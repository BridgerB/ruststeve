//! Escapes (issue 12b, brain/ruststeve/design/escapes.md): the always-rows `escape-water`,
//! `escape-lava` and `escape-fire` (clojurecraft's `trap.clj` and `swim.clj`).
//!
//! - **The trap**, re-derived every tick with hysteresis (`Traps::tick`): lava on any contact; a
//!   fire block the body touches; water once the eyes have been under for `TRAP_AFTER_TICKS` or
//!   the body afloat for `AFLOAT_AFTER_TICKS` (not while it swims on with the eyes out, issue
//!   71). A water or lava trap holds until dry land has been held `DRY_TICKS_TO_CLEAR` ticks (a
//!   one-tick bob is not out).
//! - **Water** (`swim-out`): one bank, chosen once and held (the siblings re-picked every tick
//!   and swam in circles): the nearest standable dry cell within `BANK_RADIUS` on the plane, from
//!   `BANK_DROP` below the water's surface to `BANK_RISE` above it. Forward and jump into it: the
//!   physics' out-of-liquid impulse, from pressing into the bank with free space over it, is the
//!   only lift out of water. No progress for `STUCK_TICKS` → dig what is in the way (a lid over
//!   the head, then the wall at head height toward the bank; never the block at feet height, the
//!   bank the impulse needs), else the bank is refused and another chosen. No bank at all → carve a
//!   notch two high into a wall just over the water's surface (`NOTCH_RADIUS`).
//! - **Lava** (`flee`): the nearest standable cell with no lava beside or under it within
//!   `FLEE_RADIUS`, at once, forward and jump.
//! - **Fire**: the nearest standable cell within `FIRE_RADIUS` (a fire cell is never standable).

use data::BlockKind;
use physics::Controls;
use world::{Act, BlockPos, World};

use crate::dig::{Dig, DigStatus};
use crate::path::{Cell, Cells, Class, feet_cell};
use crate::walk::yaw_to;

/// The eyes under water this long is a trap (clojurecraft's `trap-after-ticks`); wading is not.
pub const TRAP_AFTER_TICKS: u32 = 20;
/// Off the ground over water this long (3 s) is a trap, the eyes in air or not.
pub const AFLOAT_AFTER_TICKS: u32 = 60;
/// Dry land held this long ends a water or lava trap (steve's settle).
pub const DRY_TICKS_TO_CLEAR: u32 = 6;
/// How far on the plane a bank is looked for (clojurecraft's `bank-radius`).
pub const BANK_RADIUS: i32 = 16;
/// A bank's feet at most this far above the water's surface cell (`bank-rise`) ...
pub const BANK_RISE: i32 = 1;
/// ... or this far below it: a roofed pool's air pocket is sideways and down (`bank-drop`).
pub const BANK_DROP: i32 = 3;
/// Ticks without progress toward the bank before digging what is in the way (`stuck-ticks`).
pub const STUCK_TICKS: u64 = 40;
/// Ready-escape wall 3: a bank whose floor is under the feet' cell and at most this far on the
/// plane is sunk to (jump let go, sneak held) instead of swum at. Race 47856978684 lane 0 bot 2
/// floated 2.2 blocks from a nook a cell down whose top cell had dirt over it, jump held, and
/// refused it in turn for 5,440 ticks to the cap.
pub const LOW_BANK_REACH: f64 = 2.5;
/// Blocks nearer the bank that count as progress (`progress`).
pub const PROGRESS: f64 = 0.05;
/// With no bank, look again this often (`search-every-ticks`).
pub const SEARCH_EVERY_TICKS: u64 = 20;
/// How far on the plane a wall is notched into when there is no bank (`notch-radius`).
pub const NOTCH_RADIUS: i32 = 4;
/// Issue 73: no bank within `BANK_RADIUS` and no notch: the nearest standable dry cell within
/// this many on the plane, swum to. The wood explore's leg runs `EXPLORE_DISTANCE` 48 ahead (as
/// far again aside at most) and the soak trap cuts it 600 ticks in (about 30 to 60 blocks at
/// 0.05 to 0.1 a tick), so the shore a leg left is inside 64. Before it, a bot 32 blocks out
/// trod water in place for the rest of its run (races 47493236587 and 47493239148, near-wreck:
/// 12 of 28 bots, about 20,000 ticks each).
pub const FAR_BANK_RADIUS: i32 = 64;
/// How far a lava flee looks for footing (`flee-radius`).
pub const FLEE_RADIUS: i32 = 6;
/// How far a fire escape looks for footing: a step or two.
pub const FIRE_RADIUS: i32 = 2;
/// How far up a column the water's surface is looked for.
const SURFACE_SEARCH: i32 = 24;
/// A swim off an island lands at least this far away, and at most this.
pub const SWIM_FROM: i32 = 10;
pub const SWIM_TO: i32 = 32;
/// Trail entries kept.
const TRAIL: usize = 12;
/// Banks refused before the list starts over.
const MAX_REFUSED: usize = 8;

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum TrapKind {
    Water,
    Lava,
    Fire,
    /// The eyes inside a full block (in_wall damage: a fallen block, issue 13b).
    Wall,
}

impl TrapKind {
    pub fn parse(s: &str) -> Option<TrapKind> {
        match s {
            "water" => Some(TrapKind::Water),
            "lava" => Some(TrapKind::Lava),
            "fire" => Some(TrapKind::Fire),
            "wall" => Some(TrapKind::Wall),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            TrapKind::Water => "water",
            TrapKind::Lava => "lava",
            TrapKind::Fire => "fire",
            TrapKind::Wall => "wall",
        }
    }
}

/// The trap counters, the planner's state.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Traps {
    pub wet: u32,
    pub afloat: u32,
    pub dry: u32,
    pub kind: Option<TrapKind>,
    /// Ticks in a row afloat but swimming on with the eyes out (issue 71, `SWIM_PACE`): the
    /// afloat count waits while they run. The planner notes each run as it starts.
    #[serde(default)]
    pub swimming: u32,
    /// Ticks in water since dry land, swimming or not (issue 71): `SOAK_AFTER_TICKS` of them is
    /// a trap, the bound on a swim on purpose.
    #[serde(default)]
    pub soaked: u32,
    /// Lava doors fled with no seal and no health lost, and how often (`DOOR_STILL_AFTER`).
    #[serde(default)]
    pub fled: Vec<(Cell, u32)>,
    /// wall-clears: the switch (`[survival] escape_wall_clears`), set by the planner each tick,
    /// and wall traps let go with the eyes out and no dry land under the feet.
    #[serde(default)]
    pub wall_clears: bool,
    #[serde(default)]
    pub walls_cleared: u32,
}

/// Is a trap of `kind` held on this tick with nothing springing it again? Fire never is. Water
/// and lava are until dry land has been held `DRY_TICKS_TO_CLEAR` ticks. A wall trap is the eyes
/// in a full block: with `wall_clears` it ends the tick the eyes are out, wherever the feet
/// stand (on a ladder there is no dry land, and the trap was held for good: race 50738531703
/// b03, 22,700 ticks at (95, 16, -35)); without, as water. Pure.
pub fn trap_held(kind: TrapKind, dry: u32, wall_clears: bool) -> bool {
    match kind {
        TrapKind::Fire => false,
        TrapKind::Wall if wall_clears => false,
        TrapKind::Wall | TrapKind::Water | TrapKind::Lava => dry < DRY_TICKS_TO_CLEAR,
    }
}

/// A lava door fled this often with no seal and no health lost is still lava: it is no longer a
/// trap. Race 47537426132 (barter.md): the explorer stepped back beside lava at (-312, 51, 200)
/// that no block could be clicked against, the escape stepped one cell off and ended, and the two
/// took turns every 40 to 60 ticks for 11,000 ticks. Three flees are at least 120 ticks: Nether
/// lava spreads a cell in 10, so lava that has not reached the body by then is held in.
pub const DOOR_STILL_AFTER: u32 = 3;
/// Still doors remembered, the oldest dropped first.
const FLED_KEPT: usize = 64;

impl Traps {
    /// Lava at the door that is not known to be still (`DOOR_STILL_AFTER`).
    pub fn door_at(&self, w: &World, feet: Cell) -> Option<Cell> {
        lava_door(feet, |c| seen_lava(w, c) && !self.still(c))
    }

    /// Has this door been fled `DOOR_STILL_AFTER` times unsealed and unhurt?
    pub fn still(&self, door: Cell) -> bool {
        self.fled
            .iter()
            .any(|(c, n)| *c == door && *n >= DOOR_STILL_AFTER)
    }

    /// A lava escape from `door` ended on dry land with no seal and no health lost: count it.
    /// Returns the count.
    pub fn fled_unsealed(&mut self, door: Cell) -> u32 {
        if let Some((_, n)) = self.fled.iter_mut().find(|(c, _)| *c == door) {
            *n += 1;
            return *n;
        }
        if self.fled.len() >= FLED_KEPT {
            self.fled.remove(0);
        }
        self.fled.push((door, 1));
        1
    }
}

/// In water this long without dry land (30 s, a swim of about 60 blocks at water's pace) is a
/// trap however it swims (issue 71): a bot that wades a sealed pocket on explores that go
/// nowhere, its head out, is taken to a bank or a notch.
pub const SOAK_AFTER_TICKS: u32 = 600;

/// Afloat with the eyes out and moving at least this fast on the plane, blocks a tick, is a swim
/// on purpose, not a trap (issue 71): a steady swim keeps 0.078 a tick after water's drag
/// (`physics::WATER_ACCELERATION × 0.98 × WATER_DRAG / (1 - WATER_DRAG)`), a body afloat with
/// nowhere to go next to nothing. Two thirds of the swim's.
pub const SWIM_PACE: f64 = 0.05;

fn kind_at(w: &World, (x, y, z): Cell) -> Option<BlockKind> {
    w.block_at(BlockPos::new(x, y, z))
}

/// Water, or a block that only stands in water (fx-gear, docs/problems/ready-escape.md wall 1):
/// seagrass and kelp have no collision, so the routes class them clear, and the escape took a
/// lake's floor of seagrass for dry banks and its surface for the water's top. Race 47778094173's
/// rs-l07-b05, shut in a pocket under a lake at (-489, 56, 419), swam at seagrass "banks" 2 to 3
/// over its water, each refused and the next taken, for 22,500 ticks.
fn is_water(w: &World, c: Cell) -> bool {
    matches!(
        kind_at(w, c),
        Some(
            BlockKind::Water
                | BlockKind::BubbleColumn
                | BlockKind::Seagrass
                | BlockKind::TallSeagrass
                | BlockKind::Kelp
                | BlockKind::KelpPlant
        )
    )
}

fn is_lava(w: &World, c: Cell) -> bool {
    kind_at(w, c) == Some(BlockKind::Lava)
}

/// Lava at the door: over the head, or beside the head or the feet, the first such cell. It is
/// in the body's cells within a second (blaze.md wall 22: Nether lava ran down a bot's own
/// stairs and took 20 health in 80 ticks, the trap firing only once the body was in it).
///
/// And lava one cell higher beside the head's column (the ring at y + 2), last: it falls beside
/// the head in 10 ticks and is on the feet in 30 (nether-walk.md: race 45204423376 lane 5 stood
/// at (29, 34, -22) with lava spreading at y 36 over (30, 36, -22) and (29, 36, -21); the check
/// saw nothing until it was beside the head, and the body burned 20 ticks later).
pub fn lava_door(feet: Cell, lava_at: impl Fn(Cell) -> bool) -> Option<Cell> {
    let (x, y, z) = feet;
    let beside = |h: i32| [(x + 1, h, z), (x - 1, h, z), (x, h, z + 1), (x, h, z - 1)];
    std::iter::once((x, y + 2, z))
        .chain(beside(y + 1))
        .chain(beside(y))
        .chain(beside(y + 2))
        .find(|c| lava_at(*c))
}

