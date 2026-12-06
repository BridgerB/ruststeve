//! Issue 79 (docs/problems/beds.md, brain/ruststeve/design/beds.md): a bed for the night and
//! the respawn point. Night mobs were the largest killer from spawn (race 46803479148: 34 night
//! deaths against 7 by day on badlands); issue 78 hides the night in a hut or a hole. A bed
//! skips the night where the server lets it, and sets the respawn point where it stands.
//!
//! The pieces, each with its ledger note:
//! - **wool** by day: a sheep seen (never one only the server tracks, `seen::entity_seen`),
//!   unsheared, its colour the one held most of, hunted with the hunt row's own task; the kill
//!   drops one wool of its colour (loot table `entities/sheep/<colour>`). "bed: hunt sheep";
//! - **the craft** by day: three wool of one colour, then the needs planner's row for the bed
//!   (planks, a table placed or near, the bed at the table). "bed: craft";
//! - **at night** (`night.rs`, ahead of issue 78's hut and dig-in): the bed placed south of a
//!   free 2x1 on solid floor within `spot_radius`, used, the sleep confirmed by the server's
//!   sleeping pose, or its refusal read off the action bar. "bed: placed", "bed: asleep",
//!   "bed: refused", "bed: monsters near", "bed: the night will not pass", "bed: woke";
//! - **the morning**: the bed dug (its head, where its drop comes from) and carried on.
//!   "bed: picked up".
//!
//! Never in the Nether or the End: there a bed explodes (the bed rule's `explodes`).

use data::{BlockKind, EntityKind, ItemKind};
use world::{Act, BlockPos, World};

use crate::path::{self, Cell, Goal};
use crate::walk::{Arrive, Walk};

pub const BED_TOML: &str = include_str!("../../../config/bed.toml");

/// `config/bed.toml`: each number's source is beside it there.
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize)]
pub struct BedRules {
    /// The beds at all (the judge's off arm); on when absent.
    #[serde(default = "on")]
    pub enabled: bool,
    pub monster_reach_xz: f64,
    pub monster_reach_y: f64,
    pub reach_xz: f64,
    pub reach_y: f64,
    pub deep_sleep_ticks: u64,
    pub sleep_from: i64,
    pub sleep_until: i64,
    pub wool_index: u8,
    pub pose_sleeping: i32,
    pub wool_radius: f64,
    pub wool_hunts: u32,
    pub spot_radius: i32,
    pub settle_ticks: u64,
    pub confirm_ticks: u64,
    pub tries: u32,
    pub crafts: u32,
    pub leave_unless_skipping: bool,
    pub pick_up: bool,
    pub pickup_ticks: u64,
}

fn on() -> bool {
    true
}

/// The beds are on in `config/bed.toml` (an unreadable file reads as on: the bed's own steps
/// then give up with their own note).
pub fn beds_on() -> bool {
    BedRules::compiled().map_or(true, |r| r.enabled)
}

impl BedRules {
    pub fn parse(text: &str) -> Result<Self, String> {
        toml::from_str(text).map_err(|e| format!("bed.toml: {e}"))
    }

    /// The rules compiled in from `config/bed.toml`.
    pub fn compiled() -> Result<Self, String> {
        Self::parse(BED_TOML)
    }
}

/// Wool and bed by colour, in `DyeColor`'s order (its ordinal is the sheep's colour).
pub const COLOURS: [(ItemKind, ItemKind); 16] = [
    (ItemKind::WhiteWool, ItemKind::WhiteBed),
    (ItemKind::OrangeWool, ItemKind::OrangeBed),
    (ItemKind::MagentaWool, ItemKind::MagentaBed),
    (ItemKind::LightBlueWool, ItemKind::LightBlueBed),
    (ItemKind::YellowWool, ItemKind::YellowBed),
    (ItemKind::LimeWool, ItemKind::LimeBed),
    (ItemKind::PinkWool, ItemKind::PinkBed),
    (ItemKind::GrayWool, ItemKind::GrayBed),
    (ItemKind::LightGrayWool, ItemKind::LightGrayBed),
    (ItemKind::CyanWool, ItemKind::CyanBed),
    (ItemKind::PurpleWool, ItemKind::PurpleBed),
    (ItemKind::BlueWool, ItemKind::BlueBed),
    (ItemKind::BrownWool, ItemKind::BrownBed),
    (ItemKind::GreenWool, ItemKind::GreenBed),
    (ItemKind::RedWool, ItemKind::RedBed),
    (ItemKind::BlackWool, ItemKind::BlackBed),
];

/// Wool a bed takes (the shaped recipes `<colour>_bed`: three wool over three planks).
pub const WOOL_PER_BED: i32 = 3;

/// The bed a wool makes.
pub fn bed_of(wool: ItemKind) -> Option<ItemKind> {
    COLOURS.iter().find(|(w, _)| *w == wool).map(|(_, b)| *b)
}

pub fn is_bed_item(k: ItemKind) -> bool {
    COLOURS.iter().any(|(_, b)| *b == k)
}

/// A bed's block (either part).
pub fn is_bed_block(k: Option<BlockKind>) -> bool {
    k.and_then(|k| k.name())
        .and_then(ItemKind::from_name)
        .is_some_and(is_bed_item)
}

/// The bed held, if any (the first by colour).
pub fn bed_held(w: &World) -> Option<ItemKind> {
    COLOURS
        .iter()
        .map(|(_, b)| *b)
        .find(|b| crate::craft::count(w, *b) > 0)
}

/// The wool held most of, and how many (ties to the lower colour: white first).
pub fn wool_held(w: &World) -> Option<(ItemKind, i32)> {
    COLOURS
        .iter()
        .map(|(wool, _)| (*wool, crate::craft::count(w, *wool)))
        .filter(|(_, n)| *n > 0)
        .fold(None, |best: Option<(ItemKind, i32)>, (k, n)| match best {
            Some((_, m)) if m >= n => best,
            _ => Some((k, n)),
        })
}

/// Whether the bed of the held wool's colour is made from the pack at a table: three wool and
/// planks held, or wood to cut them from. The needs planner's own next step decides, a table
/// counted as near; a gather (no wood held) is not makeable.
pub fn bed_makeable(table: &crate::make::Table, w: &World) -> bool {
    let Some(bed) = wool_held(w)
        .filter(|(_, n)| *n >= WOOL_PER_BED)
        .and_then(|(wool, _)| bed_of(wool))
    else {
        return false;
    };
    let Some(provides) = bed
        .name()
        .and_then(|n| crate::make::Need::parse(&format!("item:{n}")))
    else {
        return false;
    };
    let row = crate::make::Row {
        id: "bed".to_owned(),
        needs: Vec::new(),
        provides: vec![(provides, 1)],
        holds: Vec::new(),
        spares: Vec::new(),
        wants: Vec::new(),
        act: None,
    };
    let near = |b: BlockKind| b == BlockKind::CraftingTable;
    matches!(
        crate::make::make(table, &crate::held(w), &near, &row),
        crate::make::Choice::Act(r)
            if matches!(r.act, Some(crate::make::Act::Craft(_) | crate::make::Act::Place(_)))
    )
}

