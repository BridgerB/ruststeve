//! A route over the block grid as a pure function of the world (brain/ruststeve/design/pathfinding.md):
//! a port of clojurecraft's `path.clj` at be85a92, constant for constant.
//!
//! A node is the feet cell: standing there means a floor under it and the body and head clear.
//! Moves are data (`TEMPLATES`, rotated to eight directions); goals are data (`Goal`). The search
//! is plain A* with a budget in node expansions, never time, so a recording replays to the same
//! route on any machine; running out returns the route to the node that came nearest, which a
//! walker follows before planning again as chunks arrive. Liquids are walls, never floors, no cell
//! beside or over lava is entered, and blocks the physics cannot simulate are awkward: neither
//! floor nor clear, routed around.

use std::collections::{BTreeMap, BTreeSet};

use data::BlockKind;
use data::generated::shapes::collision;
use data::types::Collision;
use world::{BlockPos, World};

/// A feet cell.
pub type Cell = (i32, i32, i32);

/// config/climb.toml, compiled in (an edit needs a rebuild).
pub const CLIMB_TOML: &str = include_str!("../../../config/climb.toml");

/// Issue 72's switch (config/climb.toml [switch] `on`): false and no route climbs a ladder or
/// vine, the walker as before 72a, so a race has a real climb-off arm. Read at compile time
/// (tests/climb.rs holds it equal to the file's parse).
pub const CLIMB_ON: bool = !contains(CLIMB_TOML.as_bytes(), b"\non = false");

/// `needle` in `hay`, at compile time.
const fn contains(hay: &[u8], needle: &[u8]) -> bool {
    let mut i = 0;
    while i + needle.len() <= hay.len() {
        let mut j = 0;
        while j < needle.len() && hay[i + j] == needle[j] {
            j += 1;
        }
        if j == needle.len() {
            return true;
        }
        i += 1;
    }
    false
}

/// Blocks a drop may fall: vanilla damage starts above 3.
pub const MAX_FALL: i32 = 3;
/// One cell on the level.
pub const WALK_COST: f64 = 1.0;
/// One cell up.
pub const JUMP_COST: f64 = 2.0;
/// One cell up a ladder or vine (issue 72): a climb rises about 0.12 a tick (`physics::CLIMB_SPEED`
/// less a tick of gravity and drag), 2.35 blocks a second against a walk's 4.3.
pub const CLIMB_COST: f64 = 1.8;
/// One cell down one: a slide at `physics::CLIMB_CLAMP`, 3 blocks a second.
pub const CLIMB_DOWN_COST: f64 = 1.5;
/// One cell up a ladder the walk lays first (72b): the climb's 1.8, and the lay's hold and click
/// (`LADDER_EVERY_TICKS`, about 10 ticks, two cells of a walk at 4.3 a second), and the ladder
/// spent (7 sticks make 3): a detour of a few cells on foot is taken before it.
pub const LADDER_COST: f64 = 4.0;
/// The fewest ladders held for a route to plan any: a climb a ladder short hangs on its last
/// rung (the walk re-plans with what it holds after each).
pub const LADDER_MIN: i32 = 2;
/// The sides a ladder's wall is looked for, in order: (dx, dz) to the wall from the ladder's
/// cell, and the wall block's face toward the ladder (the click's face).
pub const LADDER_SIDES: [(i32, i32, i8); 4] = [(0, -1, 3), (0, 1, 2), (-1, 0, 5), (1, 0, 4)];
/// One cell on the level, cornerwise.
pub const DIAGONAL_COST: f64 = std::f64::consts::SQRT_2;
/// Added to the walk cost for each block of a drop.
pub const FALL_COST_PER_BLOCK: f64 = 0.5;
/// A carpet's height: a flat shape no taller than this the physics steps onto (clojurecraft's
/// `blocks/flat-shape`).
pub const FLAT_SHAPE: f64 = 0.0625;

/// How many nodes a search may spend, by what it is for (clojurecraft's `budgets`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Budget {
    /// A local stand, a walk to a candidate close by.
    Near,
    /// Is one place reachable at all.
    Reach,
    /// One plan, the default.
    Far,
}

impl Budget {
    pub fn expansions(self) -> u32 {
        match self {
            Budget::Near => 400,
            Budget::Reach => 300,
            Budget::Far => 6000,
        }
    }
}

/// What a cell is to a route.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    Solid,
    Clear,
    Water,
    Lava,
    /// A shape the physics cannot simulate, or one that hurts: neither floor nor clear.
    Awkward,
    /// Not loaded.
    Unknown,
}

/// Definition types the physics cannot simulate, or that hurt, slow or bounce (clojurecraft's
/// `awkward-types`, the same report names without their namespace).
const AWKWARD: &[&str] = &[
    "slab",
    "stair",
    "fence",
    "wall",
    "fence_gate",
    "trapdoor",
    "door",
    "iron_bars",
    "stained_glass_pane",
    "chain",
    "lantern",
    "snow_layer",
    "farmland",
    "dirt_path",
    "cactus",
    "magma",
    "sweet_berry_bush",
    "bed",
    "candle",
    "candle_cake",
    "cake",
    "skull",
    "wall_skull",
    "player_head",
    "player_wall_head",
    "wither_skull",
    "wither_wall_skull",
    "piglinwallskull",
    "flower_pot",
    "end_rod",
    "lightning_rod",
    "pointed_dripstone",
    "amethyst_cluster",
    "big_dripleaf",
    "big_dripleaf_stem",
    "scaffolding",
    "anvil",
    "bell",
    "brewing_stand",
    "campfire",
    "cauldron",
    "layered_cauldron",
    "lava_cauldron",
    "chest",
    "copper_chest",
    "trapped_chest",
    "ender_chest",
    "composter",
    "decorated_pot",
    "enchantment_table",
    "grindstone",
    "hopper",
    "lectern",
    "stonecutter",
    "turtle_egg",
    "sniffer_egg",
    "dragon_egg",
    "daylight_detector",
    "honey",
    "slime",
    "ice",
    "frosted_ice",
    "web",
    "mud",
    "weathering_copper_slab",
    "weathering_copper_stair",
    "weathering_copper_trap_door",
    "weathering_copper_door",
    "weathering_copper_bar",
    "weathering_copper_chain",
    "weathering_copper_chest",
    "weathering_lantern",
    "weathering_lightning_rod",
    "weathering_copper_grate",
    "bamboo_stalk",
    "chorus_plant",
    "chorus_flower",
    "mangrove_roots",
    "heavy_core",
    "vault",
    "trial_spawner",
    "spawner",
    "conduit",
    "beacon",
    "shelf",
];

/// Definition types and names a route stands on though they are not a full cube: a stairs
/// block, an end portal frame, the end portal (clojurecraft's `stood-on`).
const STOOD_ON_TYPES: &[&str] = &["stair"];
const STOOD_ON_BLOCKS: &[BlockKind] = &[BlockKind::EndPortalFrame, BlockKind::EndPortal];

/// Blocks a sheet of ice is made of: the floor when the bot stands on one.
const ICE: &[BlockKind] = &[
    BlockKind::Ice,
    BlockKind::FrostedIce,
    BlockKind::PackedIce,
    BlockKind::BlueIce,
];

/// Plants that only stand in water (always waterlogged in 26.1.2): `Cells::wet_plants`.
pub const WET_PLANTS: &[BlockKind] = &[
    BlockKind::Seagrass,
    BlockKind::TallSeagrass,
    BlockKind::Kelp,
    BlockKind::KelpPlant,
];