/// `lava_door` on the world, lava seen only: a cell with an open face (no X-ray). Every cell the
/// door looks at but the ring a cell over the head borders the body's own cells; that ring, in a
/// one-wide tunnel, borders only rock, and lava shut in there is never seen.
pub fn lava_door_at(w: &World, feet: Cell) -> Option<Cell> {
    lava_door(feet, |c| seen_lava(w, c))
}

/// Lava with a face open to the air or a fluid: what can be seen.
fn seen_lava(w: &World, c: Cell) -> bool {
    is_lava(w, c) && exposed(w, c)
}

/// A cell with a neighbour that is not a full block (air, a fluid, a slab): one of its faces
/// shows. A cell all six of whose neighbours are full blocks, or not loaded, is hidden.
pub fn exposed(w: &World, (x, y, z): Cell) -> bool {
    [
        (1, 0, 0),
        (-1, 0, 0),
        (0, 1, 0),
        (0, -1, 0),
        (0, 0, 1),
        (0, 0, -1),
    ]
    .iter()
    .any(|(dx, dy, dz)| kind_at(w, (x + dx, y + dy, z + dz)).is_some_and(|k| !full(Some(k))))
}

/// The door of a lava escape that ended with no seal and no health lost since it began.
pub fn unsealed_flee(e: &Escape, w: &World) -> Option<Cell> {
    let unhurt = match (e.health, w.player.health) {
        (Some(then), Some(now)) => now >= then,
        _ => false,
    };
    (e.kind == TrapKind::Lava && e.seals == 0 && unhurt)
        .then_some(e.door)
        .flatten()
}

/// Seals tried against lava at the door before the escape flees without one.
pub const MAX_LAVA_SEALS: u32 = 16;

/// A fall of this many blocks or fewer costs no health (vanilla: fall damage is the distance
/// less 3).
const SAFE_DROP: i32 = 3;

/// Whether the walk along `yaw` (Notchian: forward is (-sin, cos)) leaves a ledge within two
/// blocks of the feet: a column with no solid floor and no water within `SAFE_DROP` cells under
/// the level of the feet.
pub fn ledge_ahead(w: &World, pos: [f64; 3], yaw: f64) -> bool {
    let r = yaw.to_radians();
    let feet_y = pos[1].floor() as i32;
    [0.8, 1.6].iter().any(|d| {
        let x = (pos[0] - r.sin() * d).floor() as i32;
        let z = (pos[2] + r.cos() * d).floor() as i32;
        !(1..=SAFE_DROP + 1).any(|dy| {
            let c = (x, feet_y - dy, z);
            full(kind_at(w, c)) || is_water(w, c)
        })
    })
}

fn full(k: Option<BlockKind>) -> bool {
    k.and_then(data::generated::shapes::collision) == Some(data::types::Collision::Full)
}

/// Does the body's box touch a fire block?
pub fn touching_fire(w: &World, pos: [f64; 3]) -> bool {
    let b = physics::aabb(pos);
    let e = 0.001;
    let f = |v: f64| v.floor() as i32;
    (f(b[0] + e)..=f(b[3] - e)).any(|x| {
        (f(b[1] + e)..=f(b[4] - e)).any(|y| {
            (f(b[2] + e)..=f(b[5] - e)).any(|z| {
                matches!(
                    kind_at(w, (x, y, z)),
                    Some(BlockKind::Fire | BlockKind::SoulFire)
                )
            })
        })
    })
}

/// On the ground, no part of the body in water, the eyes in air, a full block under the feet
/// (clojurecraft's `dry-land?`).
pub fn dry_land(w: &World, body: &physics::Body) -> bool {
    let [x, y, z] = body.pos;
    let under = (x.floor() as i32, (y - 0.5).floor() as i32, z.floor() as i32);
    // Soul sand is land too (a box 0.875 high): a bot out of Nether lava onto it is out.
    let land = full(kind_at(w, under)) || kind_at(w, under) == Some(BlockKind::SoulSand);
    body.on_ground && !body.in_water && !body.eye_in_water && land
}

/// The eyes in a full block (vanilla's `isInWall` takes the eye's cell).
pub fn eye_in_wall(w: &World, body: &physics::Body) -> bool {
    let eye = (
        body.pos[0].floor() as i32,
        (body.pos[1] + physics::EYE_HEIGHT).floor() as i32,
        body.pos[2].floor() as i32,
    );
    full(kind_at(w, eye))
}

/// Off the ground with water in the body or in the cells at or under the feet.
fn afloat(w: &World, body: &physics::Body) -> bool {
    let (x, y, z) = feet_cell(body.pos);
    !body.on_ground && (body.in_water || is_water(w, (x, y, z)) || is_water(w, (x, y - 1, z)))
}

impl Traps {
    /// The trap this tick (clojurecraft's `trapped-tick`).
    pub fn tick(&mut self, w: &World, body: &physics::Body, door: bool) -> Option<TrapKind> {
        let at_door = door && self.door_at(w, feet_cell(body.pos)).is_some();
        self.wet = if body.eye_in_water { self.wet + 1 } else { 0 };
        // Issue 71: a route may swim; afloat with the eyes out and swimming on is no trap (the
        // eyes under still are, and the air rule watches the air).
        let swim_on = !body.eye_in_water && body.vel[0].hypot(body.vel[2]) >= SWIM_PACE;
        // Issue 73: seated in a boat the feet are over water but the body is dry; a ride is no
        // trap, and a ride of 600 ticks would spring the soak trap mid-crossing.
        let floating = w.riding.is_none() && afloat(w, body);
        self.swimming = if floating && swim_on {
            self.swimming + 1
        } else {
            0
        };
        // Swimming on holds the count (never clears it): a body that swims a little and floats
        // a little in a pocket with no way out still springs the trap.
        self.afloat = match (floating, swim_on) {
            (false, _) => 0,
            (true, true) => self.afloat,
            (true, false) => self.afloat + 1,
        };
        self.dry = if dry_land(w, body) { self.dry + 1 } else { 0 };
        // Cleared only by dry land: a bob out of the water at the surface holds the count.
        self.soaked = if self.dry > 0 {
            0
        } else if (body.in_water && w.riding.is_none()) || floating {
            self.soaked + 1
        } else {
            self.soaked
        };
        let held = self
            .kind
            .filter(|k| trap_held(*k, self.dry, self.wall_clears));
        // Counted: a wall trap that would have been held with no dry land under the feet.
        if self.kind == Some(TrapKind::Wall)
            && held.is_none()
            && self.dry < DRY_TICKS_TO_CLEAR
            && !eye_in_wall(w, body)
        {
            self.walls_cleared += 1;
        }
        self.kind = if body.in_lava || at_door {
            Some(TrapKind::Lava)
        } else if self.wet >= TRAP_AFTER_TICKS
            || self.afloat >= AFLOAT_AFTER_TICKS
            || self.soaked >= SOAK_AFTER_TICKS
        {
            Some(TrapKind::Water)
        } else if touching_fire(w, body.pos) {
            Some(TrapKind::Fire)
        } else if eye_in_wall(w, body) {
            Some(TrapKind::Wall)
        } else {
            held
        };
        self.kind
    }
}

/// An escape in hand.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Escape {
    pub kind: TrapKind,
    /// The cell the feet are headed for: a bank, footing, or a notch being cut.
    pub target: Option<Cell>,
    pub refused: Vec<Cell>,
    /// Banks refused for a ledge on the way (issue 326).
    #[serde(default)]
    pub ledges: u32,
    /// Issue 186: the burrow in hand, the burrows tried, and the searches with no bank or notch
    /// from one feet cell (`burrow_dir`).
    #[serde(default)]
    pub burrow: Option<Burrow>,
    #[serde(default)]
    pub burrows: u32,
    #[serde(default)]
    pub nowhere: u32,
    #[serde(default)]
    pub nowhere_at: Option<Cell>,
    /// The best distance to the target so far, and when.
    pub best: f64,
    pub best_at: u64,
    pub next_search: u64,
    /// A block being dug out of the way, and the notch's cells still to dig.
    pub dig: Option<Dig>,
    #[serde(default)]
    pub queue: Vec<Cell>,
    pub digs: u32,
    pub started: u64,
    pub yaw: f64,
    /// A bucket being filled before the swim out (wall 10), and whether one was tried.
    #[serde(default)]
    pub fill: Option<Box<crate::scoop::Scoop>>,
    #[serde(default)]
    pub fill_tried: bool,
    /// Seals sent over the head against water pouring down a shaft (wall 11), and the last one.
    #[serde(default)]
    pub seals: u32,
    #[serde(default)]
    pub sealed_at: u64,
    /// What the escape chose and why, the last `TRAIL` entries: printed when it stalls (an escape
    /// held 25,000 ticks beside a dry cell with nothing in the ledger to say why: race 45085497535).
    #[serde(default)]
    pub trail: Vec<String>,
    /// How many long-escape reports the planner has written (one each `ESCAPE_REPORT_TICKS`).
    #[serde(default)]
    pub reports: u64,
    /// Far banks chosen (issue 73: none within `BANK_RADIUS`, no notch), and searches that found
    /// none and swam on: counted in the report, so the ledger shows the path firing.
    #[serde(default)]
    pub far: u32,
    #[serde(default)]
    pub swum_on: u32,
    /// Searches whose nearest standable cell by the routes' classes was a water plant's, passed
    /// over (ready-escape.md wall 1): counted in the report, the first noted.
    #[serde(default)]
    pub plant_banks: u32,
    /// Wall cells dug toward a refused bank with open space behind them (ready-escape.md wall 2):
    /// counted in the report, each noted.
    #[serde(default)]
    pub doors: u32,
    /// Ticks sunk toward a near bank under the feet (ready-escape.md wall 3): counted in the
    /// report, the first noted.
    #[serde(default)]
    pub sinks: u32,
    /// Issue 172: cells dug beside the feet into a water column open to the air, the body boxed
    /// with no bank, notch or swim to air (each noted).
    #[serde(default)]
    pub water_doors: u32,
    /// pocket-lid: the switch (`[survival] escape_pocket_lid`), and lids dug out of an air pocket
    /// under water open to the sky (each noted).
    #[serde(default)]
    pub pocket_lid_on: bool,
    #[serde(default)]
    pub pocket_lids: u32,
    /// The lava door that started a lava escape, and the health then (`Traps::fled_unsealed`).
    #[serde(default)]
    pub door: Option<Cell>,
    #[serde(default)]
    pub health: Option<f32>,
    /// Issue 172: lids dug over the feet's column because they stood in the lift's way, and ticks
    /// jump was held to rise to the lift's height where issue 71 let it go. Both counted in the
    /// report, and each path's first firing noted (`notes`).
    #[serde(default)]
    pub lids: u32,
    #[serde(default)]
    pub rises: u32,
    /// Issue 176: ticks with no bank or notch, the eyes under water shut overhead, the rise
    /// refused (the first noted; the count in the report).
    #[serde(default)]
    pub sealed: u32,
    /// Water band (race 47846948085): ticks a seal was passed over, the water over the head a
    /// still pool's source with air straight up (the first noted).
    #[serde(default)]
    pub pools: u32,
    /// Ledger notes ("what", "why") for the planner to write and clear.
    #[serde(default)]
    pub notes: Vec<(String, String)>,
}