/// A sheep's fleece: its wool item and whether it is sheared. `None` for anything else. A sheep
/// whose wool byte was never sent holds the default, 0: white and unsheared (entity data sends
/// only values off their default; race 46839516371: every white sheep read as no fleece, and
/// "bed: hunt sheep" fired 0 times beside 6 food hunts of sheep).
pub fn fleece(e: &world::Entity, rules: &BedRules) -> Option<(ItemKind, bool)> {
    if e.kind != EntityKind::Sheep {
        return None;
    }
    match e.metadata.get(&rules.wool_index) {
        Some(protocol::metadata::MetaValue::Byte(b)) => {
            let (wool, _) = COLOURS.get(usize::from(b & 0x0f))?;
            Some((*wool, b & 0x10 != 0))
        }
        None => Some((ItemKind::WhiteWool, false)),
        Some(_) => None,
    }
}

fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt()
}

/// Sheep that give the wool wanted, nearest first: seen, alive, unsheared, not refused, within
/// `wool_radius`, and of `colour` when one is held already.
pub fn sheep_for_wool(
    w: &World,
    rules: &BedRules,
    colour: Option<ItemKind>,
    refused: &[i32],
) -> Vec<(i32, ItemKind)> {
    let Some(body) = w.body else {
        return Vec::new();
    };
    let mut v: Vec<(f64, i32, ItemKind)> = w
        .entities
        .iter()
        .filter(|(id, e)| !e.dead && !refused.contains(id))
        .filter_map(|(id, e)| {
            let (wool, sheared) = fleece(e, rules)?;
            let d = distance(body.pos, e.pos);
            (!sheared && d <= rules.wool_radius && colour.is_none_or(|c| c == wool))
                .then_some((d, *id, wool))
        })
        .filter(|(_, id, _)| crate::seen::entity_id_seen(w, *id))
        .collect();
    v.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    v.into_iter().map(|(_, id, k)| (id, k)).collect()
}

/// Wool is kept while a bed is wanted: none held, none placed, the craft not given up, and wool
/// held.
pub fn wool_kept(w: &World, beds: &Beds) -> bool {
    beds_on()
        && bed_held(w).is_none()
        && beds.placed.is_none()
        && !beds.craft_noted
        && wool_held(w).is_some()
}

/// A junk list less every wool.
pub fn junk_without_wool(junk: &[(ItemKind, i32)]) -> Vec<(ItemKind, i32)> {
    junk.iter()
        .copied()
        .filter(|(k, _)| !COLOURS.iter().any(|(wool, _)| wool == k))
        .collect()
}

/// Within the sleep window of the clock (the bed rule's "when dark" in clear weather).
pub fn sleep_time(day_time: i64, rules: &BedRules) -> bool {
    (rules.sleep_from..=rules.sleep_until).contains(&world::time::of_day(day_time))
}

/// Monsters seen in the box the server searches round the bed's head (`startSleepInBed`).
pub fn monsters_near(w: &World, head: Cell, rules: &BedRules) -> Vec<i32> {
    let c = [
        f64::from(head.0) + 0.5,
        f64::from(head.1),
        f64::from(head.2) + 0.5,
    ];
    let monster = |k: EntityKind| {
        data::generated::mobs::MOBS
            .iter()
            .any(|m| m.entity == k && m.category == data::generated::mobs::MobCategory::Monster)
    };
    let mut v: Vec<i32> = w
        .entities
        .iter()
        .filter(|(_, e)| !e.dead && monster(e.kind))
        .filter(|(_, e)| {
            (e.pos[0] - c[0]).abs() <= rules.monster_reach_xz
                && (e.pos[1] - c[1]).abs() <= rules.monster_reach_y
                && (e.pos[2] - c[2]).abs() <= rules.monster_reach_xz
        })
        .filter(|(_, e)| crate::seen::entity_seen(w, e))
        .map(|(id, _)| *id)
        .collect();
    v.sort_unstable();
    v
}

/// The player at `pos` reaches the bed (`isReachableBedBlock` on the head or the foot).
pub fn in_reach(pos: [f64; 3], foot: Cell, head: Cell, rules: &BedRules) -> bool {
    [foot, head].iter().any(|c| {
        (pos[0] - (f64::from(c.0) + 0.5)).abs() <= rules.reach_xz
            && (pos[1] - f64::from(c.1)).abs() <= rules.reach_y
            && (pos[2] - (f64::from(c.2) + 0.5)).abs() <= rules.reach_xz
    })
}

fn kind(w: &World, c: Cell) -> Option<BlockKind> {
    w.block_at(BlockPos::new(c.0, c.1, c.2))
}

fn air(k: Option<BlockKind>) -> bool {
    matches!(
        k,
        Some(BlockKind::Air | BlockKind::CaveAir | BlockKind::VoidAir)
    )
}

fn full(k: Option<BlockKind>) -> bool {
    k.and_then(data::generated::shapes::collision) == Some(data::types::Collision::Full)
}

/// Nothing a body bumps into (air, plants): the server's `freeAt` over a bed's parts.
fn free(k: Option<BlockKind>) -> bool {
    k.and_then(data::generated::shapes::collision) == Some(data::types::Collision::Empty)
        && !matches!(
            k,
            Some(BlockKind::Water | BlockKind::Lava | BlockKind::Fire | BlockKind::SoulFire)
        )
}

const SIDES: [(i32, i32, i32); 6] = [
    (1, 0, 0),
    (-1, 0, 0),
    (0, 1, 0),
    (0, -1, 0),
    (0, 0, 1),
    (0, 0, -1),
];

/// The four ways a bed can face: the step from foot to head on the plane, and the look's yaw that
/// faces it (Notchian: south +z is 0, west -x 90, north -z 180, east +x -90).
/// BedBlock.getStateForPlacement takes the player's horizontal direction as the bed's facing.
pub const FACINGS: [((i32, i32), f64); 4] = [
    ((0, 1), 0.0),
    ((-1, 0), 90.0),
    ((0, -1), 180.0),
    ((1, 0), -90.0),
];

/// The bed's head from its foot, facing `d`.
pub fn head_of(foot: Cell, d: (i32, i32)) -> Cell {
    (foot.0 + d.0, foot.1, foot.2 + d.1)
}

/// The facing whose look is `yaw` (the nearest of the four).
pub fn facing_of(yaw: f64) -> (i32, i32) {
    let a = (yaw.rem_euclid(360.0) / 90.0).round() as i32 % 4;
    match a {
        0 => (0, 1),
        1 => (-1, 0),
        2 => (0, -1),
        _ => (1, 0),
    }
}

