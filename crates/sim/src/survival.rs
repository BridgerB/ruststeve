//! Issue 10b: the server's side of digging, drops, pickup and window 0, each rule read from the
//! 26.1.2 jar with `javap` (brain/ruststeve/design/server-model.md):
//!
//! - digging: `ServerPlayerGameMode.handleBlockBreakAction` and `tick`, with the progress of
//!   `BlockBehaviour.getDestroyProgress` and `Player.getDestroySpeed`;
//! - drops: `Block.popResource` and the `ItemEntity` constructor, then `ItemEntity.tick`;
//! - pickup: `Player.aiStep`'s touch box and `ItemEntity.playerTouch`, `Inventory.add`;
//! - window 0: `ServerGamePacketListenerImpl.handleContainerClick`,
//!   `AbstractContainerMenu.doClick`, `InventoryMenu.quickMoveStack`, `ResultSlot.onTake` and
//!   `CraftingMenu.slotChangedCraftingGrid`.

use data::{BlockKind, ItemKind};
use protocol::metadata::MetaValue;
use protocol::slot::Slot;
use protocol::{EncodeError, S2c, State};

use crate::{PLAYER_ID, Sim, Wire, wire};

/// A stack: an item and how many (at least 1).
pub type Stack = (ItemKind, i32);

/// Window 0's menu slots: 0 the craft result, 1-4 the 2x2 grid, 5-8 armour, 9-35 the main
/// inventory, 36-44 the hotbar, 45 the offhand.
pub const MENU_SLOTS: usize = 46;
const RESULT: usize = 0;
const GRID: [usize; 4] = [1, 2, 3, 4];
const HOTBAR: usize = 36;

/// FINISH is accepted once the progress reaches this (vanilla's 0.7f in handleBlockBreakAction).
const FINISH_ACCEPT: f32 = 0.7;
/// The block interaction range (the attribute's default 4.5) and the 1.0 slack
/// `isWithinBlockInteractionRange(pos, 1.0)` adds.
const INTERACTION_RANGE: f64 = 4.5 + 1.0;
/// `setDefaultPickUpDelay`: ticks before a dropped item can be picked up.
pub const PICKUP_DELAY: u32 = 10;
/// A thrown item (the cursor dropped when the window closes): `setPickUpDelay(40)`.
const THROW_PICKUP_DELAY: u32 = 40;
/// The item entity's size (EntityType.ITEM: 0.25 by 0.25).
const ITEM_SIZE: f64 = 0.25;
/// Gravity and drag of an item entity (`ItemEntity.getDefaultGravity` 0.04, the 0.98 drag).
const ITEM_GRAVITY: f64 = 0.04;
const ITEM_DRAG: f64 = 0.98;
/// Friction under an item on the ground: the block's (0.6 for all but ice and slime) times 0.98.
const GROUND_FRICTION: f64 = 0.6 * 0.98;
/// `Entity.moveTowardsClosestSpace` (javap probe 49107127743): the push's speed,
/// `nextFloat() * 0.2 + 0.1`, and the scale on the motion it keeps (0.75).
const PUSH_SPEED_SPREAD: f32 = 0.2;
const PUSH_SPEED_MIN: f32 = 0.1;
const PUSH_KEEP: f64 = 0.75;
/// A double in [0, 1), an entity's own draw at a tick: splitmix64 of its id and age.
fn entity_random((id, age): (i32, u32)) -> f64 {
    let mut z = (u64::from(id as u32) << 32 | u64::from(age)).wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^= z >> 31;
    (z >> 11) as f64 / (1u64 << 53) as f64
}

/// `ItemEntity.tick`: a tick whose motion changed by more than this (squared, 0.01: 0.1 a
/// tick) marks `hasImpulse`, and `ServerEntity.sendChanges` sends the item's place and
/// motion that tick rather than at its 20-tick update (case 186's real drop: sent as the
/// gravel's push moved it, again as it fell, again where it landed).
const IMPULSE_SQR: f64 = 0.01;
/// `new ItemEntity(level, x, y, z, stack)`: the motion up a dropped item starts with.
const ITEM_LAUNCH: f64 = 0.2;
/// An item entity despawns after 6000 ticks (five minutes).
const ITEM_LIFETIME: u32 = 6000;
/// How often the server tells the client where an item is (EntityType.ITEM's update interval).
const ITEM_UPDATE_EVERY: u32 = 20;
/// The player's touch box grows this much sideways and up (`Player.aiStep`).
const TOUCH_SIDEWAYS: f64 = 1.0;
const TOUCH_UP: f64 = 0.5;
/// The item entity's metadata index for its stack.
const ITEM_STACK_INDEX: u8 = 8;
/// An item's max stack size, from its default components (generated, issue 11a).
fn max_stack(item: ItemKind) -> i32 {
    data::generated::item_props::max_stack(item)
}

/// Where a menu slot is stored: the result, a grid cell, or one of the inventory's menu slots
/// (window 0's numbering).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Loc {
    Result,
    Grid(usize),
    Inv(usize),
    /// An open furnace's own slot: 0 input, 1 fuel, 2 result (issue 13a).
    Furnace(usize),
    /// An open chest's own slot, 0-26 (issue 77).
    Chest(usize),
}

/// The armour slot (5 helmet, 6 chestplate, 7 leggings, 8 boots) a piece of armour is worn in
/// (the `Equippable` slot of its default components, by its name).
fn armour_slot(item: ItemKind) -> Option<usize> {
    let n = item.name()?;
    [
        ("_helmet", 5),
        ("_chestplate", 6),
        ("_leggings", 7),
        ("_boots", 8),
    ]
    .into_iter()
    .find_map(|(suffix, slot)| n.ends_with(suffix).then_some(slot))
}

/// A furnace's open menu (`FurnaceMenu`, issue 13a): its slots live in the block entity.
#[derive(Clone, Debug, PartialEq)]
pub struct FurnaceMenu {
    pub id: i32,
    pub pos: (i32, i32, i32),
    pub state_id: i32,
    remote: [Option<Stack>; MENU_SLOTS],
    remote_props: [i32; 4],
}

/// A furnace menu's slots: its 3, then the inventory's 36 (window 0's 9-44).
const FURNACE_MENU_SLOTS: usize = 39;

/// A crafting table's open menu (`CraftingMenu`, issue 11a).
#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    pub id: i32,
    pub pos: (i32, i32, i32),
    pub grid: [Option<Stack>; 9],
    pub result: Option<Stack>,
    pub state_id: i32,
    remote: [Option<Stack>; MENU_SLOTS],
}

/// The blocks report's definitions a placed block replaces (air and water aside): plants, snow.
const REPLACEABLE: &[&str] = &[
    "tall_grass",
    "double_plant",
    "short_dry_grass",
    "tall_dry_grass",
    "dry_vegetation",
    "leaf_litter",
    "flower_bed",
    "snow_layer",
    "vine",
];

/// A dig the server is timing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dig {
    pub pos: (i32, i32, i32),
    /// The game tick it started (`destroyProgressStart`).
    pub start: u64,
}

/// An item entity in the model's world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ItemEntity {
    pub stack: Stack,
    pub pos: [f64; 3],
    pub velocity: [f64; 3],
    pub on_ground: bool,
    pub pickup_delay: u32,
    pub age: u32,
}

/// The player's side of play the model keeps for issue 10.
#[derive(Clone, Debug, PartialEq)]
pub struct Survival {
    /// Window 0 as the server holds it, and the cursor.
    pub slots: [Option<Stack>; MENU_SLOTS],
    pub carried: Option<Stack>,
    pub state_id: i32,
    /// What the server believes the client shows (vanilla's remote slots and carried).
    remote: [Option<Stack>; MENU_SLOTS],
    remote_carried: Option<Stack>,
    /// The selected hotbar slot, 0-8.
    pub held: u8,
    pub on_ground: bool,
    pub dig: Option<Dig>,
    pub delayed: Option<Dig>,
    pub items: std::collections::BTreeMap<i32, ItemEntity>,
    next_entity: i32,
    /// Drops a recording showed, in order: the block's cell, where the item first stood and its
    /// velocity (a case's cut). A block broken at a cell in the list drops its item there, as
    /// the server's random spread did, not as the sim's own seed would.
    pub recorded_drops: std::collections::VecDeque<([i32; 3], [f64; 3], [f64; 3])>,
    rng: u64,
    /// Blocks broken, items picked up, clicks handled: the parity table's counts.
    pub broken: u64,
    pub picked: u64,
    pub clicks: u64,
    /// Ice broken that melted into water (`IceBlock.playerDestroy`), the ice rule's count.
    pub ice_melted: u64,
    /// A crafting table's menu, when one is open (issue 11a), and the last container id given.
    pub table: Option<Table>,
    pub(crate) container_counter: i32,
    /// Furnaces placed, by position, and the one whose menu is open (issue 13a).
    pub furnaces: std::collections::BTreeMap<(i32, i32, i32), crate::furnace::Furnace>,
    pub furnace: Option<FurnaceMenu>,
    /// Chests opened, by position, and the one whose menu is open (issue 77).
    pub chests: std::collections::BTreeMap<(i32, i32, i32), crate::chest::Chest>,
    pub chest: Option<crate::chest::ChestMenu>,
    /// Blocks placed.
    pub placed: u64,
    /// Air, fire, hunger, eating and placed mobs (issue 12a, `life`).
    pub life: crate::life::Life,
}

impl Survival {
    pub fn new(seed: u64) -> Self {
        Self {
            slots: [None; MENU_SLOTS],
            carried: None,
            state_id: 0,
            remote: [None; MENU_SLOTS],
            remote_carried: None,
            held: 0,
            on_ground: false,
            dig: None,
            delayed: None,
            items: std::collections::BTreeMap::new(),
            next_entity: PLAYER_ID + 1,
            recorded_drops: std::collections::VecDeque::new(),
            rng: seed ^ 0x9e37_79b9_7f4a_7c15,
            broken: 0,
            picked: 0,
            clicks: 0,
            ice_melted: 0,
            table: None,
            container_counter: 0,
            furnaces: std::collections::BTreeMap::new(),
            furnace: None,
            chests: std::collections::BTreeMap::new(),
            chest: None,
            placed: 0,
            life: crate::life::Life::default(),
        }
    }