/// Seals tried before the escape goes on without one.
pub const MAX_SEALS: u32 = 6;
/// Ticks between two seals: the block update arrives in a tick or two.
pub const SEAL_EVERY_TICKS: u64 = 10;
/// Blocks a seal is made of, the commonest first: what a digging bot carries.
const SEAL_BLOCKS: &[data::ItemKind] = &[
    data::ItemKind::Cobblestone,
    data::ItemKind::CobbledDeepslate,
    data::ItemKind::Dirt,
    data::ItemKind::Andesite,
    data::ItemKind::Granite,
    data::ItemKind::Diorite,
    data::ItemKind::Netherrack,
];

/// Water over the cell, or past it on the far side from the bot (`away`, a unit step): digging
/// it lets more in (wall 11). The bot's own wet cells on the near side do not count.
fn holds_back_water(w: &World, (x, y, z): Cell, (ax, ay, az): Cell) -> bool {
    is_water(w, (x, y + 1, z)) || is_water(w, (x + ax, y + ay, z + az))
}

/// The cell to steer at on the way to `target` from `feet`: the target itself when it is straight
/// along x or z, else the cardinal neighbour toward it that `open` passes (the larger step first),
/// so a diagonal is taken round a corner. Neither open: the target, as before.
pub fn waypoint(feet: Cell, target: Cell, open: impl Fn(Cell) -> bool) -> Cell {
    let (dx, dz) = (target.0 - feet.0, target.2 - feet.2);
    if dx == 0 || dz == 0 {
        return target;
    }
    let along_x = (feet.0 + dx.signum(), feet.1, feet.2);
    let along_z = (feet.0, feet.1, feet.2 + dz.signum());
    let order = if dx.abs() >= dz.abs() {
        [along_x, along_z]
    } else {
        [along_z, along_x]
    };
    order.into_iter().find(|c| open(*c)).unwrap_or(target)
}

/// On the way to a diagonal `target`, a cardinal cell toward it the feet fit (not full) but the
/// head does not: its head-height block, to dig so the way round the corner is two high, never
/// one holding water back (blaze wall 14: the only way to the dry cell was a one-high stream).
pub fn corner_head(
    feet: Cell,
    target: Cell,
    full_at: impl Fn(Cell) -> bool,
    holds_back: impl Fn(Cell, Cell) -> bool,
) -> Option<Cell> {
    let (x, y, z) = feet;
    let (sx, sz) = ((target.0 - x).signum(), (target.2 - z).signum());
    if sx == 0 || sz == 0 {
        return None;
    }
    [((x + sx, y, z), (sx, 0, 0)), ((x, y, z + sz), (0, 0, sz))]
        .into_iter()
        .find_map(|(c, away)| {
            let head = (c.0, c.1 + 1, c.2);
            (!full_at(c) && full_at(head) && !holds_back(head, away)).then_some(head)
        })
}

/// Water band (race 47846948085): `over` is a water source (level 0, so no pour) and the first
/// cell up its column that is not water is air the bot knows, within `SURFACE_SEARCH`: a still
/// pool's column, the way out. Known air only: `end::air_straight_up` takes an unknown cell or a
/// column past its reach for open, and under a sealed aquifer that let the pool in over a bot
/// that drowned at its stone roof (race 47946011097 lane 1 bot 3, (-143, 28 to 32, -234)).
fn still_pool_over(w: &World, over: Cell) -> bool {
    w.fluid(over.0, over.1, over.2)
        .is_some_and(|f| f.level == 0)
        && (1..SURFACE_SEARCH)
            .map(|d| (over.0, over.1 + d, over.2))
            .find(|c| !is_water(w, *c))
            .is_some_and(|c| matches!(kind_at(w, c), Some(BlockKind::Air | BlockKind::CaveAir)))
}

/// Water band (race 47846948085 lane 0, jungle, all four bots for 20,000 ticks): afloat under a
/// lid over the head (the escape's own seal, water over it so `lift_lid` keeps it), the body can
/// neither rise nor step: the way out is a water column one cardinal step over, its floor a block
/// higher than the feet's (deepslate at (-81, -3, -286) beside the feet (-81, -3, -287), the lid at
/// (-81, -1, -287), water from y -2 up). The step needs the feet a cell up, the lid holds the head
/// down, so every bank was refused in turn. The block at the feet's level one step toward
/// `target` is dug when the two cells over it are open: the water over it is the pool the body is
/// already in. Larger step first, as `waypoint` turns.
pub fn pinned_step(feet: Cell, target: Cell, full_at: impl Fn(Cell) -> bool) -> Option<Cell> {
    let (x, y, z) = feet;
    if !full_at((x, y + 2, z)) {
        return None;
    }
    let (dx, dz) = (target.0 - x, target.2 - z);
    let along_x = (dx.signum(), 0);
    let along_z = (0, dz.signum());
    let order = if dx.abs() >= dz.abs() {
        [along_x, along_z]
    } else {
        [along_z, along_x]
    };
    order
        .into_iter()
        .filter(|s| *s != (0, 0))
        .map(|(sx, sz)| (x + sx, y, z + sz))
        .find(|c| full_at(*c) && !full_at((c.0, c.1 + 1, c.2)) && !full_at((c.0, c.1 + 2, c.2)))
}

/// Ready-escape wall 2: a cardinal wall beside the feet toward `target`, one cell thick with open
/// space behind it at the feet's height, the larger step first: its head-height cell, then its
/// feet's, whichever is full first. The shore gear snapshot held bots 13,000 to 22,700 ticks in a
/// pocket at (-57, 35, 390) whose diagonal wall cell had the lake on top, so `in_the_way` refused
/// it and every bank with it, while the dry cave was one stone block west. Never a cell holding
/// water back, never with water or lava past it (`open_past` says the far cell is neither).
pub fn wall_door(
    feet: Cell,
    target: Cell,
    full_at: impl Fn(Cell) -> bool,
    open_past: impl Fn(Cell) -> bool,
    holds_back: impl Fn(Cell, Cell) -> bool,
) -> Option<Cell> {
    let (x, y, z) = feet;
    let (dx, dz) = (target.0 - x, target.2 - z);
    let (sx, sz) = (dx.signum(), dz.signum());
    let steps = if dx.abs() >= dz.abs() {
        [(sx, 0), (0, sz)]
    } else {
        [(0, sz), (sx, 0)]
    };
    steps
        .into_iter()
        .filter(|s| *s != (0, 0))
        .find_map(|(ax, az)| {
            let foot = (x + ax, y, z + az);
            let head = (x + ax, y + 1, z + az);
            let past = (x + 2 * ax, y, z + 2 * az);
            let past_head = (x + 2 * ax, y + 1, z + 2 * az);
            let away = (ax, 0, az);
            let ok = (full_at(foot) || full_at(head))
                && !full_at(past)
                && open_past(past)
                && open_past(past_head)
                && !holds_back(foot, away)
                && !holds_back(head, away);
            ok.then(|| if full_at(head) { head } else { foot })
        })
}

/// Issue 172: water doors an escape digs at most.
pub const MAX_WATER_DOORS: u32 = 4;

/// Issue 172: a full cell beside `feet` (cardinal, at the feet's height) whose cell over it is
/// water open straight up to the air (`open_up`, from that water cell): dug, the body steps into
/// a column it swims up. The first such side, east, west, south, north.
pub fn water_door(
    feet: Cell,
    full_at: impl Fn(Cell) -> bool,
    water_at: impl Fn(Cell) -> bool,
    open_up: impl Fn(Cell) -> bool,
) -> Option<Cell> {
    let (x, y, z) = feet;
    [(1, 0), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .map(|(dx, dz)| (x + dx, y, z + dz))
        .find(|c| {
            let over = (c.0, c.1 + 1, c.2);
            full_at(*c) && water_at(over) && open_up(over)
        })
}

/// pocket-lid: cells of water over the lid looked through for an ice cap (a river's depth).
pub const ICE_CAP_CELLS: i32 = 8;

/// pocket-lid: the water straight up from `c` ends under one cell of ice with air over it: a
/// frozen river. Ice broken by hand over water turns to water, so the column is a way up as an
/// open one is. Race 50753790137 b10 (probes 50765399428, 50767030602): the pocket under
/// (60, 58, -21), water from y 59 to 61, ice at y 62, air over it; `end::air_straight_up` says
/// shut and the lid stayed, 24,000 ticks to no-progress. Pure.
pub fn ice_cap_up(c: Cell, kind_at: impl Fn(Cell) -> Option<BlockKind>) -> bool {
    (1..=ICE_CAP_CELLS)
        .map(|d| (c.0, c.1 + d, c.2))
        .find(|p| {
            !matches!(
                kind_at(*p),
                Some(BlockKind::Water | BlockKind::BubbleColumn)
            )
        })
        .is_some_and(|p| {
            kind_at(p) == Some(BlockKind::Ice)
                && matches!(
                    kind_at((p.0, p.1 + 1, p.2)),
                    Some(BlockKind::Air | BlockKind::CaveAir)
                )
        })
}

/// pocket-lid: lids an escape digs out of an air pocket at most.
pub const MAX_POCKET_LIDS: u32 = 2;

/// pocket-lid: the feet in water, the head in an air pocket, a full block over the head and over
/// that water open straight up to the air (`open_up`): the lid, which dug lets the body swim up
/// the column. Pure.
pub fn pocket_lid(
    feet: Cell,
    full_at: impl Fn(Cell) -> bool,
    water_at: impl Fn(Cell) -> bool,
    open_up: impl Fn(Cell) -> bool,
) -> Option<Cell> {
    let (x, y, z) = feet;
    let head = (x, y + 1, z);
    let lid = (x, y + 2, z);
    let over = (x, y + 3, z);
    (water_at(feet)
        && !water_at(head)
        && !full_at(head)
        && full_at(lid)
        && water_at(over)
        && open_up(over))
    .then_some(lid)
}

/// Issue 186: searches with no bank or notch from one feet cell before the burrow (100 ticks at
/// `SEARCH_EVERY_TICKS`; the bots of the issue trod on for 21,000).
pub const BURROW_AFTER: u32 = 5;
/// Issue 186: burrows an escape tries at most.
pub const MAX_BURROWS: u32 = 2;
/// Issue 186: ticks a burrow may take: four digs, each up to 300 ticks afloat with a stone
/// pickaxe on stone (five times the time off the ground, five more with the eyes under), a
/// two-cell walk, two seals.
pub const BURROW_TICKS: u64 = 2400;
/// Issue 186: clicks a burrow's door seal may take.
pub const MAX_BURROW_CLICKS: u32 = 12;

/// Issue 186: a burrow in hand: two cells into dry rock from `from` along `dir`, then the door
/// (the first cell) shut behind the body.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Burrow {
    pub from: Cell,
    pub dir: (i32, i32),
    pub since: u64,
    /// The body stands in the far cell: the door is being shut.
    pub sealing: bool,
    pub clicks: u32,
}

impl Burrow {
    /// The door's two cells (feet, head), then the far cell's.
    pub fn cells(&self) -> [Cell; 4] {
        let (x, y, z) = self.from;
        let (dx, dz) = self.dir;
        [
            (x + dx, y, z + dz),
            (x + dx, y + 1, z + dz),
            (x + 2 * dx, y, z + 2 * dz),
            (x + 2 * dx, y + 1, z + 2 * dz),
        ]
    }
}