/// Where a bed goes: a foot cell and the head beside it (any of the four facings, a mine's
/// one-wide tunnel too), both air, free over both, solid full
/// floor under both, no lava beside, not where the body stands, the bed in reach from where the
/// body stands and the floor's top within the hand's reach. Nearest the feet first.
pub fn spot(w: &World, rules: &BedRules) -> Option<(Cell, Cell, f64)> {
    let body = w.body?;
    let feet = path::feet_cell(body.pos);
    let taken = crate::cover::occupied(body.pos);
    let eye = [body.pos[0], body.pos[1] + physics::EYE_HEIGHT, body.pos[2]];
    let r = rules.spot_radius;
    let mut v: Vec<(i32, usize, Cell)> = Vec::new();
    for dy in [0, -1, 1] {
        for dx in -r..=r {
            for dz in -r..=r {
                for (fi, (d, _)) in FACINGS.iter().enumerate() {
                    let foot = (feet.0 + dx, feet.1 + dy, feet.2 + dz);
                    let head = head_of(foot, *d);
                    let ok = [foot, head].iter().all(|c| {
                        let up = (c.0, c.1 + 1, c.2);
                        air(kind(w, *c))
                            && free(kind(w, up))
                            && full(kind(w, (c.0, c.1 - 1, c.2)))
                            && !taken.contains(c)
                            && !SIDES.iter().any(|(sx, sy, sz)| {
                                kind(w, (c.0 + sx, c.1 + sy, c.2 + sz)) == Some(BlockKind::Lava)
                            })
                    });
                    let click = [
                        f64::from(foot.0) + 0.5,
                        f64::from(foot.1),
                        f64::from(foot.2) + 0.5,
                    ];
                    if ok && in_reach(body.pos, foot, head, rules) && distance(eye, click) <= 4.5 {
                        v.push((dx * dx + dy * dy + dz * dz, fi, foot));
                    }
                }
            }
        }
    }
    v.sort();
    v.first().map(|(_, fi, f)| {
        let (d, yaw) = FACINGS[*fi];
        (*f, head_of(*f, d), yaw)
    })
}

/// Blocks a night's bed may dig for its spot: the four cells of a 2x1 and the two over it, and
/// two spare for a block the dig drops back (a sand fall is refused below).
pub const CARVE_DIGS: u32 = 6;

/// A block dug for the bed's spot: a full cube that does not fall and is not one the hand cannot
/// break.
fn carvable(k: Option<BlockKind>) -> bool {
    full(k)
        && !matches!(
            k,
            Some(
                BlockKind::Sand
                    | BlockKind::RedSand
                    | BlockKind::Gravel
                    | BlockKind::SuspiciousSand
                    | BlockKind::SuspiciousGravel
                    | BlockKind::Bedrock
                    | BlockKind::Obsidian
                    | BlockKind::CryingObsidian
                    | BlockKind::ReinforcedDeepslate
                    | BlockKind::Spawner
                    | BlockKind::Chest
                    | BlockKind::Furnace
                    | BlockKind::CraftingTable
            )
        )
}

fn fluid(k: Option<BlockKind>) -> bool {
    matches!(k, Some(BlockKind::Water | BlockKind::Lava))
}

/// The bed's spot dug out when `spot` finds none: the foot beside the feet and the head beyond,
/// on the feet's level, full floor under both; each of the two cells and the cell over each free
/// or carvable, no fluid in or beside any of them, nothing that falls over them. The facing with
/// fewest blocks to dig; its next block (the upper first, so nothing is left hanging over the
/// feet) and the count left. `None` when no facing will do or nothing is left to dig.
pub fn carve(w: &World) -> Option<(Cell, usize)> {
    let body = w.body?;
    let feet = path::feet_cell(body.pos);
    let mut best: Option<(usize, Cell)> = None;
    for (d, _) in FACINGS {
        let foot = (feet.0 + d.0, feet.1, feet.2 + d.1);
        let head = head_of(foot, d);
        let cells = [
            (foot.0, foot.1 + 1, foot.2),
            (head.0, head.1 + 1, head.2),
            foot,
            head,
        ];
        let floor_ok = [foot, head]
            .iter()
            .all(|c| full(kind(w, (c.0, c.1 - 1, c.2))));
        let cells_ok = cells.iter().all(|c| {
            let k = kind(w, *c);
            (free(k) || carvable(k))
                && !fluid(k)
                && !SIDES
                    .iter()
                    .any(|(sx, sy, sz)| fluid(kind(w, (c.0 + sx, c.1 + sy, c.2 + sz))))
        });
        let roof_ok = [foot, head].iter().all(|c| {
            let k = kind(w, (c.0, c.1 + 2, c.2));
            !matches!(
                k,
                Some(
                    BlockKind::Sand
                        | BlockKind::RedSand
                        | BlockKind::Gravel
                        | BlockKind::PointedDripstone
                )
            )
        });
        if !(floor_ok && cells_ok && roof_ok) {
            continue;
        }
        let digs: Vec<Cell> = cells
            .iter()
            .copied()
            .filter(|c| !free(kind(w, *c)))
            .collect();
        if let Some(first) = digs.first()
            && best.is_none_or(|(n, _)| digs.len() < n)
        {
            best = Some((digs.len(), *first));
        }
    }
    best.map(|(n, c)| (c, n))
}

/// What the server said on the action bar since `since` (a server tick) about a bed: its
/// translate key (`block.minecraft.bed.not_safe`, `sleep.not_possible`, ...).
pub fn bed_problem(w: &World, since: u64) -> Option<String> {
    w.chat
        .iter()
        .rev()
        .take_while(|c| c.at_tick >= since)
        .find(|c| c.text.starts_with("block.minecraft.bed.") || c.text == "sleep.not_possible")
        .map(|c| c.text.split(' ').next().unwrap_or_default().to_owned())
}

/// The newest sleep count the server announced since `since`: (asleep, needed), from
/// "sleep.players_sleeping <asleep> <needed>"; "sleep.skipping_night" reads as enough.
pub fn sleep_count(w: &World, since: u64) -> Option<(i32, i32)> {
    w.chat
        .iter()
        .rev()
        .take_while(|c| c.at_tick >= since)
        .find_map(|c| {
            if c.text.starts_with("sleep.skipping_night") {
                return Some((1, 1));
            }
            let rest = c.text.strip_prefix("sleep.players_sleeping ")?;
            let mut n = rest.split(' ').filter_map(|s| s.parse::<i32>().ok());
            Some((n.next()?, n.next()?))
        })
}

/// Where the bed's night stands. A closed set.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Stage {
    /// Nothing in hand.
    #[default]
    Idle,
    /// The idle look going out before the bed is placed at `foot`.
    Settle { foot: Cell, head: Cell, since: u64 },
    /// Placed: the block update awaited.
    Placing { foot: Cell, head: Cell, since: u64 },
    /// Used: the sleeping pose or a refusal awaited (since a server tick).
    Used { since: u64, at: u64 },
    /// Asleep since a server tick.
    Asleep { since: u64 },
    /// The morning's pick-up, begun at a tick.
    PickUp { since: u64 },
}