/// What a block state is to a route (clojurecraft's `classify-id`).
pub fn classify(state: Option<u32>) -> Class {
    let Some(state) = state else {
        return Class::Unknown;
    };
    let Some(kind) = data::block_of_state(state) else {
        return Class::Unknown;
    };
    match kind {
        BlockKind::Water => return Class::Water,
        BlockKind::Lava => return Class::Lava,
        BlockKind::Fire | BlockKind::SoulFire => return Class::Awkward,
        // A ladder's box is the 3/16 against its wall (issue 72, `physics::ladder_box`): the
        // body stands and climbs in its cell.
        BlockKind::Ladder => return Class::Clear,
        // >>> structures (84): a pressure plate or a tripwire is never entered nor landed on: a
        // desert temple's stone plate sets off the TNT under it (`DesertPyramidPiece`, the
        // 26.1.2 jar; config/structures.toml's trap), a jungle temple's tripwire its arrows.
        k if crate::structures::trap(k) => return Class::Awkward,
        // <<< structures (84)
        _ => {}
    }
    let info = kind.info();
    // One layer of snow, the block's default state, has no collision: walked through.
    if kind == BlockKind::Snow && info.is_some_and(|i| i.default_state == state) {
        return Class::Clear;
    }
    let definition = info.map_or("", |i| i.definition);
    if STOOD_ON_TYPES.contains(&definition) || STOOD_ON_BLOCKS.contains(&kind) {
        return Class::Solid;
    }
    // Soul sand is ground (docs/problems/nether-walk.md): a box 0.875 high the physics stands
    // on, lining every Nether shore. The feet rest at y + 0.875, in the soul sand's own cell:
    // `stand_cell` and `plan` read the cell over it.
    if kind == BlockKind::SoulSand {
        return Class::Solid;
    }
    let shape = collision(kind);
    let tall_partial = matches!(shape, Some(Collision::Partial { top }) if top > FLAT_SHAPE);
    if AWKWARD.contains(&definition) || tall_partial {
        return Class::Awkward;
    }
    match shape {
        Some(Collision::Full) => Class::Solid,
        Some(Collision::Empty) | Some(Collision::Partial { .. }) | None => Class::Clear,
    }
}

/// The cells of a world as a route sees them, each read once and held for one question
/// (clojurecraft's `cells`): made inside a search, never kept.
pub struct Cells<'a> {
    world: &'a World,
    ice: bool,
    held: BTreeMap<Cell, Class>,
    /// `clear` answers, which read five neighbours for lava each: held too.
    clear: BTreeMap<Cell, bool>,
    /// May a search lay a held block as a floor (`MoveKind::Bridge`)? Only a far search
    /// (`Cells::far`), in the Nether, with `BRIDGE_RESERVE` blocks held.
    bridge: bool,
    /// Where the mobs a far route keeps clear of stand (`SHUN_KINDS`).
    shun: Vec<([f64; 3], f64)>,
    /// Cells a route never enters: a heading's cut cells behind the feet (docs/problems/heading.md:
    /// a leg never walks back over ground the heading already covered).
    blocked: BTreeSet<Cell>,
    // >>> overland (Q4, issue 19e): a bridge may be laid over water (a river), in any dimension.
    water: bool,
    // <<< overland
    /// May a route wade and swim (issue 71, `Cells::wading`): the walker's own searches.
    wade: bool,
    /// Seagrass and kelp read as the water they stand in (`Cells::wet_plants`).
    wet_plants: bool,
    /// A bridge block is laid in air only with something that is not air within this many
    /// cells under it (`Cells::air_drop`); 0: at any height.
    air_drop: i32,
    /// Ladders a route may lay up a wall (72b, `MoveKind::Ladder`): the walker's own searches,
    /// with `LADDER_MIN` or more held; 0 lays none.
    ladders: i32,
    /// Cells the server refused a rung in (#193): no route lays a ladder there again.
    no_ladder: BTreeSet<Cell>,
    /// Climbable cells refused as nodes for the drop under their column's foot (`climb_lands`,
    /// fortress-search wall 28): counted for the walk's note.
    hang_refused: BTreeSet<Cell>,
}

impl<'a> Cells<'a> {
    pub fn new(world: &'a World) -> Self {
        Self {
            world,
            ice: on_ice(world),
            held: BTreeMap::new(),
            clear: BTreeMap::new(),
            bridge: false,
            shun: Vec::new(),
            blocked: BTreeSet::new(),
            water: false,
            wade: false,
            wet_plants: false,
            air_drop: 0,
            ladders: 0,
            no_ladder: BTreeSet::new(),
            hang_refused: BTreeSet::new(),
        }
    }

    // >>> overland (Q4, issue 19e, docs/problems/eyes-stronghold.md)
    /// The cells for an overland leg's far search: it bridges in the overworld too, laying held
    /// blocks over water (a river) as over lava, with `keep` blocks held back.
    pub fn far_over_water(world: &'a World, keep: i64) -> Self {
        Self {
            bridge: bridge_blocks(world) >= keep.max(BRIDGE_RESERVE),
            water: true,
            ..Self::far(world)
        }
    }
    // <<< overland

    /// The cells for a far search that bridges only with `keep` blocks held (a heading's leg
    /// keeps 32: docs/problems/heading.md), and never with `keep` at `i64::MAX`.
    pub fn far_keeping(world: &'a World, keep: i64) -> Self {
        Self {
            bridge: in_the_nether(world) && bridge_blocks(world) >= keep,
            ..Self::far(world)
        }
    }

    /// The same cells with every cell within `radius` of `at` shunned (#175: where arrows hit).
    pub fn shunning(mut self, at: &[Cell], radius: f64) -> Self {
        self.shun.extend(at.iter().map(|c| {
            (
                [f64::from(c.0) + 0.5, f64::from(c.1), f64::from(c.2) + 0.5],
                radius,
            )
        }));
        self
    }

    /// The same cells with every mob position in `at` shunned within `radius` (#171: a crowd in
    /// view).
    pub fn shunning_mobs(mut self, at: &[[f64; 3]], radius: f64) -> Self {
        self.shun.extend(at.iter().map(|p| (*p, radius)));
        self
    }

    /// The same cells with `blocked` never entered.
    pub fn blocking(mut self, blocked: BTreeSet<Cell>) -> Self {
        self.blocked = blocked;
        self
    }

    /// Is `c` one a route may not enter.
    pub fn blocked(&self, c: Cell) -> bool {
        self.blocked.contains(&c)
    }

    /// The same cells, and a route may also wade and swim (issue 71,
    /// docs/problems/swim.md): a feet cell of water with the head's cell clear is a node, over a
    /// floor (wading, `wadeable`) or over more water (swimming at the surface, `swimmable`).
    /// Plain `plan` stays clojurecraft's (liquids are walls); the walker turns this on.
    pub fn wading(mut self) -> Self {
        self.wade = true;
        self
    }

    /// The same cells, and seagrass and kelp are water (`WET_PLANTS`): they have no collision
    /// and class clear, so a seagrass cell over a river's floor read as dry ground to stand
    /// on. Race 50630698473 lane 1 ended a walk in one at (-249, 62, -233), water all round,
    /// and stood there 19,660 ticks with every leg's walk refused in 0 to 6 expansions.
    pub fn wet_plants(mut self, on: bool) -> Self {
        self.wet_plants = on;
        self
    }

    /// The same cells, and a bridge block is laid in air only with ground or a fluid within
    /// `drop` cells under it (0: at any height, as before). A bridge is for a river or a gap,
    /// not a pier through the sky: race 50656613726 lane 2 (mountain-portal) laid 65 blocks at
    /// y 110 from a ridge at y 121, 283 of its 410 above the water's level, stood on the
    /// pier's end with 97 held and had every leg refused for the 138 to 176 more it asked.
    pub fn air_drop(mut self, drop: i32) -> Self {
        self.air_drop = drop;
        self
    }

    /// Is there something under the air cell `c` for a laid block to span to: a cell that is
    /// not clear within `air_drop` under it. Always with `air_drop` 0.
    pub fn air_held(&mut self, (x, y, z): Cell) -> bool {
        air_floor(
            self.air_drop,
            (1..=self.air_drop.max(0)).map(|k| self.at((x, y - k, z))),
        )
    }

    /// The same cells, and a route may lay up to `held` ladders up a wall (72b,
    /// `MoveKind::Ladder`), with climbing on (`CLIMB_ON`) and `LADDER_MIN` or more held.
    /// The same cells, and no ladder laid in `refused` (#193): cells where a rung was clicked
    /// `walk::MAX_PLACE_TRIES` times and never laid.
    pub fn unladdering(mut self, refused: BTreeSet<Cell>) -> Self {
        self.no_ladder = refused;
        self
    }