/// Issue 186 (race 48815558272 lane 4 bot 9, `why` at 30000, probe 48960088749: afloat at
/// (-167.50, 47.20, -483.30) in a flooded shaft of its own stairs under a frozen ocean, its own
/// seal over the head, no bank or notch for 21,000 ticks with a pickaxe and 149 cobblestone held):
/// the way out of a flooded pocket with nowhere to swim is into the rock. A cardinal direction
/// from `feet` whose next two cells, each two high, are rock or dry air (`full_at`, `open_at`:
/// known, not full, no fluid), with a full floor, a full roof that does not fall (`falls_at`:
/// gravel or sand, which would drop into the cell dug under it), and no fluid (`wet_at`) beside,
/// over or past any of them, the body's own two cells aside. East, west, south, north.
pub fn burrow_dir(
    feet: Cell,
    full_at: impl Fn(Cell) -> bool,
    open_at: impl Fn(Cell) -> bool,
    falls_at: impl Fn(Cell) -> bool,
    wet_at: impl Fn(Cell) -> bool,
) -> Option<(i32, i32)> {
    let (x, y, z) = feet;
    let own = [(x, y, z), (x, y + 1, z)];
    [(1, 0), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .find(|(dx, dz)| {
            let b = Burrow {
                from: feet,
                dir: (*dx, *dz),
                since: 0,
                sealing: false,
                clicks: 0,
            };
            let cells = b.cells();
            cells.iter().all(|c| {
                let beside = [
                    (c.0 + 1, c.1, c.2),
                    (c.0 - 1, c.1, c.2),
                    (c.0, c.1 + 1, c.2),
                    (c.0, c.1 - 1, c.2),
                    (c.0, c.1, c.2 + 1),
                    (c.0, c.1, c.2 - 1),
                ];
                (full_at(*c) || open_at(*c))
                    && !beside.iter().any(|n| !own.contains(n) && wet_at(*n))
            }) && [cells[0], cells[2]]
                .iter()
                .all(|c| full_at((c.0, c.1 - 1, c.2)))
                && [cells[1], cells[3]].iter().all(|c| {
                    let roof = (c.0, c.1 + 1, c.2);
                    full_at(roof) && !falls_at(roof)
                })
                && cells.iter().any(|c| full_at(*c))
        })
}

/// Ready-escape wall 3: a bank to sink to, not swim at: its floor's cell under the feet's and
/// within `LOW_BANK_REACH` on the plane (`flat`).
pub fn sinks_to(feet: Cell, target: Cell, flat: f64) -> bool {
    target.1 < feet.1 && flat <= LOW_BANK_REACH
}

/// Issue 172: the block over the feet's own column in the way of a climb to `target` above the
/// feet: the lowest full cell from the head up to the target's head height. The lift out of water
/// (`physics::OUT_OF_LIQUID_IMPULSE`) asks the box `physics::BANK_PROBE` up free of solids, and a
/// step onto the bank lifts the head a cell over the target's floor, so the feet's column needs
/// the room the target has. Race 47626280828: 10 bots afloat under a roof two cells over the
/// water (lane 0 bot 5: water at y 37, stone at (22, 39, -99), banks at y 38 refused in turn for
/// 24,000 ticks; lane 4 bot 11: a two-high tunnel, a ledge a cell up). Never one holding water back.
pub fn lift_lid(
    feet: Cell,
    target: Cell,
    full_at: impl Fn(Cell) -> bool,
    holds_back: impl Fn(Cell, Cell) -> bool,
) -> Option<Cell> {
    let (x, y, z) = feet;
    if target.1 <= y {
        return None;
    }
    (y + 1..=target.1 + 1)
        .map(|h| (x, h, z))
        .find(|c| full_at(*c))
        .filter(|c| !holds_back(*c, (0, 1, 0)))
}

/// Issue 172: the feet too low for the lift: the box `physics::BANK_PROBE` up still reaches into
/// the water's cells (vanilla's `containsAnyLiquid` takes whole cells), so the lift cannot fire
/// however the body presses. `top` is the first cell over the feet that is not water.
pub fn under_lift(feet_y: f64, top: i32) -> bool {
    feet_y + physics::BANK_PROBE < f64::from(top)
}

/// A full block beside `target` to click, and the face of it that looks at `target` (faces as
/// the protocol numbers them: 0 down, 1 up, 2 north, 3 south, 4 west, 5 east). Never the cell
/// under `target`: that is the head.
pub fn against(target: Cell, full_at: impl Fn(Cell) -> bool) -> Option<(Cell, i8)> {
    let (x, y, z) = target;
    [
        ((x, y + 1, z), 0),
        ((x + 1, y, z), 4),
        ((x - 1, y, z), 5),
        ((x, y, z + 1), 2),
        ((x, y, z - 1), 3),
    ]
    .into_iter()
    .find(|(c, _)| full_at(*c))
}

/// Afloat with an empty bucket and no water bucket: the water the bot came for is here, so it
/// fills one before swimming out (blaze.md wall 10).
pub fn wants_fill(w: &World) -> bool {
    fill_wanted(&crate::held(w))
}

/// The rule over what is held: an empty bucket, and no water bucket yet.
pub fn fill_wanted(held: &crate::make::Counts) -> bool {
    let n = |k: data::ItemKind| held.get(&k).copied().unwrap_or(0);
    n(data::ItemKind::Bucket) >= 1 && n(data::ItemKind::WaterBucket) == 0
}

/// The cell `c`'s distance to the feet: on the plane, plus how far it is above them.
fn distance(pos: [f64; 3], (x, y, z): Cell) -> f64 {
    let dx = f64::from(x) + 0.5 - pos[0];
    let dz = f64::from(z) + 0.5 - pos[2];
    (dx * dx + dz * dz).sqrt() + (f64::from(y) - pos[1]).max(0.0)
}

/// The first cell over the feet's column that is not water: the water's surface.
fn surface(w: &World, (x, y, z): Cell) -> i32 {
    (y..y + SURFACE_SEARCH)
        .find(|yy| !is_water(w, (x, *yy, z)))
        .unwrap_or(y)
}

/// Cells within `r` on the plane, nearest first, at heights `ys`.
fn around((x, _, z): Cell, r: i32, ys: std::ops::RangeInclusive<i32>) -> Vec<Cell> {
    let mut v: Vec<Cell> = (-r..=r)
        .flat_map(|dx| (-r..=r).map(move |dz| (dx, dz)))
        .filter(|(dx, dz)| dx * dx + dz * dz <= r * r)
        .flat_map(|(dx, dz)| ys.clone().map(move |y| (x + dx, y, z + dz)))
        .collect();
    v.sort_by_key(|(cx, cy, cz)| ((cx - x).pow(2) + (cz - z).pow(2), -cy));
    v
}

impl Escape {
    pub fn new(kind: TrapKind, w: &World, tick: u64) -> Self {
        Self {
            kind,
            target: None,
            refused: Vec::new(),
            best: f64::MAX,
            best_at: tick,
            next_search: tick,
            dig: None,
            queue: Vec::new(),
            digs: 0,
            started: tick,
            yaw: w.player.yaw.into(),
            fill: None,
            fill_tried: false,
            seals: 0,
            sealed_at: 0,
            trail: Vec::new(),
            reports: 0,
            far: 0,
            swum_on: 0,
            door: None,
            health: w.player.health,
            lids: 0,
            rises: 0,
            sealed: 0,
            pools: 0,
            notes: Vec::new(),
            plant_banks: 0,
            doors: 0,
            sinks: 0,
            water_doors: 0,
            pocket_lid_on: false,
            pocket_lids: 0,
            ledges: 0,
            burrow: None,
            burrows: 0,
            nowhere: 0,
            nowhere_at: None,
        }
    }

    /// A swim off an island (issue 13b): the escape's swimming, held on dry footing across the
    /// water, between `SWIM_FROM` and `SWIM_TO` blocks away on the plane, the nearest first.
    pub fn swim(w: &World, tick: u64) -> Option<Self> {
        let body = w.body?;
        let feet = feet_cell(body.pos);
        let mut e = Self::new(TrapKind::Water, w, tick);
        let cells: Vec<Cell> = around(feet, SWIM_TO, feet.1 - 3..=feet.1 + 2)
            .into_iter()
            .filter(|(x, _, z)| (x - feet.0).pow(2) + (z - feet.2).pow(2) >= SWIM_FROM * SWIM_FROM)
            .collect();
        e.target = Some(e.footing(w, cells)?);
        Some(e)
    }

    /// The nearest standable cell from `cells` not refused, with no water plant at the feet or
    /// the head (ready-escape.md wall 1: a seagrass cell is a lake's floor, not a bank).
    fn footing(&self, w: &World, cells: Vec<Cell>) -> Option<Cell> {
        let mut c = Cells::new(w);
        cells.into_iter().find(|cell| {
            !self.refused.contains(cell)
                && !is_water(w, *cell)
                && !is_water(w, (cell.0, cell.1 + 1, cell.2))
                && c.standable(*cell)
        })
    }

    /// Ready-escape wall 1: the cell the bank search took before water plants were water, when it
    /// is nearer than the bank now chosen (or there is none), counted and the first noted.
    fn count_plant_bank(&mut self, w: &World, feet: Cell, bank: Option<Cell>) {
        let top = surface(w, feet);
        let mut c = Cells::new(w);
        let plant = around(feet, BANK_RADIUS, top - BANK_DROP..=top + BANK_RISE)
            .into_iter()
            .take_while(|cell| Some(*cell) != bank)
            .find(|cell| {
                !self.refused.contains(cell)
                    && (is_water(w, *cell) || is_water(w, (cell.0, cell.1 + 1, cell.2)))
                    && c.standable(*cell)
            });
        let Some(p) = plant else {
            return;
        };
        self.plant_banks += 1;
        if self.plant_banks == 1 {
            self.notes.push((
                "escape: seagrass is no bank".to_owned(),
                format!("a water plant at {p:?} passed over from {feet:?}; bank {bank:?}"),
            ));
        }
    }

    fn bank(&self, w: &World, feet: Cell) -> Option<Cell> {
        let top = surface(w, feet);
        self.footing(
            w,
            around(feet, BANK_RADIUS, top - BANK_DROP..=top + BANK_RISE),
        )
    }

    /// The nearest standable dry cell past `BANK_RADIUS` and within `FAR_BANK_RADIUS`, at the
    /// bank's heights. A standable cell has air over its floor, so its top face is seen: no
    /// X-ray.
    fn far_bank(&self, w: &World, feet: Cell) -> Option<Cell> {
        let top = surface(w, feet);
        let near = BANK_RADIUS * BANK_RADIUS;
        self.footing(
            w,
            around(feet, FAR_BANK_RADIUS, top - BANK_DROP..=top + BANK_RISE)
                .into_iter()
                .filter(|(x, _, z)| (x - feet.0).pow(2) + (z - feet.2).pow(2) > near)
                .collect(),
        )
    }

    /// A wall to notch: a cell at the water's surface, beside water, with a full floor, whose
    /// two cells hold something to dig and no fluid; the one quickest to break with what is held
    /// (dirt before stone by hand), then the nearest.
    fn notch(&self, w: &World, feet: Cell) -> Option<(Cell, Vec<Cell>)> {
        let top = surface(w, feet);
        let mut c = Cells::new(w);
        let held = crate::dig::held_item(w);
        let cost = |cells: &[Cell]| -> u64 {
            cells
                .iter()
                .map(|k| {
                    kind_at(w, *k)
                        .and_then(|b| crate::dig::break_ticks(b, held, false, false))
                        .unwrap_or(u64::MAX / 4)
                })
                .sum()
        };
        let mut found: Vec<(u64, usize, Cell, Vec<Cell>)> = around(feet, NOTCH_RADIUS, top..=top)
            .into_iter()
            .filter(|cell| !self.refused.contains(cell))
            .filter_map(|(x, y, z)| {
                let beside_water = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(dx, dz)| {
                    is_water(w, (x + dx, y, z + dz)) || is_water(w, (x + dx, y - 1, z + dz))
                });
                let cells = [(x, y, z), (x, y + 1, z)];
                // Never a cell holding water back: over it, or beside it on the level. Dug, it
                // floods the notch, and a body in water on the notch's floor is never on dry land
                // (race 45343519424 lane 2: the aquifer round (42, 55, -136) stood at three heights).
                let wet = |(kx, ky, kz): Cell| {
                    [(0, 1, 0), (1, 0, 0), (-1, 0, 0), (0, 0, 1), (0, 0, -1)]
                        .iter()
                        .any(|(dx, dy, dz)| is_water(w, (kx + dx, ky + dy, kz + dz)))
                };
                let ok = beside_water
                    && !cells.iter().any(|k| wet(*k))
                    && c.floor((x, y - 1, z))
                    && cells
                        .iter()
                        .all(|k| matches!(c.at(*k), Class::Solid | Class::Clear | Class::Awkward));
                let dig: Vec<Cell> = cells
                    .iter()
                    .copied()
                    .filter(|k| c.at(*k) != Class::Clear)
                    .collect();
                (ok && !dig.is_empty()).then_some(((x, y, z), dig))
            })
            .enumerate()
            .map(|(i, (cell, dig))| (cost(&dig), i, cell, dig))
            .collect();
        found.sort_by_key(|(cost, i, _, _)| (*cost, *i));
        found
            .into_iter()
            .next()
            .map(|(_, _, cell, dig)| (cell, dig))
    }

    /// What the escape did, for the note at its end: how long, its seals and digs, its trail.
    pub fn report(&self) -> String {
        format!(
            "{} seals, {} digs, {} refused, {} far banks, {} swum on, {} lift lids, {} rise ticks, {} shut-overhead ticks, {} seagrass banks passed over, {} wall doors, {} sink ticks; trail: {}",
            self.seals,
            self.digs,
            self.refused.len(),
            self.far,
            self.swum_on,
            self.lids,
            self.rises,
            self.sealed,
            self.plant_banks,
            self.doors,
            self.sinks,
            if self.trail.is_empty() {
                "nothing chosen".to_owned()
            } else {
                self.trail.join(" / ")
            }
        )
    }

    fn trail(&mut self, tick: u64, what: String) {
        self.trail.push(format!("{tick} {what}"));
        if self.trail.len() > TRAIL {
            self.trail.remove(0);
        }
    }

    fn start_dig(&mut self, w: &World, cell: Cell, tick: u64) {
        self.trail(tick, format!("dig {cell:?}"));
        let mut d = Dig::new(w, cell, tick);
        // Nothing is collected on the way out.
        d.drop = None;
        self.dig = Some(d);
        self.digs += 1;
    }

    /// The block in the way: a lid over the head with the eyes under water, then the wall at
    /// head height one step toward the target.
    fn in_the_way(&self, w: &World, body: &physics::Body, target: Cell) -> Option<Cell> {
        let (x, y, z) = feet_cell(body.pos);
        let lid = (x, y + 2, z);
        // Never a block with water on it: a stair cut into an aquifer pours down the shaft, and
        // digging the lid let more in until the bot drowned (blaze.md wall 11: 4 of 12).
        if body.eye_in_water && full(kind_at(w, lid)) && !holds_back_water(w, lid, (0, 1, 0)) {
            return Some(lid);
        }
        let dx = (target.0 - x).signum();
        let dz = (target.2 - z).signum();
        [(x + dx, target.1 + 1, z + dz), (x + dx, y + 1, z + dz)]
            .into_iter()
            .find(|c| {
                full(kind_at(w, *c))
                    && *c != (target.0, target.1 - 1, target.2)
                    && !holds_back_water(w, *c, (dx, 0, dz))
            })
            .or_else(|| {
                corner_head(
                    (x, y, z),
                    target,
                    |c| full(kind_at(w, c)),
                    |c, away| holds_back_water(w, c, away),
                )
            })
            .or_else(|| {
                (body.in_water || afloat(w, body))
                    .then(|| {
                        lift_lid(
                            (x, y, z),
                            target,
                            |c| full(kind_at(w, c)),
                            |c, away| holds_back_water(w, c, away),
                        )
                    })
                    .flatten()
            })
            .or_else(|| {
                body.in_water
                    .then(|| pinned_step((x, y, z), target, |c| full(kind_at(w, c))))
                    .flatten()
            })
    }

    /// Issue 186: one tick of the burrow: `None` once it is over (shut, or given up).
    fn burrow_step(
        &mut self,
        w: &World,
        body: &physics::Body,
        tick: u64,
    ) -> Option<(Controls, Option<Act>)> {
        let b = self.burrow?;
        let [a1, a2, b1, b2] = b.cells();
        let give_up = |e: &mut Self, why: String| {
            e.notes
                .push((format!("escape: burrow given up from {:?}", b.from), why));
            e.trail(tick, "burrow given up".to_owned());
            e.burrow = None;
        };
        if tick.saturating_sub(b.since) > BURROW_TICKS {
            give_up(self, format!("{BURROW_TICKS} ticks and not shut in"));
            return None;
        }
        let still = Controls {
            yaw: self.yaw,
            pitch: None,
            ..Controls::default()
        };
        if b.sealing {
            // The door: the feet's cell on its floor, then the head's on that.
            let (cell, click) = if !full(kind_at(w, a1)) {
                (a1, (a1.0, a1.1 - 1, a1.2))
            } else if !full(kind_at(w, a2)) {
                (a2, a1)
            } else {
                self.notes.push((
                    format!("escape: burrow shut at {a1:?}"),
                    format!(
                        "in {b1:?} from {:?} after {} ticks, {} clicks",
                        b.from,
                        tick.saturating_sub(b.since),
                        b.clicks
                    ),
                ));
                self.trail(tick, format!("burrow shut at {a1:?}"));
                self.burrow = None;
                self.target = None;
                self.next_search = tick + SEARCH_EVERY_TICKS;
                return None;
            };
            if tick.saturating_sub(self.sealed_at) < SEAL_EVERY_TICKS {
                return Some((still, None));
            }
            if b.clicks >= MAX_BURROW_CLICKS {
                give_up(
                    self,
                    format!("the door {cell:?} not shut in {} clicks", b.clicks),
                );
                return None;
            }
            let item = SEAL_BLOCKS
                .iter()
                .copied()
                .find(|k| crate::held(w).get(k).copied().unwrap_or(0) > 0);
            let Some(item) = item else {
                give_up(self, "no block left for the door".to_owned());
                return None;
            };
            return Some(match crate::hold::toward(w, item) {
                crate::hold::Hold::Held => {
                    self.sealed_at = tick;
                    self.burrow = Some(Burrow {
                        clicks: b.clicks + 1,
                        ..b
                    });
                    (
                        still,
                        Some(Act::UseOn {
                            pos: BlockPos::new(click.0, click.1, click.2),
                            face: 1,
                        }),
                    )
                }
                crate::hold::Hold::Act(a) => (still, Some(a)),
                crate::hold::Hold::Wait => (still, None),
                crate::hold::Hold::Missing => {
                    give_up(self, "no block to hold for the door".to_owned());
                    return None;
                }
            });
        }
        // The head's cell before the feet's, the door before the far cell.
        if let Some(cell) = [a2, a1, b2, b1].into_iter().find(|c| full(kind_at(w, *c))) {
            self.start_dig(w, cell, tick);
            return Some(self.step(w, tick));
        }
        let centre = [f64::from(b1.0) + 0.5, body.pos[1], f64::from(b1.2) + 0.5];
        // How far into the far cell the body's centre is, along the burrow: 0.4 in, its box
        // (0.3 each way) is clear of the door's cell, which the server asks of a block laid there.
        let into = match b.dir {
            (1, _) => body.pos[0] - f64::from(b1.0),
            (-1, _) => f64::from(b1.0) + 1.0 - body.pos[0],
            (_, 1) => body.pos[2] - f64::from(b1.2),
            _ => f64::from(b1.2) + 1.0 - body.pos[2],
        };
        if feet_cell(body.pos) == b1 && into >= 0.4 {
            self.burrow = Some(Burrow { sealing: true, ..b });
            return Some((still, None));
        }
        self.yaw = yaw_to(body.pos, centre);
        Some((
            Controls {
                forward: true,
                // Afloat under the door's floor: up to it. On it or over it: walked, no jump (a
                // lid over the head holds a jump down, and the door is two high).
                jump: body.in_water && body.pos[1] < f64::from(a1.1) - 0.05,
                yaw: self.yaw,
                pitch: None,
                ..Controls::default()
            },
            None,
        ))
    }

    /// One tick: the controls and the act to send.
    pub fn step(&mut self, w: &World, tick: u64) -> (Controls, Option<Act>) {
        let Some(body) = w.body else {
            return (Controls::default(), None);
        };
        let feet = feet_cell(body.pos);
        // In the water the bot wanted: fill the bucket first, once, then swim out.
        if self.kind == TrapKind::Water && !self.fill_tried && wants_fill(w) {
            self.fill_tried = true;
            self.fill = crate::scoop::Scoop::from_here(w, tick).map(Box::new);
        }
        if let Some(s) = &mut self.fill {
            let (mut c, act, status) = s.step(w, tick);
            match status {
                crate::scoop::ScoopStatus::Running => {
                    // Keep the head up while aiming.
                    c.jump = body.in_water;
                    return (c, act);
                }
                crate::scoop::ScoopStatus::Done | crate::scoop::ScoopStatus::Failed(_) => {
                    self.fill = None;
                }
            }
        }
        // Water pouring down onto the head (a stair cut into an aquifer): put a held block into
        // the cell over the head, so the shaft drains instead of filling (blaze.md wall 11).
        let over = (feet.0, feet.1 + 2, feet.2);
        // Water band (race 47846948085, jungle): a still pool's source over the head with air
        // straight up is the way out, not a pour; sealed, it roofed three bots into the pool for
        // 21,700 ticks. A flowing cell (a pour) or a source under rock (an aquifer) is sealed.
        let pool = self.kind == TrapKind::Water
            && body.eye_in_water
            && is_water(w, over)
            && SEAL_BLOCKS
                .iter()
                .any(|k| crate::held(w).get(k).copied().unwrap_or(0) > 0)
            && still_pool_over(w, over);
        if pool {
            self.pools += 1;
            if self.pools == 1 {
                self.notes.push((
                    format!("escape: no seal under a pool's source at {over:?}"),
                    format!("air straight up from {feet:?}; the column is the way out"),
                ));
            }
        }
        if self.kind == TrapKind::Water
            && body.eye_in_water
            && is_water(w, over)
            && !pool
            && self.seals < MAX_SEALS
            && tick.saturating_sub(self.sealed_at) >= SEAL_EVERY_TICKS
            && let Some(item) = SEAL_BLOCKS
                .iter()
                .copied()
                .find(|k| crate::held(w).get(k).copied().unwrap_or(0) > 0)
            && let Some((click, face)) = against(over, |c| full(kind_at(w, c)))
        {
            // Still: a jump lifts the body into the cell sealed, and the server refuses it.
            let up = Controls::default();
            match crate::hold::toward(w, item) {
                crate::hold::Hold::Held => {
                    self.seals += 1;
                    self.trail(tick, format!("seal {over:?} on {click:?} face {face}"));
                    self.sealed_at = tick;
                    return (
                        up,
                        Some(Act::UseOn {
                            pos: BlockPos::new(click.0, click.1, click.2),
                            face,
                        }),
                    );
                }
                crate::hold::Hold::Act(a) => return (up, Some(a)),
                crate::hold::Hold::Wait => return (up, None),
                crate::hold::Hold::Missing => {}
            }
        }
        // Lava at the door and the body not yet in it: a held block into that cell (wall 22).
        if self.kind == TrapKind::Lava
            && !body.in_lava
            && self.seals < MAX_LAVA_SEALS
            && let Some(door) = lava_door_at(w, feet)
            && let Some(item) = SEAL_BLOCKS
                .iter()
                .copied()
                .find(|k| crate::held(w).get(k).copied().unwrap_or(0) > 0)
            && let Some((click, face)) = against(door, |c| full(kind_at(w, c))).or_else(|| {
                let under = (door.0, door.1 - 1, door.2);
                (under != (feet.0, feet.1 + 1, feet.2) && full(kind_at(w, under)))
                    .then_some((under, 1))
            })
        {
            let still = Controls::default();
            if tick.saturating_sub(self.sealed_at) < SEAL_EVERY_TICKS {
                return (still, None);
            }
            match crate::hold::toward(w, item) {
                crate::hold::Hold::Held => {
                    self.seals += 1;
                    self.trail(tick, format!("seal lava {door:?} on {click:?} face {face}"));
                    self.sealed_at = tick;
                    return (
                        still,
                        Some(Act::UseOn {
                            pos: BlockPos::new(click.0, click.1, click.2),
                            face,
                        }),
                    );
                }
                crate::hold::Hold::Act(a) => return (still, Some(a)),
                crate::hold::Hold::Wait => return (still, None),
                crate::hold::Hold::Missing => {}
            }
        }
        if let Some(d) = &mut self.dig {
            let (mut c, act, status) = d.step(w, tick);
            // Keep the head up while digging out of water. A burrow's digs (issue 186) are from
            // the floor when the eyes are out: afloat a block breaks five times slower.
            c.jump = if self.burrow.is_some() {
                body.eye_in_water
            } else {
                body.in_water
            };
            match status {
                DigStatus::Running => return (c, act),
                DigStatus::Done | DigStatus::Failed(_) => {
                    self.dig = None;
                    // A cell that will not break: refuse where it led, look again.
                    if matches!(status, DigStatus::Failed(_))
                        && let Some(t) = self.target.take()
                    {
                        self.refused.push(t);
                        self.trail(tick, format!("dig failed; refused {t:?}"));
                        self.queue.clear();
                        self.next_search = tick;
                    }
                    self.best = f64::MAX;
                    self.best_at = tick;
                    if act.is_some() {
                        return (c, act);
                    }
                }
            }
        }
        // Issue 186: the burrow in hand: its cells dug, walked into, the door shut behind.
        if self.burrow.is_some()
            && let Some(out) = self.burrow_step(w, &body, tick)
        {
            return out;
        }
        // A notch's cells are dug from the surface, the eyes out of the water: under it the
        // break time is five times longer (the queue waits while the body rises).
        if !body.eye_in_water
            && let Some(next) = self.queue.pop()
        {
            self.start_dig(w, next, tick);
            return self.step(w, tick);
        }
        // In a wall: dig the eye's cell, then the feet's, nothing collected.
        if self.kind == TrapKind::Wall {
            let eye = (
                feet.0,
                (body.pos[1] + physics::EYE_HEIGHT).floor() as i32,
                feet.2,
            );
            let cell = [eye, feet].into_iter().find(|c| full(kind_at(w, *c)));
            if let Some(c) = cell {
                self.start_dig(w, c, tick);
                return self.step(w, tick);
            }
            return (Controls::default(), None);
        }
        if self.target.is_none() && tick >= self.next_search {
            self.next_search = tick + SEARCH_EVERY_TICKS;
            // A bank refused (no nearer, nothing on the way it may dig) is past a swim's reach:
            // a notch beside the body comes before the next bank. With a bank within reach on
            // record the list never ran out, and the notch was never cut (race 45343519424 lane
            // 2: nine banks 12 blocks off through stone holding water back, refused in turn
            // and the list cleared, from tick 14,780 to the run's end).
            let notch_first = (self.kind == TrapKind::Water && !self.refused.is_empty())
                .then(|| self.notch(w, feet))
                .flatten();
            if let Some((cell, _)) = &notch_first {
                self.trail(
                    tick,
                    format!(
                        "notch before another bank at {cell:?}: {} banks refused",
                        self.refused.len()
                    ),
                );
            }
            self.target = match self.kind {
                TrapKind::Water if notch_first.is_some() => None,
                TrapKind::Water => {
                    let bank = self.bank(w, feet);
                    self.count_plant_bank(w, feet, bank);
                    bank
                }
                TrapKind::Lava => {
                    self.footing(w, around(feet, FLEE_RADIUS, feet.1 - 1..=feet.1 + 2))
                }
                TrapKind::Fire => {
                    self.footing(w, around(feet, FIRE_RADIUS, feet.1 - 1..=feet.1 + 1))
                }
                TrapKind::Wall => None,
            };
            self.best = f64::MAX;
            self.best_at = tick;
            if self.target.is_none()
                && self.kind == TrapKind::Water
                && let Some((cell, dig)) = notch_first.or_else(|| self.notch(w, feet))
            {
                self.target = Some(cell);
                // Popped from the end: the head-height cell first, then the feet's.
                self.queue = dig;
            }
            // Issue 73: nothing near: the nearest dry cell within `FAR_BANK_RADIUS`, swum to.
            let far = (self.target.is_none() && self.kind == TrapKind::Water)
                .then(|| self.far_bank(w, feet))
                .flatten();
            if let Some(c) = far {
                self.far += 1;
                self.target = Some(c);
            } else if self.target.is_none() && self.kind == TrapKind::Water {
                self.swum_on += 1;
            }
            let found = match self.target {
                Some(t) if far.is_some() => format!("far bank {t:?} from {feet:?}"),
                Some(t) => format!("target {t:?} from {feet:?}, {} queued", self.queue.len()),
                None => format!("no bank or notch from {feet:?}"),
            };
            self.trail(tick, found);
            // Issue 186: no bank or notch from one cell, search after search: into the rock.
            if self.target.is_none() && self.kind == TrapKind::Water {
                if self.nowhere_at == Some(feet) {
                    self.nowhere += 1;
                } else {
                    self.nowhere_at = Some(feet);
                    self.nowhere = 1;
                }
                let blocks: i32 = SEAL_BLOCKS
                    .iter()
                    .map(|k| crate::held(w).get(k).copied().unwrap_or(0))
                    .sum();
                if self.nowhere >= BURROW_AFTER
                    && self.burrows < MAX_BURROWS
                    && blocks >= 2
                    && let Some(dir) = burrow_dir(
                        feet,
                        |c| full(kind_at(w, c)),
                        |c| {
                            kind_at(w, c).is_some()
                                && !full(kind_at(w, c))
                                && !is_water(w, c)
                                && !is_lava(w, c)
                        },
                        |c| {
                            matches!(
                                kind_at(w, c),
                                Some(BlockKind::Gravel | BlockKind::Sand | BlockKind::RedSand)
                            )
                        },
                        |c| is_water(w, c) || is_lava(w, c),
                    )
                {
                    self.burrows += 1;
                    self.nowhere = 0;
                    let b = Burrow {
                        from: feet,
                        dir,
                        since: tick,
                        sealing: false,
                        clicks: 0,
                    };
                    self.notes.push((
                        format!("escape: burrow begun from {feet:?} toward {dir:?}"),
                        format!(
                            "no bank or notch in {BURROW_AFTER} searches from {feet:?}; {blocks} blocks held for the door; burrow {}",
                            self.burrows
                        ),
                    ));
                    self.trail(tick, format!("burrow from {feet:?} toward {dir:?}"));
                    self.burrow = Some(b);
                    return self.step(w, tick);
                } else if self.nowhere == BURROW_AFTER {
                    // Counted too: a pocket with no burrow is the next shape to read.
                    self.notes.push((
                        format!("escape: no burrow from {feet:?}"),
                        format!(
                            "no bank or notch in {BURROW_AFTER} searches; no direction with two dry cells under a firm roof, or fewer than two blocks held ({blocks}), or {} burrows tried already",
                            self.burrows
                        ),
                    ));
                }
            }
            // Issue 172: boxed in water with nowhere to go and no swim to air: a full cell beside
            // the feet with water over it open to the sky is dug, and the body swims up that
            // column. Race 48188180475 (8 of 8 lanes): feet in fallen sand at (191, 52, 36), its
            // own seal over the head, cobblestone beside the feet under a river's water column;
            // no bank or notch for 3,000 ticks to the cap. Holding the water back is no bar here:
            // the body is in the water already.
            if self.target.is_none()
                && self.kind == TrapKind::Water
                && self.water_doors < MAX_WATER_DOORS
                && crate::end::nearest_air(w, feet, crate::end::AIR_ROUTE_CELLS).is_none()
                && let Some(cell) = water_door(
                    feet,
                    |c| full(kind_at(w, c)) && !self.refused.contains(&c),
                    |c| is_water(w, c),
                    |c| crate::end::air_straight_up(w, c),
                )
            {
                self.water_doors += 1;
                self.notes.push((
                    format!("escape: water door dug at {cell:?}"),
                    format!(
                        "boxed at {feet:?}: no bank, notch or swim to air; water over it open to the air; door {}",
                        self.water_doors
                    ),
                ));
                self.yaw = yaw_to(
                    body.pos,
                    [
                        f64::from(cell.0) + 0.5,
                        body.pos[1],
                        f64::from(cell.2) + 0.5,
                    ],
                );
                self.start_dig(w, cell, tick);
                return self.step(w, tick);
            }
        }
        // Issue 176: no rise into water shut overhead while air is in reach through the water.
        // The escape rose from a cave's flooded floor up a sealed pool 12 cells deep, to a roof
        // dug at 25 times the dry time (race 47701700122 lane 0 bot 7, from (-64, 33, 149) at
        // 16600 to (-65, 45, 149), drowned there with its cave's air 13 cells back down). The
        // nearest air joined to the body through the water is swum to instead. A shaft with no
        // air in reach still rises to its lid (`a_shaft_under_a_lid_is_dug_out_of`).
        #[allow(clippy::cast_possible_truncation)]
        let eye = (
            feet.0,
            (body.pos[1] + physics::EYE_HEIGHT).floor() as i32,
            feet.2,
        );
        if self.kind == TrapKind::Water
            && body.eye_in_water
            && !crate::end::air_straight_up(w, eye)
            && let Some(route) = crate::end::nearest_air(w, feet, crate::end::AIR_ROUTE_CELLS)
            && let Some(next) = route.first().copied()
        {
            self.sealed += 1;
            if self.sealed == 1 {
                self.notes.push((
                    "escape: water shut overhead, no rise".to_owned(),
                    format!(
                        "air {:?}; swum to {:?}, {} cells from {feet:?}; target {:?}",
                        w.player.air,
                        route.last(),
                        route.len(),
                        self.target
                    ),
                ));
            }
            let c = crate::end::route_controls(body.pos, feet, next, self.yaw);
            return (Controls { pitch: None, ..c }, None);
        }
        let Some(target) = self.target else {
            // Nowhere yet: rise, and keep going the way the body faces. In water too (issue 73):
            // treading in place 64 blocks from any dry cell seen was the rest of the run; swum
            // on, new ground comes into view.
            return (
                Controls {
                    forward: true,
                    jump: true,
                    sneak: false,
                    yaw: self.yaw,
                    pitch: None,
                    sprint: false,
                    ..Controls::default()
                },
                None,
            );
        };
        // Wall 3: a near bank under the feet's cell is sunk to; the drop left counts toward the
        // progress, so the sinking is not read as no nearer.
        let flat_to = ((f64::from(target.0) + 0.5 - body.pos[0]).powi(2)
            + (f64::from(target.2) + 0.5 - body.pos[2]).powi(2))
        .sqrt();
        let sink = self.kind == TrapKind::Water
            && body.in_water
            && !body.on_ground
            && sinks_to(feet, target, flat_to);
        if sink {
            self.sinks += 1;
            if self.sinks == 1 {
                self.notes.push((
                    "escape: sink to the bank under the feet".to_owned(),
                    format!(
                        "bank {target:?} {flat_to:.2} off on the plane, feet at {:.2}: jump let go",
                        body.pos[1]
                    ),
                ));
            }
        }
        let d = distance(body.pos, target)
            + if sink {
                (body.pos[1] - f64::from(target.1)).max(0.0)
            } else {
                0.0
            };
        if d < self.best - PROGRESS {
            self.best = d;
            self.best_at = tick;
        } else if tick.saturating_sub(self.best_at) > STUCK_TICKS {
            match self.in_the_way(w, &body, target) {
                Some(cell) if self.kind == TrapKind::Water => {
                    // Issue 172: a lid over the feet's own column with the eyes out is the lift's.
                    if (cell.0, cell.2) == (feet.0, feet.2) && !body.eye_in_water {
                        self.lids += 1;
                        self.notes.push((
                            format!("escape: lid over the lift dug at {cell:?}"),
                            format!(
                                "no nearer {target:?} in {STUCK_TICKS} ticks from {feet:?}; lid {}",
                                self.lids
                            ),
                        ));
                    }
                    // Water band (race 47846948085): the step out from under a lid, each noted.
                    if pinned_step(feet, target, |c| full(kind_at(w, c))) == Some(cell) {
                        self.notes.push((
                            format!("escape: step under a lid dug at {cell:?}"),
                            format!(
                                "no nearer {target:?} in {STUCK_TICKS} ticks from {feet:?}; the head held down"
                            ),
                        ));
                    }
                    self.start_dig(w, cell, tick);
                }
                None if self.kind == TrapKind::Water
                    && let Some(cell) = wall_door(
                        feet,
                        target,
                        |c| full(kind_at(w, c)),
                        |c| !is_water(w, c) && !is_lava(w, c),
                        |c, away| holds_back_water(w, c, away),
                    ) =>
                {
                    self.doors += 1;
                    self.notes.push((
                        format!("escape: wall door dug at {cell:?}"),
                        format!(
                            "no nearer {target:?} in {STUCK_TICKS} ticks from {feet:?}, nothing else in the way; door {}",
                            self.doors
                        ),
                    ));
                    self.start_dig(w, cell, tick);
                }
                // pocket-lid: the feet in water under an air pocket of the bot's own making,
                // its lid under a river open to the sky: every bank is a swim the head's cell
                // blocks, and the lid "holds water back" so nothing above dug it (race 50723906230
                // b04 and b09 at (36, 57, -51), 11,400 ticks each; probe 50735742988). Holding the
                // water back is no bar here: the column over it is open to the air and swum up.
                None if self.kind == TrapKind::Water
                    && self.pocket_lid_on
                    && self.pocket_lids < MAX_POCKET_LIDS
                    && let Some(cell) = pocket_lid(
                        feet,
                        |c| full(kind_at(w, c)),
                        |c| is_water(w, c),
                        |c| crate::end::air_straight_up(w, c) || ice_cap_up(c, |p| kind_at(w, p)),
                    ) =>
                {
                    self.pocket_lids += 1;
                    self.notes.push((
                        format!("escape: pocket lid dug at {cell:?}"),
                        format!(
                            "no nearer {target:?} in {STUCK_TICKS} ticks from {feet:?}: the head in an air pocket, water over its lid open to the air{}; lid {}",
                            if ice_cap_up((cell.0, cell.1 + 1, cell.2), |p| kind_at(w, p)) {
                                " under one cell of ice"
                            } else {
                                ""
                            },
                            self.pocket_lids
                        ),
                    ));
                    self.start_dig(w, cell, tick);
                }
                Some(_) | None => {
                    self.refused.push(target);
                    self.trail(
                        tick,
                        format!("no nearer in {STUCK_TICKS}; refused {target:?}"),
                    );
                    if self.refused.len() > MAX_REFUSED {
                        self.refused.clear();
                    }
                    self.target = None;
                    self.next_search = tick;
                }
            }
            self.best = f64::MAX;
            self.best_at = tick;
        }
        let centre = [
            f64::from(target.0) + 0.5,
            f64::from(target.1),
            f64::from(target.2) + 0.5,
        ];
        // Round a corner, not into it: a diagonal target is steered at through the open cardinal
        // cell first (wall 14: a bot pressed into the stone corner between it and a dry cell one
        // diagonal step away and refused every bank for 25,000 ticks).
        let open = |c: Cell| !full(kind_at(w, c)) && !full(kind_at(w, (c.0, c.1 + 1, c.2)));
        let aim = waypoint(feet, target, open);
        self.yaw = yaw_to(
            body.pos,
            [f64::from(aim.0) + 0.5, centre[1], f64::from(aim.2) + 0.5],
        );
        let flat = ((centre[0] - body.pos[0]).powi(2) + (centre[2] - body.pos[2]).powi(2)).sqrt();
        // On footing over the target's centre: stand still and let the trap clear.
        let there = flat < 0.2 && body.on_ground;
        // Issue 172: pressing into the bank with the feet too low for the lift, jump stays held
        // to rise to it; issue 71's let-go below is for the feet over that height. In water a
        // cell deep the feet rest on the floor, 0.4 under the lift's height: let go off the
        // ground, the body bobbed there for good (race 47626280828: 10 bots, 24,000 ticks each).
        let rise = body.in_water
            && !body.eye_in_water
            && body.horizontal_collision
            && !body.on_ground
            && under_lift(body.pos[1], surface(w, feet));
        if rise {
            self.rises += 1;
            if self.rises == 1 {
                self.notes.push((
                    "escape: swim up to the lift's height".to_owned(),
                    format!(
                        "feet at {:.2} under {:.2}, the water's top {} less the lift's probe",
                        body.pos[1],
                        f64::from(surface(w, feet)) - physics::BANK_PROBE,
                        surface(w, feet)
                    ),
                ));
            }
        }
        // Issue 326: on land the straight walk to a bank walks off a ledge: race 48459259373
        // (rs-l00-b00, rs-l02-b00, rs-l03-b00) fell from y 47 to 33 during a swim, 20 to 8 health,
        // and the zombies at the foot finished it. The bank is refused and another chosen.
        if self.kind == TrapKind::Water
            && !body.in_water
            && body.on_ground
            && !there
            && ledge_ahead(w, body.pos, self.yaw)
        {
            self.refused.push(target);
            self.target = None;
            self.ledges += 1;
            self.notes.push((
                "escape: a ledge ahead, the bank refused".to_owned(),
                format!(
                    "no floor or water within {SAFE_DROP} under the way from {feet:?} to {target:?}; ledge {}",
                    self.ledges
                ),
            ));
            return (
                Controls {
                    yaw: self.yaw,
                    pitch: None,
                    ..Controls::default()
                },
                None,
            );
        }
        // Out of fire on land the escape asks to sprint (issue 56); the pace gate refuses it in
        // water (no swim model), in lava and toward either, so a swim or a lava escape walks.
        (
            Controls {
                forward: !there,
                // Issue 71: afloat, pressing into the wall with the eyes out, jump is let go: under
                // the jar's rules the bank's lift (0.3, the only one) asks the box free of solids
                // and water 0.6 up, which under a notch two high holds only once the feet sink 0.4
                // under its floor; a held jump kept them bobbing at the surface (bot::escape's pit
                // tests). On the floor of shallow water jump stays held: it swims the box up out of
                // the water the lift asks it free of (parity 46835062117, p04-wade-out).
                jump: !sink
                    && ((body.in_water
                        && (body.eye_in_water
                            || !body.horizontal_collision
                            || body.on_ground
                            || rise))
                        || body.in_lava
                        || (!body.in_water && body.horizontal_collision)),
                // Wall 3: sneak in water sinks the body (`goDownInWater`).
                sneak: sink,
                yaw: self.yaw,
                pitch: None,
                sprint: !there && !sink,
                ..Controls::default()
            },
            None,
        )
    }
}