/// Ticks a bed's settle waits for free hands before the try ends: five times a placing's wait
/// (`confirm_ticks`; the hut's and the craft's windows close in a few ticks).
pub(crate) fn settle_cap(rules: &BedRules) -> u64 {
    rules.settle_ticks + 5 * rules.confirm_ticks
}

/// A window open with no click and no act in hand, while a bed waits to be put down: closed
/// (`Act::CloseWindow`), noted "bed: a window left open closed". `true` when the close went out.
pub(crate) fn close_stale_window(p: &mut crate::Plan, w: &World, tick: u64) -> bool {
    if w.window.is_none() || w.click.is_some() || !p.acts.is_empty() {
        return false;
    }
    p.acts.push(Act::CloseWindow);
    p.beds.windows_closed += 1;
    let n = p.beds.windows_closed;
    p.note(
        tick,
        "bed: a window left open closed".to_owned(),
        format!("the bed waits for free hands; {n} this run"),
    );
    true
}

/// The run's beds: the plan's own field (`Plan::beds`).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Beds {
    pub stage: Stage,
    /// The bed placed: foot and head, and its item.
    pub placed: Option<(Cell, Cell, ItemKind)>,
    /// The day (`World::day_count`) the tries count for, and the tries.
    pub night: Option<i64>,
    pub tries: u32,
    /// The night the bed was given up for (the hut or the dig-in instead).
    pub given_up: Option<i64>,
    /// Sheep that gave no hunt (no route), never asked again.
    pub refused_sheep: Vec<i32>,
    pub wool_hunts: u32,
    pub crafts: u32,
    /// The craft's dead end, said once.
    pub craft_noted: bool,
    /// Counts for the run's note and the races.
    pub placings: u32,
    pub uses: u32,
    pub sleeps: u32,
    pub skipped: u32,
    pub refusals: u32,
    pub left: u32,
    pub picked: u32,
    /// The day time when the bot fell asleep (a skip is a clock moved past the dawn).
    pub slept_at: Option<i64>,
    /// A respawn whose place is still to be judged against the bed (`bed_respawn_watch`).
    #[serde(default)]
    pub respawn_due: bool,
    /// Respawns at the bed and away from it, after the respawn point was set.
    #[serde(default)]
    pub respawns_at_bed: u32,
    #[serde(default)]
    pub respawns_away: u32,
    /// The server tick the bed was last dug up: a respawn point set before it is gone with it.
    #[serde(default)]
    pub picked_at: Option<u64>,
    /// The wool kept off the junk list, said once.
    #[serde(default)]
    pub wool_kept_noted: bool,
    /// The idle look's yaw while a bed is placed (`FACINGS`); `None` otherwise.
    #[serde(default)]
    pub face: Option<f64>,
    /// The table kept for the bed's craft, said once.
    #[serde(default)]
    pub table_kept_noted: bool,
    /// Tables taken along while the bed was wanted but not makeable from the pack (wall 18).
    #[serde(default)]
    pub tables_let_go: u32,
    /// The day the dark found a bed held away from the wood gather, said once a night.
    #[serde(default)]
    pub anywhere_noted: Option<i64>,
    /// The beds switched off (`BedRules::enabled`), said once a run.
    #[serde(default)]
    pub off_noted: bool,
    /// Food hunts of sheep that pick up the wool too (`Plan::bed_food_wool`).
    #[serde(default)]
    pub food_wool: u32,
    /// The bed's steps taken at a choice of the goal flow (`Plan::bed_by_day`).
    #[serde(default)]
    pub by_day: u32,
    /// Windows left open that a bed's settle closed (`close_stale_window`).
    #[serde(default)]
    pub windows_closed: u32,
    /// Blocks dug tonight for the bed's spot (`carve`), and in the run.
    #[serde(default)]
    pub carve_night: u32,
    #[serde(default)]
    pub carved: u32,
}

fn overworld(w: &World) -> bool {
    w.dimension
        .as_ref()
        .is_some_and(|d| d.name == "minecraft:overworld")
}

impl crate::Plan {
    /// The bed is wanted tonight: in the overworld, a bed held, placed or being placed, not given
    /// up tonight.
    pub(crate) fn bed_wanted(&self, w: &World) -> bool {
        let Some(day) = w.day_count() else {
            return false;
        };
        beds_on()
            && overworld(w)
            && self.beds.given_up != Some(day)
            && (bed_held(w).is_some()
                || self.beds.placed.is_some()
                // A placing or a use in flight: the bed is in neither hand nor record yet.
                || !matches!(self.beds.stage, Stage::Idle))
    }

    fn bed_give_up(&mut self, w: &World, why: &str, tick: u64) -> Option<crate::Task> {
        self.beds.face = None;
        self.beds.given_up = Some(w.day_count().unwrap_or(0));
        self.beds.stage = Stage::Idle;
        self.note(
            tick,
            "bed: none tonight".to_owned(),
            format!("{why}: the hut or the dig-in instead"),
        );
        None
    }

