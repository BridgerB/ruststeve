//! The iron search (brain/ruststeve/design/iron-search.md, docs/problems/iron-search.md): what an
//! iron row does with no exposed iron in reach of `exposed_near`, the way a speedrunner finds iron
//! without X-ray, as an ordered set of modes, each with a progress invariant and a ledger note.
//!
//! The old tunnel was the same tunnel every time: `Stairs::level` on the held heading, which a
//! tunnel that ends "done" never turns. At a face it could not cut it turned inside the task, back
//! into its own open tunnel, and walked it, each step counted as a stair: 2,727 of 3,711 "cut 6
//! stairs" tunnels of race 46130982111 ended in under 100 ticks with nothing dug. #78's relay on
//! main (46213513160, no search) spent 159,020 of typecraft's bot ticks after the stone pickaxe
//! in such tunnels, and no bot made the kit. In order, the search:
//!
//! 0. **Looks round** every `look_every` ticks: a fan of `look_rays` rays from the eye out to
//!    `look_reach` (`memory::sight::fan`, stopping where `memory::sight::passes` stops, the rule
//!    the world's own looks follow). Iron ore a ray stops on is iron seen (a cliff, a hillside, a
//!    ravine's wall); a cave cell a ray passes through, inside iron's band, is a cave seen (a cave
//!    mouth, a ravine's floor), from the surface and while descending.
//! 1. **Ore in sight** (`Mode::Ore`): iron the looks saw beyond `exposed_near`'s window is walked
//!    to, or dug toward with no route (`ore_cuts` tasks a block, then given up).
//! 2. **Caves in sight** (`Mode::Cave`): open cells in a cross with room over them and a floor
//!    under them (a one-wide tunnel never makes one), from the looks or `cave_near`'s rings, each
//!    admitted by `plan::seen::source` (a ray, the eye's flood or the trail): walked into, or dug
//!    toward with no route. Their walls are then read from inside by `exposed_near`.
//! 3. **A strip at the band** (`Mode::Strip`, at the row's depth only): feet under `rise_below`
//!    rise first (deepslate digs twice as slow); then a level tunnel only on a heading whose next
//!    `fresh_ahead` columns hold nothing seen open (the bot's own tunnel is walked, so it is never
//!    cut again), turned after `strip_len` blocks or `strip_stalls` tunnels no further along,
//!    left and right in turn, so strips step across new rock. With no fresh rock on any heading,
//!    stairs to another level, never the shuttle.
//! 4. **A progress invariant per mode** (`Run`): ticks (and, for the strip, blocks cut) since the
//!    mode last showed iron (an ore seen or a raw iron gained). Past its budget (`ore_budget`,
//!    `cave_budget`, `strip_budget` and `strip_ticks`) the mode is spent: ore in sight is given
//!    up, caves rest `cave_rest` ticks, a strip hands the place to the relocation.
//!
//! Strict no X-ray: every cell the search acts on was admitted by the one sight rule
//! (`memory::sight`, through a look's rays or `plan::seen::source`); air the bot has no sight of
//! counts as rock, and ore is mined only through `exposed_near`, which judges it again. Every
//! choice writes a ledger note beginning "iron search:".

use data::{BlockKind, ItemKind};
use memory::sight;
use world::{BlockPos, World};

use crate::path::{self, Cell, Goal};
use crate::stairs::{self, Stairs};
use crate::walk::{Arrive, Walk};
use crate::{Plan, Task};

/// `[iron]` in `config/goals.toml`, each number with its source there; the defaults are the
/// config's (a test holds them equal).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct IronRules {
    /// Feet under this height cut stairs up toward the band.
    pub rise_below: i32,
    /// Blocks a strip runs on one heading before it turns.
    pub strip_len: i32,
    /// Tunnels in a row no further along the strip before it turns.
    pub strip_stalls: u32,
    /// Columns ahead that must be rock for a heading to count as fresh.
    pub fresh_ahead: i32,
    /// A cave nearer than this on the plane is not sought (its walls are already in view).
    pub cave_from: i32,
    /// The farthest a cave is sought, on the plane.
    pub cave_reach: i32,
    /// Heights a cave is sought between (iron's middle band).
    pub cave_low: i32,
    pub cave_high: i32,
    /// A cave within this of one already taken is the same cave.
    pub cave_apart: i32,
    /// Ticks between two cave searches.
    pub cave_every: u64,
    /// Dig-toward tasks spent on one cave with no route before it is given up.
    pub cave_cuts: u32,
    /// Lines of sight traced to cave candidates in one search, nearest first.
    pub cave_rays: u32,
    /// Ticks between two looks round.
    pub look_every: u64,
    /// Rays in one look round.
    pub look_rays: u32,
    /// How far a look's rays go, in blocks.
    pub look_reach: f64,
    /// Iron seen by a look is sought within this on the plane.
    pub ore_reach: i32,
    /// Dig-toward tasks spent on one ore in sight with no route before it is given up.
    pub ore_cuts: u32,
    /// Ticks the ore-in-sight mode runs with no ore seen and no raw iron gained.
    pub ore_budget: u64,
    /// Ticks the cave mode runs with no ore seen and no raw iron gained.
    pub cave_budget: u64,
    /// Ticks the caves rest once their mode is spent.
    pub cave_rest: u64,
    /// Strip blocks cut with no ore seen and no raw iron gained before the place is spent.
    pub strip_budget: u32,
    /// Ticks the strip mode runs with no ore seen and no raw iron gained.
    pub strip_ticks: u64,
    /// No iron target, cave or tunnel within this of a sculk block seen (the deep dark).
    pub dark_margin: i32,
    /// A "no fresh rock" nearer than this (on the plane and in height) to an earlier one is the
    /// same place.
    pub boxed_near: i32,
    /// ... if the earlier one was at most this many ticks before.
    pub boxed_ticks: u64,
    /// The iron-kit aim holds this many logs before its first descent (the race aim's clean flow
    /// stocks its own), looking for them at most `stock_ticks`.
    pub stock_logs: i32,
    pub stock_ticks: u64,
    /// A mine row holds out of a shooter's sight while health is at or under this with a shooter
    /// near.
    pub hold_health: f32,
    /// ... until health is back over `hold_health`, or no shooter has been near for this many
    /// ticks.
    pub hold_clear: u64,
    /// On a tree's crown with no way down, the leaves under the feet are dug only when the fall
    /// after is at most this many open cells onto a floor seen.
    pub canopy_drop: i32,
    /// The fall under the feet too long: a crown cell over the tree's trunk within this many on
    /// the plane is walked to, and the trunk dug down log by log. A birch's crown reaches two
    /// out from its trunk (race 47710628785's rs-l00-b02 stood two from it, (-43, 79, -109) to
    /// (-44, -107)); one more for a wider crown.
    pub canopy_trunk_reach: i32,
    /// ... looked for this far over the feet's floor. That bot's trunk top was under leaves at
    /// y 80, two over its floor of leaves at 78; after the first leaf dug (`canopy_drop`'s
    /// branch) the floor is 77 and that leaf three over it (race 47728565842: four bots on that
    /// crown, the trunk out of a rise of 2, 0 walks to it). One more for a crown that domes.
    pub canopy_trunk_rise: i32,
}

impl Default for IronRules {
    fn default() -> Self {
        Self {
            rise_below: 8,
            strip_len: 24,
            strip_stalls: 2,
            fresh_ahead: 3,
            cave_from: 24,
            cave_reach: 48,
            cave_low: -24,
            cave_high: 56,
            cave_apart: 16,
            cave_every: 200,
            cave_cuts: 8,
            cave_rays: 64,
            look_every: 100,
            look_rays: 256,
            look_reach: 64.0,
            ore_reach: 64,
            ore_cuts: 8,
            ore_budget: 2400,
            cave_budget: 2400,
            cave_rest: 6000,
            strip_budget: 96,
            strip_ticks: 6000,
            dark_margin: 16,
            boxed_near: 6,
            boxed_ticks: 3000,
            stock_logs: 8,
            stock_ticks: 6000,
            hold_health: 13.0,
            hold_clear: 200,
            canopy_drop: 3,
            canopy_trunk_reach: 3,
            canopy_trunk_rise: 4,
        }
    }
}

/// The search's modes, in the order they are tried. Closed: matched with no wildcard arm.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Mode {
    /// Iron seen by a look, beyond `exposed_near`'s window.
    Ore,
    /// A cave or ravine seen.
    Cave,
    /// A strip in fresh rock at the band.
    Strip,
}

impl Mode {
    pub fn name(self) -> &'static str {
        match self {
            Mode::Ore => "ore in sight",
            Mode::Cave => "cave in sight",
            Mode::Strip => "strip",
        }
    }
}

/// A mode in hand and its progress: since when it runs, the tick and the raw iron of its last
/// progress (an ore seen or a raw iron gained), the strip blocks cut since then, and the ore it
/// has seen in all.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Run {
    pub mode: Mode,
    pub from: u64,
    pub quiet_from: u64,
    pub raw_at: i32,
    pub blocks: u32,
    pub ore: u32,
}

/// A strip in hand: its heading, where it began, the furthest along it the feet have been, the
/// tunnels in a row no further, and the raw iron held when it began.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Strip {
    pub dir: (i32, i32),
    pub from: Cell,
    pub best: i32,
    pub stalls: u32,
    pub raw_at: i32,
}