#[cfg(test)]
mod fill_tests {
    use super::*;

    /// Issue 172 (race 47626280828 lane 0 bot 5, the world read from its stuck snapshot): water
    /// at (22, 37, -99), air over it, stone at (22, 39, -99); the bank (21, 38, -101) has its
    /// floor at y 37. The lid is (22, 39, -99). A lid holding water back, or a target no higher
    /// than the feet: nothing.
    #[test]
    fn a_roof_two_over_the_water_is_the_lifts_lid() {
        let full = |c: Cell| c == (22, 39, -99);
        let dry = |_: Cell, _: Cell| false;
        assert_eq!(
            lift_lid((22, 37, -99), (21, 38, -101), full, dry),
            Some((22, 39, -99))
        );
        // Lane 0 bot 2: water two deep (16, 17), the roof at 19, the bank at the surface (18).
        let full = |c: Cell| c == (-132, 19, 175);
        assert_eq!(
            lift_lid((-132, 16, 175), (-131, 18, 174), full, dry),
            Some((-132, 19, 175))
        );
        assert_eq!(
            lift_lid((-132, 16, 175), (-131, 18, 174), full, |_, _| true),
            None
        );
        assert_eq!(lift_lid((-132, 16, 175), (-131, 16, 174), full, dry), None);
        // Open over the feet's column: nothing to dig.
        assert_eq!(
            lift_lid((22, 37, -99), (21, 38, -101), |_| false, dry),
            None
        );
    }