    pub fn laddering(mut self, held: i32) -> Self {
        self.ladders = if CLIMB_ON && held >= LADDER_MIN {
            held
        } else {
            0
        };
        self
    }

    /// Whether a route may lay ladders at all.
    pub fn lays_ladders(&self) -> bool {
        self.ladders > 0
    }

    /// The wall a ladder in `c` hangs on (72b): the first side, in `LADDER_SIDES`' order, whose
    /// block is a full solid one (`LadderBlock.canSurvive` asks a sturdy face), with the face
    /// of that block a click lays the ladder by (`Act::UseOn`'s face: 2 north, 3 south, 4 west,
    /// 5 east). The ladder then faces away from the wall, as `LadderBlock` places it.
    pub fn ladder_wall(&mut self, (x, y, z): Cell) -> Option<(Cell, i8)> {
        LADDER_SIDES
            .iter()
            .map(|&(dx, dz, face)| ((x + dx, y, z + dz), face))
            .find(|(wall, _)| self.at(*wall) == Class::Solid && self.full(*wall))
    }

    /// A full cube by the collision table (a ladder's wall: no slab, fence or leaves' gap).
    fn full(&self, (x, y, z): Cell) -> bool {
        self.world
            .block_at(BlockPos::new(x, y, z))
            .and_then(collision)
            == Some(Collision::Full)
    }

    /// A cell a ladder may be laid in and climbed through (72b): clear with the head's cell
    /// clear over it, and a wall beside it.
    pub fn ladderable(&mut self, c: Cell) -> bool {
        self.ladders > 0 && self.ladder_room(c)
    }

    /// Room for a rung, whatever is held: a route's ladder waypoint stays usable as its
    /// ladders are spent.
    pub fn ladder_room(&mut self, (x, y, z): Cell) -> bool {
        !self.no_ladder.contains(&(x, y, z))
            && self.clear((x, y, z))
            && self.clear((x, y + 1, z))
            && self.ladder_wall((x, y, z)).is_some()
    }

    /// Water at the feet a route may be in: wading on, water there, no lava beside or under.
    fn wet(&mut self, c: Cell) -> bool {
        self.wade && self.at(c) == Class::Water && !self.lava_near(c)
    }

    /// A 1-deep water cell over a floor with the head in air: stood in, at water's pace.
    pub fn wadeable(&mut self, (x, y, z): Cell) -> bool {
        self.wet((x, y, z)) && self.floor((x, y - 1, z)) && self.clear((x, y + 1, z))
    }

    /// A water surface over deeper water with the head in air: swum, holding jump to stay up.
    pub fn swimmable(&mut self, (x, y, z): Cell) -> bool {
        self.wet((x, y, z)) && self.at((x, y - 1, z)) == Class::Water && self.clear((x, y + 1, z))
    }

    /// A node a route may hold: standable dry, or (wading on) waded, swum or hung on.
    pub fn node(&mut self, c: Cell) -> bool {
        self.standable(c) || self.wadeable(c) || self.swimmable(c) || self.hangable(c)
    }

    /// A climbable block in the cell (issue 72, `BlockTags.CLIMBABLE`; scaffolding is 72b's),
    /// with the walker's cells only.
    pub fn climbable(&mut self, (x, y, z): Cell) -> bool {
        CLIMB_ON
            && self.wade
            && matches!(
                self.world.block_at(BlockPos::new(x, y, z)),
                Some(
                    BlockKind::Ladder
                        | BlockKind::Vine
                        | BlockKind::WeepingVines
                        | BlockKind::WeepingVinesPlant
                        | BlockKind::TwistingVines
                        | BlockKind::TwistingVinesPlant
                        | BlockKind::CaveVines
                        | BlockKind::CaveVinesPlant
                )
            )
    }

    /// A climbable cell the body can hold, with its head's cell clear: a node with no floor.
    /// Only over ground (`climb_lands`): a climb let go of slides down its column, and off its foot.
    pub fn hangable(&mut self, (x, y, z): Cell) -> bool {
        if !(self.climbable((x, y, z)) && self.clear((x, y, z)) && self.clear((x, y + 1, z))) {
            return false;
        }
        if self.climb_lands((x, y, z)) {
            return true;
        }
        self.hang_refused.insert((x, y, z));
        false
    }

    /// Climbable cells refused as nodes so far for the drop under them (`climb_lands`).
    pub fn hang_refused(&self) -> usize {
        self.hang_refused.len()
    }

    /// Whether a body that lets go of the climbable column at `c` lands within `HANG_DROP`
    /// under the column's foot (fortress-search wall 28, #264): a body on a climbable with no
    /// controls slides down it, and past its last cell it falls. Race 48308691157 (#264's prewall
    /// case on main): a far walk's route hung on a weeping vine beside its bridge at
    /// (345, 56, 31), the walk failed there (NoPath), the bot slid off the vine's foot and fell 25
    /// blocks into the lava sea; 3 of 8 died so. A weeping vine hangs from the Nether's ceilings
    /// over the lava; a ladder or a vine down a wall has the ground at its foot.
    pub fn climb_lands(&mut self, (x, y, z): Cell) -> bool {
        let mut foot = y;
        while y - foot < CLIMB_COLUMN && self.climbable((x, foot - 1, z)) {
            foot -= 1;
        }
        (1..=HANG_DROP).any(|d| self.floor((x, foot - d, z)))
    }

    /// The cells for a far search (`plan_far`): it may bridge, and it keeps clear of the mobs
    /// that kill a bot on sight.
    pub fn far(world: &'a World) -> Self {
        Self {
            bridge: bridges(world),
            shun: world
                .entities
                .values()
                .filter(|e| !e.dead)
                .filter_map(|e| shun_radius(e.kind).map(|r| (e.pos, r)))
                .collect(),
            ..Self::new(world)
        }
    }

    /// Is `c` within its kind's `shun_radius` of a mob to keep clear of? Never within `SHUN_FREE` of the
    /// search's `start`: a bot already beside one must still be given a way off.
    pub fn shunned(&self, c: Cell, start: Cell) -> bool {
        let at = |c: Cell| [f64::from(c.0) + 0.5, f64::from(c.1), f64::from(c.2) + 0.5];
        let d = |a: [f64; 3], b: [f64; 3]| {
            ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
        };
        !self.shun.is_empty()
            && d(at(c), at(start)) > SHUN_FREE
            && self.shun.iter().any(|(m, r)| d(at(c), *m) <= *r)
    }

    /// Can a held block be laid at `c` as a floor: air or lava there (a block replaces a fluid),
    /// never water (the overworld's walks are not changed here), fire or anything awkward.
    pub fn layable(&mut self, c: Cell) -> bool {
        self.bridge && self.replaceable(c)
    }

    fn replaceable(&mut self, c: Cell) -> bool {
        match self.at(c) {
            Class::Lava => true,
            Class::Clear => {
                matches!(
                    self.world.block_at(BlockPos::new(c.0, c.1, c.2)),
                    Some(BlockKind::Air | BlockKind::CaveAir | BlockKind::VoidAir)
                ) && self.air_held(c)
            }
            // A block replaces water too: an overland leg's bridge over a river (issue 19e).
            Class::Water => self.water,
            Class::Solid | Class::Awkward | Class::Unknown => false,
        }
    }

    /// What a step onto `node` costs more for the floor's pace: on soul sand a walk settles at
    /// 0.581 of the plain pace (`physics::pace_factor`), so a cell there costs 1.72 cells; 1 on
    /// every other floor a route takes.
    pub fn pace(&mut self, (x, y, z): Cell) -> f64 {
        // Water at the feet (issue 71): a walk or a swim settles at the liquid's pace.
        if self.wade && self.at((x, y, z)) == Class::Water {
            return 1.0 / physics::water_pace_factor();
        }
        if self.world.block_at(BlockPos::new(x, y - 1, z)) == Some(BlockKind::SoulSand) {
            let factor = data::generated::movement::movement(BlockKind::SoulSand).speed_factor;
            1.0 / physics::pace_factor(f64::from(factor))
        } else {
            1.0
        }
    }