    /// splitmix64: the model's own seeded randomness (a function of the run's seed).
    fn next_u64(&mut self) -> u64 {
        self.rng = self.rng.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.rng;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// A double in [0, 1), as `RandomSource.nextDouble`.
    pub(crate) fn next_double(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// `Mth.nextDouble(random, lo, hi)`.
    fn between(&mut self, lo: f64, hi: f64) -> f64 {
        lo + self.next_double() * (hi - lo)
    }

    /// The next entity id the model gives.
    /// Ids handed out after this are above `id`.
    pub(crate) fn bump_ids_past(&mut self, id: i32) {
        self.next_entity = self.next_entity.max(id.saturating_add(1));
    }

    pub(crate) fn next_id(&mut self) -> i32 {
        let id = self.next_entity;
        self.next_entity += 1;
        id
    }

    pub(crate) fn held_slot_index(&self) -> usize {
        self.held_menu_slot()
    }

    pub(crate) fn held_menu_slot(&self) -> usize {
        HOTBAR + usize::from(self.held)
    }

    /// The held stack.
    pub fn held_stack(&self) -> Option<Stack> {
        self.slots.get(self.held_menu_slot()).copied().flatten()
    }

    /// `ItemUtils.createFilledResult` for the held stack (a bucket filled or emptied, issue
    /// 14a): one held becomes `to`; of more, one goes and `to` is added as a pickup is (dropped
    /// by the server when there is no room; here lost).
    pub(crate) fn fill_held(&mut self, to: data::ItemKind) {
        let s = self.held_menu_slot();
        match self.slots.get(s).copied().flatten() {
            Some((_, 1)) => {
                if let Some(slot) = self.slots.get_mut(s) {
                    *slot = Some((to, 1));
                }
            }
            Some((k, n)) => {
                if let Some(slot) = self.slots.get_mut(s) {
                    *slot = Some((k, n - 1));
                }
                self.add((to, 1));
            }
            None => {}
        }
    }

    /// Give a stack (a checkpoint start's kit, a test): into the inventory as a pickup goes.
    pub fn give(&mut self, stack: Stack) -> i32 {
        self.add(stack)
    }

    /// `Inventory.add`: first into stacks of the same item with room (the selected slot, the
    /// offhand, then inventory order 0-35), then into the first free slot (0-35, the hotbar
    /// first). What did not fit is returned.
    fn add(&mut self, (item, mut count): Stack) -> i32 {
        let order: Vec<usize> = std::iter::once(self.held_menu_slot())
            .chain(std::iter::once(45))
            .chain((0..9).map(|i| HOTBAR + i))
            .chain(9..36)
            .collect();
        for &s in &order {
            if count == 0 {
                return 0;
            }
            if let Some(Some((k, n))) = self.slots.get_mut(s)
                && *k == item
                && *n < max_stack(item)
            {
                let moved = count.min(max_stack(item) - *n);
                *n += moved;
                count -= moved;
            }
        }
        let free: Vec<usize> = (0..9).map(|i| HOTBAR + i).chain(9..36).collect();
        for s in free {
            if count == 0 {
                return 0;
            }
            if let Some(slot) = self.slots.get_mut(s)
                && slot.is_none()
            {
                let moved = count.min(max_stack(item));
                *slot = Some((item, moved));
                count -= moved;
            }
        }
        count
    }
}

pub(crate) fn slot_of(s: Option<Stack>) -> Slot {
    match s {
        Some((item, count)) => Slot::item(item.id(), count),
        None => Slot::Empty,
    }
}

/// The block types (the blocks report's `definition`) that need the block under them.
const RESTS_ON_BELOW: &[&str] = &[
    "tall_grass",
    "double_plant",
    "tall_flower",
    "flower",
    "flower_bed",
    "leaf_litter",
    "bush",
    "firefly_bush",
    "short_dry_grass",
    "tall_dry_grass",
    "dry_vegetation",
    "sweet_berry_bush",
    "mushroom",
    "sapling",
    "snow_layer",
    "sugar_cane",
    "torch",
    "carpet",
    "wool_carpet",
];

/// Of those, the two-high ones (a lower and an upper half of the same block).
const TWO_HIGH: &[&str] = &["double_plant", "tall_flower"];

/// A state's value for one property: the state's offset from the block's first, with the last
/// property counting fastest (the blocks report's order).
/// The state with one property set to a value (the blocks report's order: the last property
/// varies fastest), `None` when the block has no such property or value.
pub fn with_property(state: u32, name: &str, value: &str) -> Option<u32> {
    let info = data::block_of_state(state)?.info()?;
    let mut offset = state.checked_sub(info.first_state)?;
    let mut digits = Vec::new();
    for p in info.properties.iter().rev() {
        let n = u32::try_from(p.values.len()).ok()?.max(1);
        digits.push((p, n, offset % n));
        offset /= n;
    }
    let mut out = 0u32;
    let mut scale = 1u32;
    let mut found = false;
    for (p, n, d) in digits {
        let d = if p.name == name {
            found = true;
            u32::try_from(p.values.iter().position(|v| *v == value)?).ok()?
        } else {
            d
        };
        out += d * scale;
        scale *= n;
    }
    found.then_some(info.first_state + out)
}

pub fn property(state: u32, name: &str) -> Option<&'static str> {
    let info = data::block_of_state(state)?.info()?;
    let mut offset = state.checked_sub(info.first_state)?;
    for p in info.properties.iter().rev() {
        let n = u32::try_from(p.values.len()).ok()?.max(1);
        let value = p.values.get(usize::try_from(offset % n).ok()?).copied();
        if p.name == name {
            return value;
        }
        offset /= n;
    }
    None
}

pub(crate) fn block_kind(sim: &Sim, (x, y, z): (i32, i32, i32)) -> Option<BlockKind> {
    sim.state_at(x, y, z).and_then(data::block_of_state)
}

fn is_air(k: Option<BlockKind>) -> bool {
    matches!(
        k,
        None | Some(BlockKind::Air | BlockKind::CaveAir | BlockKind::VoidAir)
    )
}

/// A grid as a recipe sees it: the cells trimmed to the smallest box holding every item.
fn trimmed(width: usize, grid: &[Option<ItemKind>]) -> (usize, usize, Vec<Option<ItemKind>>) {
    let at = |r: usize, c: usize| grid.get(r * width + c).copied().flatten();
    let rows: Vec<usize> = (0..width)
        .filter(|r| (0..width).any(|c| at(*r, c).is_some()))
        .collect();
    let cols: Vec<usize> = (0..width)
        .filter(|c| (0..width).any(|r| at(r, *c).is_some()))
        .collect();
    let (Some(r0), Some(r1), Some(c0), Some(c1)) =
        (rows.first(), rows.last(), cols.first(), cols.last())
    else {
        return (0, 0, Vec::new());
    };
    let cells = (*r0..=*r1)
        .flat_map(|r| (*c0..=*c1).map(move |c| (r, c)))
        .map(|(r, c)| at(r, c))
        .collect();
    (c1 - c0 + 1, r1 - r0 + 1, cells)
}

/// Whether a set of items fills each ingredient once, in any order.
fn shapeless_matches(items: &[ItemKind], ingredients: &[&[ItemKind]]) -> bool {
    if items.len() != ingredients.len() {
        return false;
    }
    fn assign(items: &[ItemKind], ingredients: &[&[ItemKind]], used: &mut Vec<bool>) -> bool {
        let Some((first, rest)) = items.split_first() else {
            return true;
        };
        for (i, ing) in ingredients.iter().enumerate() {
            if used.get(i).copied().unwrap_or(true) || !ing.contains(first) {
                continue;
            }
            if let Some(u) = used.get_mut(i) {
                *u = true;
            }
            if assign(rest, ingredients, used) {
                return true;
            }
            if let Some(u) = used.get_mut(i) {
                *u = false;
            }
        }
        false
    }
    assign(items, ingredients, &mut vec![false; ingredients.len()])
}

/// The crafting result of a square grid (2x2 or 3x3, `width` cells a row), from the generated
/// recipes (shaped, as laid or mirrored, and shapeless).
pub fn craft_result(width: usize, grid: &[Option<ItemKind>]) -> Option<Stack> {
    use data::types::Shape;
    let (w, h, cells) = trimmed(width, grid);
    if cells.is_empty() {
        return None;
    }
    let items: Vec<ItemKind> = cells.iter().flatten().copied().collect();
    data::generated::recipes::RECIPES
        .iter()
        .find(|r| match r.shape {
            Shape::Shaped {
                width,
                height,
                cells: pattern,
            } => {
                if usize::from(width) != w || usize::from(height) != h {
                    return false;
                }
                let fits = |mirror: bool| {
                    (0..h).all(|row| {
                        (0..w).all(|col| {
                            let pc = if mirror { w - 1 - col } else { col };
                            let want = pattern.get(row * w + pc).copied().flatten();
                            let have = cells.get(row * w + col).copied().flatten();
                            match (want, have) {
                                (None, None) => true,
                                (Some(ing), Some(item)) => ing.contains(&item),
                                (None, Some(_)) | (Some(_), None) => false,
                            }
                        })
                    })
                };
                fits(false) || fits(true)
            }
            Shape::Shapeless { ingredients } => shapeless_matches(&items, ingredients),
        })
        .map(|r| (r.result, i32::from(r.count)))
}

impl Sim {
    /// The game mode's dig progress for one tick (`BlockBehaviour.getDestroyProgress` with the
    /// held item, `data::dig`): the eyes in water and the feet off the ground slow it.
    pub fn destroy_progress(&self, kind: BlockKind) -> f32 {
        let eye = [self.pos[0], self.pos[1] + physics::EYE_HEIGHT, self.pos[2]];
        let eye_cell = (
            eye[0].floor() as i32,
            eye[1].floor() as i32,
            eye[2].floor() as i32,
        );
        let eye_in_water = self.eye_in_water(eye[1], eye_cell);
        let held = self.survival.held_stack().map(|(k, _)| k);
        data::dig::progress(kind, held, eye_in_water, self.survival.on_ground)
    }

    /// `isEyeInFluid(WATER)`: the eye below the water's surface in its cell. A water cell (or a
    /// waterlogged block, kelp, seagrass, a bubble column) holds `amount / 9` of a block, the
    /// amount 8 for a source or falling water, `8 - level` for a flow; a full block when water
    /// is above it (`FluidState.getHeight`).
    pub(crate) fn eye_in_water(&self, eye_y: f64, (x, y, z): (i32, i32, i32)) -> bool {
        let Some(state) = self.state_at(x, y, z) else {
            return false;
        };
        let Some(kind) = data::block_of_state(state) else {
            return false;
        };
        let watery = |s: u32, k: BlockKind| {
            matches!(
                k,
                BlockKind::Water
                    | BlockKind::BubbleColumn
                    | BlockKind::Kelp
                    | BlockKind::KelpPlant
                    | BlockKind::Seagrass
                    | BlockKind::TallSeagrass
            ) || property(s, "waterlogged") == Some("true")
        };
        if !watery(state, kind) {
            return false;
        }
        let above = self
            .state_at(x, y + 1, z)
            .and_then(|s| data::block_of_state(s).map(|k| (s, k)));
        let height = if above.is_some_and(|(s, k)| watery(s, k)) {
            1.0
        } else {
            let level = match kind {
                BlockKind::Water => property(state, "level")
                    .and_then(|v| v.parse::<i32>().ok())
                    .unwrap_or(0),
                _ => 0,
            };
            let amount = if level == 0 || level >= 8 {
                8
            } else {
                8 - level
            };
            f64::from(amount) / 9.0
        };
        eye_y < f64::from(y) + height
    }

    fn within_reach(&self, (x, y, z): (i32, i32, i32)) -> bool {
        let eye = [self.pos[0], self.pos[1] + physics::EYE_HEIGHT, self.pos[2]];
        // The distance from the eye to the block's box, as AABB.distanceToSqr.
        let axis = |e: f64, lo: i32| {
            let lo = f64::from(lo);
            (lo - e).max(0.0).max(e - (lo + 1.0))
        };
        let (dx, dy, dz) = (axis(eye[0], x), axis(eye[1], y), axis(eye[2], z));
        dx * dx + dy * dy + dz * dz < INTERACTION_RANGE * INTERACTION_RANGE
    }

    fn block_update(&self, (x, y, z): (i32, i32, i32)) -> Result<Wire, EncodeError> {
        wire(
            State::Play,
            &S2c::BlockUpdate {
                pos: (x, y, z),
                state: self.state_at(x, y, z).unwrap_or(0),
            },
        )
    }