/// How often each path fired, for the case file and the tests.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct IronCounts {
    pub rises: u32,
    pub caves_walked: u32,
    pub caves_cut: u32,
    pub strips: u32,
    pub turned_open: u32,
    pub turned_empty: u32,
    pub turned_stalled: u32,
    pub no_fresh: u32,
    pub boxed_relocations: u32,
    pub looks: u32,
    pub ore_seen: u32,
    pub ore_looked: u32,
    pub caves_looked: u32,
    pub ore_walked: u32,
    pub ore_cut: u32,
    pub ore_given_up: u32,
    pub spent_ore: u32,
    pub spent_cave: u32,
    pub spent_strip: u32,
    /// Walks to looked ore refused: the route ran out of ground out of reach of it.
    pub ore_short: u32,
    /// Level tunnels of the other mine rows (coal, gravel) at their depth: on the held heading
    /// into fresh rock, turned to a fresh one, and none fresh (relocated).
    pub tunnel_fresh: u32,
    pub tunnel_turned: u32,
    pub tunnel_spent: u32,
    /// Leaves dug under the feet on a tree's crown with no way down.
    pub canopy_digs: u32,
    /// Falls hit on a log's climb or the dig after it: that log's area refused for good.
    #[serde(default)]
    pub climb_falls: u32,
    /// Walks over the crown to the cell over a trunk, the fall under the feet too long.
    #[serde(default)]
    pub canopy_trunks: u32,
}

/// The search's state, kept on the planner.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct IronSearch {
    pub strip: Option<Strip>,
    /// The next strip's turn is to the left (they alternate, so strips step across new ground).
    pub left: bool,
    /// Caves taken (walked to, reached or given up), oldest first, at most `CAVES_KEPT`.
    pub caves: Vec<Cell>,
    /// The cave being dug toward and the tasks spent on it.
    pub cave_aim: Option<(Cell, u32)>,
    /// The tick the next cave search may run.
    pub cave_next: u64,
    /// Where the last "no fresh rock" was: a second one there in a row hands the place to the
    /// relocation at once (race 46168732551: bots boxed by an aquifer at y 11 to 16 noted it every
    /// 20 ticks, their stairs failing `Boxed` on water, until twelve failures relocated them).
    pub boxed_at: Option<Cell>,
    /// The places of the recent "no fresh rock"s and their ticks, at most `BOXED_KEPT`: one near
    /// an earlier one, though strips were begun between, hands the place to the relocation (race
    /// 46231410438: bots went down their own staircase for fresh rock, began a strip, were walked
    /// back up by the mine, and found no fresh rock at the same cell again, 1,000 ticks a round).
    pub boxed: Vec<(Cell, u64)>,
    /// The iron-kit stock's start was noted.
    pub stock_said: bool,
    /// The shooters' hold in hand: since when.
    pub hold_from: Option<u64>,
    /// The last tick a shooter was near.
    pub shooter_at: Option<u64>,
    /// Holds begun, walks to cover in them, and tunnels dug in with no cover to walk to.
    pub holds: u32,
    pub holds_cover: u32,
    pub holds_dug: u32,
    /// fx-ready: holds not begun or ended because health cannot come back (food under
    /// `eat::HEALS_FROM`, nothing edible held), and whether this low spell has said so.
    #[serde(default)]
    pub holds_unhealed: u32,
    #[serde(default)]
    pub unhealed_said: bool,
    pub counts: IronCounts,
    /// fx-stall (#196): the last tick a walk to a log was on a route that climbs, and the
    /// latest fall hit already answered (`Plan::climb_fall`).
    pub climbed_at: Option<u64>,
    pub fall_seen: u64,
    /// The trunks (columns on the plane) a climb fell from: every log within `AREA_RADIUS` of one
    /// on the plane, at any height, is refused for the run. A sphere was not enough: race
    /// 47809865200's rs-l00-b01 fell at (25, 59, -40), then climbed the same jungle trunk to
    /// (25, 66..75, -40), over the sphere, and fell twice more to 3.2 health.
    pub fall_columns: Vec<(i32, i32)>,
    /// The mode in hand and its progress.
    pub run: Option<Run>,
    /// The tick the next look round may run.
    pub look_next: u64,
    /// Iron a look saw, not yet taken or given up, at most `ORE_KEPT`.
    pub ore: Vec<Cell>,
    /// The iron being dug toward and the tasks spent on it.
    pub ore_aim: Option<(Cell, u32)>,
    /// Iron given up, at most `ORE_KEPT`.
    pub ore_given: Vec<Cell>,
    /// Every iron cell seen (by a look or `exposed_near`), at most `KNOWN_KEPT`: each counted once.
    pub ore_known: Vec<Cell>,
    /// Cave cells a look saw, not yet taken, at most `CAVES_KEPT`.
    pub caves_seen: Vec<Cell>,
    /// Caves rest until this tick once their mode is spent.
    pub cave_rest_until: u64,
    /// Sculk seen (the deep dark: a look's rays stopped on it or passed a vein), no two within
    /// `SCULK_APART`, at most `SCULK_KEPT`.
    pub sculk: Vec<Cell>,
    /// Cells already noted as refused for the deep dark (ore, caves), each said once, at most
    /// `ORE_KEPT`.
    pub dark_said: Vec<Cell>,
    pub dark: DarkCounts,
}

/// The deep dark's counts: sculk seen (kept), and what its margin refused.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct DarkCounts {
    pub sculk: u32,
    pub ore: u32,
    pub caves: u32,
    pub headings: u32,
    pub relocations: u32,
}

/// What the deep dark's margin refused. Closed: matched with no wildcard arm.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dark {
    Ore,
    Cave,
}

impl Dark {
    pub fn name(self) -> &'static str {
        match self {
            Dark::Ore => "ore",
            Dark::Cave => "cave",
        }
    }
}

/// Cover cells a shot hold tries a route to before it digs in.
pub const HOLD_COVER_TRIES: usize = 4;

/// fx-stall (#196): how long after a log walk's climb a fall hit is still that climb's (a climb
/// walk ends, its dig from the vine runs 100 ticks; race 47695350599's rs-l03-b09 fell 40 and 20
/// ticks into the digs after its climbs, rs-l03-b10 100 ticks into its climb walk).
pub const CLIMB_FALL_TICKS: u64 = 400;
/// Cells of leaves under a crown's top looked through for the trunk's log: a crown is four or
/// five deep at most (vanilla's birch, oak and spruce foliage), so six bounds the look.
pub const CANOPY_DEPTH: i32 = 6;

/// Recent "no fresh rock" places kept: a place is judged on the last few.
pub const BOXED_KEPT: usize = 16;

/// Sculk kept no nearer each other than this: a deep dark's floor is sculk wall to wall, and the
/// margin (16) dwarfs it.
pub const SCULK_APART: i32 = 2;
/// Sculk cells kept: a deep dark seen whole at two apart.
pub const SCULK_KEPT: usize = 512;

/// Caves remembered as taken: a run reaches a few dozen at most.
pub const CAVES_KEPT: usize = 64;
/// Ore in sight remembered as targets, and as given up: a look sees a few veins at most.
pub const ORE_KEPT: usize = 64;
/// Iron cells remembered as seen, for counting each once: a geared run mines about 30.
pub const KNOWN_KEPT: usize = 512;

/// What the strip planner chose, with the ledger notes it owes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StripPlan {
    /// A level tunnel on this heading.
    Cut((i32, i32)),
    /// No heading has fresh rock ahead.
    NoFresh,
}

/// What one look round saw: iron ore its rays stopped on and cave cells they passed through.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Look {
    pub ore: Vec<Cell>,
    pub caves: Vec<Cell>,
    /// Sculk a ray stopped on, or a sculk vein it passed (a vein has no shape: sight passes it).
    pub sculk: Vec<Cell>,
}

/// The deep dark's blocks: sculk, its sensors (both), its shrieker, its catalyst and its vein. A
/// shrieker a player sets off calls the warden; a sensor hears steps and digs (vanilla's
/// vibrations).
pub fn is_sculk(k: BlockKind) -> bool {
    matches!(
        k,
        BlockKind::Sculk
            | BlockKind::SculkSensor
            | BlockKind::CalibratedSculkSensor
            | BlockKind::SculkShrieker
            | BlockKind::SculkCatalyst
            | BlockKind::SculkVein
    )
}

/// The first of `sculk` within `margin` of `c` (straight-line distance, as vibrations travel).
pub fn dark_near(sculk: &[Cell], c: Cell, margin: i32) -> Option<Cell> {
    sculk.iter().copied().find(|s| d2(*s, c) <= margin * margin)
}

/// The first sculk within the margin of the next `STAIR_DEPTH` cells of a level tunnel on `dir`
/// from `feet` (the cells a strip's next task would cut).
pub fn dark_ahead(sculk: &[Cell], feet: Cell, dir: (i32, i32), margin: i32) -> Option<Cell> {
    (1..=stairs::STAIR_DEPTH as i32).find_map(|k| {
        dark_near(
            sculk,
            (feet.0 + dir.0 * k, feet.1, feet.2 + dir.1 * k),
            margin,
        )
    })
}

/// The iron rows: their blocks name iron ore.
pub fn is_iron_row(blocks: &[BlockKind]) -> bool {
    blocks
        .iter()
        .any(|b| matches!(b, BlockKind::IronOre | BlockKind::DeepslateIronOre))
}

fn kind(w: &World, (x, y, z): Cell) -> Option<BlockKind> {
    w.block_at(BlockPos::new(x, y, z))
}

fn open(k: Option<BlockKind>) -> bool {
    matches!(
        k,
        Some(BlockKind::Air | BlockKind::CaveAir | BlockKind::VoidAir)
    )
}