    /// Clear, with no lava beside: the feet's cell of a bridge move, whose floor (lava, as like
    /// as not) is laid before the feet come.
    pub fn clear_over(&mut self, (x, y, z): Cell) -> bool {
        self.at((x, y, z)) == Class::Clear
            && ![(1, 0), (-1, 0), (0, 1), (0, -1)]
                .iter()
                .any(|(dx, dz)| self.at((x + dx, y, z + dz)) == Class::Lava)
    }

    /// A waypoint a route may still use: standable, or (a bridge's) clear with a floor to lay.
    pub fn usable(&mut self, c: Cell, kind: MoveKind) -> bool {
        self.node(c)
            || (kind == MoveKind::Ladder && (self.climbable(c) || self.ladder_room(c)))
            || (kind == MoveKind::Bridge
                && self.clear_over(c)
                && self.clear((c.0, c.1 + 1, c.2))
                && self.layable((c.0, c.1 - 1, c.2)))
    }

    pub fn at(&mut self, c: Cell) -> Class {
        if let Some(k) = self.held.get(&c) {
            return *k;
        }
        let state = self.world.state_at(BlockPos::new(c.0, c.1, c.2));
        let mut k = classify(state);
        if self.wet_plants
            && state
                .and_then(data::block_of_state)
                .is_some_and(|b| WET_PLANTS.contains(&b))
        {
            k = Class::Water;
        }
        if self.ice
            && k == Class::Awkward
            && state
                .and_then(data::block_of_state)
                .is_some_and(|b| ICE.contains(&b))
        {
            k = Class::Solid;
        }
        self.held.insert(c, k);
        k
    }

    /// Lava in any of the four horizontal neighbours or under (clojurecraft's `lava-near?`).
    fn lava_near(&mut self, (x, y, z): Cell) -> bool {
        [(1, 0, 0), (-1, 0, 0), (0, 0, 1), (0, 0, -1), (0, -1, 0)]
            .iter()
            .any(|(dx, dy, dz)| self.at((x + dx, y + dy, z + dz)) == Class::Lava)
    }

    pub fn floor(&mut self, c: Cell) -> bool {
        self.at(c) == Class::Solid
    }

    pub fn clear(&mut self, c: Cell) -> bool {
        if let Some(v) = self.clear.get(&c) {
            return *v;
        }
        let v = self.at(c) == Class::Clear && !self.lava_near(c);
        self.clear.insert(c, v);
        v
    }

    pub fn standable(&mut self, (x, y, z): Cell) -> bool {
        self.floor((x, y - 1, z)) && self.clear((x, y, z)) && self.clear((x, y + 1, z))
    }
}

/// The farthest under a climbable column's foot a body that lets go may land (`climb_lands`):
/// `sprint::safe_drop`'s 3, a fall that hurts nothing (`ceil(fallDistance - 3)`).
pub const HANG_DROP: i32 = 3;
/// A climbable column read down this far at most (`climb_lands`).
pub const CLIMB_COLUMN: i32 = 64;

/// Blocks a bridge is laid with, the commonest first: full cubes that do not fall or burn, what a
/// digging bot carries by the hundred.
pub const BRIDGE_BLOCKS: &[data::ItemKind] = &[
    data::ItemKind::Cobblestone,
    data::ItemKind::CobbledDeepslate,
    data::ItemKind::Netherrack,
    data::ItemKind::Granite,
    data::ItemKind::Diorite,
    data::ItemKind::Andesite,
    data::ItemKind::Tuff,
    data::ItemKind::Dirt,
    // The basalt deltas' own walls (issue 19d, race 45698618366: the way home restocks there):
    // full blocks a pickaxe drops as themselves.
    data::ItemKind::Basalt,
    data::ItemKind::Blackstone,
];
/// May a bridge block be laid in air with `under` the cells beneath it, nearest first:
/// with `max` over 0 only when one of the first `max` is not clear (ground, a fluid, a cell
/// not loaded). `max` 0: always.
pub fn air_floor(max: i32, under: impl Iterator<Item = Class>) -> bool {
    let Ok(n) = usize::try_from(max) else {
        return true;
    };
    n == 0 || under.take(n).any(|c| c != Class::Clear)
}

/// Blocks held before a search may bridge: fewer is not a crossing.
pub const BRIDGE_RESERVE: i64 = 16;
/// Added to a walk's cost for a cell bridged: a route takes ground up to four times as long
/// before it lays a block (and a block laid is a block spent).
pub const BRIDGE_COST: f64 = 3.0;

/// Mobs a far route keeps clear of: they attack on sight a bot with no gold on, and two piglins
/// took a bot in iron from 20 health to 0 in 100 ticks (race 45337580375 lane 1,
/// docs/problems/nether-walk.md).
pub const SHUN_KINDS: &[data::EntityKind] = &[
    data::EntityKind::Piglin,
    data::EntityKind::PiglinBrute,
    data::EntityKind::Hoglin,
    // Issue 18c: the travel at no-heal health (docs/problems/pearls-travel.md): a wither
    // skeleton's blow withers as well (race 45481633896 lane 0 died to them, 18.3 to 0).
    data::EntityKind::WitherSkeleton,
];
/// A far route enters no cell within this of one: a piglin sees a player at 16, and the travel
/// at no-heal health keeps 8 more (issue 18c; it was 20 through issue 17).
pub const SHUN_RADIUS: f64 = 24.0;
/// Magma cubes (basalt deltas) are shunned nearer: they hop, but follow from 16 only once they
/// see the bot, and a route round each at 24 would close the deltas (issue 18c's basalt rule).
pub const SHUN_MAGMA: f64 = 8.0;
/// Skeletons are shunned at their bow's reach: they shoot from 15 (`RangedBowAttackGoal`'s
/// 15-block attack radius); a soul sand valley spawns them in fives, and three arrows took two
/// frontier bots from 12.5 to under 6 at no-heal health (race 45535712274 lanes 1 and 3).
pub const SHUN_SKELETON: f64 = 16.0;

/// Creepers are shunned at their fuse's reach and a margin (#175): one primes within 3 and its
/// blast took a bot from 20 health to 0 (race 48629902966 lane 2, four creepers on the way).
pub const SHUN_CREEPER: f64 = 8.0;

/// How near a far route comes to a mob of `kind`: `SHUN_RADIUS` for `SHUN_KINDS`, `SHUN_MAGMA`
/// for a magma cube, `SHUN_SKELETON` for a skeleton, `None` for the rest.
pub fn shun_radius(kind: data::EntityKind) -> Option<f64> {
    if SHUN_KINDS.contains(&kind) {
        Some(SHUN_RADIUS)
    } else if kind == data::EntityKind::MagmaCube {
        Some(SHUN_MAGMA)
    } else if kind == data::EntityKind::Skeleton {
        Some(SHUN_SKELETON)
    } else if kind == data::EntityKind::Creeper {
        Some(SHUN_CREEPER)
    } else {
        None
    }
}
/// Cells this near the search's start are free of the rule.
pub const SHUN_FREE: f64 = 6.0;

/// The bridge blocks held, every kind together.
pub fn bridge_blocks(w: &World) -> i64 {
    w.inventory
        .slots
        .values()
        .chain(w.inventory.carried.iter())
        .filter(|(k, _)| BRIDGE_BLOCKS.contains(k))
        .map(|(_, n)| i64::from(*n))
        .sum()
}