    /// One step of the bed's night (`None`: no bed tonight, the hut or the dig-in): place it,
    /// use it, sleep, and get up when the server says the night will not pass.
    pub(crate) fn bed_night(&mut self, w: &World, tick: u64) -> Option<crate::Task> {
        let Ok(rules) = BedRules::compiled() else {
            return self.bed_give_up(w, "config/bed.toml unread", tick);
        };
        let (Some(body), Some(day_time), Some(day)) = (w.body, w.day_time(), w.day_count()) else {
            return self.bed_give_up(w, "no body or no clock", tick);
        };
        if self.beds.night != Some(day) {
            self.beds.night = Some(day);
            self.beds.tries = 0;
            self.beds.carve_night = 0;
        }
        // The cap ends the night's tries only between them: a use in flight is its own try's answer
        // (race 47554360671 typecraft: the third try was the use, the next step gave up as the
        // server put the bot to sleep, and the hut's walk woke it).
        if self.beds.tries >= rules.tries
            && matches!(self.beds.stage, Stage::Idle | Stage::PickUp { .. })
        {
            let n = self.beds.tries;
            return self.bed_give_up(w, &format!("{n} tries"), tick);
        }
        // A placed bed gone (broken, burnt): forgotten.
        if let Some((foot, head, _)) = self.beds.placed
            && !(is_bed_block(kind(w, foot)) || is_bed_block(kind(w, head)))
            && w.block_at(BlockPos::new(foot.0, foot.1, foot.2)).is_some()
            && !matches!(self.beds.stage, Stage::Asleep { .. })
        {
            self.beds.placed = None;
            self.note(
                tick,
                "bed: the placed bed is gone".to_owned(),
                format!("{foot:?} holds {:?}", kind(w, foot)),
            );
            if bed_held(w).is_none() {
                return self.bed_give_up(w, "no bed", tick);
            }
        }
        match self.beds.stage {
            Stage::Idle | Stage::PickUp { .. } => {
                if let Some((foot, head, _)) = self.beds.placed {
                    if in_reach(body.pos, foot, head, &rules) {
                        return self.bed_use(w, &rules, foot, head, day_time, tick);
                    }
                    let mut walk = Walk::new(
                        foot,
                        Goal::Near {
                            pos: foot,
                            range: 2.0,
                        },
                        Arrive::Goal,
                        tick,
                    );
                    if walk.route_now(w, tick) {
                        self.beds.tries += 1;
                        self.note(
                            tick,
                            format!("bed: walk to the bed at {foot:?}"),
                            "the bed placed is out of reach".to_owned(),
                        );
                        return Some(crate::Task::Explore(walk));
                    }
                    self.beds.placed = None;
                    if bed_held(w).is_none() {
                        return self.bed_give_up(w, "no way to the bed placed", tick);
                    }
                }
                if bed_held(w).is_none() {
                    return self.bed_give_up(w, "no bed held", tick);
                }
                let Some((foot, head, yaw)) = spot(w, &rules) else {
                    // No 2x1 where the dark found the bot (a mine's stairs: races 47574056073
                    // typecraft and 47574059023 jungle held a bed and slept on neither night): the
                    // spot is dug out beside the feet, block by block, capped a night.
                    if self.beds.carve_night < CARVE_DIGS
                        && let Some((c, n)) = carve(w)
                    {
                        self.beds.carve_night += 1;
                        self.beds.carved += 1;
                        self.note(
                            tick,
                            format!("bed: a spot dug out, {c:?}"),
                            format!(
                                "no free 2x1 in reach: {n} blocks to dig beside the feet; {} tonight of {CARVE_DIGS}",
                                self.beds.carve_night
                            ),
                        );
                        return Some(crate::Task::Dig(crate::dig::Dig::new(w, c, tick)));
                    }
                    return self.bed_give_up(w, "no free 2x1 on solid floor in reach", tick);
                };
                // The idle look turns to the bed's facing (`Plan::step`'s idle controls).
                self.beds.face = Some(yaw);
                self.beds.stage = Stage::Settle {
                    foot,
                    head,
                    since: tick,
                };
                Some(crate::Task::Idle)
            }
            Stage::Settle { foot, head, since } => {
                let Some(bed) = bed_held(w) else {
                    return self.bed_give_up(w, "no bed held", tick);
                };
                if tick < since + rules.settle_ticks {
                    return Some(crate::Task::Idle);
                }
                if w.window.is_some() || w.click.is_some() || !self.acts.is_empty() {
                    // A window left open is closed; hands that never come free end the night's
                    // bed (race 47563644720 shore: idle the whole night behind a stale window).
                    if close_stale_window(self, w, tick) {
                        return Some(crate::Task::Idle);
                    }
                    if tick > since + settle_cap(&rules) {
                        return self.bed_give_up(w, "the hands never came free", tick);
                    }
                    return Some(crate::Task::Idle);
                }
                match crate::hold::toward(w, bed) {
                    crate::hold::Hold::Held => {
                        let floor = (foot.0, foot.1 - 1, foot.2);
                        self.acts.push(Act::UseOn {
                            pos: BlockPos::new(floor.0, floor.1, floor.2),
                            face: 1,
                        });
                        self.beds.tries += 1;
                        self.beds.stage = Stage::Placing {
                            foot,
                            head,
                            since: tick,
                        };
                        self.note(
                            tick,
                            format!("bed: place {bed:?} at {foot:?}"),
                            format!(
                                "night: a free 2x1 on solid floor, its head {head:?}, the look at yaw {:?}",
                                self.beds.face
                            ),
                        );
                    }
                    crate::hold::Hold::Act(a) => self.acts.push(a),
                    crate::hold::Hold::Wait => {}
                    crate::hold::Hold::Missing => {
                        return self.bed_give_up(w, "the bed is not in the inventory", tick);
                    }
                }
                Some(crate::Task::Idle)
            }
            Stage::Placing { foot, head, since } => {
                if is_bed_block(kind(w, foot)) && is_bed_block(kind(w, head)) {
                    let item = kind(w, foot)
                        .and_then(|k| k.name())
                        .and_then(ItemKind::from_name)
                        .unwrap_or(ItemKind::WhiteBed);
                    self.beds.placed = Some((foot, head, item));
                    self.beds.face = None;
                    self.beds.placings += 1;
                    self.beds.stage = Stage::Idle;
                    self.note(
                        tick,
                        format!("bed: placed at {foot:?}"),
                        format!("foot {foot:?}, head {head:?}"),
                    );
                    return self.bed_use(w, &rules, foot, head, day_time, tick);
                }
                if tick > since + rules.confirm_ticks {
                    self.beds.stage = Stage::Idle;
                    self.beds.face = None;
                    self.beds.refusals += 1;
                    self.note(
                        tick,
                        format!("bed: placing refused at {foot:?}"),
                        format!(
                            "no bed at {foot:?} after {} ticks: {:?} and {:?}",
                            rules.confirm_ticks,
                            kind(w, foot),
                            kind(w, head)
                        ),
                    );
                }
                Some(crate::Task::Idle)
            }
            Stage::Used { since, at } => {
                if w.player.sleeping.is_some() || w.player.pose == Some(rules.pose_sleeping) {
                    // The count is announced as the sleep begins: read from the use on.
                    self.beds.stage = Stage::Asleep { since };
                    self.beds.sleeps += 1;
                    self.beds.slept_at = Some(day_time);
                    let spawn = w
                        .player
                        .respawn_set
                        .filter(|(t, _)| *t >= since)
                        .and_then(|(_, p)| p)
                        .map(|p| (p.x, p.y, p.z));
                    self.note(
                        tick,
                        format!("bed: asleep at {:?}", w.player.sleeping),
                        format!(
                            "day time {day_time}; respawn point set: {}",
                            spawn.map_or("not said".to_owned(), |p| format!("{p:?}"))
                        ),
                    );
                    return Some(crate::Task::Idle);
                }
                if let Some(key) = bed_problem(w, since) {
                    self.beds.refusals += 1;
                    self.beds.stage = Stage::Idle;
                    self.note(
                        tick,
                        format!("bed: refused ({key})"),
                        format!("day time {day_time}, the bed at {:?}", self.beds.placed),
                    );
                    return match key.as_str() {
                        // Too early: tried again once it is dark (the tries cap it).
                        "block.minecraft.bed.no_sleep" => Some(crate::Task::Idle),
                        // Too far: walked to on the next step.
                        "block.minecraft.bed.too_far_away" => Some(crate::Task::Idle),
                        _ => self.bed_give_up(w, &key, tick),
                    };
                }
                if tick > at + rules.confirm_ticks {
                    self.beds.stage = Stage::Idle;
                    self.note(
                        tick,
                        "bed: no answer to the use".to_owned(),
                        format!("{} ticks with no sleep and no refusal", rules.confirm_ticks),
                    );
                }
                Some(crate::Task::Idle)
            }
            Stage::Asleep { since } => {
                if w.player.sleeping.is_none() && w.player.pose != Some(rules.pose_sleeping) {
                    self.beds.stage = Stage::Idle;
                    return self.bed_give_up(
                        w,
                        &format!("woken at night, day time {day_time}"),
                        tick,
                    );
                }
                if rules.leave_unless_skipping
                    && let Some((asleep, needed)) = sleep_count(w, since)
                    && asleep < needed
                {
                    self.acts.push(Act::LeaveBed);
                    self.beds.left += 1;
                    self.note(
                        tick,
                        format!("bed: the night will not pass ({asleep} of {needed} asleep)"),
                        "up and into the hut or the dig-in; the respawn point stays at the bed"
                            .to_owned(),
                    );
                    return self.bed_give_up(w, "the night will not pass", tick);
                }
                Some(crate::Task::Idle)
            }
        }
    }