    /// Water band (race 47846948085 lane 0 bot 0, `why --at 5000 --blocks -81,-3,-287`): feet in
    /// water at (-81, -3, -287), water over them at y -2, the seal (cobblestone) at y -1 with
    /// water over it; south a water column from y -2 up over deepslate at (-81, -3, -286); west
    /// deepslate at y -3 and y -2. The bank (-82, -2, -282): the step south is dug, never the west
    /// one (no room over it); with no lid, nothing.
    #[test]
    fn a_step_under_a_lid_is_dug_toward_the_bank() {
        let open = [
            (-81, -3, -287),
            (-81, -2, -287),
            (-81, -2, -286),
            (-81, -1, -286),
            (-81, 0, -286),
        ];
        let full = |c: Cell| !open.contains(&c);
        assert_eq!(
            pinned_step((-81, -3, -287), (-82, -2, -282), full),
            Some((-81, -3, -286))
        );
        // The lid gone: the body rises, nothing to dig.
        let unlidded = |c: Cell| c != (-81, -1, -287) && full(c);
        assert_eq!(
            pinned_step((-81, -3, -287), (-82, -2, -282), unlidded),
            None
        );
        // The column over the step shut: digging it opens no way.
        let shut = |c: Cell| c == (-81, -1, -286) || full(c);
        assert_eq!(pinned_step((-81, -3, -287), (-82, -2, -282), shut), None);
    }