/// The next bridge block to hold: the one in hand, else the one on the cursor, else the kind
/// with the most held.
pub fn bridge_item(w: &World) -> Option<data::ItemKind> {
    // The bridge block in hand first, then one on the cursor: with the kind with the most held
    // chosen afresh each look, a stack lifted onto the cursor for the swap stopped counting, the
    // other kind became the most held and was put back in hand, and the swap undid itself for
    // 3,500 ticks 35 blocks from the warped forest (race 45531577912 lane 1, issue 18c).
    let held = crate::hold::held_item(w).filter(|k| BRIDGE_BLOCKS.contains(k));
    let carried = w
        .inventory
        .carried
        .map(|(k, _)| k)
        .filter(|k| BRIDGE_BLOCKS.contains(k));
    if let Some(k) = held.or(carried) {
        return Some(k);
    }
    BRIDGE_BLOCKS
        .iter()
        .copied()
        .map(|k| {
            let n: i64 = w
                .inventory
                .slots
                .values()
                .filter(|(i, _)| *i == k)
                .map(|(_, n)| i64::from(*n))
                .sum();
            (n, k)
        })
        .filter(|(n, _)| *n > 0)
        .max_by_key(|(n, _)| *n)
        .map(|(_, k)| k)
}

/// May a route bridge in this world: in the Nether (its seas are lava and its ground is in
/// pieces; the overworld's walks are left as they were), with blocks to spare.
fn bridges(w: &World) -> bool {
    in_the_nether(w) && bridge_blocks(w) >= BRIDGE_RESERVE
}

fn in_the_nether(w: &World) -> bool {
    w.dimension
        .as_ref()
        .is_some_and(|d| d.name == "minecraft:the_nether")
}

/// Do the feet stand on a sheet of ice (clojurecraft's `on-ice?`).
fn on_ice(w: &World) -> bool {
    let Some([x, y, z]) = w.player.pos else {
        return false;
    };
    let (cx, cy, cz) = (x.floor() as i32, (y + 0.5).floor() as i32, z.floor() as i32);
    let ice_at = |c: Cell| {
        w.block_at(BlockPos::new(c.0, c.1, c.2))
            .is_some_and(|b| ICE.contains(&b))
    };
    if [1, 2].iter().any(|d| ice_at((cx, cy - d, cz))) {
        return true;
    }
    let solid_under = w
        .block_at(BlockPos::new(cx, cy - 1, cz))
        .and_then(collision)
        .is_some_and(|c| c == Collision::Full);
    !solid_under
        && [(1, 0), (-1, 0), (0, 1), (0, -1)]
            .iter()
            .any(|(dx, dz)| ice_at((cx + dx, cy - 1, cz + dz)))
}

/// What a move needs of a cell relative to the node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Need {
    Floor,
    Clear,
    NotFloor,
    /// Air or lava a held block can be laid in (never where bridging is off).
    Layable,
    /// Clear with no lava beside, whatever is under: over a floor still to lay.
    ClearOver,
    /// The feet's cell of a move: clear, or (wading on) water with no lava near (issue 71).
    Feet,
    /// A water surface over deeper water, the head in air (`Cells::swimmable`).
    Swim,
}

/// A move along +x; `MOVES` turns it to every direction.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Move {
    pub id: MoveKind,
    pub to: Cell,
    pub cost: f64,
    fall: bool,
    needs: &'static [(Need, Cell)],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum MoveKind {
    Walk,
    JumpUp,
    Drop,
    Diagonal,
    /// One cell on the level onto a floor laid first: a held block placed against the side of
    /// the block under the feet (docs/problems/nether-walk.md).
    Bridge,
    /// One cell on the level across a water surface, swimming (issue 71).
    Swim,
    /// One cell up or down a ladder or vine (issue 72).
    Climb,
    /// One cell up a wall by a held ladder the walk lays in the cell first (72b), and in the
    /// cell climbed from when it has none.
    Ladder,
}

/// clojurecraft's `templates`, in its order.
const TEMPLATES: [Move; 6] = [
    Move {
        id: MoveKind::Walk,
        to: (1, 0, 0),
        cost: WALK_COST,
        fall: false,
        needs: &[
            (Need::Floor, (1, -1, 0)),
            (Need::Feet, (1, 0, 0)),
            (Need::Clear, (1, 1, 0)),
        ],
    },
    Move {
        id: MoveKind::JumpUp,
        to: (1, 1, 0),
        cost: JUMP_COST,
        fall: false,
        needs: &[
            (Need::Clear, (0, 2, 0)),
            (Need::Floor, (1, 0, 0)),
            (Need::Feet, (1, 1, 0)),
            (Need::Clear, (1, 2, 0)),
        ],
    },
    Move {
        id: MoveKind::Drop,
        to: (1, 0, 0),
        cost: WALK_COST,
        fall: true,
        needs: &[
            (Need::Clear, (1, 0, 0)),
            (Need::Clear, (1, 1, 0)),
            (Need::NotFloor, (1, -1, 0)),
        ],
    },
    Move {
        id: MoveKind::Diagonal,
        to: (1, 0, 1),
        cost: DIAGONAL_COST,
        fall: false,
        needs: &[
            (Need::Floor, (1, -1, 1)),
            (Need::Feet, (1, 0, 1)),
            (Need::Clear, (1, 1, 1)),
            (Need::Feet, (1, 0, 0)),
            (Need::Clear, (1, 1, 0)),
            (Need::Feet, (0, 0, 1)),
            (Need::Clear, (0, 1, 1)),
        ],
    },
    Move {
        id: MoveKind::Bridge,
        to: (1, 0, 0),
        cost: WALK_COST + BRIDGE_COST,
        fall: false,
        needs: &[
            (Need::Layable, (1, -1, 0)),
            (Need::ClearOver, (1, 0, 0)),
            (Need::Clear, (1, 1, 0)),
        ],
    },
    // Issue 71: across a water surface, the head in air (only with `Cells::wading`). Last, so
    // clojurecraft's templates keep their order.
    Move {
        id: MoveKind::Swim,
        to: (1, 0, 0),
        cost: WALK_COST,
        fall: false,
        needs: &[(Need::Swim, (1, 0, 0))],
    },
];

/// clojurecraft's `rotations`: identity, then quarter turns about y.
fn rotate(r: usize, (x, y, z): Cell) -> Cell {
    match r {
        0 => (x, y, z),
        1 => (-z, y, x),
        2 => (-x, y, -z),
        _ => (z, y, -x),
    }
}

/// One neighbour: the node a move reaches, its cost and the move.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step {
    pub node: Cell,
    pub cost: f64,
    pub kind: MoveKind,
}

/// Where a drop from `cell` comes to rest, at most `MAX_FALL` down, on a floor only.
fn landing(cells: &mut Cells<'_>, (x, y, z): Cell) -> Option<(Cell, i32)> {
    for fall in 1..=MAX_FALL {
        let feet = (x, y - fall, z);
        let below = (x, y - fall - 1, z);
        // Into water (issue 71, wading on): the water takes the fall. Onto a ladder or vine
        // (issue 72) only a step down, into a shaft's top from its rim: from higher, a body held
        // by no key slides on (race 46927370190: two jungle bots dropped five onto a vine over
        // bamboo, with no floor a route stands on, and stayed there).
        if cells.wadeable(feet) || cells.swimmable(feet) || (fall == 1 && cells.hangable(feet)) {
            return Some((feet, fall));
        }
        if !cells.clear(feet) {
            return None;
        }
        if cells.floor(below) {
            return Some((feet, fall));
        }
        if cells.at(below) != Class::Clear {
            return None;
        }
    }
    None
}