    fn bed_use(
        &mut self,
        w: &World,
        rules: &BedRules,
        foot: Cell,
        head: Cell,
        day_time: i64,
        tick: u64,
    ) -> Option<crate::Task> {
        if !sleep_time(day_time, rules) {
            // Dusk is near but it is not dark yet: wait by the bed.
            return Some(crate::Task::Idle);
        }
        let near = monsters_near(w, head, rules);
        if !near.is_empty() {
            self.note(
                tick,
                format!("bed: monsters near ({})", near.len()),
                format!(
                    "{near:?} within {} and {} of the head {head:?}: the server refuses the sleep",
                    rules.monster_reach_xz, rules.monster_reach_y
                ),
            );
            return self.bed_give_up(w, "monsters near", tick);
        }
        if w.window.is_some() || w.click.is_some() || !self.acts.is_empty() {
            return Some(crate::Task::Idle);
        }
        self.acts.push(Act::UseOn {
            pos: BlockPos::new(head.0, head.1, head.2),
            face: 1,
        });
        self.beds.tries += 1;
        self.beds.uses += 1;
        self.beds.stage = Stage::Used {
            since: w.session.server_ticks,
            at: tick,
        };
        self.note(
            tick,
            format!("bed: use at {head:?}"),
            format!("day time {day_time}, the foot {foot:?}"),
        );
        Some(crate::Task::Idle)
    }

    /// Wherever the bot is in the overworld when it is dark (a mine at night too: issue 78's rows
    /// run only in the wood gather, and race 46855843636's bots held beds through nights
    /// underground): a bed held or placed is slept in; after the dark, the morning's pick-up.
    /// Asked at every choice of the goal flow (`Plan::decide`).
    pub(crate) fn bed_anywhere(&mut self, w: &World, tick: u64) -> Option<crate::Task> {
        let rules = BedRules::compiled().ok()?;
        if !rules.enabled {
            return None;
        }
        let day_time = w.day_time()?;
        if !overworld(w) {
            return None;
        }
        if sleep_time(day_time, &rules) {
            // >>> recovery (81): the bed at the work, when near, is the night's bed.
            self.spawn_bed_night(w, tick);
            // <<< recovery (81)
            if !self.bed_wanted(w) {
                return None;
            }
            if self.beds.anywhere_noted != w.day_count() {
                self.beds.anywhere_noted = w.day_count();
                self.note(
                    tick,
                    "bed: dark, a bed held or placed".to_owned(),
                    format!("day time {day_time}: the bed before the goal's next step"),
                );
            }
            return self.bed_night(w, tick);
        }
        if self.beds.placed.is_some() || matches!(self.beds.stage, Stage::Asleep { .. }) {
            return self.bed_morning(w, tick);
        }
        None
    }

    /// The morning after a bed night: a skip counted, the bed dug at its head and its drop
    /// picked up. `None` when there is nothing more to do.
    pub(crate) fn bed_morning(&mut self, w: &World, tick: u64) -> Option<crate::Task> {
        let rules = BedRules::compiled().ok()?;
        let day_time = w.day_time()?;
        if let Stage::Asleep { .. } = self.beds.stage {
            // The dawn comes before the bed rule's dark ends (23,460 against 23,477): asleep
            // still, waited out.
            if w.player.sleeping.is_some() || w.player.pose == Some(rules.pose_sleeping) {
                return Some(crate::Task::Idle);
            }
            // Woken by the day: the night skipped when the clock jumped to the wake-up marker
            // (0) rather than running on to the dawn's 23,477.
            let skipped = world::time::of_day(day_time) < SKIP_SEEN_BEFORE;
            if skipped {
                self.beds.skipped += 1;
            }
            self.note(
                tick,
                if skipped {
                    "bed: woke, the night skipped".to_owned()
                } else {
                    "bed: woke at dawn".to_owned()
                },
                format!(
                    "day time {day_time}, asleep from {:?}; {} sleeps, {} skipped",
                    self.beds.slept_at, self.beds.sleeps, self.beds.skipped
                ),
            );
            self.beds.slept_at = None;
            self.beds.stage = Stage::Idle;
        }
        let (foot, head, item) = self.beds.placed?;
        if !rules.pick_up || !overworld(w) {
            return None;
        }
        // >>> recovery (81): the bed at the work stays, and its respawn point with it.
        if self.spawn_bed_keeps(foot, tick) {
            self.beds.placed = None;
            self.beds.stage = Stage::Idle;
            return None;
        }
        // <<< recovery (81)
        let since = match self.beds.stage {
            Stage::PickUp { since } => since,
            Stage::Idle
            | Stage::Settle { .. }
            | Stage::Placing { .. }
            | Stage::Used { .. }
            | Stage::Asleep { .. } => {
                self.beds.stage = Stage::PickUp { since: tick };
                tick
            }
        };
        let held_before = crate::craft::count(w, item);
        if !is_bed_block(kind(w, head)) && !is_bed_block(kind(w, foot)) {
            // Dug: its drop is walked over by the dig's own pick-up; done either way.
            self.beds.placed = None;
            self.beds.stage = Stage::Idle;
            self.beds.picked += 1;
            self.beds.picked_at = Some(w.session.server_ticks);
            self.note(
                tick,
                "bed: picked up".to_owned(),
                format!("{item:?} held {held_before}"),
            );
            return None;
        }
        if tick > since + rules.pickup_ticks {
            self.beds.placed = None;
            self.beds.stage = Stage::Idle;
            self.note(
                tick,
                "bed: left where it stands".to_owned(),
                format!(
                    "not dug in {} ticks: the respawn point stays at {head:?}",
                    rules.pickup_ticks
                ),
            );
            return None;
        }
        // The head part carries the drop (the bed's loot table asks for part=head).
        Some(crate::Task::Dig(crate::dig::Dig::new(w, head, tick)))
    }