fn full(k: Option<BlockKind>) -> bool {
    k.and_then(data::generated::shapes::collision) == Some(data::types::Collision::Full)
}

fn flat(a: Cell, b: Cell) -> i32 {
    (a.0 - b.0).abs().max((a.2 - b.2).abs())
}

fn d2(a: Cell, b: Cell) -> i32 {
    (a.0 - b.0).pow(2) + (a.1 - b.1).pow(2) + (a.2 - b.2).pow(2)
}

fn push_kept(v: &mut Vec<Cell>, c: Cell, kept: usize) {
    v.push(c);
    if v.len() > kept {
        v.remove(0);
    }
}

/// The eye over the feet of the body.
fn eye_of(w: &World) -> Option<[f64; 3]> {
    w.body
        .map(|b| [b.pos[0], b.pos[1] + physics::EYE_HEIGHT, b.pos[2]])
}

/// Feet under `rise_below`: cut stairs up toward the band first.
pub fn below_band(feet: Cell, rules: &IronRules) -> bool {
    feet.1 < rules.rise_below
}

/// With no fresh rock on any heading, the stairs go down (`true`) while the feet are more than a
/// staircase (six) over the rise line and the row's depth, else up: either way to another level's
/// rock.
pub fn no_fresh_down(feet: Cell, depth: Option<i32>, rules: &IronRules) -> bool {
    let floor = rules.rise_below + stairs::STAIR_DEPTH as i32;
    feet.1 > depth.map_or(floor, |d| d.min(floor))
}

/// A quarter turn to the right (east to south), as the stairs turn.
pub fn right((dx, dz): (i32, i32)) -> (i32, i32) {
    (-dz, dx)
}

/// A quarter turn to the left.
pub fn left((dx, dz): (i32, i32)) -> (i32, i32) {
    (dz, -dx)
}

/// A cell seen open: no full block, and the one sight rule admits it (`seen::source`: a ray, the
/// eye's flood or the trail). Air the bot has no sight of (a pocket sealed in the rock ahead)
/// counts as rock.
fn seen_open(w: &World, c: Cell) -> bool {
    !full(kind(w, c)) && crate::seen::source(w, c).is_some()
}

/// A heading is fresh from `feet` when none of the feet and head cells of its next `ahead`
/// columns is seen open (unseen air is rock, so it neither steers the strip toward it nor away
/// from it; the bot's own tunnel is on its trail, so it is never fresh) and its first level step
/// is not refused by the stairs' own rules.
pub fn fresh(w: &World, feet: Cell, dir: (i32, i32), ahead: i32) -> bool {
    let (x, y, z) = feet;
    let (dx, dz) = dir;
    let to = (x + dx, y, z + dz);
    let cells = [(x + dx, y + 1, z + dz), to];
    if stairs::refusal(w, &cells, (to.0, to.1 - 1, to.2)).is_some() {
        return false;
    }
    (1..=ahead).all(|k| {
        [0, 1].iter().all(|h| {
            let c = (x + dx * k, y + h, z + dz * k);
            w.columns
                .contains_key(&BlockPos::new(c.0, c.1, c.2).chunk())
                && !seen_open(w, c)
        })
    })
}

/// The bearing (degrees, the planner's `heading`) of a cardinal: south (0, 1) is 0, west 90,
/// north 180, east 270, as `Plan::mine` reads it back.
pub fn heading_of(dir: (i32, i32)) -> f64 {
    match dir {
        (-1, 0) => 90.0,
        (0, -1) => 180.0,
        (1, 0) => 270.0,
        _ => 0.0,
    }
}

/// The first fresh heading of `pref`, then a quarter to each side, then back.
pub fn fresh_heading(w: &World, feet: Cell, pref: (i32, i32), ahead: i32) -> Option<(i32, i32)> {
    [pref, right(pref), left(pref), right(right(pref))]
        .into_iter()
        .find(|d| fresh(w, feet, *d, ahead))
}

/// A cave cell: open with open over it, a full block under it, and open cells on all four sides
/// on the plane. A one-wide tunnel or staircase never has that cross; a cave, a ravine's floor
/// or a big room does.
pub fn cave_cell(w: &World, (x, y, z): Cell) -> bool {
    open(kind(w, (x, y, z)))
        && open(kind(w, (x, y + 1, z)))
        && full(kind(w, (x, y - 1, z)))
        && [(1, 0), (-1, 0), (0, 1), (0, -1)]
            .iter()
            .all(|(dx, dz)| open(kind(w, (x + dx, y, z + dz))))
}

/// Whether the cave cell is seen: the one sight rule admits it (`seen::source`: a ray from the
/// eye, the eye's flood through open cells, or the trail). A cave sealed behind rock is air in
/// the chunk data, never seen, and is not sought. `_eye` is kept for the callers; the rule finds
/// the eye itself.
pub fn cave_seen(w: &World, _eye: [f64; 3], c: Cell) -> bool {
    crate::seen::source(w, c).is_some()
}

/// The nearest cave cell seen, from `cave_from` to `cave_reach` blocks off on the plane
/// (Chebyshev, every second column), within `SEARCH_HEIGHT` of the feet and inside the band, and
/// not within `cave_apart` of a cave already taken. A candidate is acted on only once `cave_seen`
/// says the bot sees it; at most `cave_rays` candidates are judged a search, nearest first.
pub fn cave_near(
    w: &World,
    feet: Cell,
    eye: [f64; 3],
    rules: &IronRules,
    taken: &[Cell],
) -> Option<Cell> {
    let mut rays = rules.cave_rays;
    let (fx, fy, fz) = feet;
    let lo = (fy - crate::SEARCH_HEIGHT).max(rules.cave_low);
    let hi = (fy + crate::SEARCH_HEIGHT).min(rules.cave_high);
    if lo > hi {
        return None;
    }
    let near_taken = |c: Cell| near_any(taken, c, rules.cave_apart);
    // Ring by ring outward, so the first ring with a cave holds the nearest few.
    for r in (rules.cave_from..=rules.cave_reach).step_by(2) {
        let mut found: Vec<(i32, Cell)> = Vec::new();
        for dx in (-r..=r).step_by(2) {
            for dz in (-r..=r).step_by(2) {
                if dx.abs().max(dz.abs()) != r {
                    continue;
                }
                for y in lo..=hi {
                    let c = (fx + dx, y, fz + dz);
                    if cave_cell(w, c) && !near_taken(c) {
                        found.push((dx * dx + dz * dz + (y - fy).pow(2), c));
                    }
                }
            }
        }
        found.sort();
        for (_, c) in found {
            if rays == 0 {
                return None;
            }
            rays -= 1;
            if cave_seen(w, eye, c) {
                return Some(c);
            }
        }
    }
    None
}

/// Whether `c` is within `apart` (Chebyshev, in three dimensions) of any of `cells`.
fn near_any(cells: &[Cell], c: Cell, apart: i32) -> bool {
    cells.iter().any(|t| {
        (t.0 - c.0)
            .abs()
            .max((t.1 - c.1).abs())
            .max((t.2 - c.2).abs())
            <= apart
    })
}

/// One look round from `eye`: `look_rays` rays of the fan `memory::sight::fan` (turned by `turn`,
/// so looks in turn fill in between each other) out to `look_reach`, each stopping at the first
/// cell sight does not pass (`memory::sight::passes`, the world's own rule) or at the edge of the
/// loaded world. A ray that stops on a block of `kinds` saw that ore; the first cave cell a ray
/// passes through inside the band, at least `cave_from` off on the plane, is a cave seen. Nothing
/// behind the first block a ray meets is read: a pocket sealed in rock is never in a look.
pub fn look(w: &World, eye: [f64; 3], turn: u64, rules: &IronRules, kinds: &[BlockKind]) -> Look {
    let mut out = Look::default();
    let from = sight::cell_of(eye);
    let at = |c: Cell| w.state_at(BlockPos::new(c.0, c.1, c.2));
    for d in sight::fan(rules.look_rays as usize, turn) {
        let to = [
            eye[0] + d[0] * rules.look_reach,
            eye[1] + d[1] * rules.look_reach,
            eye[2] + d[2] * rules.look_reach,
        ];
        let max = usize::try_from(sight::taxicab(from, sight::cell_of(to)))
            .unwrap_or(0)
            .saturating_add(1);
        let mut cave = false;
        let sculk = |c: Cell, out: &mut Look| {
            if !out.sculk.contains(&c) {
                out.sculk.push(c);
            }
        };
        for c in sight::ray_cells(eye, to, max) {
            let s = at(c);
            if s.is_none() {
                break;
            }
            let k = kind(w, c);
            if !sight::passes(s) {
                if k.is_some_and(|k| kinds.contains(&k)) && !out.ore.contains(&c) {
                    out.ore.push(c);
                }
                if k.is_some_and(is_sculk) {
                    sculk(c, &mut out);
                }
                break;
            }
            if k.is_some_and(is_sculk) {
                sculk(c, &mut out);
            }
            if !cave
                && (rules.cave_low..=rules.cave_high).contains(&c.1)
                && flat(c, from) >= rules.cave_from
                && cave_cell(w, c)
            {
                cave = true;
                if !out.caves.contains(&c) {
                    out.caves.push(c);
                }
            }
        }
    }
    out
}