/// Every node reachable from `node` in one move, templates in order, each in four rotations
/// (clojurecraft's `moves` is `(for [m templates rot rotations] ...)`).
pub fn neighbors(cells: &mut Cells<'_>, (x, y, z): Cell) -> Vec<Step> {
    let mut out = Vec::new();
    // Issue 72: up and down a ladder or vine, the walker's cells only (`Cells::climbable`).
    if cells.climbable((x, y, z)) && cells.hangable((x, y + 1, z)) {
        out.push(Step {
            node: (x, y + 1, z),
            cost: CLIMB_COST,
            kind: MoveKind::Climb,
        });
    }
    if cells.hangable((x, y - 1, z)) {
        out.push(Step {
            node: (x, y - 1, z),
            cost: CLIMB_DOWN_COST,
            kind: MoveKind::Climb,
        });
    }
    // 72b: up a wall on a held ladder laid first, from a cell a ladder holds or may be laid in
    // (the first rung is laid where the feet stand). Not where a climb already goes.
    if cells.lays_ladders()
        && !cells.climbable((x, y + 1, z))
        && cells.ladderable((x, y + 1, z))
        && (cells.climbable((x, y, z)) || cells.ladderable((x, y, z)))
    {
        out.push(Step {
            node: (x, y + 1, z),
            cost: LADDER_COST,
            kind: MoveKind::Ladder,
        });
    }
    for m in &TEMPLATES {
        for r in 0..4 {
            let ok = m.needs.iter().all(|(need, off)| {
                let (dx, dy, dz) = rotate(r, *off);
                let c = (x + dx, y + dy, z + dz);
                match need {
                    Need::Floor => cells.floor(c),
                    Need::Clear => cells.clear(c),
                    Need::NotFloor => !cells.floor(c),
                    Need::Layable => cells.layable(c),
                    Need::ClearOver => cells.clear_over(c),
                    Need::Feet => cells.clear(c) || cells.wet(c),
                    Need::Swim => cells.swimmable(c),
                }
            });
            if !ok {
                continue;
            }
            let (dx, dy, dz) = rotate(r, m.to);
            let there = (x + dx, y + dy, z + dz);
            if m.fall {
                if let Some((node, fall)) = landing(cells, there) {
                    out.push(Step {
                        node,
                        cost: (m.cost + FALL_COST_PER_BLOCK * f64::from(fall)) * cells.pace(node),
                        kind: m.id,
                    });
                }
            } else {
                out.push(Step {
                    node: there,
                    cost: m.cost * cells.pace(there),
                    kind: m.id,
                });
            }
        }
    }
    out
}

/// Where a route should end (clojurecraft's goal kinds).
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Goal {
    /// Within `range` of `pos`, octile on the plane plus height.
    Near { pos: Cell, range: f64 },
    /// At exactly `pos`.
    Block { pos: Cell },
    /// Above or below `pos` on the plane.
    Xz { pos: Cell },
    /// Farther than `range` from `pos`, height counted.
    Away { pos: Cell, range: f64 },
    /// Farther than `range` from `pos` on the plane alone.
    Afar { pos: Cell, range: f64 },
    /// Where a block dug at `pos` drops within the pickup box (clojurecraft's `:pickup`):
    /// within `range` of it on the plane, with `pos` at the feet's height or up to `rise` above.
    Pickup { pos: Cell, range: f64, rise: i32 },
    /// `gain` or more along the compass heading `dir` from `from` (the feet's projection on the
    /// axis), no more than `gain` aside: a heading's leg (docs/problems/heading.md), which ends
    /// wherever the ground lets it, not at one cell that may be rock.
    Ahead {
        from: Cell,
        dir: (i32, i32),
        gain: i32,
    },
    /// Within `range` of `pos` on the plane, at any height (issue 18c: a travel leg toward a
    /// far point ends where the ground there is, not at the height it began; race 45535712274
    /// lane 0's legs at y 86 in the basalt deltas had no walk and tunnelled 84 pickaxe uses).
    Plane { pos: Cell, range: f64 },
    /// Within `range` of `pos` as `Near`, with `pos` at most `rise` over the feet
    /// (`reach_rise`): a walk to within reach of a block, whose arrival asks the same
    /// (`walk::Arrive::Reach`), so its route never ends where it cannot arrive (issue 56: a
    /// route under a log 3 up ended at a cell the arrival refused, and the walk turned on the
    /// spot until NoProgress).
    Reach { pos: Cell, range: f64, rise: i32 },
    // >>> strafe (70): wall L3 (docs/problems/sprint.md).
    /// `Away`, ending only where the ground runs on: from the goal cell, `run` more steps each
    /// farther from `pos` (`open_run`). A route away from a foe never ends in a pocket with the
    /// foe behind (race 46157448809 rs-l00-b12 stood boxed 2,300 ticks with a creeper at 5).
    AwayOpen { pos: Cell, range: f64, run: u32 },
    // <<< strafe (70)
}

/// Is a block at height `pos_y` within `rise` over feet at `feet_y`? The one rule a reach walk's
/// route goal (`Goal::Reach`) and its arrival (`walk::Arrive::Reach`) both read.
pub fn reach_rise(feet_y: i32, pos_y: i32, rise: i32) -> bool {
    pos_y - feet_y <= rise
}

/// A cell's projection on a compass heading from `from`, and how far aside of the axis it is.
pub fn along(from: Cell, (dx, dz): (i32, i32), c: Cell) -> (i32, i32) {
    let (x, z) = (c.0 - from.0, c.2 - from.2);
    (x * dx + z * dz, (x * dz - z * dx).abs())
}

/// Octile distance on the plane: diagonals at their real cost.
pub fn octile((ax, _, az): Cell, (bx, _, bz): Cell) -> f64 {
    let dx = f64::from((ax - bx).abs());
    let dz = f64::from((az - bz).abs());
    DIAGONAL_COST * dx.min(dz) + (dx.max(dz) - dx.min(dz))
}

/// Octile plus the height difference.
pub fn flat_distance(a: Cell, b: Cell) -> f64 {
    octile(a, b) + f64::from((a.1 - b.1).abs())
}

impl Goal {
    pub fn done(&self, node: Cell) -> bool {
        match *self {
            Goal::Near { pos, range } => flat_distance(node, pos) <= range,
            Goal::Block { pos } => node == pos,
            Goal::Xz { pos } => node.0 == pos.0 && node.2 == pos.2,
            Goal::Away { pos, range } => flat_distance(node, pos) > range,
            // The run past the cell is asked by the search, which holds the cells (`open_run`).
            Goal::AwayOpen { pos, range, .. } => flat_distance(node, pos) > range, // strafe (70)
            Goal::Afar { pos, range } => octile(node, pos) > range,
            Goal::Plane { pos, range } => octile(node, pos) <= range,
            Goal::Reach { pos, range, rise } => {
                flat_distance(node, pos) <= range && reach_rise(node.1, pos.1, rise)
            }
            Goal::Pickup { pos, range, rise } => {
                octile(node, pos) <= range && node.1 <= pos.1 && pos.1 <= node.1 + rise
            }
            Goal::Ahead { from, dir, gain } => {
                let (on, aside) = along(from, dir, node);
                on >= gain && aside <= gain
            }
        }
    }

    pub fn heuristic(&self, node: Cell) -> f64 {
        match *self {
            Goal::Near { pos, range } => (flat_distance(node, pos) - range).max(0.0),
            Goal::Block { pos } => flat_distance(node, pos),
            Goal::Xz { pos } => octile(node, pos),
            Goal::Away { pos, range } => (range - flat_distance(node, pos)).max(0.0),
            Goal::AwayOpen { pos, range, .. } => (range - flat_distance(node, pos)).max(0.0), // strafe (70)
            Goal::Afar { pos, range } => (range - octile(node, pos)).max(0.0),
            Goal::Plane { pos, range } => (octile(node, pos) - range).max(0.0),
            Goal::Reach { pos, range, rise } => {
                (flat_distance(node, pos) - range).max(0.0)
                    + f64::from((pos.1 - node.1 - rise).max(0))
            }
            Goal::Pickup { pos, range, rise } => {
                let up = if pos.1 < node.1 {
                    node.1 - pos.1
                } else if pos.1 > node.1 + rise {
                    pos.1 - node.1 - rise
                } else {
                    0
                };
                (octile(node, pos) - range).max(0.0) + f64::from(up)
            }
            Goal::Ahead { from, dir, gain } => {
                let (on, aside) = along(from, dir, node);
                f64::from((gain - on).max(0) + (aside - gain).max(0))
            }
        }
    }
}

/// How a search ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Status {
    Found,
    /// The budget ran out: the route goes to the node that came nearest.
    Partial,
    /// The frontier ran out.
    None,
}

/// A route: the waypoints after the start, its cost, how it ended and what it spent.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Route {
    pub waypoints: Vec<Cell>,
    pub cost: f64,
    pub status: Status,
    pub from: Option<Cell>,
    pub expanded: u32,
    /// The move that reaches each waypoint, one a waypoint.
    #[serde(default)]
    pub kinds: Vec<MoveKind>,
    /// Climbable cells the search refused as nodes for the drop under them (`Cells::climb_lands`).
    #[serde(default)]
    pub hang_refused: usize,
}