    /// Issue 172: the lift asks the box 0.6 up free of the water's cells; feet on the floor of
    /// water a cell deep (37.0 to 37.2, the senses of lane 0 bot 5) are under it, at 37.4 not.
    #[test]
    fn feet_on_the_floor_of_water_a_cell_deep_are_under_the_lift() {
        assert!(under_lift(37.0, 38));
        assert!(under_lift(37.2, 38));
        assert!(!under_lift(37.4, 38));
        assert!(!under_lift(37.6, 38));
    }

    /// Blaze wall 10: afloat with only an empty bucket, fill it; with water held, or no bucket,
    /// just swim out (a second empty bucket is kept for lava).
    #[test]
    fn an_empty_bucket_and_no_water_is_filled() {
        let c = |v: &[(data::ItemKind, i32)]| v.iter().copied().collect::<crate::make::Counts>();
        assert!(fill_wanted(&c(&[(data::ItemKind::Bucket, 1)])));
        assert!(!fill_wanted(&c(&[
            (data::ItemKind::Bucket, 1),
            (data::ItemKind::WaterBucket, 1)
        ])));
        assert!(!fill_wanted(&c(&[(data::ItemKind::StonePickaxe, 1)])));
    }

    /// Blaze wall 11: water over the head in a shaft is sealed by clicking the stone over it
    /// (its down face), else a wall beside it on the face that looks at it; never the head below.
    #[test]
    fn a_seal_clicks_the_stone_round_the_cell_over_the_head() {
        let over = (57, 26, -152);
        assert_eq!(
            against(over, |c| c == (57, 27, -152)),
            Some(((57, 27, -152), 0))
        );
        assert_eq!(
            against(over, |c| c == (58, 26, -152)),
            Some(((58, 26, -152), 4))
        );
        assert_eq!(
            against(over, |c| c == (57, 26, -153)),
            Some(((57, 26, -153), 3))
        );
        assert_eq!(against(over, |c| c == (57, 25, -152)), None);
    }