impl IronSearch {
    /// The strip's next tunnel from `feet`, with the notes to write. A strip the feet have left
    /// (more than a block off its line or its height) is ended; one that ran `strip_len` or made
    /// no progress for `strip_stalls` tunnels is ended and turned; a heading with open cells
    /// ahead is turned from. The blocks it gains count toward the strip mode's budget.
    pub fn next_strip(
        &mut self,
        w: &World,
        feet: Cell,
        pref: (i32, i32),
        raw: i32,
        rules: &IronRules,
    ) -> (StripPlan, Vec<(String, String)>) {
        let mut notes = Vec::new();
        let mut turn_to = None;
        if let Some(mut s) = self.strip.take() {
            let (ox, oz) = (feet.0 - s.from.0, feet.2 - s.from.2);
            let along = ox * s.dir.0 + oz * s.dir.1;
            let side = ox * s.dir.1 - oz * s.dir.0;
            let gave = raw - s.raw_at;
            if side.abs() > 1 || (feet.1 - s.from.1).abs() > 1 {
                notes.push((
                    format!("iron search: strip: left after {} blocks", s.best),
                    format!(
                        "the feet at {feet:?} are off its line from {:?}; it gave {gave} raw iron",
                        s.from
                    ),
                ));
            } else {
                if along > s.best {
                    let gained = u32::try_from(along - s.best).unwrap_or(0);
                    if let Some(r) = self.run.as_mut() {
                        r.blocks = r.blocks.saturating_add(gained);
                    }
                    s.best = along;
                    s.stalls = 0;
                } else {
                    s.stalls += 1;
                }
                let turn = if self.left { left(s.dir) } else { right(s.dir) };
                if s.best >= rules.strip_len {
                    self.counts.turned_empty += 1;
                    self.left = !self.left;
                    turn_to = Some(turn);
                    notes.push((
                        format!("iron search: strip: turned after {} blocks", s.best),
                        format!(
                            "no exposed iron in sight along it; it gave {gave} raw iron; turn to {turn:?}"
                        ),
                    ));
                } else if s.stalls >= rules.strip_stalls {
                    self.counts.turned_stalled += 1;
                    self.left = !self.left;
                    turn_to = Some(turn);
                    notes.push((
                        format!("iron search: strip: stalled at {} blocks", s.best),
                        format!(
                            "{} tunnels in a row no further along; it gave {gave} raw iron; turn to {turn:?}",
                            s.stalls
                        ),
                    ));
                } else if fresh(w, feet, s.dir, rules.fresh_ahead)
                    && dark_ahead(&self.sculk, feet, s.dir, rules.dark_margin).is_none()
                {
                    self.strip = Some(s);
                    return (StripPlan::Cut(s.dir), notes);
                } else {
                    self.counts.turned_open += 1;
                    turn_to = Some(s.dir);
                    notes.push((
                        format!(
                            "iron search: strip: turned from open cells at {} blocks",
                            s.best
                        ),
                        format!("no fresh rock on {:?} from {feet:?}", s.dir),
                    ));
                }
            }
        }
        let want = turn_to.unwrap_or(pref);
        let mut dark = None;
        let found = [want, right(want), left(want), right(right(want))]
            .into_iter()
            .filter(|d| fresh(w, feet, *d, rules.fresh_ahead))
            .find(
                |d| match dark_ahead(&self.sculk, feet, *d, rules.dark_margin) {
                    Some(sc) => {
                        dark.get_or_insert((*d, sc));
                        false
                    }
                    None => true,
                },
            );
        if let Some((d, sc)) = dark {
            self.dark.headings += 1;
            notes.push((
                format!("iron search: deep dark: heading {d:?} refused"),
                format!(
                    "a strip from {feet:?} would cut within {} of sculk seen at {sc:?}",
                    rules.dark_margin
                ),
            ));
        }
        let Some(dir) = found else {
            self.counts.no_fresh += 1;
            notes.push((
                "iron search: strip: no fresh rock on any heading".to_owned(),
                format!(
                    "every heading from {feet:?} is open, fluid or refused within {} blocks",
                    rules.fresh_ahead
                ),
            ));
            return (StripPlan::NoFresh, notes);
        };
        self.counts.strips += 1;
        self.strip = Some(Strip {
            dir,
            from: feet,
            best: 0,
            stalls: 0,
            raw_at: raw,
        });
        let (blocks, ore) = self.run.map_or((0, 0), |r| (r.blocks, r.ore));
        notes.push((
            format!("iron search: strip: begun on {dir:?} at {feet:?}"),
            format!(
                "no exposed iron in sight; fresh rock ahead ({} strips this run; {blocks} blocks \
                 since the last iron, {ore} ore seen in the mode)",
                self.counts.strips
            ),
        ));
        (StripPlan::Cut(dir), notes)
    }

    /// A "no fresh rock" at `feet`: true when the last one was here too (the place is spent),
    /// else it is remembered.
    pub fn boxed_again(&mut self, feet: Cell, tick: u64, rules: &IronRules) -> bool {
        let again = self.boxed.iter().any(|(c, t)| {
            flat(*c, feet) < rules.boxed_near
                && (c.1 - feet.1).abs() < rules.boxed_near
                && tick.saturating_sub(*t) <= rules.boxed_ticks
        });
        if again {
            self.boxed.clear();
            self.boxed_at = None;
            return true;
        }
        self.boxed.push((feet, tick));
        if self.boxed.len() > BOXED_KEPT {
            self.boxed.remove(0);
        }
        self.boxed_at = Some(feet);
        false
    }

    /// A cave taken (walked to, reached, refused or given up): kept, and the look's cave cells
    /// round it dropped.
    pub fn take_cave(&mut self, c: Cell, rules: &IronRules) {
        push_kept(&mut self.caves, c, CAVES_KEPT);
        self.caves_seen
            .retain(|s| !near_any(&[c], *s, rules.cave_apart));
    }

    /// Sculk a look saw: kept when none kept is within `SCULK_APART`. Returns the ones that
    /// begin a new deep dark (none kept within the margin before), to be said.
    pub fn take_sculk(&mut self, cells: &[Cell], rules: &IronRules) -> Vec<Cell> {
        let mut new = Vec::new();
        for c in cells {
            if dark_near(&self.sculk, *c, SCULK_APART).is_some() {
                continue;
            }
            if dark_near(&self.sculk, *c, rules.dark_margin).is_none() {
                new.push(*c);
            }
            push_kept(&mut self.sculk, *c, SCULK_KEPT);
            self.dark.sculk += 1;
        }
        new
    }

    /// The mode in hand is `mode` from now: a new run when it was another (with a note), the
    /// same run otherwise.
    pub fn enter(&mut self, mode: Mode, raw: i32, tick: u64) -> Option<(String, String)> {
        if self.run.is_some_and(|r| r.mode == mode) {
            return None;
        }
        let was = self.run.map_or("none", |r| r.mode.name());
        self.run = Some(Run {
            mode,
            from: tick,
            quiet_from: tick,
            raw_at: raw,
            blocks: 0,
            ore: 0,
        });
        Some((
            format!("iron search: mode now: {}", mode.name()),
            format!("from {was}"),
        ))
    }

    /// Progress for the mode in hand: a raw iron gained since its last progress.
    pub fn progress(&mut self, raw: i32, tick: u64) {
        if let Some(r) = self.run.as_mut()
            && raw > r.raw_at
        {
            r.raw_at = raw;
            r.quiet_from = tick;
            r.blocks = 0;
        }
    }

    /// Iron cells seen (by a look or `exposed_near`): the new ones, each counted once, are
    /// progress for the mode in hand.
    pub fn saw(&mut self, cells: &[Cell], tick: u64) -> Vec<Cell> {
        let mut new = Vec::new();
        for c in cells {
            if self.ore_known.contains(c) {
                continue;
            }
            push_kept(&mut self.ore_known, *c, KNOWN_KEPT);
            self.counts.ore_seen += 1;
            new.push(*c);
        }
        if !new.is_empty()
            && let Some(r) = self.run.as_mut()
        {
            r.ore = r
                .ore
                .saturating_add(u32::try_from(new.len()).unwrap_or(u32::MAX));
            r.quiet_from = tick;
            r.blocks = 0;
        }
        new
    }

    /// A look's sightings taken in: the iron within `ore_reach` on the plane becomes a target
    /// (unless given up), the caves within `cave_reach` and not near one taken or kept become
    /// cave targets. Returns the iron new to the search and the caves added.
    pub fn take_look(
        &mut self,
        l: &Look,
        feet: Cell,
        rules: &IronRules,
        tick: u64,
    ) -> (Vec<Cell>, Vec<Cell>) {
        // Only iron in reach counts: ore out of reach is no progress for a mode that cannot act
        // on it.
        let in_reach: Vec<Cell> = l
            .ore
            .iter()
            .copied()
            .filter(|c| flat(*c, feet) <= rules.ore_reach)
            .collect();
        let new = self.saw(&in_reach, tick);
        for c in &in_reach {
            if !self.ore.contains(c) && !self.ore_given.contains(c) {
                push_kept(&mut self.ore, *c, ORE_KEPT);
            }
        }
        let mut caves = Vec::new();
        for c in &l.caves {
            if flat(*c, feet) > rules.cave_reach
                || near_any(&self.caves, *c, rules.cave_apart)
                || near_any(&self.caves_seen, *c, rules.cave_apart)
            {
                continue;
            }
            push_kept(&mut self.caves_seen, *c, CAVES_KEPT);
            caves.push(*c);
        }
        self.counts.ore_looked += u32::try_from(new.len()).unwrap_or(0);
        self.counts.caves_looked += u32::try_from(caves.len()).unwrap_or(0);
        (new, caves)
    }