/// An f64 that orders totally, for the open set.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Ord64(f64);

impl Eq for Ord64 {}

impl PartialOrd for Ord64 {
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}

impl Ord for Ord64 {
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        self.0.total_cmp(&o.0)
    }
}

/// A* from `start` toward `goal`, spending at most `max_nodes` expansions (clojurecraft's
/// `search`). The open set is ordered by (f, g, node), so ties break on the node itself.
pub fn search(cells: &mut Cells<'_>, start: Cell, goal: &Goal, max_nodes: u32) -> Route {
    search_weighted(cells, start, goal, max_nodes, 1.0)
}

/// `search` with the heuristic weighed: f = g + `weight` × h. At 1 it is A* and the route is the
/// cheapest; over 1 the search leans toward the goal and reaches far ones in a fraction of the
/// expansions, its route at most `weight` times the cheapest (docs/problems/nether-walk.md: a
/// fortress 110 blocks off is past 6,000 plain expansions).
pub fn search_weighted(
    cells: &mut Cells<'_>,
    start: Cell,
    goal: &Goal,
    max_nodes: u32,
    weight: f64,
) -> Route {
    let h0 = goal.heuristic(start);
    let mut open: BTreeSet<(Ord64, Ord64, Cell)> = BTreeSet::new();
    open.insert((Ord64(weight * h0), Ord64(0.0), start));
    let mut g: BTreeMap<Cell, f64> = BTreeMap::new();
    g.insert(start, 0.0);
    let mut parents: BTreeMap<Cell, (Cell, MoveKind)> = BTreeMap::new();
    let mut closed: BTreeSet<Cell> = BTreeSet::new();
    let (mut best, mut best_h) = (start, h0);
    let mut expanded = 0u32;
    let done = |status,
                parents: &BTreeMap<Cell, (Cell, MoveKind)>,
                node: Cell,
                g: &BTreeMap<Cell, f64>,
                expanded| {
        let mut back = Vec::new();
        let mut at = node;
        while let Some((p, kind)) = parents.get(&at) {
            back.push((at, *kind));
            at = *p;
        }
        back.reverse();
        Route {
            waypoints: back.iter().map(|(c, _)| *c).collect(),
            cost: g.get(&node).copied().unwrap_or(0.0),
            status,
            from: Some(start),
            expanded,
            kinds: back.iter().map(|(_, k)| *k).collect(),
            hang_refused: 0,
        }
    };
    loop {
        let Some(entry) = open.pop_first() else {
            return done(Status::None, &parents, best, &g, expanded);
        };
        if expanded >= max_nodes {
            return done(Status::Partial, &parents, best, &g, expanded);
        }
        let (_, Ord64(gn), node) = entry;
        if closed.contains(&node) {
            continue;
        }
        // >>> strafe (70): an `AwayOpen` goal cell must have its run past it.
        let runs_on = match *goal {
            Goal::AwayOpen { pos, run, .. } => open_run(cells, node, pos, run, start),
            _ => true,
        };
        // <<< strafe (70)
        if goal.done(node) && runs_on {
            return done(Status::Found, &parents, node, &g, expanded);
        }
        closed.insert(node);
        let hn = goal.heuristic(node);
        // Issue 72: a route that falls short never stops hung on a ladder or vine, so its best
        // node is one with a floor (race 46933812470: a jungle bot in the canopy cut every
        // partial route back off its vines to its own cell and stood 23,000 ticks).
        // 72b: nor on a rung a ladder move lays (no floor there either).
        let laid = parents
            .get(&node)
            .is_some_and(|(_, k)| *k == MoveKind::Ladder);
        if hn < best_h && ((!cells.hangable(node) && !laid) || cells.standable(node)) {
            best = node;
            best_h = hn;
        }
        for s in neighbors(cells, node) {
            if cells.shunned(s.node, start) || cells.blocked(s.node) {
                continue;
            }
            let g2 = gn + s.cost;
            if !closed.contains(&s.node) && g2 < g.get(&s.node).copied().unwrap_or(f64::MAX) {
                open.insert((
                    Ord64(g2 + weight * goal.heuristic(s.node)),
                    Ord64(g2),
                    s.node,
                ));
                g.insert(s.node, g2);
                parents.insert(s.node, (node, s.kind));
            }
        }
        expanded += 1;
    }
}

// >>> strafe (70): wall L3.
/// Whether the ground runs on from `node`: `run` steps, each to a neighbour farther from `pos`
/// than the last (the farthest one taken), none shunned or blocked.
pub fn open_run(cells: &mut Cells<'_>, node: Cell, pos: Cell, run: u32, start: Cell) -> bool {
    let mut at = node;
    for _ in 0..run {
        let here = flat_distance(at, pos);
        let next = neighbors(cells, at)
            .into_iter()
            .map(|s| s.node)
            .filter(|n| !cells.shunned(*n, start) && !cells.blocked(*n))
            .map(|n| (flat_distance(n, pos), n))
            .filter(|(d, _)| *d > here)
            .max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)));
        match next {
            Some((_, n)) => at = n,
            None => return false,
        }
    }
    true
}
// <<< strafe (70)

/// The node a player at feet position `pos` stands in: each coordinate floored.
pub fn feet_cell([x, y, z]: [f64; 3]) -> Cell {
    (x.floor() as i32, y.floor() as i32, z.floor() as i32)
}

/// The node a body stands in for a route: its feet's cell, or the cell over it when the feet
/// rest in soul sand's own cell (a box 0.875 high: feet at y + 0.875 floor to the soul sand, and
/// the node a route gives them is the cell over it). `feet_cell` itself is not changed: every
/// other task reads it as it always has (docs/problems/nether-walk.md, fix 5).
pub fn stand_cell(w: &World, pos: [f64; 3]) -> Cell {
    // Feet at a soul sand top (y + 0.875) stand in the cell over it whatever is in the centre's
    // column: a body over the edge of a dug cell rests on the soul sand beside (Q10's race
    // 45777976793: feet 69.875 at (22, 69, 57), the cell under the centre dug, the dig-in aimed
    // at (22, 68, 57), already air, "Gone" 336 times).
    let c = feet_cell(pos);
    if (pos[1] - pos[1].floor() - SOUL_SAND_TOP).abs() < 0.01 {
        return (c.0, c.1 + 1, c.2);
    }
    over_soul_sand(w, c)
}

/// Soul sand's top over its cell's floor line (`walk::SOUL_SAND_TOP`).
const SOUL_SAND_TOP: f64 = 0.875;

/// `c`, or the cell over it when `c` is soul sand.
fn over_soul_sand(w: &World, c: Cell) -> Cell {
    if w.block_at(BlockPos::new(c.0, c.1, c.2)) == Some(BlockKind::SoulSand) {
        (c.0, c.1 + 1, c.2)
    } else {
        c
    }
}

/// The cells at the feet's height whose columns the body's box overlaps, the one under most of
/// it first (clojurecraft's `rests`): a box over a ledge's edge rests on the block beside.
fn rests(pos: [f64; 3]) -> Vec<Cell> {
    let [px, py, pz] = pos;
    let y = py.floor() as i32;
    let lo = |v: f64| (v - physics::HALF_WIDTH).floor() as i32;
    let hi = |v: f64| (v + physics::HALF_WIDTH).floor() as i32;
    let mut xs = vec![lo(px), hi(px)];
    xs.dedup();
    let mut zs = vec![lo(pz), hi(pz)];
    zs.dedup();
    let away = |(x, _, z): &Cell| {
        let (dx, dz) = (px - (f64::from(*x) + 0.5), pz - (f64::from(*z) + 0.5));
        (dx * dx + dz * dz).sqrt()
    };
    let mut out: Vec<Cell> = xs
        .iter()
        .flat_map(|x| zs.iter().map(move |z| (*x, y, *z)))
        .collect();
    out.sort_by(|a, b| away(a).total_cmp(&away(b)));
    out
}