    /// `handleBlockBreakAction` then `ackBlockChangesUpTo`.
    pub(crate) fn on_player_action(
        &mut self,
        status: i32,
        pos: (i32, i32, i32),
        sequence: i32,
    ) -> Result<Vec<Wire>, EncodeError> {
        let mut out = Vec::new();
        // The use let go is no block's: a drawn bow looses its arrow wherever `pos` is
        // (`ServerGamePacketListenerImpl.handlePlayerAction`, issue 76).
        if status == 5 && self.survival.life.drawing_since.is_some() {
            out.extend(self.release_bow()?);
        }
        if self.within_reach(pos) {
            match status {
                0 => out.extend(self.start_destroy(pos)?),
                2 => out.extend(self.stop_destroy(pos)?),
                1 => {
                    self.survival.dig = None;
                }
                5 => self.on_release_use(),
                other => self.violations.push(format!("player action {other}")),
            }
        }
        out.push(wire(State::Play, &S2c::BlockChangedAck { sequence })?);
        Ok(out)
    }

    fn start_destroy(&mut self, pos: (i32, i32, i32)) -> Result<Vec<Wire>, EncodeError> {
        let mut out = Vec::new();
        let kind = block_kind(self, pos);
        let progress = match kind {
            Some(k) if !is_air(kind) => self.destroy_progress(k),
            Some(_) | None => 1.0,
        };
        if !is_air(kind) && progress >= 1.0 {
            out.extend(self.destroy_and_ack(pos)?);
            return Ok(out);
        }
        if let Some(old) = self.survival.dig
            && old.pos != pos
        {
            // "abort destroying since another started": the old block is told as it is.
            out.push(self.block_update(old.pos)?);
        }
        self.survival.dig = Some(Dig {
            pos,
            start: self.ticks,
        });
        Ok(out)
    }

    fn stop_destroy(&mut self, pos: (i32, i32, i32)) -> Result<Vec<Wire>, EncodeError> {
        let Some(dig) = self.survival.dig.filter(|d| d.pos == pos) else {
            return Ok(Vec::new());
        };
        let kind = block_kind(self, pos);
        let Some(k) = kind.filter(|_| !is_air(kind)) else {
            return Ok(Vec::new());
        };
        let ticks = self.ticks.saturating_sub(dig.start);
        let done = self.destroy_progress(k) * (ticks as f32 + 1.0);
        if done >= FINISH_ACCEPT {
            self.survival.dig = None;
            return self.destroy_and_ack(pos);
        }
        // An early FINISH is not an abort: the server keeps the dig and breaks the block itself
        // once the progress reaches 1 (`hasDelayedDestroy`), unless one is already pending.
        if self.survival.delayed.is_none() {
            self.survival.dig = None;
            self.survival.delayed = Some(dig);
        }
        Ok(Vec::new())
    }

    /// `destroyAndAck`: break it, or tell the client the block as it is.
    fn destroy_and_ack(&mut self, pos: (i32, i32, i32)) -> Result<Vec<Wire>, EncodeError> {
        match self.destroy_block(pos)? {
            Some(out) => Ok(out),
            None => Ok(vec![self.block_update(pos)?]),
        }
    }

    /// `destroyBlock`: air in its place, the update, and the block's drops.
    fn destroy_block(&mut self, pos: (i32, i32, i32)) -> Result<Option<Vec<Wire>>, EncodeError> {
        let kind = block_kind(self, pos);
        let Some(k) = kind.filter(|_| !is_air(kind)) else {
            return Ok(None);
        };
        if data::generated::hardness::hardness(k).unwrap_or(0.0) < 0.0 {
            return Ok(None);
        }
        let air = BlockKind::Air.info().map_or(0, |i| i.default_state);
        // With its updates (`Level.setBlock`): the fluids beside the hole are told, so a lake
        // whose bank is dug runs into the cut, and gravel over the hole falls into it.
        let mut out = self.set_and_update(pos, air)?;
        self.survival.broken += 1;
        self.mined();
        // The tool as it was when the block broke decides the drops (`ServerPlayerGameMode.destroyBlock`:
        // a copy of the stack taken before `mineBlock` wears it): the use that breaks the tool still
        // harvests.
        let held = self.survival.held_stack().map(|(k, _)| k);
        // The held tool wears for a block that takes time to break (`ItemStack.mineBlock`; issue
        // 18): 1 a block, a sword 2 (its tool's `damage_per_block`); an instant one wears nothing.
        if data::generated::hardness::hardness(k).unwrap_or(0.0) > 0.0 {
            let sword = self
                .survival
                .held_stack()
                .and_then(|(i, _)| i.name())
                .is_some_and(|n| n.ends_with("_sword"));
            out.extend(self.wear_held(if sword { 2 } else { 1 })?);
        }
        // setBlock's neighbour updates run before the broken block's own drops: what rested on
        // it pops off first.
        out.extend(self.pop_unsupported((pos.0, pos.1 + 1, pos.2))?);
        if data::dig::harvests(k, held) {
            for item in self.roll_drops(k) {
                out.extend(self.pop_resource(pos, (item, 1))?);
            }
        }
        // `IceBlock.playerDestroy` (javap probe 49138351813), after the drops: ice broken
        // without silk touch (the bot never holds it) melts into water (`meltsInto`, a source)
        // when the block under it `blocksMotion` or is a liquid, unless the dimension has
        // `WATER_EVAPORATES` (the Nether alone, as its fast lava); else the cell stays air. The
        // model left air: a bot digging up through ice over water got a breathing hole the
        // game would have filled (#405's drownings are water escapes).
        if k == BlockKind::Ice && !self.world.fast_lava() {
            let below = self.state_at(pos.0, pos.1 - 1, pos.2);
            if below.is_some_and(|s| {
                crate::fluid::blocks_motion(s) || crate::fluid::fluid_of(s).is_some()
            }) {
                let water = BlockKind::Water.info().map_or(0, |i| i.default_state);
                out.extend(self.set_and_update(pos, water)?);
                self.survival.ice_melted += 1;
            }
        }
        Ok(Some(out))
    }

    /// A block that needs the one under it (`canSurvive`: plants, leaf litter, snow, torches)
    /// breaks when that one goes, dropping its loot (leaf litter and flower beds as many as
    /// their segments); a two-high plant loses its upper half too. Seagrass and kelp turn to
    /// water and are not modelled.
    fn pop_unsupported(&mut self, pos: (i32, i32, i32)) -> Result<Vec<Wire>, EncodeError> {
        let Some(state) = self.state_at(pos.0, pos.1, pos.2) else {
            return Ok(Vec::new());
        };
        let Some(kind) = data::block_of_state(state) else {
            return Ok(Vec::new());
        };
        let Some(info) = kind.info() else {
            return Ok(Vec::new());
        };
        if !RESTS_ON_BELOW.contains(&info.definition) {
            return Ok(Vec::new());
        }
        let air = BlockKind::Air.info().map_or(0, |i| i.default_state);
        self.world.set_block(pos.0, pos.1, pos.2, air)?;
        let mut out = vec![self.block_update(pos)?];
        let upper = (pos.0, pos.1 + 1, pos.2);
        if TWO_HIGH.contains(&info.definition) && block_kind(self, upper) == Some(kind) {
            self.world.set_block(upper.0, upper.1, upper.2, air)?;
            out.push(self.block_update(upper)?);
        }
        let count = property(state, "segment_amount")
            .and_then(|v| v.parse::<i32>().ok())
            .unwrap_or(1);
        for item in self.roll_drops(kind) {
            out.extend(self.pop_resource(pos, (item, count))?);
        }
        Ok(out)
    }

    /// The block's first loot pool: tried in order, the first that rolls under its chance.
    fn roll_drops(&mut self, kind: BlockKind) -> Vec<ItemKind> {
        let tries = data::generated::loot::drops_of(kind);
        for d in tries {
            if d.chance >= 1.0 || self.survival.next_double() < d.chance {
                return vec![d.item];
            }
        }
        Vec::new()
    }

    /// `Block.popResource`: an item entity near the block's centre with the constructor's random
    /// velocity and the default pickup delay.
    pub(crate) fn pop_resource(
        &mut self,
        (x, y, z): (i32, i32, i32),
        stack: Stack,
    ) -> Result<Vec<Wire>, EncodeError> {
        let s = &mut self.survival;
        let px = f64::from(x) + 0.5 + s.between(-0.25, 0.25);
        let py = f64::from(y) + 0.5 + s.between(-0.25, 0.25) - ITEM_SIZE / 2.0;
        let pz = f64::from(z) + 0.5 + s.between(-0.25, 0.25);
        let vx = s.next_double() * 0.2 - 0.1;
        let vz = s.next_double() * 0.2 - 0.1;
        let (pos, vel) = match s.recorded_drops.iter().position(|d| d.0 == [x, y, z]) {
            // A drop cut before the cut took the spawn packet's motion stored none (all zero):
            // the constructor's launch is 0.2 up always (javap probe 49123129110); its sideways
            // draw is not known, so none (case 186: at rest the flint drop sat in the dug cell
            // when the gravel above came down on it, where the real one was still in the air).
            Some(i) => {
                s.recorded_drops
                    .remove(i)
                    .map_or(([px, py, pz], [vx, ITEM_LAUNCH, vz]), |d| {
                        let v = if d.2 == [0.0; 3] {
                            [0.0, ITEM_LAUNCH, 0.0]
                        } else {
                            d.2
                        };
                        (d.1, v)
                    })
            }
            None => ([px, py, pz], [vx, ITEM_LAUNCH, vz]),
        };
        self.spawn_item(stack, pos, vel, PICKUP_DELAY)
    }

    /// Lay an item on the ground before the player joins (a parity row's `items`, issue 18: a
    /// pearl at the mouth), at rest with no pickup delay, as the real side's `summon item …
    /// {PickupDelay:0s}`. The join announces it.
    pub fn place_item(&mut self, stack: Stack, pos: [f64; 3]) -> i32 {
        let id = self.survival.next_id();
        self.survival.items.insert(
            id,
            ItemEntity {
                stack,
                pos,
                velocity: [0.0; 3],
                on_ground: false,
                pickup_delay: 0,
                age: 0,
            },
        );
        id
    }

    /// The items on the ground as the join tells a new player of them.
    pub(crate) fn items_added(&self) -> Result<Vec<Wire>, EncodeError> {
        let mut out = Vec::new();
        for (id, it) in &self.survival.items {
            let mut uuid = [0u8; 16];
            uuid[12..].copy_from_slice(&id.to_be_bytes());
            out.push(wire(
                State::Play,
                &S2c::AddEntity {
                    id: *id,
                    uuid,
                    kind: data::EntityKind::Item.id(),
                    x: it.pos[0],
                    y: it.pos[1],
                    z: it.pos[2],
                    velocity: [0.0; 3],
                },
            )?);
            out.push(wire(
                State::Play,
                &S2c::SetEntityData {
                    id: *id,
                    entries: vec![(ITEM_STACK_INDEX, MetaValue::Item(slot_of(Some(it.stack))))],
                },
            )?);
        }
        Ok(out)
    }

    /// An item on the ground a recording knew, under its id (a case's cut): the client has it
    /// already, so nothing is sent. `false` when the id is taken.
    pub fn place_item_as(
        &mut self,
        id: i32,
        stack: Stack,
        pos: [f64; 3],
        velocity: [f64; 3],
        pickup_delay: u32,
    ) -> bool {
        if id == crate::PLAYER_ID
            || self.survival.items.contains_key(&id)
            || self.survival.life.mobs.contains_key(&id)
        {
            return false;
        }
        self.survival.items.insert(
            id,
            ItemEntity {
                stack,
                pos,
                velocity,
                on_ground: velocity[1].abs() < 1e-6,
                pickup_delay,
                age: 0,
            },
        );
        self.survival.bump_ids_past(id);
        true
    }