    /// The mode in hand, if it is past its budget with no progress: its run ends and what it held
    /// is given up (ore in sight), rested (caves) or ended (the strip; the caller relocates),
    /// with the note to write.
    pub fn spent(&mut self, rules: &IronRules, tick: u64) -> Option<(Mode, String, String)> {
        let r = self.run?;
        let quiet = tick.saturating_sub(r.quiet_from);
        let (over, budget) = match r.mode {
            Mode::Ore => (
                quiet >= rules.ore_budget,
                format!("{} ticks", rules.ore_budget),
            ),
            Mode::Cave => (
                quiet >= rules.cave_budget,
                format!("{} ticks", rules.cave_budget),
            ),
            Mode::Strip => (
                r.blocks >= rules.strip_budget || quiet >= rules.strip_ticks,
                format!(
                    "{} blocks or {} ticks",
                    rules.strip_budget, rules.strip_ticks
                ),
            ),
        };
        if !over {
            return None;
        }
        self.run = None;
        let to = match r.mode {
            Mode::Ore => {
                self.counts.spent_ore += 1;
                let ore = std::mem::take(&mut self.ore);
                for c in ore {
                    push_kept(&mut self.ore_given, c, ORE_KEPT);
                }
                self.ore_aim = None;
                "the ore in sight given up; to the caves and the strip"
            }
            Mode::Cave => {
                self.counts.spent_cave += 1;
                self.cave_rest_until = tick + rules.cave_rest;
                self.cave_aim = None;
                "the caves rest; to the strip"
            }
            Mode::Strip => {
                self.counts.spent_strip += 1;
                self.strip = None;
                "relocate"
            }
        };
        Some((
            r.mode,
            format!("iron search: mode spent: {}", r.mode.name()),
            format!(
                "{quiet} ticks and {} strip blocks since the last iron (budget {budget}), {} ore \
                 seen in its {} ticks; {to}",
                r.blocks,
                r.ore,
                tick.saturating_sub(r.from)
            ),
        ))
    }
}

impl Plan {
    /// The run's one total of the search, written at its close: the ore seen (each cell once,
    /// by a look or `exposed_near`), and every path's count. A run that never searched says 0.
    pub(crate) fn iron_close(&mut self, at: u64) {
        let c = self.iron.counts;
        self.note(
            at,
            format!("iron search: run total: ore seen {}", c.ore_seen),
            format!(
                "looks {}, ore seen by looks {}, caves seen by looks {}; ore in sight walked {}, \
                 dug toward {}, given up {}; caves walked {}, dug toward {}; strips {}, turned \
                 {} empty {} stalled {} open, no fresh rock {}, rises {}; spent: ore {}, caves {}, \
                 strip {}; boxed relocations {}; deep dark: sculk kept {}, ore refused {}, caves \
                 refused {}, headings refused {}, relocations {}; ore walks ending short {}; \
                 other rows' tunnels fresh {} turned {} spent {}; canopy digs {}",
                c.looks,
                c.ore_looked,
                c.caves_looked,
                c.ore_walked,
                c.ore_cut,
                c.ore_given_up,
                c.caves_walked,
                c.caves_cut,
                c.strips,
                c.turned_empty,
                c.turned_stalled,
                c.turned_open,
                c.no_fresh,
                c.rises,
                c.spent_ore,
                c.spent_cave,
                c.spent_strip,
                c.boxed_relocations,
                self.iron.dark.sculk,
                self.iron.dark.ore,
                self.iron.dark.caves,
                self.iron.dark.headings,
                self.iron.dark.relocations,
                c.ore_short,
                c.tunnel_fresh,
                c.tunnel_turned,
                c.tunnel_spent,
                c.canopy_digs
            ),
        );
    }

    /// A look round when one is due (`look_every`): the ore, caves and sculk it saw are taken in
    /// and the new ones noted. Called by the mine for an iron row each choice, and by the search.
    pub fn iron_look(&mut self, w: &World, kinds: &[BlockKind], tick: u64) {
        let rules = IronRules::default();
        if tick < self.iron.look_next {
            return;
        }
        let (Some(eye), Some(body)) = (eye_of(w), w.body) else {
            return;
        };
        let feet = path::feet_cell(body.pos);
        self.iron.look_next = tick + rules.look_every;
        self.iron.counts.looks += 1;
        let l = look(w, eye, tick / rules.look_every.max(1), &rules, kinds);
        for c in self.iron.take_sculk(&l.sculk, &rules) {
            self.note(
                tick,
                format!("iron search: deep dark: sculk seen at {c:?}"),
                format!(
                    "by a look's ray, {} blocks off on the plane: no iron target, cave or tunnel \
                     within {}",
                    flat(c, feet),
                    rules.dark_margin
                ),
            );
        }
        let (ore, caves) = self.iron.take_look(&l, feet, &rules, tick);
        for c in ore {
            self.note(
                tick,
                format!("iron search: seen: ore at {c:?}"),
                format!("by a look's ray, {} blocks off on the plane", flat(c, feet)),
            );
        }
        for c in caves {
            self.note(
                tick,
                format!("iron search: seen: cave at {c:?}"),
                format!(
                    "by a look's ray, {} blocks off on the plane, inside iron's band",
                    flat(c, feet)
                ),
            );
        }
    }

    /// The ore `exposed_near` admitted for an iron row, less what lies within the margin of
    /// sculk seen: each of those is refused (the mine's walks and digs pass it by) and said once.
    pub fn iron_dark(
        &mut self,
        cells: &[(Cell, sight::Source)],
        tick: u64,
    ) -> Vec<(Cell, sight::Source)> {
        let rules = IronRules::default();
        let mut kept = Vec::new();
        for (c, by) in cells {
            match dark_near(&self.iron.sculk, *c, rules.dark_margin) {
                Some(sc) => {
                    self.refuse(*c, tick);
                    self.dark_refused(*c, sc, Dark::Ore, &rules, tick);
                }
                None => kept.push((*c, *by)),
            }
        }
        kept
    }

    /// A target refused for the deep dark, said once a cell.
    fn dark_refused(&mut self, c: Cell, sc: Cell, what: Dark, rules: &IronRules, tick: u64) {
        if self.iron.dark_said.contains(&c) {
            return;
        }
        push_kept(&mut self.iron.dark_said, c, ORE_KEPT);
        match what {
            Dark::Cave => self.iron.dark.caves += 1,
            Dark::Ore => self.iron.dark.ore += 1,
        }
        self.note(
            tick,
            format!("iron search: deep dark: {} refused at {c:?}", what.name()),
            format!("sculk seen at {sc:?}, within {}", rules.dark_margin),
        );
    }

    /// Iron cells `exposed_near` admitted for an iron row: the new ones are noted and counted as
    /// the mode's progress.
    pub(crate) fn iron_saw(&mut self, cells: &[(Cell, sight::Source)], tick: u64) {
        let only: Vec<Cell> = cells.iter().map(|(c, _)| *c).collect();
        let new = self.iron.saw(&only, tick);
        for c in new {
            let by = cells.iter().find(|(o, _)| *o == c).map(|(_, s)| *s);
            let mode = self.iron.run.map_or("none", |r| r.mode.name());
            self.note(
                tick,
                format!("iron search: seen: ore at {c:?}"),
                format!("in reach, seen by {by:?}; mode {mode}"),
            );
        }
    }

    /// The iron search (module docs); `None` leaves the mine's own stairs down (above the depth)
    /// or its old tunnel. `deep`: the feet at the row's depth, where the strip runs.
    pub fn iron_search(
        &mut self,
        w: &World,
        kinds: &[BlockKind],
        pref: (i32, i32),
        depth: Option<i32>,
        deep: bool,
        tick: u64,
    ) -> Option<Task> {
        let rules = IronRules::default();
        let body = w.body?;
        let feet = path::feet_cell(body.pos);
        let raw = crate::craft::count(w, ItemKind::RawIron);
        self.iron.progress(raw, tick);
        self.iron_look(w, kinds, tick);
        // The deep dark: feet within the margin of sculk seen leave the place, whatever the
        // mode (#78's relay: all 7 warden deaths were at iron depth in pale-garden's deep dark).
        if let Some(sc) = dark_near(&self.iron.sculk, feet, rules.dark_margin) {
            self.iron.dark.relocations += 1;
            self.iron.strip = None;
            self.iron.run = None;
            self.note(
                tick,
                format!("iron search: deep dark: relocate from {feet:?}"),
                format!(
                    "sculk seen at {sc:?}, within {} of the feet: no iron mode works here",
                    rules.dark_margin
                ),
            );
            self.give_up(
                tick,
                format!("iron search: deep dark at {feet:?}, sculk seen at {sc:?}"),
            );
            return Some(Task::Idle);
        }
        if let Some((mode, what, why)) = self.iron.spent(&rules, tick) {
            self.note(tick, what, why);
            match mode {
                Mode::Ore | Mode::Cave => {}
                Mode::Strip => {
                    self.give_up(
                        tick,
                        format!(
                            "iron search: the strip's budget spent at {feet:?} with no iron: the \
                             place is spent"
                        ),
                    );
                    return Some(Task::Idle);
                }
            }
        }
        if let Some(t) = self.iron_ore(w, feet, kinds, &rules, tick) {
            self.iron_enter(Mode::Ore, raw, tick, true);
            return Some(t);
        }
        if tick >= self.iron.cave_rest_until
            && let Some(t) = self.iron_cave(w, feet, &rules, tick)
        {
            self.iron.strip = None;
            self.iron_enter(Mode::Cave, raw, tick, true);
            return Some(t);
        }
        if !deep {
            return None;
        }
        if below_band(feet, &rules) {
            self.iron.strip = None;
            self.iron.counts.rises += 1;
            self.note(
                tick,
                format!("iron search: strip: rise to the band from y {}", feet.1),
                format!(
                    "no exposed iron in sight, the feet under y {}: deepslate digs twice as slow \
                     and the band thins",
                    rules.rise_below
                ),
            );
            return Some(Task::Stairs(Box::new(Stairs::up(pref, tick))));
        }
        self.iron_enter(Mode::Strip, raw, tick, false);
        let (plan, notes) = self.iron.next_strip(w, feet, pref, raw, &rules);
        for (what, why) in notes {
            self.note(tick, what, why);
        }
        match plan {
            StripPlan::Cut(dir) => {
                self.iron.boxed_at = None;
                Some(Task::Stairs(Box::new(Stairs::level(dir, tick))))
            }
            StripPlan::NoFresh if self.iron.boxed_again(feet, tick, &rules) => {
                self.iron.counts.boxed_relocations += 1;
                self.give_up(
                    tick,
                    format!(
                        "iron search: strip: no fresh rock again near {feet:?}: the place is spent"
                    ),
                );
                Some(Task::Idle)
            }
            StripPlan::NoFresh => {
                let down = no_fresh_down(feet, depth, &rules);
                self.note(
                    tick,
                    format!(
                        "iron search: strip: stairs {} for fresh rock",
                        if down { "down" } else { "up" }
                    ),
                    format!("no fresh rock on any heading from {feet:?}"),
                );
                Some(Task::Stairs(Box::new(if down {
                    Stairs::new(pref, tick)
                } else {
                    Stairs::up(pref, tick)
                })))
            }
        }
    }