    /// By day: wool from a sheep seen, then the bed crafted. `None` when there is nothing to
    /// do for a bed now.
    pub(crate) fn bed_day(&mut self, w: &World, tick: u64) -> Option<crate::Task> {
        let rules = BedRules::compiled().ok()?;
        if !rules.enabled {
            if !self.beds.off_noted {
                self.beds.off_noted = true;
                self.note(
                    tick,
                    "bed: beds off".to_owned(),
                    "config/bed.toml enabled = false: no wool, no bed, the hut or the dig-in"
                        .to_owned(),
                );
            }
            return None;
        }
        let day_time = w.day_time()?;
        if !overworld(w)
            || world::time::ticks_to_dusk(day_time) < crate::DUSK_MARGIN
            || bed_held(w).is_some()
            || self.beds.placed.is_some()
        {
            return None;
        }
        let wool = wool_held(w);
        if let Some((k, n)) = wool
            && n >= WOOL_PER_BED
        {
            return self.bed_craft(w, &rules, k, tick);
        }
        if self.beds.wool_hunts >= rules.wool_hunts {
            return None;
        }
        let colour = wool.map(|(k, _)| k);
        let mut held = wool.map_or(0, |(_, n)| n);
        let mut sheep = sheep_for_wool(w, &rules, colour, &self.beds.refused_sheep);
        // No sheep of the colour held in sight: any colour (race 46869430570: two bots held two
        // light gray and a brown wool from the food row's kills and saw only white sheep; the
        // colour held most of a rare colour is a bed never made).
        if sheep.is_empty() && colour.is_some() {
            sheep = sheep_for_wool(w, &rules, None, &self.beds.refused_sheep);
            if let Some((_, k)) = sheep.first() {
                held = crate::craft::count(w, *k);
            }
        }
        for (id, k) in sheep.into_iter().take(hunt_candidates()) {
            let mut h = crate::hunt::Hunt::new(w, id, EntityKind::Sheep, tick);
            h.extra = vec![k];
            if !h.reachable(w, tick) {
                self.beds.refused_sheep.push(id);
                continue;
            }
            self.beds.wool_hunts += 1;
            self.note(
                tick,
                format!("bed: hunt sheep {id} for {k:?}"),
                format!(
                    "{held} of {WOOL_PER_BED} wool held; hunt {} of {}",
                    self.beds.wool_hunts, rules.wool_hunts
                ),
            );
            return Some(crate::Task::Hunt(Box::new(h)));
        }
        None
    }

    /// By day, at every choice of the goal flow (`Plan::decide`, after `bed_anywhere`): the
    /// bed's craft once three wool of one colour are held, even inside the dusk margin (a craft is
    /// a few dozen ticks; race 47536513722 shore held five wool at day time 10,679 and no bed by
    /// the dark), and otherwise `bed_day`'s hunt for a sheep seen. Before, the bed was asked only
    /// in the wood gather or once mining (races 47531678868 to 47542456816: 5 beds in 16 bots).
    /// Noted "bed: the bed's step at the goal's choice".
    pub(crate) fn bed_by_day(&mut self, w: &World, tick: u64) -> Option<crate::Task> {
        let rules = BedRules::compiled().ok()?;
        let day_time = w.day_time()?;
        if !rules.enabled
            || !overworld(w)
            || sleep_time(day_time, &rules)
            || bed_held(w).is_some()
            || self.beds.placed.is_some()
            || !matches!(self.beds.stage, Stage::Idle)
        {
            return None;
        }
        let wool = wool_held(w);
        let task = match wool {
            Some((k, n)) if n >= WOOL_PER_BED => self.bed_craft(w, &rules, k, tick),
            _ => self.bed_day(w, tick),
        }?;
        self.beds.by_day += 1;
        self.note(
            tick,
            "bed: the bed's step at the goal's choice".to_owned(),
            format!(
                "{} wool held, day time {day_time}; {} such steps",
                wool.map_or(0, |(_, n)| n),
                self.beds.by_day
            ),
        );
        Some(task)
    }

    /// The needs planner's next step to the bed of `wool`'s colour: planks, a table, the bed.
    fn bed_craft(
        &mut self,
        w: &World,
        rules: &BedRules,
        wool: ItemKind,
        tick: u64,
    ) -> Option<crate::Task> {
        let bed = bed_of(wool)?;
        let table = self.table.clone()?;
        if self.beds.crafts >= rules.crafts {
            if !self.beds.craft_noted {
                self.beds.craft_noted = true;
                self.note(
                    tick,
                    "bed: craft given up".to_owned(),
                    format!("{} crafts begun and no {bed:?}", self.beds.crafts),
                );
            }
            return None;
        }
        let provides = crate::make::Need::parse(&format!("item:{}", bed.name()?))?;
        let row = crate::make::Row {
            id: "bed".to_owned(),
            needs: Vec::new(),
            provides: vec![(provides, 1)],
            holds: Vec::new(),
            spares: Vec::new(),
            wants: Vec::new(),
            act: None,
        };
        let table_cell = self.near_block(w, BlockKind::CraftingTable, tick);
        let table_near = table_cell.is_some();
        let near = move |b: BlockKind| b == BlockKind::CraftingTable && table_near;
        let counts = crate::held(w);
        let task = match crate::make::make(&table, &counts, &near, &row) {
            crate::make::Choice::Done | crate::make::Choice::Stuck => None,
            crate::make::Choice::Act(r) => match r.act {
                Some(crate::make::Act::Craft(recipe)) if !crate::make::fits_grid(recipe) => {
                    table_cell.map(|t| {
                        (
                            format!("bed: craft {} at the table {t:?}", recipe.id),
                            crate::Task::Craft(crate::craft::Craft::at_table(recipe, t, tick)),
                        )
                    })
                }
                Some(crate::make::Act::Craft(recipe)) => Some((
                    format!("bed: craft {}", recipe.id),
                    crate::Task::Craft(crate::craft::Craft::new(recipe, tick)),
                )),
                Some(crate::make::Act::Place(b)) => crate::place::Place::new(b, tick)
                    .map(|p| (format!("bed: place {b:?}"), crate::Task::Place(p))),
                // A log gathered, a mine or a trip: the gather it is part of goes on.
                Some(
                    crate::make::Act::Gather
                    | crate::make::Act::Mine { .. }
                    | crate::make::Act::Redig(_)
                    | crate::make::Act::Scoop
                    | crate::make::Act::Smelt(_),
                )
                | None => None,
            },
        };
        let (what, t) = task?;
        self.beds.crafts += 1;
        self.note(
            tick,
            what,
            format!(
                "{} {wool:?} held: the needs planner's next step to the {bed:?}",
                crate::craft::count(w, wool)
            ),
        );
        Some(t)
    }