    pub(crate) fn spawn_item(
        &mut self,
        stack: Stack,
        pos: [f64; 3],
        velocity: [f64; 3],
        pickup_delay: u32,
    ) -> Result<Vec<Wire>, EncodeError> {
        let id = self.survival.next_entity;
        self.survival.next_entity += 1;
        let mut uuid = [0u8; 16];
        uuid[..8].copy_from_slice(&self.survival.next_u64().to_be_bytes());
        uuid[8..].copy_from_slice(&self.survival.next_u64().to_be_bytes());
        self.survival.items.insert(
            id,
            ItemEntity {
                stack,
                pos,
                velocity,
                on_ground: false,
                pickup_delay,
                age: 0,
            },
        );
        Ok(vec![
            wire(
                State::Play,
                &S2c::AddEntity {
                    id,
                    uuid,
                    kind: data::EntityKind::Item.id(),
                    x: pos[0],
                    y: pos[1],
                    z: pos[2],
                    velocity: [0.0; 3],
                },
            )?,
            wire(
                State::Play,
                &S2c::SetEntityData {
                    id,
                    entries: vec![(ITEM_STACK_INDEX, MetaValue::Item(slot_of(Some(stack))))],
                },
            )?,
        ])
    }

    /// The game mode's tick: a delayed destroy breaks once its progress reaches 1.
    pub(crate) fn tick_digging(&mut self) -> Result<Vec<Wire>, EncodeError> {
        let Some(d) = self.survival.delayed else {
            return Ok(Vec::new());
        };
        let kind = block_kind(self, d.pos);
        let Some(k) = kind.filter(|_| !is_air(kind)) else {
            self.survival.delayed = None;
            return Ok(Vec::new());
        };
        let ticks = self.ticks.saturating_sub(d.start);
        if self.destroy_progress(k) * (ticks as f32 + 1.0) >= 1.0 {
            self.survival.delayed = None;
            return Ok(self.destroy_block(d.pos)?.unwrap_or_default());
        }
        Ok(Vec::new())
    }

    /// Where an item at (x, z) stops falling: the highest top of what collides under `y` in
    /// any column its box's footprint (0.25 square, shrunk 1e-7 a side as `item_stuck`)
    /// stands over (`Entity.collide` takes the whole box). The centre's column alone let a
    /// drop over the edge of a step fall past the step's top into it, where the push took
    /// it (probe 925: most of the pushes left in cases 342-stairs-lane7 and
    /// 343-idle-boxed-falling, fresh drops falling at -0.2 into the block beside).
    fn floor_under(&self, x: f64, y: f64, z: f64) -> Option<f64> {
        const SHRINK: f64 = 1e-7;
        let h = ITEM_SIZE / 2.0 - SHRINK;
        let cells = |lo: f64, hi: f64| (lo.floor() as i32)..=(hi.floor() as i32);
        let top = y.floor() as i32;
        let column = |cx: i32, cz: i32| {
            (top - 64..=top).rev().find_map(|cy| {
                let h = self.solid(cx, cy, cz)?;
                let surface = f64::from(cy) + h;
                (surface <= y + 1e-9).then_some(surface)
            })
        };
        cells(x - h, x + h)
            .flat_map(|cx| cells(z - h, z + h).map(move |cz| (cx, cz)))
            .filter_map(|(cx, cz)| column(cx, cz))
            .max_by(f64::total_cmp)
    }

    /// The underside of the lowest block an item's box, rising from its top at `from` to `to`,
    /// would run into in the cells over its footprint; `None` when the way is open. The
    /// footprint is shrunk by 1e-7 a side so a drop resting against a wall does not read the
    /// wall's cells as over it (as `item_stuck`).
    fn ceiling_over(&self, x: f64, from: f64, to: f64, z: f64) -> Option<f64> {
        const SHRINK: f64 = 1e-7;
        let h = ITEM_SIZE / 2.0 - SHRINK;
        let cells = |lo: f64, hi: f64| (lo.floor() as i32)..=(hi.floor() as i32);
        // The first cell over the box's top (a top at a cell's face starts in the next one).
        let lo = (from + SHRINK).floor() as i32;
        let hi = to.floor() as i32;
        (lo..=hi).find_map(|cy| {
            let hit = cells(x - h, x + h)
                .any(|cx| cells(z - h, z + h).any(|cz| self.solid(cx, cy, cz).is_some()));
            let bottom = f64::from(cy);
            (hit && bottom < to && bottom >= from - SHRINK).then_some(bottom)
        })
    }

    /// Whether an item's box at (x, y, z) would be inside something that collides.
    fn item_blocked(&self, x: f64, y: f64, z: f64) -> bool {
        let h = ITEM_SIZE / 2.0;
        let cells = |lo: f64, hi: f64| (lo.floor() as i32)..=(hi.floor() as i32);
        cells(x - h, x + h).any(|cx| {
            cells(z - h, z + h).any(|cz| {
                cells(y + 1e-3, y + ITEM_SIZE - 1e-3).any(|cy| {
                    self.solid(cx, cy, cz)
                        .is_some_and(|top| y + 1e-3 < f64::from(cy) + top)
                })
            })
        })
    }

    /// `Entity.moveTowardsClosestSpace` from an item's centre: of north, south, west, east and
    /// up (in that order, the first nearest kept), the side whose neighbour is not a full
    /// collision cube and whose face is nearest; up when none is open. The motion on that
    /// axis becomes the push, the rest is kept at 0.75.
    fn push_to_closest_space(&self, pos: [f64; 3], v: [f64; 3], who: (i32, u32)) -> [f64; 3] {
        let c = [pos[0], pos[1] + ITEM_SIZE / 2.0, pos[2]];
        let cell = c.map(|a| a.floor() as i32);
        let d = [0, 1, 2].map(|i| c[i] - f64::from(cell[i]));
        // (axis, step) for NORTH, SOUTH, WEST, EAST, UP.
        let dirs: [(usize, i32); 5] = [(2, -1), (2, 1), (0, -1), (0, 1), (1, 1)];
        let mut best = (1, 1);
        let mut best_dist = f64::MAX;
        for (axis, step) in dirs {
            let mut n = cell;
            n[axis] += step;
            if self.full_cube(n[0], n[1], n[2]) {
                continue;
            }
            let dist = if step > 0 { 1.0 - d[axis] } else { d[axis] };
            if dist < best_dist {
                best_dist = dist;
                best = (axis, step);
            }
        }
        // The entity's own random (`Entity.random`), not the model's shared stream: a push
        // draws nothing the other draws (mob drops, arrows' spread) would then see shifted.
        let r = entity_random(who);
        let speed = f64::from(r as f32 * PUSH_SPEED_SPREAD + PUSH_SPEED_MIN);
        let mut out = v.map(|a| a * PUSH_KEEP);
        out[best.0] = f64::from(best.1) * speed;
        out
    }

    /// `ItemEntity.tick`'s `!noCollision(box.deflate(1.0E-7))`: the item's box, shrunk by 1e-7
    /// on every side, overlaps a block's collision. A box that only touches a face (a drop that
    /// came to rest against a wall, at x n + 0.125) does not (probe 819: without the shrink 1,901
    /// pushes in case 168-arrow-jungle, most of drops at rest beside a block from the first tick).
    fn item_stuck(&self, p: [f64; 3]) -> bool {
        const DEFLATE: f64 = 1e-7;
        let h = ITEM_SIZE / 2.0 - DEFLATE;
        let (lo, hi) = (p[1] + DEFLATE, p[1] + ITEM_SIZE - DEFLATE);
        let cells = |a: f64, b: f64| (a.floor() as i32)..=(b.floor() as i32);
        cells(p[0] - h, p[0] + h).any(|cx| {
            cells(p[2] - h, p[2] + h).any(|cz| {
                // Only full cubes the model holds. A cell of a column it lacks is no wall (the
                // game ticks no item there; probe 823). A partial shape is known only by its
                // top, not its sides: bamboo and azalea read as filling their cells, and the
                // drops beside their stalks in case 168-arrow-jungle were pushed every tick
                // (probe 827: an oak sapling in bamboo 1,808 times). A drop held in a partial
                // block is not pushed.
                cells(lo, hi)
                    .any(|cy| self.state_at(cx, cy, cz).is_some() && self.full_cube(cx, cy, cz))
            })
        })
    }

    /// `BlockState.isCollisionShapeFullBlock`: a full cube of collision (a cell the model does
    /// not hold counts as one, so nothing is pushed into the unknown).
    fn full_cube(&self, x: i32, y: i32, z: i32) -> bool {
        use data::types::Collision;
        self.state_at(x, y, z).is_none_or(|s| {
            matches!(
                data::block_of_state(s).and_then(data::generated::shapes::collision),
                Some(Collision::Full)
            )
        })
    }

    /// `ItemEntity.tick` for each item: gravity, the move (straight down onto what is under it;
    /// sideways the drift is small and not collided), drag and friction; the delay and the age.
    /// Then `Player.aiStep`'s touch: an item with no delay left inside the grown box is picked
    /// up as far as the inventory has room.
    pub(crate) fn tick_items(&mut self) -> Result<Vec<Wire>, EncodeError> {
        let mut out = Vec::new();
        let ids: Vec<i32> = self.survival.items.keys().copied().collect();
        let mut gone = Vec::new();
        for id in ids {
            let Some(mut it) = self.survival.items.get(&id).copied() else {
                continue;
            };
            it.age += 1;
            it.pickup_delay = it.pickup_delay.saturating_sub(1);
            if it.age >= ITEM_LIFETIME {
                gone.push(id);
                continue;
            }
            // `ItemEntity.tick`: a box that does not fit where it is (a block landed or was set
            // on it; #167's falling gravel on a dug drop) has no physics this tick and is
            // pushed toward the nearest open side, after the gravity (case 186: the flint
            // dig's drop under the gravel that fell into its cell went out into the open
            // column beside it and down, as the real drop did, where the model left it in
            // the block).
            let before = it.velocity;
            if self.item_stuck(it.pos) {
                it.velocity[1] -= ITEM_GRAVITY;
                it.velocity = self.push_to_closest_space(it.pos, it.velocity, (id, it.age));
                it.pos = [
                    it.pos[0] + it.velocity[0],
                    it.pos[1] + it.velocity[1],
                    it.pos[2] + it.velocity[2],
                ];
                it.on_ground = false;
            } else if !it.on_ground {
                it.velocity[1] -= ITEM_GRAVITY;
                // Sideways, a move into a block is stopped on that axis (Entity.collide, per
                // axis): a drop beside a trunk stays in the dug log's column rather than sinking
                // into the higher ground next to it (found by issue 10c's sim measure).
                let mut x = it.pos[0] + it.velocity[0];
                if self.item_blocked(x, it.pos[1], it.pos[2]) {
                    x = it.pos[0];
                    it.velocity[0] = 0.0;
                }
                let mut z = it.pos[2] + it.velocity[2];
                if self.item_blocked(x, it.pos[1], z) {
                    z = it.pos[2];
                    it.velocity[2] = 0.0;
                }
                let mut next = [x, it.pos[1] + it.velocity[1], z];
                // Upward, a move into a block's underside stops there and the rise ends
                // (`Entity.move`: the collided y, then `updateEntityMovementAfterFallOn` zeroes
                // y on any vertical collision). Without it a drop launched 0.2 up in a 2-high
                // stair cut went into the rock over it, and the push carried it out the top:
                // probe 913, case 342-stairs-lane7, 3,393 pushes, a cobblestone from y 33 to 65.
                if it.velocity[1] > 0.0
                    && let Some(c) =
                        self.ceiling_over(x, it.pos[1] + ITEM_SIZE, next[1] + ITEM_SIZE, z)
                {
                    next[1] = c - ITEM_SIZE;
                    it.velocity[1] = 0.0;
                }
                let floor = self.floor_under(next[0], it.pos[1].max(next[1]), next[2]);
                match floor {
                    Some(f) if next[1] <= f => {
                        it.pos = [next[0], f, next[2]];
                        it.velocity[1] = 0.0;
                        it.on_ground = true;
                    }
                    Some(_) | None => it.pos = next,
                }
            }
            let f = if it.on_ground {
                GROUND_FRICTION
            } else {
                ITEM_DRAG
            };
            it.velocity = [
                it.velocity[0] * f,
                it.velocity[1] * ITEM_DRAG,
                it.velocity[2] * f,
            ];
            self.survival.items.insert(id, it);
            let impulse = (0..3)
                .map(|i| (it.velocity[i] - before[i]).powi(2))
                .sum::<f64>()
                > IMPULSE_SQR;
            if impulse {
                out.push(wire(
                    State::Play,
                    &S2c::SetEntityMotion {
                        id,
                        velocity: it.velocity,
                    },
                )?);
            }
            if impulse || it.age.is_multiple_of(ITEM_UPDATE_EVERY) {
                out.push(wire(
                    State::Play,
                    &S2c::EntityPositionSync {
                        id,
                        x: it.pos[0],
                        y: it.pos[1],
                        z: it.pos[2],
                    },
                )?);
            }
        }
        out.extend(self.touch_items()?);
        for id in &gone {
            self.survival.items.remove(id);
        }
        if !gone.is_empty() {
            out.push(wire(State::Play, &S2c::RemoveEntities { ids: gone })?);
        }
        Ok(out)
    }