    /// Hurt with a shooter near, a mine row holds out of the shooter's sight (G3): judge race
    /// 46810170999 lost 23 bots to skeleton arrows before the kit (main 8), nine on the cold
    /// seed; the defence's retreat to cover ended once no shooter saw the bot, and the next choice
    /// walked back out to the same ore at 3 to 6 health (rs-l04-b05: retreat, walk, retreat,
    /// walk, dead at 11,480). Never a hold in the open: seen, the bot walks to a cell no shooter
    /// sees (`cover::cover_cells`), else digs in (a level tunnel away from the nearest). The
    /// hold ends only when health is back over `hold_health` or no shooter has been near for
    /// `hold_clear` ticks. Each begin, walk, dig-in and end writes a note.
    pub fn shot_hold(&mut self, w: &World, tick: u64) -> Option<Task> {
        let rules = IronRules::default();
        let body = w.body?;
        let eyes = crate::cover::shooters(w);
        if !eyes.is_empty() {
            self.iron.shooter_at = Some(tick);
        }
        let hurt = w.player.health.is_some_and(|h| h <= rules.hold_health);
        let clear = self
            .iron
            .shooter_at
            .is_none_or(|t| tick.saturating_sub(t) >= rules.hold_clear);
        // fx-ready: a hold waits for health to come back, which it never does with the food bar
        // under `eat::HEALS_FROM` and nothing edible held. Race 48173330919's rs-l00-b01 and
        // rs-l00-b03 resumed at health 4.9, food 15, no food, a skeleton heard 11 off the whole
        // run: each held 24,000 ticks idle to the end. No hold then, said once a low spell.
        let fed = match &self.table {
            Some(t) => crate::eat::best_food(w, &t.survival).is_some(),
            None => crate::held(w)
                .into_iter()
                .any(|(k, n)| n > 0 && data::generated::item_props::food_of(k).is_some()),
        };
        let unhealed = hurt && !fed && w.player.food.is_some_and(|f| f < crate::eat::HEALS_FROM);
        if !unhealed {
            self.iron.unhealed_said = false;
        } else {
            let held = self.iron.hold_from.take().map(|f| tick.saturating_sub(f));
            // Said where a hold would have begun or was in hand.
            if !self.iron.unhealed_said && (held.is_some() || !eyes.is_empty()) {
                self.iron.unhealed_said = true;
                self.iron.holds_unhealed += 1;
                self.note(
                    tick,
                    "shot hold: none, health cannot come back".to_owned(),
                    format!(
                        "health {:?}, food {:?} under {}, nothing edible held{}: a hold would wait for ever",
                        w.player.health,
                        w.player.food,
                        crate::eat::HEALS_FROM,
                        held.map_or(String::new(), |t| format!(", the hold ended after {t} ticks"))
                    ),
                );
            }
            return None;
        }
        match self.iron.hold_from {
            Some(f) if !hurt || clear => {
                self.iron.hold_from = None;
                self.note(
                    tick,
                    "shot hold: over".to_owned(),
                    format!(
                        "after {} ticks: health {:?}, the last shooter near {} ticks ago",
                        tick.saturating_sub(f),
                        w.player.health,
                        self.iron.shooter_at.map_or(0, |t| tick.saturating_sub(t))
                    ),
                );
                return None;
            }
            Some(_) => {}
            None if !hurt || eyes.is_empty() => return None,
            None => {
                self.iron.hold_from = Some(tick);
                self.iron.holds += 1;
                self.note(
                    tick,
                    format!("shot hold: {} shooters near", eyes.len()),
                    format!(
                        "health {:?} at or under {}: out of their sight until it is back over, \
                         or none is near for {} ticks",
                        w.player.health, rules.hold_health, rules.hold_clear
                    ),
                );
            }
        }
        if eyes.is_empty() || !crate::cover::seen_body(w, &eyes, body.pos) {
            return Some(Task::Idle);
        }
        // Seen: to cover, never a hold in the open.
        for c in crate::cover::cover_cells(w, &eyes)
            .into_iter()
            .take(HOLD_COVER_TRIES)
        {
            let mut walk = Walk::new(c, Goal::Block { pos: c }, Arrive::Goal, tick);
            if walk.route_now(w, tick) && walk.route == Some(path::Status::Found) {
                self.iron.holds_cover += 1;
                self.note(
                    tick,
                    format!("shot hold: to cover at {c:?}"),
                    format!("{} shooters see the bot", eyes.len()),
                );
                return Some(Task::Explore(walk));
            }
        }
        // No cover to walk to: dig in, away from the nearest shooter.
        let feet = path::feet_cell(body.pos);
        let near = eyes
            .iter()
            .min_by(|a, b| {
                let d = |e: &[f64; 3]| (e[0] - body.pos[0]).powi(2) + (e[2] - body.pos[2]).powi(2);
                d(a).total_cmp(&d(b))
            })
            .copied()
            .unwrap_or(body.pos);
        let (dx, dz) = (body.pos[0] - near[0], body.pos[2] - near[2]);
        let away = if dx.abs() >= dz.abs() {
            (if dx >= 0.0 { 1 } else { -1 }, 0)
        } else {
            (0, if dz >= 0.0 { 1 } else { -1 })
        };
        self.iron.holds_dug += 1;
        self.note(
            tick,
            format!("shot hold: dig in on {away:?} at {feet:?}"),
            format!(
                "{} shooters see the bot and no cover has a route",
                eyes.len()
            ),
        );
        Some(Task::Stairs(Box::new(Stairs::level(away, tick))))
    }

    /// On a tree's crown with no walk to any log and no explore (G3): the leaves under the feet are
    /// dug, the bot dropping a layer, when the fall after is at most `canopy_drop` open cells onto
    /// a floor the sight rule admits (leaves are seen through: `memory::sight::SEE_THROUGH`).
    /// Race 46810170999's rs-l04-b04 spawned on a spruce's crown at (29, 80, -67), every walk and
    /// explore from it failed `NoPath` (5 nodes: `replan`, probe 46828044171) and it stood
    /// there 20,000 ticks; main's cold and the bow race's cold lane had the same.
    pub fn canopy_down(&mut self, w: &World, tick: u64) -> Option<Task> {
        let rules = IronRules::default();
        let body = w.body?;
        let feet = path::feet_cell(body.pos);
        let under = (feet.0, feet.1 - 1, feet.2);
        let leaves = |c: Cell| {
            kind(w, c).is_some_and(|k| {
                data::generated::tags::block_tag("leaves").is_some_and(|t| t.contains(&k))
            })
        };
        if !leaves(under) {
            return None;
        }
        // The open cells under `c` and the floor they end on, if at most `canopy_drop`.
        let fall = |c: Cell| -> Option<(i32, Cell)> {
            let mut drop = 0;
            let mut y = c.1 - 1;
            loop {
                let below = (c.0, y, c.2);
                match kind(w, below) {
                    Some(BlockKind::Air | BlockKind::CaveAir) => {
                        drop += 1;
                        if drop > rules.canopy_drop {
                            return None;
                        }
                        y -= 1;
                    }
                    Some(_) => return Some((drop, below)),
                    None => return None,
                }
            }
        };
        let Some((drop, floor)) = fall(under) else {
            return self.canopy_trunk(w, feet, tick);
        };
        crate::seen::source(w, floor)?;
        self.iron.counts.canopy_digs += 1;
        self.note(
            tick,
            format!("canopy: dig the leaves under the feet at {under:?}"),
            format!(
                "no walk to a log and no explore from the crown; a fall of {drop} onto {floor:?}"
            ),
        );
        Some(Task::Dig(crate::dig::Dig::new(w, under, tick)))
    }