/// Where a search from the feet begins (clojurecraft's `start-cell`).
fn start_cell(cells: &mut Cells<'_>, from: Cell, under_box: &[Cell]) -> Option<Cell> {
    // Issue 71: with wading on, a route starts in water too (`Cells::node`).
    if cells.node(from) {
        return Some(from);
    }
    let (x, y, z) = from;
    let near = [0, -1, 1].iter().flat_map(|dy| {
        [0, -1, 1]
            .iter()
            .flat_map(move |dx| [0, -1, 1].iter().map(move |dz| (x + dx, y + dy, z + dz)))
    });
    under_box
        .iter()
        .copied()
        .chain(near)
        .find(|c| cells.node(*c))
}

/// A route for the feet from `from` toward `goal` (clojurecraft's `plan`): pure and
/// deterministic. It may leave a supported, clear feet cell directly when that reaches the goal;
/// otherwise it starts from `start_cell`.
pub fn plan(world: &World, from: Cell, goal: &Goal, max_nodes: u32) -> Route {
    plan_weighted(world, from, goal, max_nodes, 1.0)
}

/// `plan` with the heuristic weighed (`search_weighted`).
pub fn plan_weighted(world: &World, from: Cell, goal: &Goal, max_nodes: u32, weight: f64) -> Route {
    plan_over(Cells::new(world), from, goal, max_nodes, weight)
}

/// A route to a goal far off (docs/problems/nether-walk.md): weighed, over `Cells::far`, so it
/// may bridge and keeps clear of the mobs that kill on sight. A plain `plan` does neither: an
/// explore's walk laid nine blocks out over a lava sea on its first try.
pub fn plan_far(world: &World, from: Cell, goal: &Goal, max_nodes: u32, weight: f64) -> Route {
    plan_over(Cells::far(world), from, goal, max_nodes, weight)
}

/// A route over cells made by the caller (`Cells::far_keeping`, `Cells::blocking`): as
/// `plan`, weighed.
pub fn plan_over(
    mut cells: Cells<'_>,
    from: Cell,
    goal: &Goal,
    max_nodes: u32,
    weight: f64,
) -> Route {
    let world = cells.world;
    // Feet resting in soul sand's own cell search from the cell over it.
    let asked = from;
    let from = over_soul_sand(world, from);
    let under_box = world
        .player
        .pos
        .filter(|p| feet_cell(*p) == asked)
        .map(rests)
        .unwrap_or_default();
    let (x, y, z) = from;
    let start = start_cell(&mut cells, from, &under_box);
    let supported = world
        .block_at(BlockPos::new(x, y - 1, z))
        .and_then(collision)
        .is_some_and(|c| c == Collision::Full);
    if start != Some(from) && supported && cells.clear(from) && cells.clear((x, y + 1, z)) {
        let mut departure = search_weighted(&mut cells, from, goal, max_nodes, weight);
        if departure.status == Status::Found {
            departure.hang_refused = cells.hang_refused.len();
            return departure;
        }
    }
    let mut r = match start {
        Some(s) => search_weighted(&mut cells, s, goal, max_nodes, weight),
        None => Route {
            waypoints: Vec::new(),
            cost: 0.0,
            status: Status::None,
            from: None,
            expanded: 0,
            kinds: Vec::new(),
            hang_refused: 0,
        },
    };
    r.hang_refused = cells.hang_refused.len();
    r
}

#[cfg(test)]
mod pickup_tests {
    use super::*;

    #[test]
    fn pickup_is_beside_with_the_block_up_to_rise_above() {
        let g = Goal::Pickup {
            pos: (0, 70, 0),
            range: DIAGONAL_COST,
            rise: 2,
        };
        assert!(g.done((1, 70, 0)));
        assert!(g.done((1, 68, 1)));
        assert!(!g.done((1, 67, 1)), "the block too high");
        assert!(!g.done((1, 71, 0)), "the block below the feet");
        assert!(!g.done((2, 70, 0)), "too far");
        assert_eq!(g.heuristic((1, 70, 0)), 0.0);
        assert!(g.heuristic((5, 70, 0)) > 0.0);
    }
}

#[cfg(test)]
mod bridge_item_tests {
    use super::*;
    use data::ItemKind;

    /// Race 45531577912 lane 1: cobblestone in hand, netherrack the most held. Lifting the
    /// netherrack onto the cursor must not make cobblestone the choice again (the swap undid
    /// itself for 3,500 ticks): the block in hand is kept, and a lifted stack still counts.
    #[test]
    fn the_bridge_block_choice_holds_through_a_swap() {
        let mut w = World::new();
        w.held = 0;
        w.inventory.slots.insert(36, (ItemKind::Cobblestone, 40));
        w.inventory.slots.insert(10, (ItemKind::Netherrack, 64));
        w.inventory.slots.insert(11, (ItemKind::Netherrack, 64));
        assert_eq!(bridge_item(&w), Some(ItemKind::Cobblestone), "in hand");
        assert_eq!(bridge_blocks(&w), 168);
        w.inventory.slots.remove(&36);
        assert_eq!(bridge_item(&w), Some(ItemKind::Netherrack), "the most held");
        let lifted = w.inventory.slots.remove(&10);
        w.inventory.carried = lifted;
        w.inventory.slots.insert(36, (ItemKind::Cobblestone, 100));
        w.held = 1;
        assert_eq!(bridge_item(&w), Some(ItemKind::Netherrack), "on the cursor");
        assert_eq!(bridge_blocks(&w), 228, "the cursor's stack counts");
    }
}

// >>> strafe (70): wall L3.
#[cfg(test)]
mod away_open_tests {
    use super::*;

    fn put(w: &mut World, (x, y, z): Cell, b: BlockKind) {
        let pos = BlockPos::new(x, y, z);
        let state = b.info().map_or(0, |i| i.default_state);
        w.overlay.entry(pos.chunk()).or_default().insert(pos, state);
    }

    /// Stone from (-4, 63, -4) to (16, 67, 16), carved at the feet's height (64, two high): a
    /// tunnel east from (1, 64, 0) that ends at x 7 (a pocket), and one north from (3, 64, 0)
    /// to z 14. The foe is at the origin.
    fn tunnels() -> World {
        let mut w = World::new();
        for x in -4..=16 {
            for y in 63..=67 {
                for z in -4..=16 {
                    put(&mut w, (x, y, z), BlockKind::Stone);
                }
            }
        }
        let mut air = |c: Cell| {
            put(&mut w, c, BlockKind::Air);
            put(&mut w, (c.0, c.1 + 1, c.2), BlockKind::Air);
        };
        for x in 0..=7 {
            air((x, 64, 0));
        }
        for z in 0..=14 {
            air((3, 64, z));
        }
        w
    }

    /// Race 46157448809 rs-l00-b12: boxed with a creeper behind. `Away` takes the nearest cell
    /// past its range, in the east pocket; `AwayOpen` (3 steps of run) ends up the north tunnel.
    #[test]
    fn an_open_away_route_never_ends_in_the_pocket() {
        let w = tunnels();
        let start = (3, 64, 0);
        let foe = (0, 64, 0);
        let away = search(
            &mut Cells::new(&w),
            start,
            &Goal::Away {
                pos: foe,
                range: 5.0,
            },
            4000,
        );
        assert_eq!(away.status, Status::Found);
        let end = away.waypoints.last().copied();
        assert_eq!(
            end.map(|c| c.2),
            Some(0),
            "the plain route ends east: {end:?}"
        );
        let mut cells = Cells::new(&w);
        assert!(end.is_some_and(|c| !open_run(&mut cells, c, foe, 3, start)));
        let open = search(
            &mut Cells::new(&w),
            start,
            &Goal::AwayOpen {
                pos: foe,
                range: 5.0,
                run: 3,
            },
            4000,
        );
        assert_eq!(open.status, Status::Found);
        let end = open.waypoints.last().copied();
        assert!(
            end.is_some_and(|c| c.0 == 3 && c.2 >= 4),
            "the open route goes north: {end:?}"
        );
    }
}
// <<< strafe (70)