    fn touch_items(&mut self) -> Result<Vec<Wire>, EncodeError> {
        if self.health <= 0.0 {
            return Ok(Vec::new());
        }
        let b = physics::aabb(self.pos);
        let reach = [
            b[0] - TOUCH_SIDEWAYS,
            b[1] - TOUCH_UP,
            b[2] - TOUCH_SIDEWAYS,
            b[3] + TOUCH_SIDEWAYS,
            b[4] + TOUCH_UP,
            b[5] + TOUCH_SIDEWAYS,
        ];
        let mut out = Vec::new();
        let mut taken = Vec::new();
        let touching: Vec<(i32, ItemEntity)> = self
            .survival
            .items
            .iter()
            .filter(|(_, it)| it.pickup_delay == 0)
            .filter(|(_, it)| {
                let h = ITEM_SIZE / 2.0;
                let ib = [
                    it.pos[0] - h,
                    it.pos[1],
                    it.pos[2] - h,
                    it.pos[0] + h,
                    it.pos[1] + ITEM_SIZE,
                    it.pos[2] + h,
                ];
                (0..3).all(|a| physics::overlaps(&reach, &ib, a))
            })
            .map(|(id, it)| (*id, *it))
            .collect();
        for (id, it) in touching {
            let left = self.survival.add(it.stack);
            let amount = it.stack.1 - left;
            if amount == 0 {
                continue;
            }
            self.survival.picked += 1;
            out.push(wire(
                State::Play,
                &S2c::TakeItemEntity {
                    item: id,
                    collector: PLAYER_ID,
                    amount,
                },
            )?);
            if left == 0 {
                self.survival.items.remove(&id);
                taken.push(id);
            } else if let Some(e) = self.survival.items.get_mut(&id) {
                e.stack.1 = left;
            }
        }
        if !taken.is_empty() {
            out.push(wire(State::Play, &S2c::RemoveEntities { ids: taken })?);
        }
        Ok(out)
    }

    /// The menu open now: a crafting table's, else the inventory's (window 0).
    fn menu_id(&self) -> i32 {
        if let Some(c) = &self.survival.chest {
            return c.id;
        }
        match (&self.survival.table, &self.survival.furnace) {
            (Some(t), _) => t.id,
            (None, Some(f)) => f.id,
            (None, None) => 0,
        }
    }

    /// The open menu's slot count.
    fn menu_size(&self) -> usize {
        if self.survival.chest.is_some() {
            return crate::chest::MENU;
        }
        if self.survival.furnace.is_some() {
            FURNACE_MENU_SLOTS
        } else {
            MENU_SLOTS
        }
    }

    /// The client's view of a menu slot, as the server last told it.
    fn remote_slot(&self, i: usize) -> Option<Stack> {
        if let Some(c) = &self.survival.chest {
            return c.remote.get(i).copied().flatten();
        }
        match (&self.survival.table, &self.survival.furnace) {
            (Some(t), _) => t.remote.get(i).copied().flatten(),
            (None, Some(f)) => f.remote.get(i).copied().flatten(),
            (None, None) => self.survival.remote.get(i).copied().flatten(),
        }
    }

    fn set_remote_slot(&mut self, i: usize, v: Option<Stack>) {
        let cell = match (
            &mut self.survival.table,
            &mut self.survival.furnace,
            &mut self.survival.chest,
        ) {
            (_, _, Some(c)) => c.remote.get_mut(i),
            (Some(t), _, None) => t.remote.get_mut(i),
            (None, Some(f), None) => f.remote.get_mut(i),
            (None, None, None) => self.survival.remote.get_mut(i),
        };
        if let Some(c) = cell {
            *c = v;
        }
    }

    /// Where a menu slot is stored. Window 0: 0 the result, 1-4 the 2x2 grid, 5-45 the inventory's
    /// menu slots. A crafting table's: 0 the result, 1-9 its 3x3 grid, 10-45 the inventory's main
    /// and hotbar slots (window 0's 9-44).
    fn loc(&self, slot: usize) -> Option<Loc> {
        // A chest's: 0-26 its own, 27-62 the inventory's main and hotbar slots (issue 77).
        if self.survival.chest.is_some() {
            return match slot {
                0..=26 => Some(Loc::Chest(slot)),
                _ => crate::chest::inventory_slot(slot).map(Loc::Inv),
            };
        }
        // A furnace's: 0-2 its own, 3-38 the inventory's main and hotbar slots.
        if self.survival.furnace.is_some() {
            return match slot {
                0..=2 => Some(Loc::Furnace(slot)),
                3..=38 => Some(Loc::Inv(slot + 6)),
                _ => None,
            };
        }
        match (self.survival.table.is_some(), slot) {
            (_, 0) => Some(Loc::Result),
            (false, 1..=4) => Some(Loc::Grid(slot - 1)),
            (false, 5..=45) => Some(Loc::Inv(slot)),
            (true, 1..=9) => Some(Loc::Grid(slot - 1)),
            (true, 10..=45) => Some(Loc::Inv(slot - 1)),
            (_, _) => None,
        }
    }

    fn get(&self, l: Loc) -> Option<Stack> {
        if let Loc::Chest(i) = l {
            let pos = self.survival.chest.as_ref()?.pos;
            return self
                .survival
                .chests
                .get(&pos)?
                .items
                .get(i)
                .copied()
                .flatten();
        }
        if let Loc::Furnace(i) = l {
            let pos = self.survival.furnace.as_ref()?.pos;
            return self
                .survival
                .furnaces
                .get(&pos)?
                .items
                .get(i)
                .copied()
                .flatten();
        }
        match (&self.survival.table, l) {
            (Some(t), Loc::Result) => t.result,
            (Some(t), Loc::Grid(i)) => t.grid.get(i).copied().flatten(),
            (None, Loc::Result) => self.survival.slots.get(RESULT).copied().flatten(),
            (None, Loc::Grid(i)) => self.survival.slots.get(1 + i).copied().flatten(),
            (_, Loc::Inv(i)) => self.survival.slots.get(i).copied().flatten(),
            (_, Loc::Furnace(_) | Loc::Chest(_)) => None,
        }
    }

    fn put(&mut self, l: Loc, v: Option<Stack>) {
        if let Loc::Chest(i) = l {
            if let Some(pos) = self.survival.chest.as_ref().map(|c| c.pos)
                && let Some(cell) = self
                    .survival
                    .chests
                    .get_mut(&pos)
                    .and_then(|c| c.items.get_mut(i))
            {
                *cell = v;
            }
            return;
        }
        if let Loc::Furnace(i) = l {
            if let Some(pos) = self.survival.furnace.as_ref().map(|f| f.pos)
                && let Some(f) = self.survival.furnaces.get_mut(&pos)
            {
                f.set(i, v);
            }
            return;
        }
        let cell = match (&mut self.survival.table, l) {
            (Some(t), Loc::Result) => Some(&mut t.result),
            (Some(t), Loc::Grid(i)) => t.grid.get_mut(i),
            (None, Loc::Result) => self.survival.slots.get_mut(RESULT),
            (None, Loc::Grid(i)) => self.survival.slots.get_mut(1 + i),
            (_, Loc::Inv(i)) => self.survival.slots.get_mut(i),
            (_, Loc::Furnace(_) | Loc::Chest(_)) => None,
        };
        if let Some(c) = cell {
            *c = v;
        }
    }

    fn view(&self, slot: usize) -> Option<Stack> {
        self.loc(slot).and_then(|l| self.get(l))
    }

    /// The open menu's grid: its width and items, top left first.
    fn grid(&self) -> (usize, Vec<Option<ItemKind>>) {
        match &self.survival.table {
            Some(t) => (3, t.grid.iter().map(|s| s.map(|(k, _)| k)).collect()),
            None => (
                2,
                GRID.iter()
                    .map(|i| {
                        self.survival
                            .slots
                            .get(*i)
                            .copied()
                            .flatten()
                            .map(|(k, _)| k)
                    })
                    .collect(),
            ),
        }
    }

    fn state_id_mut(&mut self) -> &mut i32 {
        if let Some(c) = &mut self.survival.chest {
            return &mut c.state_id;
        }
        match (&mut self.survival.table, &mut self.survival.furnace) {
            (Some(t), _) => &mut t.state_id,
            (None, Some(f)) => &mut f.state_id,
            (None, None) => &mut self.survival.state_id,
        }
    }

    fn next_state_id(&mut self) -> i32 {
        let s = self.state_id_mut();
        *s += 1;
        *s
    }

    /// A menu slot as it goes on the wire: in the inventory's own menu a worn shield carries its
    /// `damage` (life.rs, `shield_wear`).
    fn slot_wire(&self, i: usize, s: Option<Stack>) -> Slot {
        let worn = (self.menu_id() == 0)
            .then(|| {
                self.survival
                    .life
                    .shield_wear
                    .get(&i)
                    .or_else(|| self.survival.life.tool_wear.get(&i))
                    .copied()
            })
            .flatten();
        match (s, worn) {
            (Some((item, count)), Some(d)) if data::generated::item_props::max_damage(item) > 0 => {
                Slot::Item {
                    item: item.id(),
                    count,
                    wear: protocol::slot::Wear {
                        damage: Some(d),
                        max_damage: None,
                    },
                }
            }
            _ => slot_of(s),
        }
    }