    /// After a respawn, once the body is back: at the bed (within `RESPAWN_NEAR` of the cell the
    /// server set the respawn point at) or away (the world spawn: the bed gone or blocked), noted
    /// and counted. Nothing is said when no respawn point was ever set.
    pub(crate) fn bed_respawn_watch(&mut self, w: &World) {
        if !self.beds.respawn_due {
            return;
        }
        let Some(body) = w.body else {
            return;
        };
        if w.death.is_some() {
            return;
        }
        self.beds.respawn_due = false;
        let Some((set_at, Some(bed))) = w.player.respawn_set else {
            return;
        };
        if self.beds.picked_at.is_some_and(|p| p >= set_at) {
            self.note(
                w.ticks,
                "bed: respawned with no bed set".to_owned(),
                format!(
                    "the respawn point set at ({}, {}, {}) went with the bed dug up",
                    bed.x, bed.y, bed.z
                ),
            );
            return;
        }
        let d = distance(
            body.pos,
            [
                f64::from(bed.x) + 0.5,
                f64::from(bed.y),
                f64::from(bed.z) + 0.5,
            ],
        );
        let at_bed = d <= RESPAWN_NEAR;
        if at_bed {
            self.beds.respawns_at_bed += 1;
        } else {
            self.beds.respawns_away += 1;
        }
        self.note(
            w.ticks,
            if at_bed {
                format!("bed: respawned at the bed ({d:.1} from it)")
            } else {
                format!("bed: respawned away from the bed ({d:.0} from it)")
            },
            format!(
                "the respawn point set at ({}, {}, {}); at the bed {}, away {}",
                bed.x, bed.y, bed.z, self.beds.respawns_at_bed, self.beds.respawns_away
            ),
        );
    }

    /// The keep rule's junk list with the wool taken off while a bed is wanted (`wool_kept`), so
    /// a full pack never drops the wool before the bed is crafted (the keep rule lists every
    /// wool as junk: overworld-leg wall 10). Noted once a run, when wool held would have gone.
    pub(crate) fn bed_keep_wool(
        &mut self,
        w: &World,
        junk: Vec<(ItemKind, i32)>,
        tick: u64,
    ) -> Vec<(ItemKind, i32)> {
        if !wool_kept(w, &self.beds) {
            return junk;
        }
        let kept: Vec<(ItemKind, i32)> = junk_without_wool(&junk);
        if kept.len() != junk.len()
            && !self.beds.wool_kept_noted
            && let Some((k, n)) = wool_held(w)
        {
            self.beds.wool_kept_noted = true;
            self.note(
                tick,
                format!("bed: wool kept off the junk list ({n} {k:?})"),
                "a bed is wanted and none is held: the wool is the bed's".to_owned(),
            );
        }
        kept
    }

    /// The table is not carried off while the bed's craft wants it: three wool of one colour
    /// held, no bed, the craft not given up (race 46845339865 lane 3: the table placed for the
    /// bed was dug again at once, "take the table along", five times, until the craft gave up).
    /// Noted once a run. Only while the pack makes the bed at a table (G4 wall 18: typecraft race
    /// 47285061796 b03 held three wool and no wood from tick 40, so every table it placed was left
    /// behind, the Nether kit's too, and its Nether lineage dug netherrack by hand from 3,000 to
    /// 23,000 ticks in with 20 sticks and 122 cobblestone in the pack; race 47333162613 spawner
    /// 0/8). A table taken along so is counted where it is dug (`bed_table_let_go`).
    pub(crate) fn bed_keeps_table(&mut self, w: &World, tick: u64) -> bool {
        let keep =
            self.bed_wants_table(w) && self.table.as_ref().is_some_and(|t| bed_makeable(t, w));
        if keep && !self.beds.table_kept_noted {
            self.beds.table_kept_noted = true;
            self.note(
                tick,
                "bed: the table kept for the bed".to_owned(),
                "three wool held and no bed: the table is not taken along until the bed is made"
                    .to_owned(),
            );
        }
        keep
    }

    /// The bed would keep a table if the pack made it: three wool of one colour held, no bed,
    /// none placed, the craft not given up, in the overworld.
    fn bed_wants_table(&self, w: &World) -> bool {
        beds_on()
            && overworld(w)
            && bed_held(w).is_none()
            && self.beds.placed.is_none()
            && !self.beds.craft_noted
            && wool_held(w).is_some_and(|(_, n)| n >= WOOL_PER_BED)
    }

    /// Called as a table is dug to be taken along: with the bed wanting it but no wood to make
    /// the bed, the table goes (wall 18), counted and noted.
    pub(crate) fn bed_table_let_go(&mut self, w: &World, tick: u64) {
        if !self.bed_wants_table(w) {
            return;
        }
        self.beds.tables_let_go += 1;
        self.note(
            tick,
            "bed: the table not kept, no wood for the bed".to_owned(),
            format!(
                "three wool held, no planks or logs: the table goes along ({} this run)",
                self.beds.tables_let_go
            ),
        );
    }

    /// The wool a food hunt of the sheep `id` picks up besides its meat: its fleece's, while
    /// the beds are on and a bed is wanted (none held or placed, the craft not given up), in the
    /// overworld. Race 47515635226 (far-stronghold, beds on): four food hunts of sheep took four
    /// mutton drops and two wool, the hunt's collect looking only for meat, and with the sheep
    /// near all killed no bed was ever made ("bed: hunt sheep" 0).
    pub(crate) fn bed_food_wool(&self, w: &World, id: i32) -> Option<ItemKind> {
        let rules = BedRules::compiled().ok()?;
        if !rules.enabled
            || !overworld(w)
            || bed_held(w).is_some()
            || self.beds.placed.is_some()
            || self.beds.craft_noted
        {
            return None;
        }
        let (wool, sheared) = fleece(w.entities.get(&id)?, &rules)?;
        (!sheared).then_some(wool)
    }

    /// A food hunt that picks up the wool too, counted and noted.
    pub(crate) fn bed_food_wool_noted(&mut self, id: i32, wool: ItemKind, tick: u64) {
        self.beds.food_wool += 1;
        self.note(
            tick,
            format!("bed: the food hunt of sheep {id} picks up its {wool:?} too"),
            format!(
                "a bed is wanted: the wool is the bed's ({} such hunts)",
                self.beds.food_wool
            ),
        );
    }

    /// The run's bed counts, for the run's close note.
    pub fn bed_counts(&self) -> String {
        let b = &self.beds;
        format!(
            "wool hunts {}, crafts {}, placings {}, uses {}, sleeps {}, skipped {}, refusals {}, left {}, picked {}, respawns at the bed {}, away {}, food hunts with wool {}",
            b.wool_hunts,
            b.crafts,
            b.placings,
            b.uses,
            b.sleeps,
            b.skipped,
            b.refusals,
            b.left,
            b.picked,
            b.respawns_at_bed,
            b.respawns_away,
            b.food_wool
        )
    }
}

/// A wake before this time of day is the clock moved to the `wake_up_from_sleep` marker (0):
/// a night skipped. A natural wake comes at the end of the dark, 23,477; the planner reads the
/// world every tick, so the first read after a skip is within a few ticks of 0.
pub const SKIP_SEEN_BEFORE: i64 = 1_000;

/// A respawn this near the bed (blocks, feet to the bed's cell) is at the bed: the server stands
/// the player up beside it (BedBlock.findStandUpPosition: a cell round the bed's two blocks).
pub const RESPAWN_NEAR: f64 = 4.0;

/// Sheep asked for a route each choice (the hunt's own `CANDIDATES`).
fn hunt_candidates() -> usize {
    crate::hunt::CANDIDATES
}