    /// Blaze wall 14 (race 45091345688, lane 1): from (13, 31, 2) the dry cell (14, 31, 3) is a
    /// diagonal step past the stone at (13, 31, 3): steer through (14, 31, 2), the open one.
    #[test]
    fn a_diagonal_bank_is_reached_round_the_corner() {
        let stone = (13, 31, 3);
        let open = |c: Cell| c != stone && c != (13, 32, 3);
        assert_eq!(waypoint((13, 31, 2), (14, 31, 3), open), (14, 31, 2));
        assert_eq!(waypoint((13, 31, 2), (16, 30, 2), open), (16, 30, 2));
        assert_eq!(waypoint((13, 31, 2), (14, 31, 3), |_| false), (14, 31, 3));
    }

    /// Blaze wall 14 again (race 45096903034, lanes 2, 8, 9, 10 at (13, 31, 2)): the cardinal cell
    /// (14, 31, 2) is a one-high stream under stone, so the stone over it is dug; (13, 31, 3) is
    /// stone at the feet, no way. Holding water back, or a straight target: nothing.
    #[test]
    fn the_one_high_way_round_a_corner_is_dug_two_high() {
        let full = |c: Cell| matches!(c, (14, 32, 2) | (13, 31, 3) | (13, 32, 3));
        let dry = |_: Cell, _: Cell| false;
        assert_eq!(
            corner_head((13, 31, 2), (14, 31, 3), full, dry),
            Some((14, 32, 2))
        );
        assert_eq!(
            corner_head((13, 31, 2), (14, 31, 3), full, |_, _| true),
            None
        );
        assert_eq!(corner_head((13, 31, 2), (16, 31, 2), full, dry), None);
    }

    /// Ready-escape wall 2 (race 47808102153 lane 0 bot 2, `why` at 28400, probe 47842992192): feet
    /// in water at (-57, 35, 390), the bank (-64, 35, 386) north-west. West, (-58, 35, 390) and
    /// (-58, 36, 390) are stone with the dry cave's air at (-59, 35, 390): the head's cell is dug
    /// first, then the feet's, then nothing (the way is open). North, (-57, 35, 389) has stone
    /// behind it: no door. Water past the wall, or over it: nothing.
    #[test]
    fn a_wall_one_block_thick_with_air_behind_is_dug_through() {
        let stone = [
            (-58, 35, 390),
            (-58, 36, 390),
            (-59, 36, 390),
            (-57, 35, 389),
            (-57, 35, 388),
            (-57, 36, 389),
        ];
        let open = |_: Cell| true;
        let dry = |_: Cell, _: Cell| false;
        let feet = (-57, 35, 390);
        let bank = (-64, 35, 386);
        let full = |c: Cell| stone.contains(&c);
        assert_eq!(wall_door(feet, bank, full, open, dry), Some((-58, 36, 390)));
        let head_dug = |c: Cell| full(c) && c != (-58, 36, 390);
        assert_eq!(
            wall_door(feet, bank, head_dug, open, dry),
            Some((-58, 35, 390))
        );
        let both_dug = |c: Cell| head_dug(c) && c != (-58, 35, 390);
        assert_eq!(wall_door(feet, bank, both_dug, open, dry), None);
        // Water past the wall: never let in.
        let wet_past = |c: Cell| c != (-59, 35, 390);
        assert_eq!(wall_door(feet, bank, full, wet_past, dry), None);
        assert_eq!(wall_door(feet, bank, full, open, |_, _| true), None);
        // A wall two thick (stone past it too): no door.
        let thick = |c: Cell| full(c) || c == (-59, 35, 390);
        assert_eq!(wall_door(feet, bank, thick, open, dry), None);
    }

    /// Ready-escape wall 3 (race 47856978684 lane 0 bot 2, `why` at 35300, probe 47869725910):
    /// afloat at (134.30, 55.20, 247.70), the bank (134, 54, 245) a cell down, 2.2 off, dirt over
    /// its top cell: sunk to. A bank level with the feet, or a far one under them: swum at.
    #[test]
    fn a_near_bank_a_cell_down_is_sunk_to() {
        assert!(sinks_to((134, 55, 247), (134, 54, 245), 2.2));
        assert!(!sinks_to((134, 55, 247), (134, 55, 245), 2.2));
        assert!(!sinks_to((134, 55, 247), (134, 54, 241), 6.2));
    }

    /// Issue 186 (race 48815558272 lane 4 bot 9, the cells of `why` at 30000): feet
    /// (-168, 47, -484), the sea down the column north of it, the head-height cell south dug to
    /// air over a shaft: the burrow goes east, rock two deep with rock under and over. Water past
    /// it, a gravel roof, an open floor or nothing to dig: not that way.
    #[test]
    fn a_burrow_goes_into_dry_rock_two_deep() {
        let feet = (-168, 47, -484);
        let water = [(-168, 47, -485), (-168, 48, -485), (-168, 48, -484)];
        let air = [(-168, 48, -483), (-168, 46, -483)];
        let wet = |c: Cell| water.contains(&c);
        let full = |c: Cell| !water.contains(&c) && !air.contains(&c);
        let open = |c: Cell| air.contains(&c);
        let firm = |_: Cell| false;
        assert_eq!(burrow_dir(feet, full, open, firm, wet), Some((1, 0)));
        // Water beside the east burrow's far cell: west.
        let wet_east = |c: Cell| wet(c) || c == (-165, 47, -484);
        let full_east = |c: Cell| full(c) && c != (-165, 47, -484);
        assert_eq!(
            burrow_dir(feet, full_east, open, firm, wet_east),
            Some((-1, 0))
        );
        // Gravel over both: neither; south has no floor under its door, north is the sea.
        let gravel = |c: Cell| c.1 == 49;
        assert_eq!(burrow_dir(feet, full, open, gravel, wet), None);
        // Dry air both ways already: nothing to dig, no burrow (a bank's work).
        let hall = |c: Cell| (47..=48).contains(&c.1) && c.2 == -484 && c.0 != -168;
        assert_eq!(
            burrow_dir(
                feet,
                |c| full(c) && !hall(c),
                |c| open(c) || hall(c),
                firm,
                wet
            ),
            None
        );
    }

    /// Blaze wall 22: lava over the head, beside the head or beside the feet is at the door;
    /// lava under a neighbour's floor, or two cells off, is not.
    #[test]
    fn lava_at_the_door_is_seen_over_and_beside_the_body() {
        let feet = (30, 31, -18);
        let at = |cells: &'static [Cell]| move |c: Cell| cells.contains(&c);
        assert_eq!(lava_door(feet, at(&[(30, 33, -18)])), Some((30, 33, -18)));
        assert_eq!(lava_door(feet, at(&[(30, 32, -19)])), Some((30, 32, -19)));
        assert_eq!(lava_door(feet, at(&[(30, 31, -19)])), Some((30, 31, -19)));
        // Over the head first, then the head's height, then the feet's.
        assert_eq!(
            lava_door(feet, at(&[(30, 31, -19), (31, 32, -18), (30, 33, -18)])),
            Some((30, 33, -18))
        );
        assert_eq!(lava_door(feet, at(&[(30, 30, -19), (30, 31, -20)])), None);
        // Lava a cell over the head's height, beside its column, is seen, and last.
        assert_eq!(lava_door(feet, at(&[(31, 33, -18)])), Some((31, 33, -18)));
        assert_eq!(
            lava_door(feet, at(&[(31, 33, -18), (30, 31, -19)])),
            Some((30, 31, -19))
        );
        assert_eq!(lava_door(feet, at(&[(31, 33, -19), (30, 34, -18)])), None);
    }

    /// Barter.md (race 47537426132, tick 17,420 on): feet at (-313, 49, 200), lava at
    /// (-312, 51, 200) beside the head's column a cell up, no face to seal it against; the escape
    /// stepped off and ended, the explorer stepped back, 11,000 ticks. After `DOOR_STILL_AFTER`
    /// unsealed, unhurt flees that door is no longer at the door; new lava beside the body is.
    #[test]
    fn a_door_fled_unsealed_three_times_is_still_lava() {
        let feet = (-313, 49, 200);
        let door = (-312, 51, 200);
        let mut traps = Traps::default();
        let at = |t: &Traps, lava: &[Cell]| lava_door(feet, |c| lava.contains(&c) && !t.still(c));
        assert_eq!(at(&traps, &[door]), Some(door));
        assert_eq!(traps.fled_unsealed(door), 1);
        assert_eq!(traps.fled_unsealed(door), 2);
        assert_eq!(at(&traps, &[door]), Some(door));
        assert_eq!(traps.fled_unsealed(door), DOOR_STILL_AFTER);
        assert_eq!(at(&traps, &[door]), None);
        // Lava that moves is a new cell, and a trap at once.
        assert_eq!(at(&traps, &[door, (-312, 50, 200)]), Some((-312, 50, 200)));
        // Another door's count is its own.
        assert_eq!(traps.fled_unsealed((-700, 33, 212)), 1);
        assert!(!traps.still((-700, 33, 212)));
    }

    /// Only a lava escape from a door, with no seal and no health lost, counts as a flee.
    #[test]
    fn a_flee_counts_unsealed_and_unhurt_only() {
        let mut w = World::new();
        w.player.health = Some(20.0);
        let mut e = Escape::new(TrapKind::Lava, &w, 0);
        assert_eq!(unsealed_flee(&e, &w), None);
        e.door = Some((-312, 51, 200));
        assert_eq!(unsealed_flee(&e, &w), Some((-312, 51, 200)));
        e.seals = 1;
        assert_eq!(unsealed_flee(&e, &w), None);
        e.seals = 0;
        w.player.health = Some(19.0);
        assert_eq!(unsealed_flee(&e, &w), None);
        w.player.health = Some(20.0);
        e.kind = TrapKind::Water;
        assert_eq!(unsealed_flee(&e, &w), None);
    }
}