    /// Wear on the held tool or weapon (issue 18; `ItemStack.hurtAndBreak`): `n` uses, its `damage`
    /// component sent at once; at its max damage it breaks and its slot empties. A held item that
    /// does not wear, or a shield (worn by its own blocking rule), is left alone.
    pub(crate) fn wear_held(&mut self, n: i32) -> Result<Vec<Wire>, EncodeError> {
        let slot = self.survival.held_menu_slot();
        let Some((item, _)) = self.survival.held_stack() else {
            return Ok(Vec::new());
        };
        let max = data::generated::item_props::max_damage(item);
        if max <= 0 || item == ItemKind::Shield || n <= 0 {
            return Ok(Vec::new());
        }
        let life = &mut self.survival.life;
        let worn = life.tool_wear.get(&slot).copied().unwrap_or(0) + n;
        life.tools_worn += u64::try_from(n).unwrap_or(0);
        if worn >= max {
            life.tool_wear.remove(&slot);
            life.tools_broken += 1;
            if let Some(s) = self.survival.slots.get_mut(slot) {
                *s = None;
            }
            // The emptied slot goes out with the tick's `broadcast_changes`.
            return Ok(Vec::new());
        }
        life.tool_wear.insert(slot, worn);
        self.wear_sent(slot)
    }

    /// A worn shield's slot told at once (`broadcastChanges` sends a changed component as a
    /// changed slot), when the inventory's own menu is open.
    pub(crate) fn wear_sent(&mut self, slot: usize) -> Result<Vec<Wire>, EncodeError> {
        if self.menu_id() != 0 {
            return Ok(Vec::new());
        }
        let now = self.survival.slots.get(slot).copied().flatten();
        let item = self.slot_wire(slot, now);
        let state_id = self.next_state_id();
        Ok(vec![wire(
            State::Play,
            &S2c::ContainerSetSlot {
                window: 0,
                state_id,
                slot: i16::try_from(slot).unwrap_or(0),
                item,
            },
        )?])
    }

    /// The open menu's changes since the client was last told (`broadcastChanges`): one slot
    /// packet per changed slot, each with a new state id, and the cursor when it differs.
    pub(crate) fn broadcast_changes(&mut self) -> Result<Vec<Wire>, EncodeError> {
        let mut out = Vec::new();
        let window = self.menu_id();
        for i in 0..self.menu_size() {
            let now = self.view(i);
            if self.remote_slot(i) == now {
                continue;
            }
            self.set_remote_slot(i, now);
            let state_id = self.next_state_id();
            out.push(wire(
                State::Play,
                &S2c::ContainerSetSlot {
                    window,
                    state_id,
                    slot: i16::try_from(i).unwrap_or(0),
                    item: self.slot_wire(i, now),
                },
            )?);
        }
        if self.survival.remote_carried != self.survival.carried {
            self.survival.remote_carried = self.survival.carried;
            out.push(wire(
                State::Play,
                &S2c::SetCursorItem {
                    item: slot_of(self.survival.carried),
                },
            )?);
        }
        out.extend(self.furnace_data(false)?);
        Ok(out)
    }

    /// A furnace menu's properties the client has not been told (all of them on `full`), each
    /// a `container_set_data` (`broadcastChanges`'s data slots).
    fn furnace_data(&mut self, full: bool) -> Result<Vec<Wire>, EncodeError> {
        let Some(m) = &self.survival.furnace else {
            return Ok(Vec::new());
        };
        let (id, pos, remote) = (m.id, m.pos, m.remote_props);
        let now = self
            .survival
            .furnaces
            .get(&pos)
            .map_or([0; 4], crate::furnace::Furnace::properties);
        let mut out = Vec::new();
        for (i, (v, r)) in now.iter().zip(remote.iter()).enumerate() {
            if full || v != r {
                out.push(wire(
                    State::Play,
                    &S2c::ContainerSetData {
                        window: id,
                        property: i16::try_from(i).unwrap_or(0),
                        value: i16::try_from(*v).unwrap_or(i16::MAX),
                    },
                )?);
            }
        }
        if let Some(m) = &mut self.survival.furnace {
            m.remote_props = now;
        }
        Ok(out)
    }

    /// `sendAllDataToRemote`/`broadcastFullState`: the whole open menu with a new state id.
    pub(crate) fn full_state(&mut self) -> Result<Wire, EncodeError> {
        let window = self.menu_id();
        let view: Vec<Option<Stack>> = (0..self.menu_size()).map(|i| self.view(i)).collect();
        for (i, v) in view.iter().enumerate() {
            self.set_remote_slot(i, *v);
        }
        self.survival.remote_carried = self.survival.carried;
        let state_id = self.next_state_id();
        wire(
            State::Play,
            &S2c::ContainerSetContent {
                window,
                state_id,
                slots: view
                    .iter()
                    .enumerate()
                    .map(|(i, s)| self.slot_wire(i, *s))
                    .collect(),
                carried: Some(slot_of(self.survival.carried)),
            },
        )
    }

    /// `slotChangedCraftingGrid`: the result recomputed and sent at once with a new state id.
    fn grid_changed(&mut self) -> Result<Wire, EncodeError> {
        let (width, items) = self.grid();
        let result = craft_result(width, &items);
        self.put(Loc::Result, result);
        match &mut self.survival.table {
            Some(t) => t.remote[RESULT] = result,
            None => self.survival.remote[RESULT] = result,
        }
        let window = self.menu_id();
        let state_id = self.next_state_id();
        wire(
            State::Play,
            &S2c::ContainerSetSlot {
                window,
                state_id,
                slot: 0,
                item: slot_of(result),
            },
        )
    }

    /// `ResultSlot.onTake`: one of each grid ingredient is used up.
    fn take_result(&mut self) -> Result<Wire, EncodeError> {
        let (width, _) = self.grid();
        for i in 0..width * width {
            let v = match self.get(Loc::Grid(i)) {
                Some((k, n)) if n > 1 => Some((k, n - 1)),
                Some(_) | None => None,
            };
            self.put(Loc::Grid(i), v);
        }
        self.grid_changed()
    }

    /// `handleContainerClick` for the open menu: the click, then the changes (or the whole menu
    /// when the client's state id is not the server's). The client's claimed cursor (the bot
    /// claims nothing: empty) becomes the remote one first, as `setRemoteCarried` does.
    pub(crate) fn on_click(
        &mut self,
        window: i32,
        state_id: i32,
        slot: i16,
        button: i8,
        mode: i32,
    ) -> Result<Vec<Wire>, EncodeError> {
        if window != self.menu_id() {
            self.violations
                .push(format!("click in window {window}, open {}", self.menu_id()));
            return Ok(Vec::new());
        }
        self.survival.clicks += 1;
        let current = *self.state_id_mut();
        let stale = state_id != current;
        let mut out = self.clicked(slot, button, mode)?;
        self.survival.remote_carried = None;
        if stale {
            out.push(self.full_state()?);
        } else {
            out.extend(self.broadcast_changes()?);
        }
        Ok(out)
    }

    fn clicked(&mut self, slot: i16, button: i8, mode: i32) -> Result<Vec<Wire>, EncodeError> {
        let Ok(i) = usize::try_from(slot) else {
            if slot == -999 {
                self.violations.push("drop from the cursor".to_owned());
            }
            return Ok(Vec::new());
        };
        let Some(l) = self.loc(i) else {
            self.violations.push(format!("click slot {slot}"));
            return Ok(Vec::new());
        };
        // Mode 2 (SWAP) with button 40: an inventory slot's stack and the off hand's change
        // places (`AbstractContainerMenu.doClick`, the `F` key over a slot): how a shield gets
        // to the off hand (docs/problems/shield.md).
        if mode == 2 && button == 40 {
            match l {
                Loc::Inv(n) if (9..=44).contains(&n) => {
                    let (here, off) = (self.get(l), self.get(Loc::Inv(45)));
                    self.put(l, off);
                    self.put(Loc::Inv(45), here);
                    self.swap_wear(n, 45);
                }
                _ => self.violations.push(format!("swap click on slot {slot}")),
            }
            return Ok(Vec::new());
        }
        // Mode 2 with a hotbar button 0 to 8 (a number key over a slot): that slot's stack and the
        // hotbar slot's change places (issue 18: the hunt holds its weapon so; the model took it
        // for a bad click and moved nothing).
        if mode == 2 && (0..=8).contains(&button) {
            match l {
                Loc::Inv(n) if (9..=44).contains(&n) => {
                    let bar = HOTBAR + usize::try_from(button).unwrap_or(0);
                    let (here, there) = (self.get(l), self.get(Loc::Inv(bar)));
                    self.put(l, there);
                    self.put(Loc::Inv(bar), here);
                    self.swap_wear(n, bar);
                }
                _ => self.violations.push(format!("swap click on slot {slot}")),
            }
            return Ok(Vec::new());
        }
        if !(button == 0 || button == 1) {
            self.violations.push(format!("click button {button}"));
            return Ok(Vec::new());
        }
        match mode {
            0 => self.pickup_click(l, button == 0),
            1 => self.quick_move(i, l),
            4 => self.throw_click(l, button == 1),
            other => {
                self.violations.push(format!("click mode {other}"));
                Ok(Vec::new())
            }
        }
    }

    /// A swap's wear moves with its stacks (the shield's and the tools', keyed by slot).
    fn swap_wear(&mut self, a: usize, b: usize) {
        let life = &mut self.survival.life;
        for map in [&mut life.shield_wear, &mut life.tool_wear] {
            let (wa, wb) = (map.remove(&a), map.remove(&b));
            if let Some(w) = wa {
                map.insert(b, w);
            }
            if let Some(w) = wb {
                map.insert(a, w);
            }
        }
    }

    /// Whether a stack may be put in a slot: never the result; armour slots only armour (none of
    /// issue 11's items).
    fn may_place(l: Loc, item: ItemKind) -> bool {
        match l {
            Loc::Result | Loc::Furnace(crate::furnace::RESULT) => false,
            Loc::Inv(i) if (5..=8).contains(&i) => armour_slot(item) == Some(i),
            Loc::Inv(_) => true,
            Loc::Grid(_) => true,
            // `FurnaceFuelSlot.mayPlace`: fuel, or a bucket.
            Loc::Furnace(crate::furnace::FUEL) => {
                data::generated::fuel::fuel_ticks(item).is_some() || item == ItemKind::Bucket
            }
            Loc::Furnace(_) | Loc::Chest(_) => true,
        }
    }

    /// Mode 0 (PICKUP), left (`all`) or right.
    /// Mode 4 (THROW, `AbstractContainerMenu.doClick`): with nothing on the cursor, one item of
    /// the slot (Q) or its whole stack (ctrl+Q, button 1) thrown as `Player.drop` throws it: from
    /// the eye less 0.3, along the look at 0.3 and 0.1 up, a 0.02 spread in a random heading and
    /// up to 0.1 up or down, picked up after 40 ticks. The model ignored the mode: the bot's junk
    /// stayed in its pack.
    fn throw_click(&mut self, l: Loc, all: bool) -> Result<Vec<Wire>, EncodeError> {
        if self.survival.carried.is_some() {
            return Ok(Vec::new());
        }
        let Some((kind, n)) = self.get(l) else {
            return Ok(Vec::new());
        };
        let take = if all { n } else { 1 };
        self.put(l, (n > take).then_some((kind, n - take)));
        let (yaw, pitch) = (
            f64::from(self.look.0).to_radians(),
            f64::from(self.look.1).to_radians(),
        );
        let f = 0.3;
        let s = &mut self.survival;
        let heading = f64::from(s.next_double() as f32) * std::f64::consts::TAU;
        let spread = 0.02 * f64::from(s.next_double() as f32);
        let up = (f64::from(s.next_double() as f32) - f64::from(s.next_double() as f32)) * 0.1;
        let v = [
            -yaw.sin() * pitch.cos() * f + heading.cos() * spread,
            -pitch.sin() * f + 0.1 + up,
            yaw.cos() * pitch.cos() * f + heading.sin() * spread,
        ];
        let at = [
            self.pos[0],
            self.pos[1] + physics::EYE_HEIGHT - 0.3,
            self.pos[2],
        ];
        self.spawn_item((kind, take), at, v, THROW_PICKUP_DELAY)
    }