    /// A fall hit on a log's climb, or in the dig from the climb's end (`CLIMB_FALL_TICKS`), ends
    /// the task and refuses the trunk's column for the run (`AREA_RADIUS` on the plane, any height,
    /// `fall_columns`): a fall is never tried
    /// twice. Race 47695350599 (jungle): rs-l03-b09 climbed the vines to (60, 80, -132) and
    /// fell in the dig from there five times, from 15.8 health to dead; rs-l03-b10 the same at
    /// (39, 70, -45). Each fall was the walk-short dig or the dig after a climb walk done, and
    /// the next choice took the same trunk.
    pub fn climb_fall(&mut self, w: &World, tick: u64) -> Option<physics::Controls> {
        let target = match &self.task {
            Task::ToLog(walk) => {
                if walk.more.kinds.contains(&path::MoveKind::Climb) {
                    self.iron.climbed_at = Some(tick);
                }
                walk.target
            }
            Task::Dig(d) => d.target,
            _ => return None,
        };
        let fell = w
            .hits
            .iter()
            .filter(|h| h.damage_type == "fall" && h.at_tick > self.iron.fall_seen)
            .map(|h| h.at_tick)
            .max()?;
        self.iron.fall_seen = fell;
        let climbed = self
            .iron
            .climbed_at
            .is_some_and(|t| fell.saturating_sub(t) <= CLIMB_FALL_TICKS);
        let log = kind(w, target).is_some_and(|k| {
            data::generated::tags::block_tag("logs").is_some_and(|t| t.contains(&k))
        });
        if !(climbed && log) {
            return None;
        }
        self.iron.counts.climb_falls += 1;
        // Kept apart from the refused areas: a relocation clears those, and the bot walks back to
        // the same trunk after one.
        self.iron.fall_columns.push((target.0, target.2));
        self.note(
            tick,
            format!("climb fell: log area refused for good: {target:?}"),
            format!(
                "a fall hit at {fell}, {} ticks after a climb toward it; health {:?}",
                fell.saturating_sub(self.iron.climbed_at.unwrap_or(fell)),
                w.player.health
            ),
        );
        self.finish_walk();
        self.task = Task::Idle;
        self.retry_at = tick + crate::RETRY_TICKS;
        Some(physics::Controls::default())
    }

    /// On a crown's leaves over its trunk (the leaves under the feet end, within `CANOPY_DEPTH`, on
    /// a log seen): the leaves under the feet are dug before any walk to a log is tried. Race
    /// 47737669748's rs-l01-b03 reached the cell over the trunk (`canopy_trunk`) at tick 640, and
    /// the next choice walked to a log below that claimed a route and failed `NoPath` 20 ticks on,
    /// one after another; it never came back to the trunk (28 walks to it, no log by the cap).
    pub fn canopy_over_trunk(&mut self, w: &World, tick: u64) -> Option<Task> {
        let body = w.body?;
        let feet = path::feet_cell(body.pos);
        let under = (feet.0, feet.1 - 1, feet.2);
        let tagged = |c: Cell, tag: &str| {
            kind(w, c).is_some_and(|k| {
                data::generated::tags::block_tag(tag).is_some_and(|t| t.contains(&k))
            })
        };
        if !tagged(under, "leaves") {
            return None;
        }
        let log = (1..=CANOPY_DEPTH)
            .map(|d| (under.0, under.1 - d, under.2))
            .find(|c| !tagged(*c, "leaves"))
            .filter(|c| tagged(*c, "logs"))?;
        crate::seen::source(w, log)?;
        self.iron.counts.canopy_digs += 1;
        self.note(
            tick,
            format!("canopy: down onto the trunk at {log:?}"),
            format!("on the crown at {feet:?}, the leaves under the feet over the trunk's log"),
        );
        Some(Task::Dig(crate::dig::Dig::new(w, under, tick)))
    }

    /// The fall under the feet too long (`canopy_down`): a walk over the crown to a cell over the
    /// tree's trunk, where the leaves under the feet end on a log seen (leaves are seen through),
    /// so the leaves are dug and then the trunk, a log at a time, each a fall of one. Race
    /// 47710628785 (fresh-750288815391592359): rs-l00-b02 and b03 spawned on a tall birch's crown
    /// at (-43, 79, -109), the ground at y 66; the leaves under the feet had 10 open cells under
    /// them, every walk to the logs below failed `NoPath`, and both stood there till no-progress
    /// (24,000 ticks), the trunk two cells off at (-44, 68..79, -107).
    fn canopy_trunk(&mut self, w: &World, feet: Cell, tick: u64) -> Option<Task> {
        let rules = IronRules::default();
        let tagged = |c: Cell, tag: &str| {
            kind(w, c).is_some_and(|k| {
                data::generated::tags::block_tag(tag).is_some_and(|t| t.contains(&k))
            })
        };
        let open = |c: Cell| matches!(kind(w, c), Some(BlockKind::Air | BlockKind::CaveAir));
        let r = rules.canopy_trunk_reach;
        let mut cols: Vec<(i32, i32)> = (-r..=r)
            .flat_map(|dx| (-r..=r).map(move |dz| (dx, dz)))
            .filter(|(dx, dz)| (*dx, *dz) != (0, 0) && dx * dx + dz * dz <= r * r)
            .collect();
        cols.sort_by_key(|(dx, dz)| (dx * dx + dz * dz, *dx, *dz));
        for (dx, dz) in cols {
            let (x, z) = (feet.0 + dx, feet.2 + dz);
            for top in (feet.1 - 1..=feet.1 - 1 + rules.canopy_trunk_rise).rev() {
                let crown = (x, top, z);
                if !tagged(crown, "leaves") || !open((x, top + 1, z)) || !open((x, top + 2, z)) {
                    continue;
                }
                // Under the crown's top: leaves, then the trunk's log, no open cell between.
                let log = (1..=CANOPY_DEPTH)
                    .map(|d| (x, top - d, z))
                    .find(|c| !tagged(*c, "leaves"))
                    .filter(|c| tagged(*c, "logs"));
                let Some(log) = log else {
                    continue;
                };
                if crate::seen::source(w, log).is_none() {
                    continue;
                }
                let stand = (x, top + 1, z);
                let mut walk = Walk::new(stand, Goal::Block { pos: stand }, Arrive::Goal, tick);
                if !(walk.route_now(w, tick) && walk.route == Some(path::Status::Found)) {
                    continue;
                }
                self.iron.counts.canopy_trunks += 1;
                self.note(
                    tick,
                    format!("canopy: to the trunk at {log:?}"),
                    format!(
                        "on the crown at {feet:?}, the fall under the feet over {}; over the trunk from {stand:?}",
                        rules.canopy_drop
                    ),
                );
                return Some(Task::Explore(walk));
            }
        }
        None
    }

    /// The iron-kit aim's stock (G3): logs held before the first descent, as the race aim's clean
    /// flow stocks its twelve. Without them a bot underground with its iron climbed back up for
    /// planks (fuel, sticks, a table): judge race 46231410438's kit bots spent 51,000 ticks in
    /// "stairs up toward the log", and four bots with every pickaxe worn out cut stairs up by hand
    /// for 20,000 to 30,000 ticks each. True while the stock row is wanted; looked for at most
    /// `stock_ticks` (a treeless place costs minutes, never the run).
    pub fn kit_stock(&mut self, w: &World, tick: u64) -> bool {
        let rules = IronRules::default();
        if self.stocked || rules.stock_logs <= 0 {
            return false;
        }
        let logs = crate::logs_held(w);
        // Only a bot that starts from nothing at the surface stocks: one that starts under rock
        // or with a pickaxe (a snapshot, a made-up kit) goes on with what it holds.
        if self.provision_since.is_none()
            && logs < rules.stock_logs
            && (!world::stage::open_sky(w) || crate::holds_pickaxe(w))
        {
            self.stocked = true;
            self.note(
                tick,
                "kit stock: not from a bare start".to_owned(),
                format!("{logs} logs held, under rock or with a pickaxe: no stock gathered"),
            );
            return false;
        }
        let since = *self.provision_since.get_or_insert(tick);
        let spent = tick.saturating_sub(since);
        if logs < rules.stock_logs && spent < rules.stock_ticks {
            if !self.iron.stock_said {
                self.iron.stock_said = true;
                self.note(
                    tick,
                    format!("kit stock: gather {} logs", rules.stock_logs),
                    format!(
                        "{logs} held; the planks for fuel, sticks and a table, before the first \
                         descent"
                    ),
                );
            }
            return true;
        }
        self.stocked = true;
        self.provision_since = None;
        self.note(
            tick,
            format!("kit stock: {logs} logs held"),
            format!("after {spent} ticks (wanted {})", rules.stock_logs),
        );
        false
    }

    /// The heading of a level tunnel at a mine row's depth, for the rows the search does not run
    /// (coal, gravel): the held heading while its rock ahead is fresh, else the first fresh one,
    /// held from then on; with none, the place is spent and handed to the relocation, and the old
    /// heading is cut once more. Judge race 46231410438: 629 of 767 coal tunnels ended in under
    /// 100 ticks having cut nothing, the old tunnel walking the bot's own tunnel again.
    pub fn fresh_tunnel(
        &mut self,
        w: &World,
        blocks: &[BlockKind],
        dir: (i32, i32),
        tick: u64,
    ) -> (i32, i32) {
        let rules = IronRules::default();
        let Some(body) = w.body else {
            return dir;
        };
        let feet = path::feet_cell(body.pos);
        match fresh_heading(w, feet, dir, rules.fresh_ahead) {
            Some(d) if d == dir => {
                self.iron.counts.tunnel_fresh += 1;
                dir
            }
            Some(d) => {
                self.iron.counts.tunnel_turned += 1;
                self.heading = heading_of(d);
                self.note(
                    tick,
                    format!("fresh tunnel: turned to {d:?} from {dir:?}"),
                    format!(
                        "open cells or a refused step ahead of the held heading; mining {:?}",
                        blocks.first()
                    ),
                );
                d
            }
            None => {
                self.iron.counts.tunnel_spent += 1;
                self.relocate = true;
                self.note(
                    tick,
                    format!("fresh tunnel: no fresh rock on any heading at {feet:?}"),
                    format!(
                        "mining {:?}: the place is spent; relocate after this tunnel",
                        blocks.first()
                    ),
                );
                dir
            }
        }
    }