    fn pickup_click(&mut self, l: Loc, all: bool) -> Result<Vec<Wire>, EncodeError> {
        let s = self.get(l);
        let c = self.survival.carried;
        let mut out = Vec::new();
        let grid_before = self.grid();
        match (s, c) {
            (None, None) => {}
            (None, Some((ck, cn))) => {
                if Self::may_place(l, ck) {
                    let put = if all { cn } else { 1 }.min(max_stack(ck));
                    self.put(l, Some((ck, put)));
                    self.survival.carried = (cn > put).then_some((ck, cn - put));
                }
            }
            (Some((sk, sn)), None) => {
                if l == Loc::Result {
                    self.survival.carried = Some((sk, sn));
                    self.put(l, None);
                    out.push(self.take_result()?);
                } else {
                    let take = if all { sn } else { (sn + 1) / 2 };
                    self.survival.carried = Some((sk, take));
                    self.put(l, (sn > take).then_some((sk, sn - take)));
                }
            }
            (Some((sk, sn)), Some((ck, cn))) => {
                if Self::may_place(l, ck) {
                    if sk == ck {
                        let put = if all { cn } else { 1 }.min(max_stack(sk) - sn);
                        self.put(l, Some((sk, sn + put)));
                        self.survival.carried = (cn > put).then_some((ck, cn - put));
                    } else if cn <= max_stack(ck) {
                        self.put(l, Some((ck, cn)));
                        self.survival.carried = Some((sk, sn));
                    }
                } else if l == Loc::Result && sk == ck && cn + sn <= max_stack(sk) {
                    self.survival.carried = Some((ck, cn + sn));
                    self.put(l, None);
                    out.push(self.take_result()?);
                } else if l == Loc::Furnace(crate::furnace::RESULT) && sk == ck {
                    // The furnace's result onto a cursor of the same item, as much as fits.
                    let take = sn.min(max_stack(ck) - cn);
                    self.survival.carried = Some((ck, cn + take));
                    self.put(l, (sn > take).then_some((sk, sn - take)));
                }
            }
        }
        if l != Loc::Result && self.grid() != grid_before {
            out.push(self.grid_changed()?);
        }
        Ok(out)
    }

    /// `moveItemStackTo(stack, from, to, reverse)` over the open menu's slots: into stacks of the
    /// same item, then empty slots, in order or reversed; what did not fit is returned.
    fn move_to(
        &mut self,
        (item, mut count): Stack,
        range: std::ops::Range<usize>,
        reverse: bool,
    ) -> i32 {
        let order: Vec<usize> = if reverse {
            range.clone().rev().collect()
        } else {
            range.clone().collect()
        };
        let max = max_stack(item);
        for &s in &order {
            if count == 0 {
                break;
            }
            let Some(l) = self.loc(s) else { continue };
            if let Some((k, n)) = self.get(l)
                && k == item
                && n < max
            {
                let moved = count.min(max - n);
                self.put(l, Some((k, n + moved)));
                count -= moved;
            }
        }
        for &s in &order {
            if count == 0 {
                break;
            }
            let Some(l) = self.loc(s) else { continue };
            if self.get(l).is_none() && Self::may_place(l, item) {
                let moved = count.min(max);
                self.put(l, Some((item, moved)));
                count -= moved;
            }
        }
        count
    }

    /// Whether menu slot `s` holds nothing.
    fn slot_free(&self, s: usize) -> bool {
        self.loc(s).is_some_and(|l| self.get(l).is_none())
    }

    /// Mode 1 (QUICK_MOVE). The result crafts again and again into the inventory from the
    /// hotbar's end while it fits whole. Window 0 (`InventoryMenu.quickMoveStack`): the grid and
    /// armour to 9-44, the main inventory to the hotbar, the hotbar to the main inventory. A
    /// table (`CraftingMenu.quickMoveStack`): the grid to 10-45; the inventory into the grid
    /// first, then the main inventory to the hotbar or the hotbar to the main inventory.
    fn quick_move(&mut self, i: usize, l: Loc) -> Result<Vec<Wire>, EncodeError> {
        let mut out = Vec::new();
        let table = self.survival.table.is_some();
        let inventory = if table { 10..46 } else { 9..45 };
        if l == Loc::Result {
            while let Some(stack) = self.get(Loc::Result) {
                let (saved_slots, saved_table) = (self.survival.slots, self.survival.table.clone());
                if self.move_to(stack, inventory.clone(), true) != 0 {
                    self.survival.slots = saved_slots;
                    self.survival.table = saved_table;
                    break;
                }
                self.put(Loc::Result, None);
                out.push(self.take_result()?);
                if self.get(Loc::Result).map(|s| s.0) != Some(stack.0) {
                    break;
                }
            }
            return Ok(out);
        }
        let Some(stack) = self.get(l) else {
            return Ok(out);
        };
        if self.survival.furnace.is_some() {
            self.furnace_quick_move(i, l, stack);
            return Ok(out);
        }
        if self.survival.chest.is_some() {
            self.chest_quick_move(i, l, stack);
            return Ok(out);
        }
        let grid_before = self.grid();
        self.put(l, None);
        let left = match (table, i) {
            // `InventoryMenu.quickMoveStack`: a piece of armour from the main inventory or the
            // hotbar goes to its own slot when that one is empty, before the hotbar/main swap.
            (false, 9..=44) if armour_slot(stack.0).is_some_and(|a| self.slot_free(a)) => {
                let a = armour_slot(stack.0).unwrap_or(5);
                self.move_to(stack, a..a + 1, false)
            }
            (false, 1..=8) => self.move_to(stack, 9..45, false),
            (false, 9..=35) => self.move_to(stack, 36..45, false),
            (false, _) => self.move_to(stack, 9..36, false),
            (true, 1..=9) => self.move_to(stack, 10..46, false),
            (true, _) => {
                let left = self.move_to(stack, 1..10, false);
                match (left, i) {
                    (0, _) => 0,
                    (n, 10..=36) => self.move_to((stack.0, n), 37..46, false),
                    (n, _) => self.move_to((stack.0, n), 10..37, false),
                }
            }
        };
        if left > 0 {
            match self.get(l) {
                None => self.put(l, Some((stack.0, left))),
                // Moved into its own slot's place by a move into the grid: keep the rest beside it.
                Some(_) => {
                    let rest = self.survival.add((stack.0, left));
                    if rest > 0 {
                        self.violations.push("quick move lost items".to_owned());
                    }
                }
            }
        }
        if self.grid() != grid_before {
            out.push(self.grid_changed()?);
        }
        Ok(out)
    }

    /// `AbstractFurnaceMenu.quickMoveStack`: the result to the inventory from its end; the input
    /// and fuel to the inventory; from the inventory, what smelts to the input (or nowhere), else
    /// fuel to the fuel slot, else the main inventory to the hotbar or back.
    fn furnace_quick_move(&mut self, i: usize, l: Loc, stack: Stack) {
        self.put(l, None);
        let left = match i {
            2 => self.move_to(stack, 3..39, true),
            0 | 1 => self.move_to(stack, 3..39, false),
            _ if crate::furnace::recipe(stack.0).is_some() => self.move_to(stack, 0..1, false),
            _ if data::generated::fuel::fuel_ticks(stack.0).is_some() => {
                self.move_to(stack, 1..2, false)
            }
            3..=29 => self.move_to(stack, 30..39, false),
            _ => self.move_to(stack, 3..30, false),
        };
        if left > 0 {
            match self.get(l) {
                None => self.put(l, Some((stack.0, left))),
                Some(_) => {
                    let rest = self.survival.add((stack.0, left));
                    if rest > 0 {
                        self.violations.push("quick move lost items".to_owned());
                    }
                }
            }
        }
    }

    /// `ChestMenu.quickMoveStack` (issue 77): a chest slot to the inventory from its end, an
    /// inventory slot to the chest from its start; what does not fit stays where it was.
    fn chest_quick_move(&mut self, i: usize, l: Loc, stack: Stack) {
        self.put(l, None);
        let (range, reverse) = crate::chest::quick_move_target(i);
        let left = self.move_to(stack, range, reverse);
        if left > 0 {
            self.put(l, Some((stack.0, left)));
        }
    }

    /// The client closed a menu (`removed`): its grid goes back into the inventory, and so does
    /// the cursor (`dropOrPlaceInInventory`: a live player keeps it; only a full inventory drops
    /// what does not fit).
    pub(crate) fn on_close(&mut self, window: i32) -> Result<Vec<Wire>, EncodeError> {
        if window != self.menu_id() {
            return Ok(Vec::new());
        }
        if self.survival.furnace.take().is_some() || self.survival.chest.take().is_some() {
            // A furnace or a chest keeps its slots; only the cursor goes back.
            if let Some(c) = self.survival.carried.take() {
                let left = self.survival.add(c);
                if left > 0 {
                    let at = [self.pos[0], self.pos[1] + 1.32, self.pos[2]];
                    return self.spawn_item((c.0, left), at, [0.0, 0.1, 0.0], THROW_PICKUP_DELAY);
                }
            }
            return Ok(Vec::new());
        }
        let mut back = Vec::new();
        let (width, _) = self.grid();
        let window0_grid = self.survival.table.is_none();
        for i in 0..width * width {
            if let Some(stack) = self.get(Loc::Grid(i)) {
                self.put(Loc::Grid(i), None);
                back.push(stack);
            }
        }
        if let Some(c) = self.survival.carried.take() {
            back.push(c);
        }
        if window0_grid {
            self.put(Loc::Result, None);
        }
        self.survival.table = None;
        let mut out = Vec::new();
        for stack in back {
            let left = self.survival.add(stack);
            if left > 0 {
                let at = [self.pos[0], self.pos[1] + 1.32, self.pos[2]];
                out.extend(self.spawn_item(
                    (stack.0, left),
                    at,
                    [0.0, 0.1, 0.0],
                    THROW_PICKUP_DELAY,
                )?);
            }
        }
        if window0_grid {
            out.push(self.grid_changed()?);
        }
        Ok(out)
    }

    /// `ServerboundSetCarriedItemPacket`: a slot outside 0-8 is refused.
    pub(crate) fn on_hold(&mut self, slot: i16) {
        match u8::try_from(slot) {
            Ok(s) if s < 9 => self.survival.held = s,
            Ok(_) | Err(_) => self.violations.push(format!("held slot {slot}")),
        }
    }

    /// `handleUseItemOn` (issue 11a): out of reach it does nothing; else a crafting table opens
    /// (`CraftingTableBlock`, the player not sneaking), or a held block item is placed against the
    /// face (`BlockItem.place`: in the clicked cell when that is replaceable, else beside it,
    /// never where a player stands). Then, always, the block updates for the clicked cell and
    /// its neighbour on that face, and the ack.
    pub(crate) fn on_use_item_on(
        &mut self,
        pos: (i32, i32, i32),
        face: i32,
        sequence: i32,
    ) -> Result<Vec<Wire>, EncodeError> {
        let beside = match face {
            0 => (pos.0, pos.1 - 1, pos.2),
            1 => (pos.0, pos.1 + 1, pos.2),
            2 => (pos.0, pos.1, pos.2 - 1),
            3 => (pos.0, pos.1, pos.2 + 1),
            4 => (pos.0 - 1, pos.1, pos.2),
            _ => (pos.0 + 1, pos.1, pos.2),
        };
        let mut out = Vec::new();
        if self.within_reach(pos) {
            if crate::bed::is_bed(block_kind(self, pos)) {
                // A bed used (issue 79): the sleep or the server's refusal.
                out.extend(self.on_bed_use(pos)?);
            } else if block_kind(self, pos) == Some(BlockKind::CraftingTable) {
                out.extend(self.open_table(pos)?);
            } else if block_kind(self, pos) == Some(BlockKind::Furnace) {
                out.extend(self.open_furnace(pos)?);
            } else if block_kind(self, pos) == Some(BlockKind::Chest) {
                out.extend(self.open_chest(pos)?);
            } else if self.survival.held_stack().map(|(k, _)| k)
                == Some(data::ItemKind::FlintAndSteel)
            {
                // `FlintAndSteelItem.useOn` (issue 14a).
                out.extend(self.strike(pos, face)?);
            } else {
                out.extend(self.place_held(pos, beside)?);
            }
        }
        out.push(self.block_update(pos)?);
        out.push(self.block_update(beside)?);
        out.push(wire(State::Play, &S2c::BlockChangedAck { sequence })?);
        Ok(out)
    }

    /// `openMenu` for a crafting table: the next container id (1 to 100, round), `open_screen`,
    /// then the whole menu (`initMenu`).
    fn open_table(&mut self, pos: (i32, i32, i32)) -> Result<Vec<Wire>, EncodeError> {
        let mut out = self.close_open_menu()?;
        let id = self.survival.container_counter % 100 + 1;
        self.survival.container_counter = id;
        self.survival.table = Some(Table {
            id,
            pos,
            grid: [None; 9],
            result: None,
            state_id: 0,
            remote: [None; MENU_SLOTS],
        });
        let menu = data::generated::registries::MENU
            .iter()
            .position(|m| *m == "crafting")
            .and_then(|i| i32::try_from(i).ok())
            .unwrap_or(-1);
        out.push(wire(State::Play, &S2c::OpenScreen { window: id, menu })?);
        out.push(self.full_state()?);
        Ok(out)
    }

    /// Another menu is open: the server closes it first.
    pub(crate) fn close_open_menu(&mut self) -> Result<Vec<Wire>, EncodeError> {
        let id = self.menu_id();
        if id == 0 {
            return Ok(Vec::new());
        }
        let mut out = self.on_close(id)?;
        out.push(wire(State::Play, &S2c::ContainerClose { window: id })?);
        Ok(out)
    }

    /// `openMenu` for a furnace: its block entity made if new, the next container id,
    /// `open_screen`, the whole menu and its four properties.
    fn open_furnace(&mut self, pos: (i32, i32, i32)) -> Result<Vec<Wire>, EncodeError> {
        let mut out = self.close_open_menu()?;
        self.survival.furnaces.entry(pos).or_default();
        let id = self.survival.container_counter % 100 + 1;
        self.survival.container_counter = id;
        self.survival.furnace = Some(FurnaceMenu {
            id,
            pos,
            state_id: 0,
            remote: [None; MENU_SLOTS],
            remote_props: [0; 4],
        });
        let menu = data::generated::registries::MENU
            .iter()
            .position(|m| *m == "furnace")
            .and_then(|i| i32::try_from(i).ok())
            .unwrap_or(-1);
        out.push(wire(State::Play, &S2c::OpenScreen { window: id, menu })?);
        out.push(self.full_state()?);
        out.extend(self.furnace_data(true)?);
        Ok(out)
    }

    /// Every placed furnace's tick, its `lit` state set when that changes (issue 13a); one whose
    /// block is gone is forgotten.
    pub(crate) fn tick_furnaces(&mut self) -> Result<Vec<Wire>, EncodeError> {
        let positions: Vec<(i32, i32, i32)> = self.survival.furnaces.keys().copied().collect();
        let mut out = Vec::new();
        for pos in positions {
            if block_kind(self, pos) != Some(BlockKind::Furnace) {
                self.survival.furnaces.remove(&pos);
                continue;
            }
            let changed = self
                .survival
                .furnaces
                .get_mut(&pos)
                .is_some_and(|f| f.tick());
            if changed {
                let lit = self.survival.furnaces.get(&pos).is_some_and(|f| f.lit());
                let state = self.state_at(pos.0, pos.1, pos.2).unwrap_or(0);
                if let Some(new) = with_property(state, "lit", if lit { "true" } else { "false" }) {
                    self.world.set_block(pos.0, pos.1, pos.2, new)?;
                    out.push(self.block_update(pos)?);
                }
            }
        }
        Ok(out)
    }

    /// `BlockItem.place` for the held stack. Water and lava are replaceable (their blocks'
    /// `replaceable` property): a block goes into a fluid's cell, the fluid is gone from it, and
    /// the fluids round it are told (`Level.setBlock` with updates), so a flow cut off by the
    /// block drains and a lake's bank is sealed.
    fn place_held(
        &mut self,
        clicked: (i32, i32, i32),
        beside: (i32, i32, i32),
    ) -> Result<Vec<Wire>, EncodeError> {
        let held = self.survival.held_menu_slot();
        let Some((item, count)) = self.survival.slots.get(held).copied().flatten() else {
            return Ok(Vec::new());
        };
        let Some(block) = item.name().and_then(BlockKind::from_name) else {
            return Ok(Vec::new());
        };
        let replaceable = |k: Option<BlockKind>| {
            is_air(k)
                || k == Some(BlockKind::Water)
                || k == Some(BlockKind::Lava)
                || k.and_then(|k| k.info())
                    .is_some_and(|i| REPLACEABLE.contains(&i.definition))
        };
        let at = if replaceable(block_kind(self, clicked)) {
            clicked
        } else {
            beside
        };
        // 72b: a ladder (`LadderBlock.getStateForPlacement`, `canSurvive`): laid against the
        // side of a full block, facing away from it (the side clicked), its box the 3/16 against
        // that block; a click on a top or bottom face, or on a block with no sturdy face, lays
        // none (the bot only clicks sides). The body is checked against that thin box.
        let ladder = (block == BlockKind::Ladder).then(|| {
            let facing = match (beside.0 - clicked.0, beside.2 - clicked.2) {
                (0, -1) => Some(("north", physics::Facing::North)),
                (0, 1) => Some(("south", physics::Facing::South)),
                (-1, 0) => Some(("west", physics::Facing::West)),
                (1, 0) => Some(("east", physics::Facing::East)),
                _ => None,
            };
            let sturdy = block_kind(self, clicked).and_then(data::generated::shapes::collision)
                == Some(data::types::Collision::Full);
            facing.filter(|_| sturdy && at == beside)
        });
        if let Some(None) = ladder {
            return Ok(Vec::new());
        }
        let blocked = match ladder.flatten() {
            Some((_, f)) => {
                let b = physics::aabb(self.pos);
                let l = physics::ladder_box(f, at.0, at.1, at.2);
                (0..3).all(|a| physics::overlaps(&b, &l, a))
            }
            None => self.player_in(at),
        };
        if !replaceable(block_kind(self, at)) || blocked {
            return Ok(Vec::new());
        }
        let state = block.info().map_or(0, |i| i.default_state);
        let state = match ladder.flatten() {
            Some((name, _)) => with_property(state, "facing", name).unwrap_or(state),
            None => state,
        };
        // A bed (#176; javap probe 49080446082, BedBlock): `getStateForPlacement` bc 0-66
        // faces it the player's horizontal look (`Direction.fromYRot`) and lays nothing when
        // the cell beyond, its head, cannot be replaced; `setPlacedBy` bc 18-54 sets the head
        // there (PART head). The model used to lay the foot alone, facing north.
        let bed_head = if crate::bed::is_bed(Some(block)) {
            #[allow(clippy::cast_possible_truncation)]
            let quarter = ((f64::from(self.look.0) / 90.0 + 0.5).floor() as i64).rem_euclid(4);
            let (name, (dx, dz)) = match quarter {
                0 => ("south", (0, 1)),
                1 => ("west", (-1, 0)),
                2 => ("north", (0, -1)),
                _ => ("east", (1, 0)),
            };
            let head = (at.0 + dx, at.1, at.2 + dz);
            if !replaceable(block_kind(self, head)) {
                return Ok(Vec::new());
            }
            Some((head, name))
        } else {
            None
        };
        let state = match bed_head {
            Some((_, name)) => with_property(state, "facing", name).unwrap_or(state),
            None => state,
        };
        let mut out = self.set_and_update(at, state)?;
        if let Some((head, _)) = bed_head
            && let Some(h) = with_property(state, "part", "head")
        {
            out.extend(self.set_and_update(head, h)?);
        }
        if let Some(s) = self.survival.slots.get_mut(held) {
            *s = (count > 1).then_some((item, count - 1));
        }
        self.survival.placed += 1;
        Ok(out)
    }

    /// Whether the player's box overlaps a block cell (`isUnobstructed` for a full block).
    fn player_in(&self, (x, y, z): (i32, i32, i32)) -> bool {
        let b = physics::aabb(self.pos);
        let c = [
            f64::from(x),
            f64::from(y),
            f64::from(z),
            f64::from(x) + 1.0,
            f64::from(y) + 1.0,
            f64::from(z) + 1.0,
        ];
        (0..3).all(|a| physics::overlaps(&b, &c, a))
    }

    /// `stillValid`: a crafting table's menu closes when the player is more than 8 blocks from
    /// it (or it is gone), told by `container_close`.
    pub(crate) fn tick_menu(&mut self) -> Result<Vec<Wire>, EncodeError> {
        self.forget_broken_chests();
        let (id, (x, y, z), kind) = match (
            &self.survival.table,
            &self.survival.furnace,
            &self.survival.chest,
        ) {
            (_, _, Some(c)) => (c.id, c.pos, BlockKind::Chest),
            (Some(t), _, None) => (t.id, t.pos, BlockKind::CraftingTable),
            (None, Some(f), None) => (f.id, f.pos, BlockKind::Furnace),
            (None, None, None) => return Ok(Vec::new()),
        };
        let c = [f64::from(x) + 0.5, f64::from(y) + 0.5, f64::from(z) + 0.5];
        let d2: f64 = (0..3).map(|i| (self.pos[i] - c[i]).powi(2)).sum();
        if d2 <= 64.0 && block_kind(self, (x, y, z)) == Some(kind) {
            return Ok(Vec::new());
        }
        let mut out = self.on_close(id)?;
        out.push(wire(State::Play, &S2c::ContainerClose { window: id })?);
        Ok(out)
    }
}

/// What a placed block (and a falling one, `canBeReplaced`) takes the place of: air, and the
/// blocks report's replaceable definitions (plants, snow). Liquids are asked apart.
pub(crate) fn replaceable(k: Option<BlockKind>) -> bool {
    is_air(k)
        || k.and_then(|k| k.info())
            .is_some_and(|i| REPLACEABLE.contains(&i.definition))
}