    /// The mode in hand is `mode`; a change is noted. `picked`: the pick's own note was just
    /// written, and the change goes before it, so the task's reason (the tick's last note) is the
    /// pick (race 46231410438: tasks started "iron search: mode now: cave in sight").
    fn iron_enter(&mut self, mode: Mode, raw: i32, tick: u64, picked: bool) {
        if let Some((what, why)) = self.iron.enter(mode, raw, tick) {
            self.note(tick, what, why);
            let n = self.events.len();
            if picked && n >= 2 {
                self.events.swap(n - 1, n - 2);
            }
        }
    }

    /// Iron a look saw, beyond `exposed_near`'s window: walked to, or dug toward with no route.
    fn iron_ore(
        &mut self,
        w: &World,
        feet: Cell,
        kinds: &[BlockKind],
        rules: &IronRules,
        tick: u64,
    ) -> Option<Task> {
        let is_ore = |c: Cell| kind(w, c).is_some_and(|k| kinds.contains(&k));
        self.iron.ore.retain(|c| is_ore(*c));
        let dark: Vec<(Cell, Cell)> = self
            .iron
            .ore
            .iter()
            .filter_map(|c| dark_near(&self.iron.sculk, *c, rules.dark_margin).map(|s| (*c, s)))
            .collect();
        for (c, sc) in dark {
            self.iron.ore.retain(|o| *o != c);
            push_kept(&mut self.iron.ore_given, c, ORE_KEPT);
            if self.iron.ore_aim.is_some_and(|(a, _)| a == c) {
                self.iron.ore_aim = None;
            }
            self.dark_refused(c, sc, Dark::Ore, rules, tick);
        }
        if let Some((c, n)) = self.iron.ore_aim
            && (n >= rules.ore_cuts || !is_ore(c))
        {
            self.iron.ore_aim = None;
            self.iron.ore.retain(|o| *o != c);
            if is_ore(c) {
                self.iron.counts.ore_given_up += 1;
                push_kept(&mut self.iron.ore_given, c, ORE_KEPT);
                self.note(
                    tick,
                    format!("iron search: ore in sight: given up at {c:?}"),
                    format!("{n} cuts toward it and no route yet"),
                );
            }
        }
        let mut targets: Vec<Cell> = self
            .iron
            .ore
            .iter()
            .copied()
            .filter(|c| !self.refused_now(*c, tick))
            .collect();
        targets.sort_by_key(|c| (d2(*c, feet), *c));
        // The aim in hand first: a dig toward it is not undone by a nearer one seen meanwhile.
        if let Some((c, _)) = self.iron.ore_aim
            && let Some(i) = targets.iter().position(|t| *t == c)
        {
            let held = targets.remove(i);
            targets.insert(0, held);
        }
        let first = *targets.first()?;
        for c in targets.iter().take(3).copied() {
            let mut walk = Walk::to_dig(c, tick);
            let routed = walk.route_now(w, tick);
            if routed && walk.enclosed_short() {
                // The ground runs out out of reach of it: a cut toward it, not a walk back up the
                // stairs (judge race 46231410438, rs-l00-b00 at 8240).
                self.iron.counts.ore_short += 1;
                self.note(
                    tick,
                    format!("iron search: ore in sight: walk to {c:?} refused: ends short"),
                    format!(
                        "{} blocks off on the plane: the ground the bot can stand on runs out \
                         out of reach of it",
                        flat(c, feet)
                    ),
                );
            } else if routed {
                self.walks += 1;
                self.iron.counts.ore_walked += 1;
                self.note(
                    tick,
                    format!("iron search: ore in sight: walk to {c:?}"),
                    format!(
                        "{} blocks off on the plane, seen by a look, with a route",
                        flat(c, feet)
                    ),
                );
                return Some(Task::ToLog(walk));
            }
            self.expanded += walk.expanded;
        }
        let cuts = match self.iron.ore_aim {
            Some((c, n)) if c == first => n,
            Some(_) | None => 0,
        };
        match self.dig_toward(
            w,
            first,
            true,
            ("iron ore", "iron ore seen by a look with no walk to it"),
            tick,
        ) {
            Some(t) => {
                self.iron.ore_aim = Some((first, cuts + 1));
                self.iron.counts.ore_cut += 1;
                self.note(
                    tick,
                    format!("iron search: ore in sight: dig toward {first:?}"),
                    format!(
                        "seen by a look {} blocks off with no route (cut {} of {})",
                        flat(first, feet),
                        cuts + 1,
                        rules.ore_cuts
                    ),
                );
                Some(t)
            }
            None => {
                self.iron.ore_aim = None;
                self.iron.ore.retain(|o| *o != first);
                self.iron.counts.ore_given_up += 1;
                push_kept(&mut self.iron.ore_given, first, ORE_KEPT);
                self.note(
                    tick,
                    format!("iron search: ore in sight: given up at {first:?}"),
                    "no route and no cut toward it".to_owned(),
                );
                None
            }
        }
    }

    /// A cave seen beyond `exposed_near`'s reach (by a look, or `cave_near`'s rings judged by the
    /// sight rule): walked into, or dug toward with no route.
    fn iron_cave(&mut self, w: &World, feet: Cell, rules: &IronRules, tick: u64) -> Option<Task> {
        let held = match self.iron.cave_aim {
            Some((c, n)) if n < rules.cave_cuts => Some((c, n)),
            Some((c, n)) => {
                self.iron.cave_aim = None;
                self.iron.take_cave(c, rules);
                self.note(
                    tick,
                    format!("iron search: cave in sight: given up at {c:?}"),
                    format!("{n} cuts toward it and no route yet"),
                );
                None
            }
            None => None,
        };
        let (aim, cuts) = match held {
            Some(h) => h,
            None => {
                // Caves a look saw in the dark are taken (never sought) and said.
                let dark: Vec<(Cell, Cell)> = self
                    .iron
                    .caves_seen
                    .iter()
                    .filter_map(|c| {
                        dark_near(&self.iron.sculk, *c, rules.dark_margin).map(|s| (*c, s))
                    })
                    .collect();
                for (c, sc) in dark {
                    self.iron.take_cave(c, rules);
                    self.dark_refused(c, sc, Dark::Cave, rules, tick);
                }
                // A cave a look saw, still a cave and in reach, nearest first.
                let taken = self.iron.caves.clone();
                self.iron.caves_seen.retain(|c| {
                    cave_cell(w, *c)
                        && flat(*c, feet) <= rules.cave_reach
                        && !near_any(&taken, *c, rules.cave_apart)
                });
                let looked = self
                    .iron
                    .caves_seen
                    .iter()
                    .copied()
                    .filter(|c| !self.refused_now(*c, tick))
                    .min_by_key(|c| (d2(*c, feet), *c));
                match looked {
                    Some(c) => (c, 0),
                    None => {
                        if tick < self.iron.cave_next {
                            return None;
                        }
                        self.iron.cave_next = tick + rules.cave_every;
                        let eye = eye_of(w)?;
                        (cave_near(w, feet, eye, rules, &self.iron.caves)?, 0)
                    }
                }
            }
        };
        if let Some(sc) = dark_near(&self.iron.sculk, aim, rules.dark_margin) {
            self.iron.cave_aim = None;
            self.iron.take_cave(aim, rules);
            self.dark_refused(aim, sc, Dark::Cave, rules, tick);
            return None;
        }
        let off = flat(aim, feet);
        if off <= 3 && (aim.1 - feet.1).abs() <= 2 {
            self.iron.cave_aim = None;
            self.iron.take_cave(aim, rules);
            self.note(
                tick,
                format!("iron search: cave in sight: reached {aim:?}"),
                "its walls are in view now; look along it".to_owned(),
            );
            return None;
        }
        let mut walk = Walk::new(aim, Goal::Block { pos: aim }, Arrive::Goal, tick);
        if walk.route_now(w, tick) {
            self.walks += 1;
            self.iron.cave_aim = None;
            self.iron.take_cave(aim, rules);
            self.iron.counts.caves_walked += 1;
            self.note(
                tick,
                format!("iron search: cave in sight: walk into {aim:?}"),
                format!("no exposed iron in sight; a cave seen {off} blocks off, with a route"),
            );
            return Some(Task::Explore(walk));
        }
        self.expanded += walk.expanded;
        match self.dig_toward(
            w,
            aim,
            true,
            ("a cave", "a cave seen with no walk to it"),
            tick,
        ) {
            Some(t) => {
                self.iron.cave_aim = Some((aim, cuts + 1));
                self.iron.counts.caves_cut += 1;
                self.note(
                    tick,
                    format!("iron search: cave in sight: dig toward {aim:?}"),
                    format!(
                        "no exposed iron in sight; a cave seen {off} blocks off with no route (cut \
                         {} of {})",
                        cuts + 1,
                        rules.cave_cuts
                    ),
                );
                Some(t)
            }
            None => {
                self.iron.cave_aim = None;
                self.iron.take_cave(aim, rules);
                self.note(
                    tick,
                    format!("iron search: cave in sight: refused at {aim:?}"),
                    "no route and no cut toward it".to_owned(),
                );
                None
            }
        }
    }
}
