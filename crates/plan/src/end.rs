//! Issue 20e (agent E3, docs/problems/end-island.md): the End from the arrival platform to the
//! main island, a bunker in its end stone and a stock of end stone; then the hand-offs to the
//! crystals (E4, `spikes`) and the dragon (E5, `dragon`).
//!
//! - **Gaze**: every look still leaves through `endermen::keep_look`; in the End a look no act
//!   asks for is straight down (`end_look`, `Plan::end_gaze`), and a look an act asks for is
//!   tested against every enderman's eyes within 64 (`look::stares`) before it is sent.
//! - **The bridge**: west from the platform at (100, 48, 0) along z 0 at the platform's height, a
//!   block at a time against the side of the block stood on (as `walk.rs`'s bridge move), with the
//!   way home's guards on both sides (`home::guard_next`: Bridger's "rails always"), sneaking the
//!   whole way (a sneaking body is held at an edge), cut only while the dragon is more than
//!   `DRAGON_CLEAR` off or perched; otherwise the bot waits crouched in the cell's middle. A cliff
//!   of end stone ahead is climbed by stairs cut up into it (`Stairs::up`): inside the island the
//!   bot is under dragon-immune end stone.
//! - **The bunker**: a 1x2 cell dug four down into the end stone about `BUNKER_FROM_FOUNTAIN` from
//!   the fountain, its top cell laid back as a roof; its door (a stair out) is dug only to leave
//!   and filled again on the way in. Eat to `FED` and heal to `HEALED` there; every retreat goes
//!   there.
//! - **The stock**: level tunnels from the bunker (`Stairs::level`) until `STOCK_WANTED` end stone
//!   is held: pillars and walls for the crystals.
//!
//! Geography: the End is fixed by the seed (Bridger's ruling); each number says where it came
//! from. No X-ray: every dig is of a cell under the feet, beside an open cell, or ahead of one.

use data::{BlockKind, EntityKind, ItemKind};
use physics::Controls;
use protocol::metadata::MetaValue;
use world::{BlockPos, World};

use crate::dig::{Dig, DigStatus};
use crate::path::{self, Cell, Goal};
use crate::stairs::Stairs;
use crate::walk::{Arrive, Walk};
use crate::{Plan, Task, craft, eat, hold, look};

/// The End's level name.
pub const END: &str = "minecraft:the_end";
/// The arrival platform's floor centre: `ServerLevel.END_SPAWN_POINT` (100, 49, 0) is the feet,
/// the obsidian 5x5 platform one under it (`EndPlatformFeature`; config/starts.toml
/// dev-end-arrival builds the same).
pub const PLATFORM: Cell = (100, 48, 0);
/// The bridge's floor height on seed `typecraft` (E1's measure, docs/problems/end-observe.md): the
/// gap is void at x 73 to 97, and the island ends at x 72 in a lip one block thick at y 52 (x 68
/// to 72), thickening at x 65 (y 50 to 54). A bridge at the platform's height (floor 48) runs
/// under the lip into its side, so the bot first pillars up 4 on the platform and bridges at
/// floor 52, onto the lip's top. A fixture for tests and models only since issue 70: the planner
/// reads its floor from the end stone it sees (`seen_edge`, `EndState::floor`).
pub const BRIDGE_FLOOR: i32 = 52;
// >>> seen End (issue 70): the bridge's floor read from the end stone the bot sees.
/// Columns west of the feet looked through for the island's edge: the widest gap measured is 37
/// (pale-garden: the platform's edge x 98 to the end stone at x 63; docs/problems/seeds.md
/// wall 7), and `BRIDGE_MAX` is 96.
pub const FLOOR_SCAN: i32 = 64;
/// Cells over and under the feet a column is looked through for its end stone (the measured
/// edges' tops are 42 to 59 against the platform's 48: seeds.md wall 7).
pub const FLOOR_SPAN: i32 = 24;
/// Edge columns whose top no source admits before the read gives up for this tick.
pub const FLOOR_TRIES: usize = 8;
/// The pillar on the platform rises at most this far for the bridge (the measured edges stand
/// at most 11 over the platform's floor).
pub const FLOOR_RISE: i32 = 16;
/// Ticks the bridge waits for the columns west to load before it runs at the level stood on
/// (ten seconds: the End's chunks arrive within the first seconds of an arrival).
pub const FLOOR_WAIT: u32 = 200;
/// The column this far west of the feet must be loaded before "no end stone seen" is believed
/// (two chunk columns).
pub const FLOOR_LOADED: i32 = 32;

/// The island's edge as the bot sees it from `feet`, along the bridge's line: the nearest column
/// west whose top end stone a source admits (`cast::seen`: a ray from the eye, the flood, the
/// trail; never chunk data alone), as (x, the top's y). `None` with no end stone seen within
/// `FLOOR_SCAN`, or past `FLOOR_TRIES` edge columns unseen.
pub fn seen_edge(w: &World, feet: Cell) -> Option<(i32, i32)> {
    let (dx, dz) = BRIDGE_DIR;
    let mut unseen = 0;
    for k in 3..=FLOOR_SCAN {
        let (x, z) = (feet.0 + k * dx, feet.2 + k * dz);
        // Not loaded: nothing further is known.
        kind(w, (x, feet.1, z))?;
        let top = (feet.1 - FLOOR_SPAN..=feet.1 + FLOOR_SPAN)
            .rev()
            .find(|y| kind(w, (x, *y, z)) == Some(BlockKind::EndStone));
        let Some(y) = top else {
            continue;
        };
        if crate::cast::seen(w, (x, y, z)) == Some(BlockKind::EndStone) {
            return Some((x, y));
        }
        unseen += 1;
        if unseen >= FLOOR_TRIES {
            return None;
        }
    }
    None
}

/// The bridge's floor for an edge top seen at `top` from feet at height `feet_y`: flush with the
/// edge's top, so the bridge walks onto it; never under the level stood on (a bridge cannot go
/// down: over a lower island it ends once the ground is seen under it, `ground_under`), and at most
/// `FLOOR_RISE` over it.
pub fn floor_for(top: i32, feet_y: i32) -> i32 {
    top.clamp(feet_y - 1, feet_y - 1 + FLOOR_RISE)
}

/// Cells under the bridge's floor looked through for the island's ground (the measured edges
/// stand at most 6 under the platform's floor: seeds.md wall 7; twice that).
pub const LOW_MAX: i32 = 12;
/// Columns the bridge runs on once the ground is seen two and three columns ahead (the column
/// next to the feet is hidden by the bridge's own floor), so it ends two columns onto the
/// island and the way down is not by its edge.
pub const LOW_IN: i32 = 4;

/// The top of the island's ground under a bridge whose floor is at `floor_y`, in column
/// `(x, z)`: the first cell under the floor that is not open, when it is end stone, within
/// `LOW_MAX`. From chunk data: `ground_under` asks a source to admit it.
fn loaded_ground_under(w: &World, (x, z): (i32, i32), floor_y: i32) -> Option<i32> {
    let y = (floor_y - LOW_MAX..floor_y)
        .rev()
        .find(|y| !open(w, (x, *y, z)))?;
    (kind(w, (x, y, z)) == Some(BlockKind::EndStone)).then_some(y)
}

/// `loaded_ground_under`, seen: a source admits the end stone (`cast::seen`: a ray from the eye,
/// the flood, the trail), so a column ahead of the bridge counts only once looked down into.
pub fn ground_under(w: &World, col: (i32, i32), floor_y: i32) -> Option<i32> {
    let y = loaded_ground_under(w, col, floor_y)?;
    (crate::cast::seen(w, (col.0, y, col.1)) == Some(BlockKind::EndStone)).then_some(y)
}
// <<< seen End
/// The bridge runs west from the platform toward the fountain at (0, 0) along z 0 (the platform
/// is on the +x axis: `END_SPAWN_POINT`).
pub const BRIDGE_DIR: (i32, i32) = (-1, 0);
/// The fountain (the exit portal's bedrock) is at the End's origin (`EndDragonFight`'s
/// `origin`, 0 0).
pub const FOUNTAIN: [f64; 2] = [0.5, 0.5];
/// The bunker is dug this far from the fountain (the plan, 20e: about 12; the exit portal's
/// bedrock reaches 3 out and the perched dragon's body about 5, `EnderDragon` parts).
pub const BUNKER_FROM_FOUNTAIN: f64 = 12.0;
/// No bunker nearer the fountain than this (the dragon perches on it: the plan's 20g, within 6).
pub const BUNKER_MIN: f64 = 8.0;
/// A bunker is dug where the bot stands when it is within this of the fountain and the walks to
/// the site have failed (the `island` stage's 30, docs/problems/end.md).
pub const ISLAND_REACH: f64 = 30.0;
/// The walk to the bunker's site ends within this of it.
pub const SITE_RANGE: f64 = 2.0;
/// Bearings tried for the site, in degrees off the bot's own bearing from the fountain.
pub const SITE_TURNS: [f64; 5] = [0.0, 30.0, -30.0, 60.0, -60.0];
/// End stone held before the stock is over (the plan, 20e: about 160 for the pillars and walls
/// of 20f; spikes' tops at 76 to 103 over ground at 60 to 65).
pub const STOCK_WANTED: i32 = 160;
/// The stock's level tunnels run this far under the bunker's feet (stairs down first): the
/// ground's top within 30 of the fountain runs 57 to 64 (E1), and a tunnel one or two under it
/// came out under the sky where the ground dipped and a dragon fireball's cloud killed the bot in
/// it (races 45872058898 and 45876313549).
pub const STOCK_DEPTH: i32 = 6;
/// Stock tunnels (`Stairs::level`, six cells and twelve blocks a run) at most.
pub const STOCK_RUNS: u32 = 24;
/// The bridge is cut only while the dragon is farther than this, or perched (the plan, 20e).
pub const DRAGON_CLEAR: f64 = 48.0;
/// The dragon's phase: `EnderDragon.DATA_PHASE`, an int at metadata index 16 (after Mob's 15).
pub const DRAGON_PHASE_INDEX: u8 = 16;
/// Perched phases (`EnderDragonPhase`: 5 sitting flaming, 6 sitting scanning, 7 sitting
/// attacking): it does not fly at the bridge.
pub const PERCHED_PHASES: [i32; 3] = [5, 6, 7];
/// Ticks the bridge may go without a new cell gained (dragon waits not counted) before it fails.
pub const BRIDGE_STALL: u64 = 1200;
/// Cells the bridge lays at most (E1 measures the gap; the island's edge is under 80 west).
pub const BRIDGE_MAX: u32 = 96;
/// Clicks for one block (the walk's `MAX_PLACE_TRIES`), one every `PLACE_EVERY` ticks.
pub const PLACE_TRIES: u32 = 8;
pub const PLACE_EVERY: u64 = 6;
/// The feet within this of the cell's centre before a dig under them or a block laid ahead
/// (arrival's `CENTRE`, sneaking; the walk's `BRIDGE_STAND` is 0.45).
pub const CENTRE: f64 = 0.15;
/// A work (the bunker's digs and roof) with no op done this long fails.
pub const WORK_STALL: u64 = 900;
/// Stair runs (`Stairs::up`, six stairs each) up through a cliff of end stone at most.
pub const CLIFF_RUNS: u32 = 8;
/// Stair runs up out of the stock tunnels at most, when no walk leads back to the bunker.
pub const OUT_RUNS: u32 = 8;
/// Rounds of site walks begun again from out of the island's reach.
pub const SITE_ROUNDS: u32 = 3;
/// Ticks from the first End tick when every look is straight down (five seconds: the arrival's
/// chunks and their endermen arrive in the first two).
pub const ARRIVAL_DOWN: u64 = 100;
/// Walks to the bunker's site at most.
pub const SITE_WALKS: u32 = 10;
/// Retreat to the bunker under this health (the danger line 8 plus 6, the plan's climb line).
pub const RETREAT_HEALTH: f32 = 14.0;
/// Held in the bunker until this health (and `FED` food, while food is held).
pub const HEALED: f32 = 18.0;
/// Eat in the bunker under this food (the plan, 20e: 18 or more lets health heal).
pub const FED: i32 = 18;
/// Walks back to the bunker at most a run before the bot holds where it stands.
pub const HOME_WALKS: u32 = 24;

const SIDES: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

/// The world is the End.
pub fn in_end(w: &World) -> bool {
    w.dimension.as_ref().is_some_and(|d| d.name == END)
}

/// The face of a block that points along `(dx, dz)`.
pub fn face_to((dx, dz): (i32, i32)) -> i8 {
    match (dx, dz) {
        (1, _) => 5,
        (-1, _) => 4,
        (_, 1) => 3,
        _ => 2,
    }
}

fn kind(w: &World, (x, y, z): Cell) -> Option<BlockKind> {
    w.block_at(BlockPos::new(x, y, z))
}

fn open(w: &World, c: Cell) -> bool {
    path::Cells::new(w).at(c) == path::Class::Clear
}

/// A full block. Ice counts: a route calls it awkward (slippery) unless stood on, but it shuts
/// a pool as stone does (issue 176, race 47744845996 lane 1 bot 6: risen under the sea ice at
/// y 62, the drowning guard took the ice for open water, swam up into it and drowned there).
fn solid(w: &World, c: Cell) -> bool {
    path::Cells::new(w).at(c) == path::Class::Solid
        || matches!(
            kind(w, c),
            Some(
                BlockKind::Ice | BlockKind::PackedIce | BlockKind::BlueIce | BlockKind::FrostedIce
            )
        )
}

/// Issue 170: a floor to stand on within two cells under the feet (the feet cell's own floor or
/// the next), so a body let sink lands while the cell over its old eye stays in reach (3.6 at
/// most, under the 4.5 a dig reaches).
pub fn floor_under(w: &World, pos: [f64; 3]) -> bool {
    let feet = path::feet_cell(pos);
    (1..=2).any(|d| solid(w, (feet.0, feet.1 - d, feet.2)))
}

/// Issue 170: the most cells a swim back to air may take: 300 air at one cell in 20 ticks
/// (`escape::SWIM_PACE`, 0.05 blocks a tick, the slowest swim the escape counts as progress).
pub const AIR_ROUTE_CELLS: i32 = 15;
pub const AIR_ROUTE_TICKS_A_CELL: i32 = 20;
/// The air's end is not the body's: drown hits take 2 health a second, so 100 ticks past it costs
/// 10 of 20 health. A swim back that long is still the way out.
pub const AIR_ROUTE_GRACE: i32 = 100;
/// How far off its column's middle the body may be for a route's step up or down: the box's
/// half-width 0.3 and this stay inside the cell's 0.5, with 0.05 to spare.
const ROUTE_CENTRE: f64 = 0.15;
/// The cells the air search looks at before it gives up (a 15-cell reach in open water).
const AIR_ROUTE_NODES: usize = 4000;

fn breathable(k: Option<BlockKind>) -> bool {
    matches!(k, Some(BlockKind::Air | BlockKind::CaveAir))
}

fn swimmable(k: Option<BlockKind>) -> bool {
    matches!(
        k,
        Some(BlockKind::Air | BlockKind::CaveAir | BlockKind::Water | BlockKind::BubbleColumn)
    )
}

/// Water straight up from the eye ends in air (a surface to rise to), not rock. Water deeper
/// than the search reaches counts as open: up is the way.
pub fn air_straight_up(w: &World, eye: Cell) -> bool {
    // Kelp, seagrass and the like are no roof: only a solid cell over the water shuts it.
    (1..=AIR_ROUTE_CELLS)
        .map(|d| (eye.0, eye.1 + d, eye.2))
        .find(|c| {
            !matches!(
                kind(w, *c),
                Some(BlockKind::Water | BlockKind::BubbleColumn)
            )
        })
        .is_none_or(|c| !solid(w, c))
}

/// Issue 170: the shortest route for the feet, through water and air only, to a cell whose
/// cell over it is air (the eye out), at most `budget` cells; the route's cells from the first
/// step to that cell. The body is two cells high, so a step needs the cell and the one over it
/// to swim in. Only cells joined to the feet's are walked (each shows a face): no X-ray.
pub fn nearest_air(w: &World, feet: Cell, budget: i32) -> Option<Vec<Cell>> {
    let fits = |c: Cell| swimmable(kind(w, c)) && swimmable(kind(w, (c.0, c.1 + 1, c.2)));
    let mut seen = std::collections::BTreeMap::from([(feet, feet)]);
    let mut queue = std::collections::VecDeque::from([(feet, 0)]);
    while let Some((c, n)) = queue.pop_front() {
        if c != feet && breathable(kind(w, (c.0, c.1 + 1, c.2))) {
            let mut route = vec![c];
            let mut at = c;
            while let Some(&from) = seen.get(&at).filter(|f| **f != feet) {
                route.push(from);
                at = from;
            }
            route.reverse();
            return Some(route);
        }
        if n >= budget || seen.len() > AIR_ROUTE_NODES {
            continue;
        }
        for (dx, dy, dz) in [
            (0, 1, 0),
            (0, -1, 0),
            (1, 0, 0),
            (-1, 0, 0),
            (0, 0, 1),
            (0, 0, -1),
        ] {
            let next = (c.0 + dx, c.1 + dy, c.2 + dz);
            if !seen.contains_key(&next) && fits(next) {
                seen.insert(next, c);
                queue.push_back((next, n + 1));
            }
        }
    }
    None
}

/// How far over a side's floor the feet may be for the step across into it under a shut cell:
/// the box is 1.8 high, so its top stays clear of the cell two over that floor.
pub const LOW_SIDE_SLACK: f64 = 0.15;

/// Issue 172: the route's next cell is across, no higher than the feet's, the cell two over it
/// shut (`solid_at`), and the feet more than `LOW_SIDE_SLACK` over its floor: the box does not
/// fit through until it sinks.
pub fn low_side(pos: [f64; 3], feet: Cell, next: Cell, solid_at: impl Fn(Cell) -> bool) -> bool {
    (next.0 != feet.0 || next.2 != feet.2)
        && next.1 <= feet.1
        && pos[1] > f64::from(next.1) + LOW_SIDE_SLACK
        && solid_at((next.0, next.1 + 2, next.2))
}

/// The controls for a route's next cell: down is let sink (no jump), up is a jump, across is
/// forward toward its middle with the jump let go so the body settles under a low roof. Up or
/// down, a body off its column's middle presses toward it too: the box is 0.6 wide, so more than
/// 0.2 off the middle it rests on the next column's floor and never sinks (race 47695087587
/// lane 0 bot 6 began a swim back two cells off at 99 air and drowned without reaching it).
/// Straight down, the sneak is held: in water it takes 0.04 a tick off the fall (`LivingEntity
/// .goDownInWater`), where a body only let sink drifts down slower than the air runs out over a
/// deep pool (issue 176, race 47701700122 lane 0 bot 7: 13 cells down at 219 air).
pub fn route_controls(pos: [f64; 3], feet: Cell, next: Cell, yaw_now: f64) -> Controls {
    let dx = f64::from(next.0) + 0.5 - pos[0];
    let dz = f64::from(next.2) + 0.5 - pos[2];
    let across = next.0 != feet.0 || next.2 != feet.2 || dx.abs().max(dz.abs()) > ROUTE_CENTRE;
    Controls {
        forward: across,
        jump: next.1 > feet.1,
        // Centred first: a sneak on a floor stops at its edge, and it slows the press to 0.3.
        sneak: next.1 < feet.1 && !across,
        yaw: if across {
            (-dx).atan2(dz).to_degrees()
        } else {
            yaw_now
        },
        pitch: Some(crate::endermen::EYES_DOWN),
        sprint: false,
        ..Controls::default()
    }
}

fn flat_to_fountain(pos: [f64; 3]) -> f64 {
    ((pos[0] - FOUNTAIN[0]).powi(2) + (pos[2] - FOUNTAIN[1]).powi(2)).sqrt()
}

fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt()
}

/// The look every act in the End uses: `want` when it stares at no enderman within 64 (from the
/// standing and the crouching eye), else straight down along the same yaw; straight down with
/// no look wanted.
pub fn end_look(w: &World, want: Option<(f32, f32)>) -> (f32, f32) {
    let down = crate::endermen::EYES_DOWN;
    let Some((yaw, pitch)) = want else {
        return (w.player.yaw, down);
    };
    let Some(body) = w.body else {
        return (yaw, down);
    };
    let eyes = [
        [body.pos[0], body.pos[1] + physics::EYE_HEIGHT, body.pos[2]],
        [body.pos[0], body.pos[1] + look::SNEAK_EYE, body.pos[2]],
    ];
    if eyes
        .iter()
        .all(|e| look::stares(w, *e, yaw, pitch).is_none())
    {
        (yaw, pitch)
    } else {
        (yaw, down)
    }
}

/// The dragon as the server sends it: its position and phase (`None` while not sent).
pub fn dragon(w: &World) -> Option<([f64; 3], Option<i32>)> {
    w.entities
        .values()
        .filter(|e| e.kind == EntityKind::EnderDragon && !e.dead)
        .map(|e| {
            let phase = match e.metadata.get(&DRAGON_PHASE_INDEX) {
                Some(MetaValue::Int(p)) => Some(*p),
                Some(_) | None => None,
            };
            (e.pos, phase)
        })
        .next()
}

/// The bunker's shaft is begun only with the dragon farther than this, or perched.
pub const DRAGON_DIG_CLEAR: f64 = 64.0;

/// No dragon sent, or farther than `range`, or perched.
pub fn dragon_away(w: &World, range: f64) -> bool {
    let Some(body) = w.body else {
        return true;
    };
    dragon(w).is_none_or(|(pos, phase)| {
        dist(pos, body.pos) > range || phase.is_some_and(|p| PERCHED_PHASES.contains(&p))
    })
}

/// The bridge may be cut: no dragon sent, or farther than `DRAGON_CLEAR`, or perched.
pub fn dragon_calm(w: &World) -> bool {
    let Some(body) = w.body else {
        return true;
    };
    dragon(w).is_none_or(|(pos, phase)| {
        dist(pos, body.pos) > DRAGON_CLEAR || phase.is_some_and(|p| PERCHED_PHASES.contains(&p))
    })
}

/// An end crystal the server has sent and not removed.
pub fn crystals_alive(w: &World) -> usize {
    w.entities
        .values()
        .filter(|e| e.kind == EntityKind::EndCrystal && !e.dead)
        .count()
}

/// A side of `feet` drops to the void: the cell beside its floor and every cell under it down to
/// the dimension's floor are loaded and clear (no ground under it in loaded chunks).
pub fn void_edge(w: &World, feet: Cell) -> bool {
    SIDES
        .iter()
        .any(|(dx, dz)| void_column(w, (feet.0 + dx, feet.1 - 1, feet.2 + dz)))
}

/// `c` and every cell under it down to the dimension's floor are loaded and clear: a fall from
/// there ends in the void.
pub fn void_column(w: &World, c: Cell) -> bool {
    let Some(min_y) = w.dimension.as_ref().and_then(|d| d.min_y) else {
        return false;
    };
    let mut cells = path::Cells::new(w);
    c.1 >= min_y && (min_y..=c.1).all(|y| cells.at((c.0, y, c.2)) == path::Class::Clear)
}

/// Under the end stone: a full block over the feet column and over every open side column
/// within the sky check (the bunker, its tunnels and the stairs down). There no pocket is sealed
/// from an angry enderman: the 3-high stair cells kept failing the 2-high test, and the pockets
/// sealed in them shut the way home (race 45884609352: 499 "provoked enderman", both stocks
/// ended "no way back to the bunker").
pub fn covered(w: &World) -> bool {
    let Some(body) = w.body else {
        return false;
    };
    let f = path::stand_cell(w, body.pos);
    let roofed =
        |c: Cell| (c.1 + 2..c.1 + 2 + world::stage::SKY_CHECK).any(|y| solid(w, (c.0, y, c.2)));
    open(w, f)
        && roofed(f)
        && SIDES.iter().all(|(dx, dz)| {
            let n = (f.0 + dx, f.1, f.2 + dz);
            !(open(w, n) && open(w, (n.0, n.1 + 1, n.2))) || roofed(n)
        })
}

/// Covered notes are written at most this often (a second's worth of angry endermen at once).
pub const COVERED_NOTE_EVERY: u64 = 600;

/// An area cloud's radius: `AreaEffectCloud.DATA_RADIUS`, a float at metadata index 8 (after
/// Entity's 0 to 7); 3 (its default) when not sent.
pub const CLOUD_RADIUS_INDEX: u8 = 8;
/// A route keeps this far outside a cloud's radius (the plan's 20g breath margin).
pub const CLOUD_MARGIN: f64 = 1.5;

/// The first cell of `cells` inside an area cloud (the dragon's breath, a fireball's splash),
/// with the cloud's centre: within its radius and `CLOUD_MARGIN` on the plane and 3 of its height.
pub fn cloud_on(w: &World, cells: &[Cell]) -> Option<(Cell, [f64; 3])> {
    let clouds: Vec<([f64; 3], f64)> = w
        .entities
        .values()
        .filter(|e| e.kind == EntityKind::AreaEffectCloud && !e.dead)
        .map(|e| {
            let r = match e.metadata.get(&CLOUD_RADIUS_INDEX) {
                Some(MetaValue::Float(r)) => f64::from(*r),
                Some(_) | None => 3.0,
            };
            (e.pos, r)
        })
        .collect();
    cells.iter().find_map(|c| {
        let at = [f64::from(c.0) + 0.5, f64::from(c.1), f64::from(c.2) + 0.5];
        clouds
            .iter()
            .find(|(p, r)| {
                ((at[0] - p[0]).powi(2) + (at[2] - p[2]).powi(2)).sqrt() <= r + CLOUD_MARGIN
                    && (at[1] - p[1]).abs() <= 3.0
            })
            .map(|(p, _)| (*c, *p))
    })
}

/// A walk with a whole route to its goal: a partial one (which `route_now` takes for a goal walk)
/// is no way home through tunnels, it wanders toward a shut cell.
fn found(walk: &mut Walk, w: &World, tick: u64) -> bool {
    walk.route_now(w, tick) && walk.route == Some(path::Status::Found)
}

/// The bunker is left only with no dragon fireball and no area cloud this near its stair's top.
pub const STAIR_CLEAR: f64 = 8.0;

/// A dragon fireball or an area cloud within `range` of `c`: its kind and place.
pub fn fire_near(w: &World, c: Cell, range: f64) -> Option<(EntityKind, [f64; 3])> {
    let at = [f64::from(c.0) + 0.5, f64::from(c.1), f64::from(c.2) + 0.5];
    w.entities
        .values()
        .filter(|e| {
            !e.dead
                && matches!(
                    e.kind,
                    EntityKind::DragonFireball | EntityKind::AreaEffectCloud
                )
        })
        .find(|e| dist(e.pos, at) <= range)
        .map(|e| (e.kind, e.pos))
}

/// End stone enough to begin the crystals' pillars when a strafe calls the bot out of the stock
/// (the spikes' pillars rise 15 to 40 a crystal, 20f).
pub const STOCK_ENOUGH: i32 = 64;
/// Seals that may fail in a row before no more are begun.
pub const SEAL_TRIES: u32 = 3;
/// A fireball in flight this near (no longer a reason to seal: wall 15).
pub const STRAFE_RANGE: f64 = 64.0;
/// The dragon's strafe phase (`EnderDragonPhase.STRAFE_PLAYER`, 1).
pub const STRAFE_PHASE: i32 = 1;

/// A dragon fireball in flight within `STRAFE_RANGE` of the bot: its kind and place (frontier
/// race 45931225605 lane 1: the fireball aimed at the bot came into its open bunker, the cloud
/// 0.0 off it). Not the strafe alone: a strafe ends only once the dragon has seen its target
/// within 64 for 5 ticks and fired (`DragonStrafePlayerPhase`, probe 45938702513), so a bot
/// sealed for a whole strafe holds it for good.
pub fn strafe_threat(w: &World) -> Option<(EntityKind, [f64; 3])> {
    let body = w.body?;
    w.entities
        .values()
        .filter(|e| !e.dead && e.kind == EntityKind::DragonFireball)
        .find(|e| dist(e.pos, body.pos) <= STRAFE_RANGE)
        .map(|e| (e.kind, e.pos))
}

/// A strafe held near the bot: the dragon in its strafe within `STRAFE_RANGE`, or a fireball in
/// flight within it. No path of E3's takes the bot under the ground then (a bot out of sight holds
/// the strafe for good: the coordinator, wall 17).
pub fn strafe_near(w: &World) -> bool {
    let Some(body) = w.body else {
        return false;
    };
    strafe_threat(w).is_some()
        || dragon(w).is_some_and(|(pos, phase)| {
            phase == Some(STRAFE_PHASE) && dist(pos, body.pos) <= STRAFE_RANGE
        })
}

/// A lull: no dragon sent, or the dragon holding (phase 0) farther than `STRAFE_RANGE` off. Only
/// in one may the stock resume, or a retreat or a meal take the bot into the bunker.
pub fn lull(w: &World) -> bool {
    let Some(body) = w.body else {
        return true;
    };
    dragon(w).is_none_or(|(pos, phase)| phase == Some(0) && dist(pos, body.pos) > STRAFE_RANGE)
}

/// The calm gate's distance (the coordinator's rule, shared with E4): the dragon holding (phase 0)
/// at least this far off is calm (`Plan::calm_why`; holding over 64 off is seldom true for long:
/// race 46071506005).
pub const CALM_FROM: f64 = 40.0;
/// Unused since race 46079924222 dropped the closing test (a holding circle closes on part of
/// every arc); kept so a recorded plan's fields still read.
pub const CALM_TICKS: u64 = 20;
pub const CALM_CLOSING: f64 = 1.0;

/// The dragon is strafing (any distance): a hold for a cloud alone is capped.
pub fn strafing(w: &World) -> bool {
    dragon(w).is_some_and(|(_, phase)| phase == Some(STRAFE_PHASE))
}

/// The stairs down's foot is kept only this far or more under the bunker's feet.
pub const STOCK_FOOT_DEPTH: i32 = 3;
/// Pickaxe uses kept for dig-outs: no surface dig into them (the End has no wood and the bot no
/// sticks: a broken pickaxe is final).
pub const PICK_RESERVE: i32 = 40;

/// Blocks a pillar is built of: end stone, and the cobblestone, cobbled deepslate and netherrack
/// carried (E4 builds from any; the frontier bot carries about 92: the first pillar may need no
/// mining at all).
pub fn pillar_blocks(w: &World) -> i32 {
    // E4's own count, so the stock and the climb agree (frontier race 46055289196).
    crate::spikes::pillar_blocks(w)
}

/// The hotbar slot (0 to 8) of the most worn pickaxe there, used first so another stays fresh.
pub fn most_worn_pick(w: &World) -> Option<u8> {
    let picks = data::generated::tags::item_tag("pickaxes").unwrap_or(&[]);
    (36i16..=44)
        .filter(|s| {
            w.inventory
                .slots
                .get(s)
                .is_some_and(|(k, _)| picks.contains(k))
        })
        .filter_map(|s| w.inventory.uses_left(s).map(|u| (u, s)))
        .min()
        .and_then(|(_, s)| u8::try_from(s - 36).ok())
}

/// Surface mining only this far or more from the fountain (the perch's reach: race 46038776204
/// lane 4 mined at 24 while the dragon landed and sat).
pub const MINE_FROM_FOUNTAIN: f64 = 40.0;

/// The dragon landing (2, 3), on its perch (5 to 7) or charging (8).
pub fn dragon_down_or_charging(w: &World) -> bool {
    dragon(w).is_some_and(|(_, phase)| phase.is_some_and(|p| matches!(p, 2 | 3 | 5 | 6 | 7 | 8)))
}

/// A full air supply (the player's metadata index 1), and how recent a drown hit counts.
pub const FULL_AIR: i32 = 300;
pub const DROWN_RECENT: u64 = 40;
/// The guard acts only under this much air (about a third of the 300: time to swim out yet).
pub const LOW_AIR: i32 = 100;

/// E4's "too few blocks" notes count this many ticks back.
pub const WANTED_RECENT: u64 = 200;

/// The number before " wanted" in a note ("29 blocks held, 37 wanted for the pillar …" gives 37).
pub fn wanted_in(text: &str) -> Option<i32> {
    let at = text.find(" wanted")?;
    let head = text.get(..at)?;
    let digits: String = head
        .chars()
        .rev()
        .take_while(char::is_ascii_digit)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    digits.parse().ok()
}

/// Ground walked to for mining, kept so the next walk goes elsewhere.
pub const MINE_TRIED_KEPT: usize = 16;
/// How far round the feet the next mining ground is looked for.
pub const MINE_LOOK: i32 = 12;

/// The next ground to mine from: a cell standing on exposed surface end stone, `MINE_FROM_FOUNTAIN`
/// or more from the fountain, with a block to dig beside it (`surface_cell`), not one of `tried`,
/// nearest the feet first, within `MINE_LOOK`.
pub fn mine_ground(w: &World, feet: Cell, tried: &[Cell]) -> Option<Cell> {
    let mut best: Option<(i32, Cell)> = None;
    for dx in -MINE_LOOK..=MINE_LOOK {
        for dz in -MINE_LOOK..=MINE_LOOK {
            let d2 = dx * dx + dz * dz;
            if d2 < 4 || best.is_some_and(|(b, _)| d2 >= b) {
                continue;
            }
            let (x, z) = (feet.0 + dx, feet.2 + dz);
            let at = [f64::from(x) + 0.5, 0.0, f64::from(z) + 0.5];
            if flat_to_fountain(at) < MINE_FROM_FOUNTAIN {
                continue;
            }
            let Some(top) = surface_y(w, x, z, feet.1 + 8) else {
                continue;
            };
            let cell = (x, top + 1, z);
            if kind(w, (x, top, z)) != Some(BlockKind::EndStone)
                || tried.contains(&cell)
                || !path::Cells::new(w).standable(cell)
                || surface_cell(w, cell).is_none()
            {
                continue;
            }
            best = Some((d2, cell));
        }
    }
    best.map(|(_, c)| c)
}

/// No full block at the feet's height this near: the true ground, where a dig one under may go.
pub const PIT_LOOK: i32 = 2;

/// Runs of wooden pickaxes at a placed table at most (the frontier bot's wood makes two or three).
pub const WOOD_RUNS: u32 = 3;

/// How deep the feet stand under the ground round them: the highest ground's top within 2
/// columns over the feet's floor, in blocks (1 a one-deep pit), with the heading toward it; `None`
/// on open ground (no ground higher than the feet's floor) or on a slope (fewer than three sides
/// walled two or more over the feet).
pub fn pit_depth(w: &World, feet: Cell) -> Option<(i32, (i32, i32))> {
    let mut best: Option<(i32, (i32, i32))> = None;
    for dx in -2i32..=2 {
        for dz in -2i32..=2 {
            if (dx, dz) == (0, 0) {
                continue;
            }
            let Some(top) = surface_y(w, feet.0 + dx, feet.2 + dz, feet.1 + 12) else {
                continue;
            };
            let depth = top + 1 - feet.1;
            if depth > 0 && best.is_none_or(|(b, _)| depth > b) {
                let dir = if dx.abs() >= dz.abs() {
                    (dx.signum(), 0)
                } else {
                    (0, dz.signum())
                };
                best = Some((depth, dir));
            }
        }
    }
    // A pit, not a slope: three or more of the four sides walled two or more over the feet.
    let walled = SIDES
        .iter()
        .filter(|(dx, dz)| {
            surface_y(w, feet.0 + dx, feet.2 + dz, feet.1 + 12).is_some_and(|t| t + 1 - feet.1 >= 2)
        })
        .count();
    best.filter(|(d, _)| *d <= 1 || walled >= 3)
}

/// A surface dig keeps this far from any void edge (a fall there is a death).
pub const VOID_KEEP: i32 = 3;
/// Walks for surface end stone a hand-back at most, and the length of one.
pub const SURFACE_WALKS: u32 = 12;
pub const SURFACE_STEP: f64 = 4.0;

/// The surface end stone to dig from `feet`: an end stone cell beside the feet at their height,
/// or one under an open cell beside them (its top face exposed), never the cell under the feet,
/// and with no void column within `VOID_KEEP` of it.
pub fn surface_cell(w: &World, feet: Cell) -> Option<Cell> {
    surface_cell_at(w, feet, true)
}

/// `surface_cell`, the cells one under an open cell beside the feet only with `under` (never once
/// the feet are below where the mining began: the pit stays one deep and walkable, race
/// 45988967677 lanes 1 and 5 stalled in surface-mining pits).
pub fn surface_cell_at(w: &World, feet: Cell, under_ok: bool) -> Option<Cell> {
    let near_void = |c: Cell| {
        (-VOID_KEEP..=VOID_KEEP)
            .any(|dx| (-VOID_KEEP..=VOID_KEEP).any(|dz| void_column(w, (c.0 + dx, c.1, c.2 + dz))))
    };
    // A block beside the feet at their height whose drop lands where it lies, on a full block,
    // within the pickup's reach, first (race 46038776204 lane 8: 77 surface digs for 51 end stone,
    // 6 "Uncollected", about 160 ticks a block). A block one under an open cell beside the feet
    // drops into a hole the collect walks into: only with `under_ok` (a trench's start, its walls
    // then cut from inside at the feet's height), and on flat ground: the cells beside open two
    // high (the same race, lanes 4 and 8: caught in their own pits, no dodge cell).
    let beside = SIDES.iter().filter_map(|(dx, dz)| {
        let c = (feet.0 + dx, feet.1, feet.2 + dz);
        (kind(w, c) == Some(BlockKind::EndStone) && solid(w, (c.0, c.1 - 1, c.2))).then_some(c)
    });
    // Flat, and on the true ground: no full block at the feet's height within `PIT_LOOK` (the bottom
    // of a wide trench looks flat too, and digging under it again made a pit 8 deep: race
    // 46066925064 lane 0, killed by breath mining at (7, 54, -42)).
    let flat = SIDES.iter().all(|(dx, dz)| {
        let b = (feet.0 + dx, feet.1, feet.2 + dz);
        open(w, b) && open(w, (b.0, b.1 + 1, b.2))
    }) && (-PIT_LOOK..=PIT_LOOK)
        .all(|dx| (-PIT_LOOK..=PIT_LOOK).all(|dz| !solid(w, (feet.0 + dx, feet.1, feet.2 + dz))));
    let under = SIDES.iter().filter_map(|(dx, dz)| {
        let b = (feet.0 + dx, feet.1, feet.2 + dz);
        let c = (b.0, b.1 - 1, b.2);
        (under_ok
            && flat
            && kind(w, c) == Some(BlockKind::EndStone)
            && solid(w, (c.0, c.1 - 1, c.2)))
        .then_some(c)
    });
    beside
        .chain(under)
        .find(|c| *c != (feet.0, feet.1 - 1, feet.2) && !near_void(*c))
}

/// The crystals are done: the `crystals` stage reached (every crystal gone). Before it the End is
/// worked in the open (no bunker, no tunnels).
pub fn crystals_done(w: &World) -> bool {
    w.stage_reached
        .is_some_and(|s| s >= world::stage::Stage::Crystals)
}

/// The block a bunker or a bridge is laid with: end stone first (dragon-immune), then the walk's
/// bridge blocks.
pub fn lay_item(w: &World) -> Option<ItemKind> {
    if craft::count(w, ItemKind::EndStone) > 0 {
        return Some(ItemKind::EndStone);
    }
    path::bridge_item(w)
}

/// The highest full block in a column, read down from `top`: the surface (its top face is open
/// to the sky, seen). `None` with the column not loaded or empty.
pub fn surface_y(w: &World, x: i32, z: i32, top: i32) -> Option<i32> {
    let mut cells = path::Cells::new(w);
    (0..=top)
        .rev()
        .find(|y| cells.at((x, *y, z)) == path::Class::Solid)
}

/// The bunker's cells: its feet cell, the roof over its head and the door's cells (the stair out
/// along `door`: its first step's feet and head, the second step's feet).
pub fn bunker_cells(b: Cell, (dx, dz): (i32, i32)) -> (Cell, Cell, [Cell; 7]) {
    let roof = (b.0, b.1 + 2, b.2);
    // Three steps up to the surface (the bunker is four down: two of end stone over its head),
    // each step's feet and head cut and the room over the head before it.
    let at = |i: i32, y: i32| (b.0 + i * dx, b.1 + y, b.2 + i * dz);
    let door = [
        at(1, 1),
        at(1, 2),
        at(1, 3),
        at(2, 2),
        at(2, 3),
        at(3, 3),
        at(3, 4),
    ];
    (b, roof, door)
}

/// A side of `c` with a full block beside it at its height, never `not`: the block a block laid
/// into `c` is clicked on, with the face toward `c`.
pub fn support(w: &World, c: Cell, not: Option<(i32, i32)>) -> Option<(Cell, i8)> {
    SIDES
        .iter()
        .filter(|s| Some(**s) != not)
        .map(|(dx, dz)| ((c.0 + dx, c.1, c.2 + dz), face_to((-dx, -dz))))
        .find(|(n, _)| solid(w, *n))
}

/// The bunker's shaft from `feet` (on the ground), `against` the ground block beside its top
/// cell: never open to the sky (race 45878860222 lane 1: a fireball into the open shaft). A post
/// of two blocks on `against` first, then four times: a dig under the feet, the fall, and the
/// cell over the new head laid at once (on the post above the ground, on the shaft's side below).
pub fn shaft_ops(feet: Cell, against: Cell) -> Vec<Op> {
    let s = feet.1 - 1;
    let post = [(against.0, s + 1, against.2), (against.0, s + 2, against.2)];
    let mut ops = vec![
        Op::Centre,
        Op::Place {
            cell: post[0],
            against,
            face: 1,
        },
        Op::Place {
            cell: post[1],
            against: post[0],
            face: 1,
        },
    ];
    for d in 0..4 {
        ops.extend([
            Op::Centre,
            Op::Dig((feet.0, s - d, feet.2)),
            Op::Settle,
            Op::Roof((feet.0, s - d + 2, feet.2)),
        ]);
    }
    ops
}

/// One op of a work, in order.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Op {
    /// The feet to their cell's centre, sneaking (before a dig under them).
    Centre,
    /// A cell dug, unless it is open already.
    Dig(Cell),
    /// The feet on the ground again (after a fall into a cell dug under them).
    Settle,
    /// A block laid into `cell`, clicked on `against`'s `face`; skipped when the cell is not
    /// open.
    Place { cell: Cell, against: Cell, face: i8 },
    /// A block laid into `cell` (over the head) on whichever side block is there when it is
    /// laid; skipped when the cell is not open. Counted in `EndState::roofs`.
    Roof(Cell),
    /// The feet onto `cell` (a stair's step, one up and over), steered with a jump; done once the
    /// feet are there or higher.
    Step(Cell),
    /// One block up: a jump from the cell's centre and a block put into the cell the feet left
    /// at the jump's top (arrival's shaft, the pearls hunt's pillar).
    Rise,
}

/// A stock run out: the stairs down, or a level arm.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum StockRun {
    Down,
    Arm(u8),
}

/// What a work is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum WorkKind {
    /// The bunker dug four down and roofed two deep.
    Build,
    /// A pillar up on the platform to the bridge's height.
    Pillar,
    /// Up the opened bunker's stair onto the ground.
    Exit,
    /// The roof and the door laid back from inside.
    Seal,
    /// The roof and the door's stair dug, to leave.
    Open,
}

/// A short list of digs and blocks laid, a tick at a time.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Work {
    pub kind: WorkKind,
    pub ops: Vec<Op>,
    pub dig: Option<Dig>,
    pub clicks: u32,
    pub click_at: u64,
    pub op_at: u64,
    pub done: u32,
    /// A rise's jump: the cell it left, and whether the block went in.
    #[serde(default)]
    pub jump_from: Option<Cell>,
    #[serde(default)]
    pub jumped_click: bool,
}

/// The bridge in hand.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Bridge {
    pub since: u64,
    /// The cell a block is being laid into (the floor ahead or a guard), with its clicks.
    pub laying: Option<Cell>,
    pub clicks: u32,
    pub click_at: u64,
    /// The progress invariant: the farthest cell reached along the bridge, and when.
    pub best: i32,
    pub best_at: u64,
    /// Dragon waits: whether one is in hand, its ticks in all.
    pub waiting: bool,
    pub wait_ticks: u64,
}

/// The End's state (E3's, one field of `Plan`).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct EndState {
    /// Arrival noted.
    #[serde(default)]
    pub arrived: bool,
    /// The bridge is over: the feet on the island's end stone.
    #[serde(default)]
    pub bridged: bool,
    #[serde(default)]
    pub bridge: Option<Bridge>,
    /// Bridge blocks laid, guards laid, guard cells given up, dragon waits begun.
    #[serde(default)]
    pub laid: u32,
    #[serde(default)]
    pub guards: u32,
    #[serde(default)]
    pub guard_refused: Vec<Cell>,
    #[serde(default)]
    pub waits: u32,
    /// Stair runs up through a cliff.
    #[serde(default)]
    pub cliff_runs: u32,
    /// Walks to the bunker's site begun, and the bearing tried next.
    #[serde(default)]
    pub site_walks: u32,
    /// The work in hand, and the eat in hand.
    #[serde(default)]
    pub work: Option<Work>,
    #[serde(default)]
    pub eat: Option<eat::Eat>,
    /// The bunker's door: the stair out runs this way.
    #[serde(default)]
    pub door: Option<(i32, i32)>,
    /// Stock runs begun, and the stock over.
    #[serde(default)]
    pub stock_runs: u32,
    #[serde(default)]
    pub stock_over: bool,
    /// In the bunker to heal (until `HEALED`), retreats begun, walks back begun.
    #[serde(default)]
    pub healing: bool,
    #[serde(default)]
    pub retreats: u32,
    #[serde(default)]
    pub home_walks: u32,
    /// Hand-offs begun, and the last hold noted.
    #[serde(default)]
    pub handoffs: u32,
    #[serde(default)]
    pub hold_noted: bool,
    /// Ticks the bunker or a tunnel stood for a pocket from an angry enderman, and the last note.
    #[serde(default)]
    pub covered_ticks: u64,
    #[serde(default)]
    pub covered_noted: Option<u64>,
    /// Stair runs up out of the tunnels begun.
    #[serde(default)]
    pub out_runs: u32,
    /// The stock's runs: the one out (none between runs), the stairs' foot, the arms (heading,
    /// tip), the arm walked to, whether the bot is on its way back, and runs ended at home.
    #[serde(default)]
    pub stock_out: Option<StockRun>,
    #[serde(default)]
    pub stock_foot: Option<Cell>,
    #[serde(default)]
    pub arms: Vec<((i32, i32), Option<Cell>)>,
    #[serde(default)]
    pub going: Option<u8>,
    #[serde(default)]
    pub returning: bool,
    #[serde(default)]
    pub stock_back: u32,
    /// The stock paused for a strafe (resumed in its next lull), and pauses begun.
    #[serde(default)]
    pub strafe_paused: bool,
    #[serde(default)]
    pub strafe_pauses: u32,
    /// The crystals' task handed back (returned none with a crystal alive), and stocks begun again.
    #[serde(default)]
    pub handed_back: bool,
    #[serde(default)]
    pub restocks: u32,
    /// The feet's height where this surface mining began: no cell under one beside the feet once
    /// they are below it.
    #[serde(default)]
    pub surface_y: Option<i32>,
    /// The drowning guard: in force, its dig over the head, guards begun.
    #[serde(default)]
    pub drowning: bool,
    #[serde(default)]
    pub drown_dig: Option<Dig>,
    #[serde(default)]
    pub drown_guards: u32,
    /// Issue 170: the side swum to for air beside a shut cell over the eye, and swims begun.
    #[serde(default)]
    pub drown_side: Option<(i32, i32)>,
    #[serde(default)]
    pub drown_swims: u32,
    /// Issue 170: digs over the head done standing on the floor under the water (5 times the
    /// dry time, not 25 held afloat).
    #[serde(default)]
    pub drown_floor_digs: u32,
    /// Issue 170: the air swum back to through the water (no air straight up), and routes begun.
    #[serde(default)]
    pub drown_route: Option<Cell>,
    #[serde(default)]
    pub drown_routes: u32,
    /// Issue 170: digs over the head let go (their cell open, or the air short with a way back).
    #[serde(default)]
    pub drown_let_go: u32,
    /// Issue 176: the route in hand already held past the budget its air gives (noted once a
    /// route), and such holds.
    #[serde(default)]
    pub drown_route_held: bool,
    #[serde(default)]
    pub drown_holds: u32,
    /// Issue 172: the route in hand already sunk for (noted once a route), and such sinks: a
    /// step to a side too low for the box is taken from its floor, not pressed into from above.
    #[serde(default)]
    pub drown_route_sunk: bool,
    #[serde(default)]
    pub drown_sinks: u32,
    /// Issue 176: the shut cell over the eye last refused for the water over it, and such
    /// refusals.
    #[serde(default)]
    pub drown_held_back: Option<Cell>,
    #[serde(default)]
    pub drown_held_backs: u32,
    /// The cell of the surface dig in hand (cut for a cloud on the feet).
    #[serde(default)]
    pub surface_dig: Option<Cell>,
    /// Wooden pickaxe runs begun.
    #[serde(default)]
    pub wood_runs: u32,
    /// The dragon's distance by tick, the last `CALM_TICKS` and a few (the calm gate).
    #[serde(default)]
    pub dragon_dists: Vec<(u64, f64)>,
    /// Mining ground walked to, the newest last.
    #[serde(default)]
    pub mine_tried: Vec<Cell>,
    /// The hold for the dragon noted.
    #[serde(default)]
    pub dragon_held_noted: bool,
    /// Surface digs' pickaxe uses, and the reserve's hold noted.
    #[serde(default)]
    pub surface_uses: u32,
    #[serde(default)]
    pub reserve_noted: bool,
    /// The surface stock before the crystals is over (the target held, or none in reach).
    #[serde(default)]
    pub open_stock_over: bool,
    /// Surface end stone digs begun and walks for it in this hand-back.
    #[serde(default)]
    pub surface_digs: u32,
    #[serde(default)]
    pub surface_walks: u32,
    /// The first stock run's wait for a lull, noted.
    #[serde(default)]
    pub lull_wait_noted: bool,
    /// Seals failed in a row.
    #[serde(default)]
    pub seal_fails: u32,
    /// When the wait for fire by the stair began.
    #[serde(default)]
    pub fire_since: Option<u64>,
    /// A wait for a fireball or cloud by the stair in hand, and waits begun.
    #[serde(default)]
    pub fire_waiting: bool,
    #[serde(default)]
    pub fire_waits: u32,
    /// The stair's steps walked: stairs up on if no sky is over the top.
    #[serde(default)]
    pub exit_up: bool,
    /// The first tick seen in the End.
    #[serde(default)]
    pub end_since: Option<u64>,
    /// The bunker opened to leave: the walk up its stair is due.
    #[serde(default)]
    pub exit_walk: bool,
    /// Rounds of site walks begun again.
    #[serde(default)]
    pub site_rounds: u32,
    /// Bunker shafts begun, cells over the head laid in them, dragon waits before one.
    #[serde(default)]
    pub shafts: u32,
    #[serde(default)]
    pub roofs: u32,
    #[serde(default)]
    pub dig_waits: u32,
    #[serde(default)]
    pub dig_waiting: bool,
    /// Walks to the bunker held back for a cloud on the way.
    #[serde(default)]
    pub cloud_waits: u32,
    /// Up a pillar handed to the crystals' task for the way down, noted.
    #[serde(default)]
    pub down_noted: bool,
    // >>> seen End (issue 70)
    /// The bridge's floor, once read from the end stone seen (or settled at the level stood on).
    #[serde(default)]
    pub floor: Option<i32>,
    /// Ticks waited for the columns west of the platform to load.
    #[serde(default)]
    pub floor_waits: u32,
    /// The column (x, z) where a bridge over a lower island ends: set once end stone is seen
    /// under the bridge two and three columns ahead.
    #[serde(default)]
    pub low_stop: Option<(i32, i32)>,
    // <<< seen End
}

/// Where a work stands after a tick.
enum WorkStep {
    Running(Controls),
    Done,
    Failed(String),
}

fn down(w: &World) -> Controls {
    let (yaw, pitch) = end_look(w, None);
    Controls {
        yaw: f64::from(yaw),
        pitch: Some(pitch),
        ..Controls::default()
    }
}

/// Toward the feet cell's centre, sneaking; `None` once within `CENTRE`.
fn centre(w: &World, feet: Cell) -> Option<Controls> {
    let body = w.body?;
    let (dx, dz) = (
        f64::from(feet.0) + 0.5 - body.pos[0],
        f64::from(feet.2) + 0.5 - body.pos[2],
    );
    (dx.abs() > CENTRE || dz.abs() > CENTRE).then(|| Controls {
        forward: true,
        sneak: true,
        yaw: (-dx).atan2(dz).to_degrees(),
        ..down(w)
    })
}

/// The stock tunnel's heading for run `n`: a widening square spiral from the bunker (legs of
/// 1, 1, 2, 2, 3, 3 ... runs), starting a quarter turn from the door so the stair out stays clear.
pub fn stock_dir(door: (i32, i32), n: u32) -> (i32, i32) {
    let mut leg = 0u32;
    let mut left = n;
    loop {
        let len = leg / 2 + 1;
        if left < len {
            break;
        }
        left -= len;
        leg += 1;
    }
    let mut d = (-door.1, door.0);
    for _ in 0..leg % 4 {
        d = (-d.1, d.0);
    }
    d
}

impl Plan {
    // >>> E3 (issue 20e)
    /// The End's next task, or `None` with a step of E3's own in hand (the bridge, a work, an
    /// eat) or nothing to begin: arrival, bridge, island, bunker, stock; then the crystals while
    /// one is alive, then the dragon.
    pub fn end_task(&mut self, w: &World, tick: u64) -> Option<Task> {
        if !in_end(w) {
            return None;
        }
        let body = w.body?;
        // >>> exit (80): once the dragon is dead, the exit outranks every row of the End's
        // (race 46221357439 lane 0: the fight handed back 200 ticks after the kill, inside the
        // wait for the exit portal, and E3's "up a pillar" row held the bot to NoProgress; the
        // dragon dead at 38,940, no win). The fight's `Want::Exit` walks into the portal.
        if (self.dragon.dead || w.dragon_dead.is_some())
            && !w.won
            && let Some(t) = self.dragon_task(w, tick)
        {
            self.note(
                tick,
                "exit: the dragon dead, the exit first".to_owned(),
                format!(
                    "ahead of the End's rows; {} pillars standing, the feet at {:?}",
                    self.spikes.pillars.len(),
                    path::stand_cell(w, body.pos)
                ),
            );
            return Some(t);
        }
        // <<< exit (80)
        let feet = path::stand_cell(w, body.pos);
        let floor = kind(w, (feet.0, feet.1 - 1, feet.2));
        // A resume past the island (a snapshot on a spike's stand, a pillar): no arrival and never a
        // bridge (race 46108868213 lane 3: resumed atop spike [42, 0] at (42.5, 82, 3.5), taken for a
        // fresh arrival, a sky bridge west at y 81, knocked off, dead).
        if !self.end.bridged
            && w.stage_reached
                .is_some_and(|s| s >= world::stage::Stage::Island)
        {
            self.end.arrived = true;
            self.end.bridged = true;
            self.note(
                tick,
                format!("end: resumed at {feet:?}, past the island"),
                format!(
                    "stage {:?}: no arrival, no bridge; {:.0} from the fountain",
                    w.stage_reached,
                    flat_to_fountain(body.pos)
                ),
            );
        }
        // Up a spike or a pillar: E4's step-off first, before any other path of E3's.
        if self.end.bridged
            && (crate::spikes::on_spike(w, feet)
                || crate::spikes::on_pillar(w, feet, &self.spikes.pillars))
            && let Some(t) = self.end_spikes(w, tick)
        {
            if !self.end.down_noted {
                self.end.down_noted = true;
                self.note(
                    tick,
                    format!("end: up a spike or pillar at {feet:?}, the crystals' task first"),
                    "E4's step-off and descent".to_owned(),
                );
            }
            return Some(t);
        }
        if !self.end.arrived {
            self.end.arrived = true;
            self.note(
                tick,
                format!("end: arrived at {feet:?}"),
                format!(
                    "{:.0} from the fountain; {} end stone, {} bridge blocks held",
                    flat_to_fountain(body.pos),
                    craft::count(w, ItemKind::EndStone),
                    path::bridge_blocks(w)
                ),
            );
        }
        // The planner's give-up counts walks across phases; the End's own steps bound themselves.
        self.failed_in_row = 0;
        // 1. The bridge, then any cliff of end stone climbed from inside.
        if !self.end.bridged {
            if floor == Some(BlockKind::EndStone) && world::stage::open_sky(w) {
                self.end.bridged = true;
                self.note(
                    tick,
                    format!("end: on the island at {feet:?}"),
                    format!(
                        "end stone under the feet, {:.0} from the fountain; {} bridge blocks, {} guards laid, {} dragon waits",
                        flat_to_fountain(body.pos),
                        self.end.laid,
                        self.end.guards,
                        self.end.waits
                    ),
                );
            } else if self.cliff_ahead(w, feet) || floor == Some(BlockKind::EndStone) {
                return self.cliff_stairs(w, feet, tick);
            } else if body.on_ground && self.end.floor.is_none() && !self.read_floor(w, feet, tick)
            {
                // The columns west are still loading: the floor is read once they are.
                self.retry_at = tick + 1;
                return Some(Task::Idle);
            } else if let Some(floor) = self.end.floor
                && feet.1 <= floor
                && body.on_ground
            {
                // Under the bridge's height on the platform: a pillar up first.
                let rises = floor + 1 - feet.1;
                let mut ops = vec![Op::Centre];
                ops.extend((0..rises).map(|_| Op::Rise));
                self.note(
                    tick,
                    format!("end: pillar up {rises} at {feet:?}"),
                    format!(
                        "the bridge runs at floor {floor}, onto the island's edge; {} blocks held",
                        path::bridge_blocks(w)
                    ),
                );
                self.end.work = Some(Work::new(WorkKind::Pillar, ops, tick));
                return None;
            } else {
                self.end.bridge = Some(Bridge {
                    since: tick,
                    laying: None,
                    clicks: 0,
                    click_at: 0,
                    best: feet.0,
                    best_at: tick,
                    waiting: false,
                    wait_ticks: 0,
                });
                self.note(
                    tick,
                    format!("end: bridge west from {feet:?}"),
                    format!(
                        "{} bridge blocks held; guards on both sides, sneaking; cut only with the dragon over {DRAGON_CLEAR} off or perched",
                        path::bridge_blocks(w)
                    ),
                );
                return None;
            }
        }
        // Before the crystals are done, no bunker and no tunnels: the bot stays on the island's
        // surface in the open and mines its end stone there, in sight (the coordinator's decision
        // from frontier race 45978279345: five of eight died on or by the bunker's stair while it
        // opened, the shaft taking away the dodge; a cloud lands on any body within 4 of a
        // fireball's hit, through walls; lane 4 lived to 22,460 in the open with 27 dodges).
        if !crystals_done(w) {
            return self.open_task(w, feet, tick);
        }
        // 2. The bunker (after the crystals).
        let Some(b) = self.bunker.map(|[x, y, z]| (x, y, z)) else {
            let site = self.bunker_site(w, feet, tick);
            // >>> E5 (wall 56): the fight never waits on a bunker. With no site task, the dragon
            // down on its perch or the site's walks spent, the fight begins with none (race
            // 46101740935 lane 1: every crystal gone at 3,900, "no bunker site" 55 from the
            // fountain to 16,840, the dragon at 190 and never fought).
            if site.is_none()
                && (crate::dragon::view(w).is_some_and(|(_, v)| crate::dragon::grounded(&v))
                    || self.end.site_walks >= SITE_WALKS)
            {
                return self.end_dragon(w, tick);
            }
            // <<< E5
            return site;
        };
        let door = *self.end.door.get_or_insert((1, 0));
        let (_, roof, door_cells) = bunker_cells(b, door);
        let inside = feet == b;
        let sealed = !open(w, roof) && !open(w, door_cells[0]);
        // Down a notch under the bunker (E5's breath rule digs one; race 45918666403 lane 2: the
        // bot dug to (14, 56, 0) under its bunker at (14, 58, 0) and every way out from there was
        // refused to the cap): back up into the bunker once no fire is by its stair.
        if feet.0 == b.0
            && feet.2 == b.2
            && feet.1 < b.1
            && feet.1 >= b.1 - 3
            && body.on_ground
            && fire_near(w, door_cells[6], STAIR_CLEAR).is_none()
            && self.calm(w, tick)
        {
            let rises = b.1 - feet.1;
            self.note(
                tick,
                format!("end: up out of the notch to the bunker from {feet:?}"),
                format!("{rises} up into {b:?}"),
            );
            let mut ops = vec![Op::Centre];
            ops.extend((0..rises).map(|_| Op::Rise));
            self.end.work = Some(Work::new(WorkKind::Pillar, ops, tick));
            return None;
        }
        // The bunker open (its roof and first step dug) with a cell of its stair shut, the bot in
        // it or on its stair: the stair dug again (race 45969992660 lane 2: the step (12, 60, 0)
        // shut with the shaft open, no way out on foot). The open skips cells already dug.
        let stair_shut = open(w, roof)
            && open(w, door_cells[0])
            && door_cells[..6].iter().any(|c| !open(w, *c))
            && fire_near(w, door_cells[6], STAIR_CLEAR).is_none();
        if stair_shut
            && (inside || self.at_bunker(w))
            && !self
                .end
                .work
                .as_ref()
                .is_some_and(|wk| wk.kind == WorkKind::Open)
        {
            self.note(
                tick,
                "end: the bunker's stair dug again".to_owned(),
                format!("a cell of the stair shut, the roof and door open; from {feet:?}"),
            );
            self.end.work = Some(Work::new(
                WorkKind::Open,
                std::iter::once(roof)
                    .chain(door_cells)
                    .map(Op::Dig)
                    .collect(),
                tick,
            ));
            return None;
        }
        // Up a pillar or a spike, or a pillar of E4's still standing: the crystals' task brings
        // the bot down first, crystals left or not (E6's closed loop: the last crystal gone, the
        // bot stayed 18 up and asked for walks to the bunker 24 times).
        let up = crate::spikes::on_pillar(w, feet, &self.spikes.pillars)
            || crate::spikes::on_spike(w, feet)
            || !self.spikes.pillars.is_empty();
        let up_task = if up { self.end_spikes(w, tick) } else { None };
        if up && up_task.is_none() && crystals_alive(w) > 0 {
            self.end.handed_back = true;
        }
        if let Some(t) = up_task {
            if !self.end.down_noted {
                self.end.down_noted = true;
                self.note(
                    tick,
                    format!("end: up a pillar at {feet:?}, the crystals' task first"),
                    format!(
                        "{} crystals alive, {} pillars standing",
                        crystals_alive(w),
                        self.spikes.pillars.len()
                    ),
                );
            }
            return Some(t);
        }
        self.end.down_noted = false;
        // Home: the walks back count again (frontier race 45969992660 lane 1 spent its 24 walks to
        // a bunker with no way in by tick 2,300 and then stood idle at a spike's foot).
        if inside {
            self.end.home_walks = 0;
            self.end.hold_noted = false;
        }
        // Short of end stone for the crystals: mined from the island's surface where the bot
        // stands, in the dragon's sight (the same lane: the crystals handed back for 6 of 27 at
        // 1,820, the tunnel restock waited for a lull to 4,600, then stood 3,020 ticks idle). E5's
        // dodge and pace run ahead of this.
        if self.end.handed_back
            && crystals_alive(w) > 0
            && craft::count(w, ItemKind::EndStone) < STOCK_ENOUGH
            && world::stage::open_sky(w)
        {
            return self.surface_mine(w, feet, tick);
        }
        // 3. Retreat, eat and heal.
        let health = w.player.health.unwrap_or(20.0);
        let food = w.player.food.unwrap_or(20);
        let rules = self.table.as_ref().map(|t| t.survival.clone());
        let food_held = rules
            .as_ref()
            .and_then(|r| eat::best_food(w, r))
            .filter(|_| food < FED);
        if health < RETREAT_HEALTH && !self.end.healing {
            self.end.healing = true;
            self.end.retreats += 1;
            self.note(
                tick,
                "end: retreat to the bunker".to_owned(),
                format!(
                    "health {health:.1} under {RETREAT_HEALTH}; food {food}; retreat {}",
                    self.end.retreats
                ),
            );
        }
        if self.end.healing && health >= HEALED {
            self.end.healing = false;
            self.note(
                tick,
                "end: healed in the bunker".to_owned(),
                format!("health {health:.1}, food {food}"),
            );
        }
        // Into the bunker to heal and eat only in a lull (wall 17); else the hand-off's way.
        if (self.end.healing || food_held.is_some()) && (inside || self.calm(w, tick)) {
            if !inside {
                return self.walk_home(w, b, tick, "to heal and eat");
            }
            if !sealed && self.begin_seal(w, b, door, tick) {
                return None;
            }
            if let Some(item) = food_held {
                self.note(
                    tick,
                    format!("end: eat {item:?} in the bunker"),
                    format!("food {food} under {FED}, health {health:.1}"),
                );
                self.end.eat = Some(eat::Eat::new(w, item, tick));
                return None;
            }
            return None;
        }
        // 4. The stock, under the end stone.
        let stone = craft::count(w, ItemKind::EndStone);
        // The crystals handed back for want of blocks (E4's "no climb: too few blocks"; frontier
        // race 45959448248 lane 3 paused its stock for a strafe at 3,840 and held about 0 end stone
        // to the cap): the stock again, over or paused, in the next lull.
        if self.end.handed_back
            && crystals_alive(w) > 0
            && stone < STOCK_ENOUGH
            && (self.end.stock_over || self.end.strafe_paused)
            && self.calm(w, tick)
        {
            self.end.handed_back = false;
            self.end.stock_over = false;
            self.end.strafe_paused = false;
            self.end.stock_runs = 0;
            self.end.restocks += 1;
            self.note(
                tick,
                "end: stock again: the crystals handed back for blocks".to_owned(),
                format!(
                    "{stone} end stone held, under {STOCK_ENOUGH}; in a lull; restock {}",
                    self.end.restocks
                ),
            );
        }
        if !self.end.stock_over && (stone >= STOCK_WANTED || self.end.stock_runs >= STOCK_RUNS) {
            self.end.stock_over = true;
            self.note(
                tick,
                "end: stock over".to_owned(),
                format!(
                    "{stone} end stone held ({STOCK_WANTED} wanted) after {} runs",
                    self.end.stock_runs
                ),
            );
        }
        // A strafe: out from under the ground, so the dragon sees the bot and the strafe ends (it
        // ends only once the dragon has seen its target within 64 and fired: frontier race
        // 45947478869, three bots about 10,000 ticks in the stock's tunnels, "strafe: unseen …
        // no sky"). With `STOCK_ENOUGH` held the stock is over; with less it waits for the next
        // lull.
        if !self.end.stock_over && (strafing(w) || strafe_near(w)) {
            let stone = craft::count(w, ItemKind::EndStone);
            if stone >= STOCK_ENOUGH {
                self.end.stock_over = true;
                self.note(
                    tick,
                    "end: stock over for a strafe".to_owned(),
                    format!("{stone} end stone held ({STOCK_ENOUGH} enough to begin the pillars); up to be seen"),
                );
            } else if !self.end.strafe_paused {
                self.end.strafe_paused = true;
                self.end.strafe_pauses += 1;
                self.note(
                    tick,
                    "end: stock paused for a strafe".to_owned(),
                    format!(
                        "{stone} end stone held; up to be seen, pause {}",
                        self.end.strafe_pauses
                    ),
                );
            }
        } else if self.end.strafe_paused && self.calm(w, tick) {
            self.end.strafe_paused = false;
            self.note(
                tick,
                "end: stock resumed in a lull".to_owned(),
                "the dragon holding over 64 off".to_owned(),
            );
        }
        if !self.end.stock_over && !self.end.strafe_paused {
            // The first run waits for a lull, as a resume does.
            if self.end.stock_runs == 0 && !self.calm(w, tick) {
                if !self.end.lull_wait_noted {
                    self.end.lull_wait_noted = true;
                    self.note(
                        tick,
                        "end: stock waits for a lull".to_owned(),
                        "the dragon within 64 or not holding".to_owned(),
                    );
                }
                self.retry_at = tick + crate::RETRY_TICKS * 2;
                return None;
            }
            return self.stock_step(w, b, door, feet, inside, sealed, tick);
        }
        // The bunker opened to hand over: up its stair before any hand-off is asked (the
        // crystals' task, once asked, holds the bot in its own wait).
        if self.end.exit_walk && self.fire_at_stair(w, door_cells[6], tick) {
            // Open and waiting: shut again until the stair's top is clear (the open re-digs it).
            if inside && open(w, roof) {
                self.end.exit_walk = false;
                let _ = self.begin_seal(w, b, door, tick);
            }
            return None;
        }
        if self.end.exit_walk {
            self.end.exit_walk = false;
            // Up the stair a step at a time, steered (race 45898928805 lane 0: from (14, 59, 0),
            // half on the first step after the open's digs walked to their drops, no route
            // was found up the stair to the ground, and the hand-off sat 14,000 ticks).
            let steps = [door_cells[0], door_cells[3], door_cells[5]];
            self.note(
                tick,
                format!("end: up the bunker's stair by {steps:?}"),
                format!("from {feet:?}; onto the ground before the hand-off"),
            );
            self.end.exit_up = true;
            // Each step's cells dug again first if shut (the bot's own blocks: a pocket laid in
            // the stair), then the step.
            let ops = steps
                .into_iter()
                .flat_map(|c| {
                    [
                        Op::Dig((c.0 - door.0, c.1 + 1, c.2 - door.1)),
                        Op::Dig((c.0, c.1 + 1, c.2)),
                        Op::Dig(c),
                        Op::Step(c),
                    ]
                })
                .collect();
            self.end.work = Some(Work::new(WorkKind::Exit, ops, tick));
            return None;
        }
        // Shut in the bunker with fire by its stair: no hand-off is asked (once asked, the
        // crystals' task holds the bot in its own wait), the bunker stays shut.
        if inside
            && (!open(w, roof) || !open(w, door_cells[0]))
            && self.fire_at_stair(w, door_cells[6], tick)
        {
            return None;
        }
        // 5. The hand-offs: the crystals while one is alive, then the dragon. A strafe near with
        // the bot under the ground and nothing handed over: out all the same, to be seen.
        let next = if crystals_alive(w) > 0 {
            let t = self.end_spikes(w, tick);
            if t.is_none() {
                self.end.handed_back = true;
            }
            t
        } else {
            self.end_dragon(w, tick)
        };
        let next =
            next.or_else(|| (strafe_near(w) && !world::stage::open_sky(w)).then_some(Task::Idle));
        if let Some(t) = next {
            // Out from under the end stone first: from the tunnel back to the bunker, then its
            // roof and stair dug; the task is chosen again once the sky is over the head.
            let shut = !open(w, roof) || !open(w, door_cells[0]);
            // Opened only part way (an open cut short): open again, skipping the cells dug.
            let opened = open(w, roof) && door_cells.iter().all(|c| open(w, *c));
            if !world::stage::open_sky(w) && !inside && !open(w, door_cells[0]) {
                let mut probe = Walk::new(b, Goal::Block { pos: b }, Arrive::Goal, tick);
                if found(&mut probe, w, tick) || self.end.out_runs >= OUT_RUNS {
                    return self.walk_home(w, b, tick, "to leave by the bunker's stair");
                }
                // No way back through the tunnels (race 45878860222 lane 0: 23 walks refused from
                // 52 deep after the stock): stairs up from where the bot stands to the sky.
                self.end.out_runs += 1;
                let dir = stock_dir(door, self.end.out_runs);
                self.note(
                    tick,
                    format!("end: stairs up out of the tunnels from {feet:?} toward {dir:?}"),
                    format!(
                        "no walk back to the bunker {b:?}; run {} of {OUT_RUNS}",
                        self.end.out_runs
                    ),
                );
                let mut st = Stairs::up(dir, tick);
                st.dry = true;
                return Some(Task::Stairs(Box::new(st)));
            }
            if inside && (shut || (!opened && !self.end.exit_up)) {
                // Out of the bunker first, the task chosen again once the door is open.
                self.note(
                    tick,
                    "end: open the bunker".to_owned(),
                    format!(
                        "to hand over to the {}; health {health:.1}, food {food}",
                        if crystals_alive(w) > 0 {
                            "crystals"
                        } else {
                            "dragon"
                        }
                    ),
                );
                self.end.work = Some(Work::new(
                    WorkKind::Open,
                    std::iter::once(roof)
                        .chain(door_cells)
                        .map(Op::Dig)
                        .collect(),
                    tick,
                ));
                return None;
            }
            // Up the stair onto the ground first (race 45890445738: both bots stood half on the
            // stair's first step, the feet cell over the bunker's air, and every route from there
            // was refused for 14,000 ticks).
            // At the stair's top with no sky over it (the ground higher there): stairs up on.
            if self.end.exit_up && !world::stage::open_sky(w) && self.end.out_runs < OUT_RUNS {
                self.end.out_runs += 1;
                self.note(
                    tick,
                    format!("end: stairs up from the bunker's stair at {feet:?}"),
                    format!(
                        "no sky over the head; run {} of {OUT_RUNS}",
                        self.end.out_runs
                    ),
                );
                let mut st = Stairs::up(door, tick);
                st.dry = true;
                return Some(Task::Stairs(Box::new(st)));
            }
            self.end.exit_up = false;
            self.end.handoffs += 1;
            self.end.hold_noted = false;
            return Some(t);
        }
        // 6. Nothing to hand over to: held sealed in the bunker; under a strafe near, where the
        // bot stands in the open (E5's pace answers the strafe).
        if strafe_near(w) {
            return None;
        }
        if !inside {
            return self.walk_home(w, b, tick, "nothing to hand over to");
        }
        if !sealed && self.begin_seal(w, b, door, tick) {
            return None;
        }
        if !self.end.hold_noted {
            self.end.hold_noted = true;
            self.note(
                tick,
                format!("end: hold in the bunker at {b:?}"),
                format!(
                    "{} crystals seen alive; no hand-off ready; {stone} end stone, health {health:.1}, food {food}",
                    crystals_alive(w)
                ),
            );
        }
        None
    }

    /// The stock, a run at a time, every run begun and ended at the bunker: the stairs down
    /// `STOCK_DEPTH` under it first (their foot kept), then level arms from that foot, each run
    /// walked out to its arm's tip, cut, and walked back. A run with no walk back ends the stock
    /// (the invariant: the tunnels always lead home).
    #[allow(clippy::too_many_arguments)]
    fn stock_step(
        &mut self,
        w: &World,
        b: Cell,
        door: (i32, i32),
        feet: Cell,
        inside: bool,
        sealed: bool,
        tick: u64,
    ) -> Option<Task> {
        let stone = craft::count(w, ItemKind::EndStone);
        // A run just ended: its end kept, then home.
        if let Some(run) = self.end.stock_out.take() {
            match run {
                StockRun::Down => self.keep_foot(feet, tick),
                StockRun::Arm(i) => {
                    if let Some(a) = self.end.arms.get_mut(usize::from(i)) {
                        a.1 = Some(feet);
                    }
                }
            }
            self.end.returning = true;
            self.note(
                tick,
                format!("end: stock run {} over at {feet:?}", self.end.stock_runs),
                format!("{stone} end stone held; back to the bunker {b:?}"),
            );
        }
        if let Some(i) = self.end.going.take() {
            let tip = self.arm_start(i);
            if feet == tip {
                return Some(self.begin_arm(i, feet, stone, tick));
            }
            self.note(
                tick,
                format!("end: stock walk to {tip:?} ended at {feet:?}"),
                "back to the bunker first".to_owned(),
            );
            self.end.returning = true;
        }
        if !inside {
            let mut walk = Walk::new(b, Goal::Block { pos: b }, Arrive::Goal, tick);
            if found(&mut walk, w, tick) {
                self.walks += 1;
                self.note(
                    tick,
                    format!("end: stock back to the bunker {b:?}"),
                    format!("from {feet:?}; {stone} end stone held"),
                );
                return Some(Task::Explore(walk));
            }
            if world::stage::open_sky(w) {
                return self.walk_home(w, b, tick, "to tunnel for end stone");
            }
            // The invariant broken: the stock is over where it stands.
            self.end.stock_over = true;
            self.note(
                tick,
                format!("end: no way back to the bunker from the stock at {feet:?}"),
                format!(
                    "{stone} end stone held after {} runs; the stock ends",
                    self.end.stock_runs
                ),
            );
            return None;
        }
        if self.end.returning {
            self.end.returning = false;
            self.end.stock_back += 1;
            self.note(
                tick,
                format!(
                    "end: back at the bunker after stock run {}",
                    self.end.stock_runs
                ),
                format!(
                    "{} runs back home; {stone} end stone held",
                    self.end.stock_back
                ),
            );
        }
        if !sealed && self.begin_seal(w, b, door, tick) {
            return None;
        }
        let d0 = stock_dir(door, 0);
        if self.end.stock_foot.is_none() {
            self.end.stock_runs += 1;
            self.end.stock_out = Some(StockRun::Down);
            self.note(
                tick,
                format!("end: stock run {} toward {d0:?}", self.end.stock_runs),
                format!("{stone} end stone held, {STOCK_WANTED} wanted; stairs down {STOCK_DEPTH} under the bunker"),
            );
            let mut st = Stairs::new(d0, tick);
            st.dry = true;
            st.rock = Some(feet);
            return Some(Task::Stairs(Box::new(st)));
        }
        // The arms from the foot: on along the stairs' heading and to both sides, never back
        // under the stairs.
        if self.end.arms.is_empty() {
            // On along the stairs and away from the door; never toward the door's stair (race
            // 45969992660 lane 2: an arm run toward it from a foot left at the bunker).
            let away = (-door.0, -door.1);
            self.end.arms = vec![(d0, None), (away, None)];
        }
        let n = u8::try_from(self.end.arms.len()).unwrap_or(1).max(1);
        let i = u8::try_from(self.end.stock_runs % u32::from(n)).unwrap_or(0);
        let start = self.arm_start(i);
        let mut walk = Walk::new(start, Goal::Block { pos: start }, Arrive::Goal, tick);
        if !found(&mut walk, w, tick) {
            self.end.stock_over = true;
            self.note(
                tick,
                format!("end: no walk to the stock arm's tip {start:?}"),
                format!("{stone} end stone held; the stock ends"),
            );
            return None;
        }
        self.end.going = Some(i);
        self.walks += 1;
        self.note(
            tick,
            format!("end: stock walk to {start:?}"),
            format!("arm {i}, run {} next", self.end.stock_runs + 1),
        );
        Some(Task::Explore(walk))
    }

    /// The stairs down's end kept as the foot only when it is `STOCK_FOOT_DEPTH` or more under the
    /// bunker's feet; a run cut short (a strafe at its first cell, race 45969992660 lane 2: the
    /// foot left at the bunker, the arms run along its stair) is begun again.
    fn keep_foot(&mut self, feet: Cell, tick: u64) {
        let deep = self
            .bunker
            .is_some_and(|[_, y, _]| feet.1 <= y - STOCK_FOOT_DEPTH);
        if deep {
            self.end.stock_foot = Some(feet);
        } else {
            self.note(
                tick,
                format!("end: the stairs down cut short at {feet:?}"),
                format!("under {STOCK_FOOT_DEPTH} below the bunker: begun again"),
            );
        }
    }

    /// Where arm `i`'s next run begins: its tip, or the stairs' foot.
    fn arm_start(&self, i: u8) -> Cell {
        self.end
            .arms
            .get(usize::from(i))
            .and_then(|a| a.1)
            .or(self.end.stock_foot)
            .unwrap_or_default()
    }

    fn begin_arm(&mut self, i: u8, feet: Cell, stone: i32, tick: u64) -> Task {
        let dir = self.end.arms.get(usize::from(i)).map_or((1, 0), |a| a.0);
        self.end.stock_runs += 1;
        self.end.stock_out = Some(StockRun::Arm(i));
        self.note(
            tick,
            format!("end: stock run {} toward {dir:?}", self.end.stock_runs),
            format!("{stone} end stone held, {STOCK_WANTED} wanted; arm {i}, a level tunnel deep under the ground"),
        );
        let mut st = Stairs::level(dir, tick);
        st.dry = true;
        st.rock = Some(feet);
        Task::Stairs(Box::new(st))
    }

    /// One block of the island's surface end stone, exposed beside the feet at their height or one
    /// under an open cell beside them; never under the feet, never within `VOID_KEEP` of a void
    /// edge. With none, a short walk toward the fountain over the island's top.
    fn surface_mine(&mut self, w: &World, feet: Cell, tick: u64) -> Option<Task> {
        let stone = craft::count(w, ItemKind::EndStone);
        // The pickaxe budget: no surface dig into the reserve kept for dig-outs.
        let uses = crate::endermen::pickaxe_uses_left(w);
        if uses <= PICK_RESERVE {
            if !self.end.reserve_noted {
                self.end.reserve_noted = true;
                self.note(
                    tick,
                    "end: surface dig held for the pickaxe reserve".to_owned(),
                    format!("{uses} pickaxe uses left, {PICK_RESERVE} kept for dig-outs; {stone} end stone held"),
                );
            }
            return None;
        }
        self.end.reserve_noted = false;
        // The dragon landing, on its perch or charging: no mining; up onto the flat if in a pit.
        if dragon_down_or_charging(w) {
            let level = self.end.surface_y.unwrap_or(feet.1);
            if feet.1 < level
                && let Some(t) = self.step_up(w, feet, level, tick)
            {
                return Some(t);
            }
            if !self.end.dragon_held_noted {
                self.end.dragon_held_noted = true;
                self.note(
                    tick,
                    "end: surface mining held for the dragon".to_owned(),
                    format!("landing, on its perch or charging; at {feet:?}"),
                );
            }
            return None;
        }
        self.end.dragon_held_noted = false;
        // Only at `MINE_FROM_FOUNTAIN` or more from the fountain (lane 4 mined at 24, under the
        // perch): out there first.
        if let Some(body) = w.body
            && flat_to_fountain(body.pos) < MINE_FROM_FOUNTAIN
        {
            return self.walk_out_to_mine(w, feet, tick);
        }
        // The most worn pickaxe in the hotbar in hand first, so another stays fresh.
        if let Some(slot) = most_worn_pick(w)
            && w.held != slot
        {
            if self.acts.is_empty() && w.click.is_none() && w.window.is_none() {
                self.acts.push(world::Act::Hold { slot });
            }
            return Some(Task::Idle);
        }
        let level = *self.end.surface_y.get_or_insert(feet.1);
        if let Some(c) =
            surface_cell_at(w, feet, feet.1 >= level).filter(|c| !self.refused_now(*c, tick))
        {
            self.end.surface_walks = 0;
            self.end.surface_digs += 1;
            self.end.surface_uses += 1;
            // Every dig its reason (race 45988967677: 117 of its digs began with none, the
            // coverage row's "tasks with a reason" 620/1500).
            self.note(
                tick,
                format!("end: surface end stone at {c:?}"),
                format!(
                    "{stone} held, {STOCK_ENOUGH} wanted for the crystals; dig {} in the open; {uses} pickaxe uses left",
                    self.end.surface_digs
                ),
            );
            self.end.surface_dig = Some(c);
            return Some(Task::Dig(Dig::new(w, c, tick)));
        }
        // None in reach: the next ground is the mining's level again.
        self.end.surface_y = None;
        // None in reach: on to the next ground outside the fountain's 40.
        self.end.surface_walks += 1;
        if self.end.surface_walks > SURFACE_WALKS {
            self.end.handed_back = false;
            self.note(
                tick,
                "end: no surface end stone in reach".to_owned(),
                format!("{SURFACE_WALKS} walks; {stone} held; back to the hand-off"),
            );
            return None;
        }
        // The next ground: exposed end stone at `MINE_FROM_FOUNTAIN` or more from the fountain,
        // nearest first (race 46063334187 lanes 3 and 6: a walk toward the fountain to inside 40,
        // then "out to mine" again, 25 times, 0 mined in 2,900 ticks).
        let Some(target) = mine_ground(w, feet, &self.end.mine_tried) else {
            self.end.surface_walks = SURFACE_WALKS + 1;
            self.retry_at = tick + crate::RETRY_TICKS;
            return None;
        };
        self.end.mine_tried.push(target);
        if self.end.mine_tried.len() > MINE_TRIED_KEPT {
            self.end.mine_tried.remove(0);
        }
        let mut walk = Walk::new(
            target,
            Goal::Near {
                pos: target,
                range: 1.5,
            },
            Arrive::Goal,
            tick,
        );
        if !walk.route_now(w, tick) {
            self.retry_at = tick + crate::RETRY_TICKS;
            return None;
        }
        self.walks += 1;
        self.note(
            tick,
            format!("end: walk for surface end stone to {target:?}"),
            format!(
                "none in reach of {feet:?}; walk {} of {SURFACE_WALKS}",
                self.end.surface_walks
            ),
        );
        Some(Task::Explore(walk))
    }

    /// The End before the crystals are done, all in the open: down a pillar first (E4's), out
    /// from under the ground by stairs up, end stone from the surface up to `STOCK_ENOUGH`, then
    /// the hand-off; nothing to hand over, the bot stays where it stands.
    fn open_task(&mut self, w: &World, feet: Cell, tick: u64) -> Option<Task> {
        let up = crate::spikes::on_pillar(w, feet, &self.spikes.pillars)
            || crate::spikes::on_spike(w, feet)
            || !self.spikes.pillars.is_empty();
        if up && let Some(t) = self.end_spikes(w, tick) {
            return Some(t);
        }
        if !world::stage::open_sky(w) {
            if self.end.out_runs < OUT_RUNS {
                self.end.out_runs += 1;
                let dir = stock_dir(self.end.door.unwrap_or((1, 0)), self.end.out_runs);
                self.note(
                    tick,
                    format!("end: stairs up to the open from {feet:?}"),
                    format!(
                        "before the crystals the bot stays on the surface; run {} of {OUT_RUNS}",
                        self.end.out_runs
                    ),
                );
                let mut st = Stairs::up(dir, tick);
                st.dry = true;
                return Some(Task::Stairs(Box::new(st)));
            }
            return None;
        }
        self.end.out_runs = 0;
        // In a pit more than one deep (whoever dug it): out by a planned stair first, no dig of
        // E3's below one (race 46099479836 lane 0 died of breath in a pit 8 deep at (25, 54, -56)).
        if let Some((depth, dir)) = pit_depth(w, feet)
            && depth > 1
        {
            self.note(
                tick,
                format!("end: out of a pit {depth} deep at {feet:?} by stairs"),
                format!("toward {dir:?}, the ground's top {depth} over the feet"),
            );
            let mut st = Stairs::up(dir, tick);
            st.dry = true;
            return Some(Task::Stairs(Box::new(st)));
        }
        // >>> E8 (issue 20, the bow line): with a bow, the open crystals before any end stone
        // stock (the stock is for the caged ones' pillars).
        if let Some(t) = self.bow_task(w, tick) {
            return Some(t);
        }
        // <<< E8
        // Wooden pickaxes from the wood carried, under the reserve (race 46071506005 lanes 2 and
        // 3 down to 2 and 9 uses at about 16,800 with a table, a log, 6 planks and 4 sticks held:
        // wood mines end stone; the stone swords do not).
        if let Some(t) = self.end_wood_picks(w, feet, tick) {
            return Some(t);
        }
        let stone = pillar_blocks(w);
        // What the next pillar needs, no more (race 45994686575 lane 5: three stone pickaxes worn
        // out by 49,600, 44 held against the last pillar's 49, the End has no wood): at most the
        // tallest pillar and its walls; a hand-back for blocks mines again.
        let want = self.blocks_wanted(w, tick);
        // Short again (the next pillar wants more than the last, or blocks were spent): the stock
        // reopens, marked over or not (race 46055289196: "surface stock over (29 … (29 wanted))"
        // then E4's "too few blocks (29 held, 37 wanted)" 60 times, no progress to 5,700 ticks;
        // the old reopen asked a hand-back of none, and E4's hold is a task).
        if self.end.open_stock_over && stone < want {
            self.end.open_stock_over = false;
            self.end.surface_walks = 0;
            self.note(
                tick,
                "end: surface stock again".to_owned(),
                format!("{stone} blocks held, {want} wanted for the next pillar"),
            );
        }
        if stone < want && self.end.surface_walks <= SURFACE_WALKS && !self.end.open_stock_over {
            if let Some(t) = self.surface_mine(w, feet, tick) {
                return Some(t);
            }
            if self.end.surface_walks > SURFACE_WALKS {
                // None in reach after the walks: on with what is held.
                self.end.open_stock_over = true;
            }
        } else if stone >= want && !self.end.open_stock_over {
            self.end.open_stock_over = true;
            self.note(
                tick,
                "end: surface stock over".to_owned(),
                format!("{stone} blocks held ({want} wanted), mined in the open"),
            );
        }
        let next = if crystals_alive(w) > 0 {
            let t = self.end_spikes(w, tick);
            if t.is_none() && stone < want {
                // Handed back (for blocks): mine again.
                self.end.handed_back = true;
                self.end.open_stock_over = false;
                self.end.surface_walks = 0;
            }
            t
        } else {
            self.end_dragon(w, tick)
        };
        if next.is_some() {
            self.end.handoffs += 1;
        }
        next
    }

    /// A run of wooden pickaxes at a crafting table placed where the bot stands (way home's
    /// `TRIP_WOOD_STEPS`; `arrival_table` places the carried one and takes it back after), begun
    /// with the pickaxe uses under `PICK_RESERVE`, two or more logs and planks held, on the ground
    /// under the sky with no cloud near and the dragon in a lull; at most `WOOD_RUNS`. Noted.
    fn end_wood_picks(&mut self, w: &World, feet: Cell, tick: u64) -> Option<Task> {
        let picking = self.base.steps == crate::home::TRIP_WOOD_STEPS.to_vec() && !self.base.over;
        if !picking {
            let uses = crate::endermen::pickaxe_uses_left(w);
            let wood = crate::base::logs_held(w) + crate::base::planks_held(w);
            let body = w.body?;
            let calm = world::stage::open_sky(w)
                && body.on_ground
                && cloud_on(w, &[feet]).is_none()
                && fire_near(w, feet, STAIR_CLEAR).is_none()
                && self.calm(w, tick);
            if uses >= PICK_RESERVE || wood < 2 || self.end.wood_runs >= WOOD_RUNS || !calm {
                return None;
            }
            self.end.wood_runs += 1;
            self.base = crate::base::BaseState {
                steps: crate::home::TRIP_WOOD_STEPS.to_vec(),
                ..crate::base::BaseState::default()
            };
            self.note(
                tick,
                format!("end: wooden pickaxes at a placed table ({})", self.end.wood_runs),
                format!(
                    "pickaxe uses {uses} under {PICK_RESERVE}; {} logs, {} planks, {} sticks, {} tables",
                    crate::base::logs_held(w),
                    crate::base::planks_held(w),
                    craft::count(w, ItemKind::Stick),
                    craft::count(w, ItemKind::CraftingTable)
                ),
            );
        }
        let running = self.base.steps == crate::home::TRIP_WOOD_STEPS.to_vec() && !self.base.over;
        if let Some(t) = self.arrival_table(w, tick, running) {
            return Some(t);
        }
        if running {
            return self.base_task(w, tick);
        }
        None
    }

    /// Up out of a mining pit onto the flat at `level`: a walk to a standable cell there beside.
    fn step_up(&mut self, w: &World, feet: Cell, level: i32, tick: u64) -> Option<Task> {
        let mut cells = path::Cells::new(w);
        let to = SIDES
            .iter()
            .map(|(dx, dz)| (feet.0 + dx, level, feet.2 + dz))
            .find(|c| cells.standable(*c))?;
        let mut walk = Walk::new(to, Goal::Block { pos: to }, Arrive::Goal, tick);
        if !found(&mut walk, w, tick) {
            return None;
        }
        self.walks += 1;
        self.note(
            tick,
            format!("end: up out of the mining pit to {to:?}"),
            "the dragon landing, on its perch or charging".to_owned(),
        );
        Some(Task::Explore(walk))
    }

    /// Out to `MINE_FROM_FOUNTAIN` from the fountain (and `SURFACE_STEP` past it), the bot's
    /// bearing, to mine there.
    fn walk_out_to_mine(&mut self, w: &World, feet: Cell, tick: u64) -> Option<Task> {
        let body = w.body?;
        self.end.surface_walks += 1;
        let d = flat_to_fountain(body.pos).max(1.0);
        let r = MINE_FROM_FOUNTAIN + SURFACE_STEP;
        #[allow(clippy::cast_possible_truncation)]
        let (x, z) = (
            (FOUNTAIN[0] + (body.pos[0] - FOUNTAIN[0]) / d * r).floor() as i32,
            (FOUNTAIN[1] + (body.pos[2] - FOUNTAIN[1]) / d * r).floor() as i32,
        );
        let y = surface_y(w, x, z, 120).map_or(feet.1, |y| y + 1);
        let mut walk = Walk::far((x, y, z), SITE_RANGE, tick);
        if !walk.route_now(w, tick) {
            self.retry_at = tick + crate::RETRY_TICKS;
            return None;
        }
        self.walks += 1;
        self.end.surface_y = None;
        self.note(
            tick,
            format!("end: out to mine at {:?}", (x, y, z)),
            format!("{MINE_FROM_FOUNTAIN} or more from the fountain; {d:.0} now"),
        );
        Some(Task::Explore(walk))
    }

    /// The blocks the next pillar wants, as the crystals' own check counts them: E4's
    /// `spikes::blocks_wanted`, else `next_pillar_need` (at most `STOCK_ENOUGH`); E4's last "too few
    /// blocks (… N wanted …)" note within `WANTED_RECENT` ticks raises it, a backstop.
    pub fn blocks_wanted(&self, w: &World, tick: u64) -> i32 {
        let asked = self
            .events
            .iter()
            .rev()
            .take_while(|e| tick.saturating_sub(e.tick) <= WANTED_RECENT)
            .find(|e| e.what.starts_with("spikes:") && e.what.contains("too few blocks"))
            .and_then(|e| wanted_in(&e.what).or_else(|| wanted_in(&e.why)));
        // E4's exact number first (`spikes::blocks_wanted`: the next pillar's height plus its
        // spare); with no crystal to work, the estimate.
        let ours = crate::spikes::blocks_wanted(self, w).unwrap_or_else(|| {
            self.next_pillar_need(w)
                .unwrap_or(STOCK_ENOUGH)
                .min(STOCK_ENOUGH)
        });
        asked.map_or(ours, |a| a.max(ours))
    }

    /// The next pillar's blocks: from the nearest crystal's spike, its top over the ground beside it
    /// and E4's spare (`spikes::PILLAR_SPARE`); `None` with no crystal or spike known.
    pub fn next_pillar_need(&self, w: &World) -> Option<i32> {
        let body = w.body?;
        let (_, pos) = crate::spikes::nearest_crystal(w, body.pos)?;
        let spike = crate::spikes::spike_for(w, &self.spikes.geography, pos)?;
        let (x, z) = (spike.centre[0] + spike.radius + 3, spike.centre[1]);
        #[allow(clippy::cast_possible_truncation)]
        let ground =
            crate::spikes::ground(w, x, z, spike.top_y).unwrap_or(body.pos[1].floor() as i32);
        Some(spike.top_y + 1 - ground + crate::spikes::PILLAR_SPARE)
    }

    /// The crystals' hand-off: E4's `Plan::spikes_task` (issue 20f), the pillar and strike.
    fn end_spikes(&mut self, w: &World, tick: u64) -> Option<Task> {
        // >>> E8 (issue 20, the bow line): an open crystal is shot from the ground first; the
        // pillar takes the caged ones and any the bow leaves (docs/problems/end-bow.md).
        if let Some(t) = self.bow_task(w, tick) {
            return Some(t);
        }
        // <<< E8
        self.spikes_task(w, tick)
    }

    /// The dragon's hand-off: E5's `Plan::dragon_task` (issue 20g), the fight and the exit portal.
    fn end_dragon(&mut self, w: &World, tick: u64) -> Option<Task> {
        self.dragon_task(w, tick)
    }

    // >>> seen End (issue 70)
    /// The bridge's floor settled from what the bot sees (`seen_edge`, `floor_for`), noted:
    /// true once `self.end.floor` is set, false while the columns west still load (at most
    /// `FLOOR_WAIT` ticks). With no end stone seen the bridge runs at the level stood on, to the
    /// first end stone it meets.
    fn read_floor(&mut self, w: &World, feet: Cell, tick: u64) -> bool {
        let level = feet.1 - 1;
        if let Some((x, top)) = seen_edge(w, feet) {
            let floor = floor_for(top, feet.1);
            self.end.floor = Some(floor);
            self.note(
                tick,
                format!("end: bridge floor {floor} read from end stone seen at ({x}, {top}, {})", feet.2),
                format!(
                    "the island's edge {} west of the feet at {feet:?}, its top {} the level stood on; waited {} ticks",
                    feet.0 - x,
                    match top - level {
                        d if d > 0 => format!("{d} over"),
                        0 => "at".to_owned(),
                        d => format!("{} under", -d),
                    },
                    self.end.floor_waits
                ),
            );
            return true;
        }
        let (dx, dz) = BRIDGE_DIR;
        let far = (
            feet.0 + FLOOR_LOADED * dx,
            feet.1,
            feet.2 + FLOOR_LOADED * dz,
        );
        if kind(w, far).is_none() && self.end.floor_waits < FLOOR_WAIT {
            if self.end.floor_waits == 0 {
                self.note(
                    tick,
                    format!("end: bridge floor waits for the columns west of {feet:?}"),
                    format!("{far:?} not loaded; at most {FLOOR_WAIT} ticks"),
                );
            }
            self.end.floor_waits += 1;
            return false;
        }
        self.end.floor = Some(level);
        self.note(
            tick,
            format!("end: bridge floor {level}, no end stone seen west of {feet:?}"),
            format!(
                "within {FLOOR_SCAN} along the bridge's line; the bridge runs at the level stood on to the first end stone; waited {} ticks",
                self.end.floor_waits
            ),
        );
        true
    }
    // <<< seen End

    /// The feet-level or head-level cell ahead along the bridge is end stone: a cliff.
    fn cliff_ahead(&self, w: &World, feet: Cell) -> bool {
        let (dx, dz) = BRIDGE_DIR;
        [0, 1]
            .iter()
            .any(|dy| kind(w, (feet.0 + dx, feet.1 + dy, feet.2 + dz)) == Some(BlockKind::EndStone))
    }

    /// Stairs up into a cliff of end stone, west first: under the island's end stone the dragon
    /// cannot reach.
    fn cliff_stairs(&mut self, w: &World, feet: Cell, tick: u64) -> Option<Task> {
        if self.end.cliff_runs >= CLIFF_RUNS {
            // On the island's end stone with no sky over it after the runs: the island it is.
            self.end.bridged = true;
            self.note(
                tick,
                format!("end: cliff stairs over at {feet:?}"),
                format!(
                    "{CLIFF_RUNS} runs; the sky over the head {}",
                    world::stage::open_sky(w)
                ),
            );
            return None;
        }
        self.end.cliff_runs += 1;
        self.note(
            tick,
            format!("end: cliff at {feet:?}, stairs up into the end stone"),
            format!(
                "run {} of {CLIFF_RUNS}; {:.0} from the fountain",
                self.end.cliff_runs,
                w.body.map_or(-1.0, |b| flat_to_fountain(b.pos))
            ),
        );
        let mut st = Stairs::up(BRIDGE_DIR, tick);
        st.dry = true;
        Some(Task::Stairs(Box::new(st)))
    }

    /// The bunker's site: dug where the bot stands within reach of the fountain, else a walk
    /// toward `BUNKER_FROM_FOUNTAIN` off the fountain on the bot's side.
    fn bunker_site(&mut self, w: &World, feet: Cell, tick: u64) -> Option<Task> {
        let body = w.body?;
        let d = flat_to_fountain(body.pos);
        let floor = kind(w, (feet.0, feet.1 - 1, feet.2));
        // On end stone, or on a block the bot laid over it (a pocket's, a guard's: race 45888713362
        // lane 0 stood on cobblestone 25 from the fountain through ten site walks).
        let ground = floor == Some(BlockKind::EndStone)
            || floor.is_some_and(|k| crate::spikes::PLACED.contains(&k));
        let here = ground
            && body.on_ground
            && d >= BUNKER_MIN
            && (d <= BUNKER_FROM_FOUNTAIN + SITE_RANGE + 1.0
                || (self.end.site_walks >= SITE_WALKS && d <= ISLAND_REACH));
        if here {
            // Begun only with the dragon far or perched, as the bridge (the coordinator, wall 4).
            if !dragon_away(w, DRAGON_DIG_CLEAR) {
                if !self.end.dig_waiting {
                    self.end.dig_waiting = true;
                    self.end.dig_waits += 1;
                    self.note(
                        tick,
                        format!("end: the bunker waits for the dragon at {feet:?}"),
                        format!(
                            "the dragon within {DRAGON_DIG_CLEAR} and flying; wait {}",
                            self.end.dig_waits
                        ),
                    );
                }
                self.retry_at = tick + crate::RETRY_TICKS;
                return None;
            }
            self.end.dig_waiting = false;
            return self.begin_build(w, feet, tick);
        }
        if self.end.site_walks >= SITE_WALKS {
            self.note(
                tick,
                format!("end: no bunker site from {feet:?}"),
                format!("{SITE_WALKS} walks; {d:.0} from the fountain, floor {floor:?}"),
            );
            self.retry_at = tick + crate::RETRY_TICKS * 10;
            // Out of reach of the fountain: the walks again, a round at a time.
            if d > ISLAND_REACH && self.end.site_rounds < SITE_ROUNDS {
                self.end.site_rounds += 1;
                self.end.site_walks = 0;
            }
            return None;
        }
        let turn = SITE_TURNS[(self.end.site_walks as usize) % SITE_TURNS.len()];
        self.end.site_walks += 1;
        let bearing =
            (body.pos[2] - FOUNTAIN[1]).atan2(body.pos[0] - FOUNTAIN[0]) + turn.to_radians();
        #[allow(clippy::cast_possible_truncation)]
        let (sx, sz) = (
            (FOUNTAIN[0] + BUNKER_FROM_FOUNTAIN * bearing.cos()).floor() as i32,
            (FOUNTAIN[1] + BUNKER_FROM_FOUNTAIN * bearing.sin()).floor() as i32,
        );
        let sy = surface_y(w, sx, sz, 120).map_or(feet.1, |y| y + 1);
        let target = (sx, sy, sz);
        let mut walk = Walk::far(target, SITE_RANGE, tick);
        if !walk.route_now(w, tick) {
            self.note(
                tick,
                format!("end: no walk to the bunker site {target:?}"),
                format!(
                    "walk {} of {SITE_WALKS}, {turn:.0} degrees off the bearing",
                    self.end.site_walks
                ),
            );
            return None;
        }
        self.walks += 1;
        self.note(
            tick,
            format!("end: walk to the bunker site {target:?}"),
            format!(
                "{BUNKER_FROM_FOUNTAIN} from the fountain, {turn:.0} degrees off the bot's bearing; walk {} of {SITE_WALKS}",
                self.end.site_walks
            ),
        );
        Some(Task::Explore(walk))
    }

    /// Dig four down where the feet stand and lay the top two cells back as the roof: two of end
    /// stone over the head and over every stock tunnel, so a dip of one in the ground opens none
    /// to the sky (race 45872058898: both bots killed in their tunnels by a dragon fireball's
    /// cloud, the tunnels one under the surface).
    fn begin_build(&mut self, w: &World, feet: Cell, tick: u64) -> Option<Task> {
        let s = feet.1 - 1;
        let top = (feet.0, s, feet.2);
        let Some((against, _)) = support(w, top, None) else {
            self.note(
                tick,
                format!("end: no bunker at {feet:?}"),
                "no full block beside the top cell to roof it from".to_owned(),
            );
            self.end.site_walks += 1;
            self.retry_at = tick + crate::RETRY_TICKS;
            return None;
        };
        // The door runs to a side other than the roof's support.
        let roof_side = (against.0 - top.0, against.2 - top.2);
        let door = SIDES
            .iter()
            .copied()
            .find(|s| *s != roof_side)
            .unwrap_or((1, 0));
        self.end.door = Some(door);
        let ops = shaft_ops(feet, against);
        let post = (against.0, s + 1, against.2);
        self.end.shafts += 1;
        self.note(
            tick,
            format!("end: dig the bunker at {feet:?}"),
            format!(
                "{:.0} from the fountain; four down, the cell over the head laid after every dig (a post at {:?}); door {door:?}",
                w.body.map_or(-1.0, |b| flat_to_fountain(b.pos)),
                post
            ),
        );
        self.end.work = Some(Work::new(WorkKind::Build, ops, tick));
        None
    }

    /// The roof and the door laid back; never a cell in the body's own box, and no more after
    /// `SEAL_TRIES` seals failed in a row (E5's dev race 45940964839 lane 0: "Seal work failed
    /// ((13, 59, 0) is in the body's box)" 1,067 times). Whether a seal was begun.
    fn begin_seal(&mut self, w: &World, b: Cell, door: (i32, i32), tick: u64) -> bool {
        if self.end.seal_fails >= SEAL_TRIES {
            return false;
        }
        let in_body = |c: Cell| crate::fortress_way::body_in_cell(w, c);
        let (_, roof, cells) = bunker_cells(b, door);
        let mut ops = Vec::new();
        if open(w, roof)
            && !in_body(roof)
            && let Some((against, face)) = support(w, roof, Some(door))
        {
            ops.push(Op::Place {
                cell: roof,
                against,
                face,
            });
        }
        let d = cells[0];
        if open(w, d) && !in_body(d) {
            ops.push(Op::Place {
                cell: d,
                against: (d.0, d.1 - 1, d.2),
                face: 1,
            });
        }
        if ops.is_empty() {
            return false;
        }
        self.note(
            tick,
            format!("end: seal the bunker at {b:?}"),
            format!("the roof {roof:?} and the door {d:?} laid back"),
        );
        self.end.work = Some(Work::new(WorkKind::Seal, ops, tick));
        true
    }

    /// A walk back to the bunker's cell (`HOME_WALKS` at most, then a hold where the bot is).
    fn walk_home(&mut self, w: &World, b: Cell, tick: u64, why: &str) -> Option<Task> {
        if self.end.home_walks >= HOME_WALKS {
            if !self.end.hold_noted {
                self.end.hold_noted = true;
                self.note(
                    tick,
                    "end: no more walks to the bunker".to_owned(),
                    format!("{HOME_WALKS} walks; held where the bot stands"),
                );
            }
            return None;
        }
        self.end.home_walks += 1;
        let mut walk = Walk::new(b, Goal::Block { pos: b }, Arrive::Goal, tick);
        if !found(&mut walk, w, tick) {
            self.note(
                tick,
                format!("end: no walk to the bunker {b:?}"),
                format!("{why}; walk {} of {HOME_WALKS}", self.end.home_walks),
            );
            self.retry_at = tick + crate::RETRY_TICKS;
            return None;
        }
        // Never through a cloud (E4's race 45875049490 lane 1 died walking this route through the
        // dragon's breath): wait where the bot is until it is gone.
        if let Some((c, at)) = cloud_on(w, walk.waypoints.as_deref().unwrap_or_default()) {
            self.end.home_walks -= 1;
            self.end.cloud_waits += 1;
            self.note(
                tick,
                format!("end: the way to the bunker waits for a cloud at {c:?}"),
                format!(
                    "{why}; the cloud at {:.0}, {:.0}, {:.0}; wait {}",
                    at[0], at[1], at[2], self.end.cloud_waits
                ),
            );
            self.retry_at = tick + crate::RETRY_TICKS * 2;
            return None;
        }
        self.walks += 1;
        self.note(
            tick,
            format!("end: back to the bunker {b:?}"),
            format!("{why}; walk {} of {HOME_WALKS}", self.end.home_walks),
        );
        Some(Task::Explore(walk))
    }

    /// One tick of E3's own steps in the End (the bridge, a work, an eat) while no task runs, or
    /// the choice of the next (`end_task`). `None` outside the End or while a task runs.
    pub fn end_step(&mut self, w: &World, tick: u64) -> Option<Controls> {
        if !in_end(w) {
            return None;
        }
        // A cloud on the feet: nothing of E3's holds the bot there, not a work or a choice; E5's
        // breath rule walks it out (frontier race 45978279345 lane 2: the stair dug again and the
        // open cut for the cloud by the stair, 43 times each in turn over 60 ticks, the bot stood
        // in the cloud, 20 to dead).
        if let Some(body) = w.body
            && cloud_on(w, &[path::stand_cell(w, body.pos)]).is_some()
        {
            if self.end.work.is_some() {
                self.end.work = None;
                self.note(
                    tick,
                    "end: work dropped for a cloud on the feet".to_owned(),
                    "the breath rule walks the bot out".to_owned(),
                );
            }
            // A surface dig of E3's under way: cut too (the same race: the dig went on with the
            // cloud on the feet until the bot died).
            let cut = if let Task::Dig(d) = &self.task {
                (self.end.surface_dig == Some(d.target)).then_some(d.target)
            } else {
                None
            };
            if let Some(c) = cut {
                self.task = Task::Idle;
                self.end.surface_dig = None;
                self.note(
                    tick,
                    format!("end: surface dig at {c:?} cut for a cloud on the feet"),
                    "the breath rule walks the bot out".to_owned(),
                );
            }
            // No choice of E3's either; an idle tick is a still one (the planner's other phases
            // never run in the End).
            return matches!(self.task, Task::Idle).then(|| Controls {
                sneak: true,
                ..down(w)
            });
        }
        // A stock run under way when a strafe begins: cut, the run's end kept, up to be seen.
        if !self.end.stock_over
            && self.end.stock_out.is_some()
            && matches!(self.task, Task::Stairs(_))
            && (strafing(w) || strafe_near(w))
        {
            self.task = Task::Idle;
            // The run's end kept where it was cut, as a run that ended there.
            if let (Some(run), Some(body)) = (self.end.stock_out.take(), w.body) {
                let feet = path::stand_cell(w, body.pos);
                match run {
                    StockRun::Down => self.keep_foot(feet, tick),
                    StockRun::Arm(i) => {
                        if let Some(a) = self.end.arms.get_mut(usize::from(i)) {
                            a.1 = Some(feet);
                        }
                    }
                }
            }
            self.note(
                tick,
                "end: stock run cut for a strafe".to_owned(),
                "the dragon strafes; out from under the ground to be seen".to_owned(),
            );
        }
        if !matches!(self.task, Task::Idle) {
            return None;
        }
        let hold = Controls {
            sneak: true,
            ..down(w)
        };
        if let Some(mut b) = self.end.bridge.take() {
            if let Some(c) = self.bridge_tick(w, tick, &mut b) {
                self.end.bridge = Some(b);
                return Some(c);
            }
            self.retry_at = tick;
            return Some(hold);
        }
        // An open with fire coming by the stair: cut, the bunker sealed again (race 45918666403
        // lane 2: a fireball on the half-dug stair).
        if let (Some(work), Some([x, y, z]), Some(door)) =
            (&self.end.work, self.bunker, self.end.door)
            && work.kind == WorkKind::Open
        {
            let b = (x, y, z);
            let (_, _, door_cells) = bunker_cells(b, door);
            if fire_near(w, door_cells[6], STAIR_CLEAR)
                .is_some_and(|(k, _)| k == EntityKind::AreaEffectCloud)
            {
                self.end.work = None;
                self.note(
                    tick,
                    "end: the open cut for fire by the stair".to_owned(),
                    format!("the bunker {b:?} sealed again"),
                );
                let _ = self.begin_seal(w, b, door, tick);
            }
        }
        if let Some(mut work) = self.end.work.take() {
            match self.work_tick(w, tick, &mut work) {
                WorkStep::Running(c) => {
                    self.end.work = Some(work);
                    return Some(c);
                }
                WorkStep::Done => self.work_done(w, &work, tick),
                WorkStep::Failed(why) => {
                    self.note(
                        tick,
                        format!("end: {:?} work failed", work.kind),
                        format!("{why}; {} ops done", work.done),
                    );
                    if work.kind == WorkKind::Build {
                        self.end.site_walks += 1;
                    }
                    if work.kind == WorkKind::Seal {
                        self.end.seal_fails += 1;
                    }
                    self.retry_at = tick + crate::RETRY_TICKS;
                }
            }
            return Some(hold);
        }
        if let Some(mut e) = self.end.eat.take() {
            let (act, status) = e.step(w, tick);
            self.acts.extend(act);
            match status {
                eat::EatStatus::Running => {
                    self.end.eat = Some(e);
                }
                eat::EatStatus::Done => {
                    self.meals += 1;
                    self.note(
                        tick,
                        format!("end: ate {:?} in the bunker", e.item),
                        format!("food {:?}", w.player.food),
                    );
                }
                eat::EatStatus::Failed(f) => {
                    self.note(
                        tick,
                        format!("end: eat failed {f:?}"),
                        "choose again".to_owned(),
                    );
                    self.retry_at = tick + crate::RETRY_TICKS;
                }
            }
            return Some(hold);
        }
        // Waiting: the planner's own idle wait, and the steps after this one (E4's driver) run.
        if tick < self.retry_at {
            return None;
        }
        if let Some(t) = self.end_task(w, tick) {
            self.begin(t);
            return None;
        }
        Some(hold)
    }

    fn work_done(&mut self, w: &World, work: &Work, tick: u64) {
        let feet = w.body.map(|b| path::stand_cell(w, b.pos));
        match work.kind {
            WorkKind::Build => {
                if let Some(f) = feet {
                    self.bunker = Some([f.0, f.1, f.2]);
                    self.note(
                        tick,
                        format!("end: bunker dug at {f:?}"),
                        format!(
                            "roofed; {} ops; {} end stone held; door {:?}",
                            work.done,
                            craft::count(w, ItemKind::EndStone),
                            self.end.door
                        ),
                    );
                }
            }
            WorkKind::Seal => {
                self.end.home_walks = 0;
                self.end.seal_fails = 0;
                self.note(
                    tick,
                    "end: bunker sealed".to_owned(),
                    format!(
                        "{} ops; health {:?}, food {:?}",
                        work.done, w.player.health, w.player.food
                    ),
                );
            }
            WorkKind::Exit => self.note(
                tick,
                format!("end: up the bunker's stair at {feet:?}"),
                format!("{} steps", work.done),
            ),
            WorkKind::Pillar => self.note(
                tick,
                format!("end: pillar up to the bridge's height at {feet:?}"),
                format!("{} ops; floor {:?}", work.done, self.end.floor),
            ),
            WorkKind::Open => {
                self.end.exit_walk = true;
                self.note(
                    tick,
                    "end: bunker opened".to_owned(),
                    format!("the roof and the stair out dug; {} ops", work.done),
                );
            }
        }
    }

    fn work_tick(&mut self, w: &World, tick: u64, work: &mut Work) -> WorkStep {
        let Some(body) = w.body else {
            return WorkStep::Failed("no body".to_owned());
        };
        if tick.saturating_sub(work.op_at) > WORK_STALL {
            return WorkStep::Failed(format!(
                "no op done for {WORK_STALL} ticks; next {:?}",
                work.ops.first()
            ));
        }
        let feet = path::stand_cell(w, body.pos);
        let Some(op) = work.ops.first().cloned() else {
            return WorkStep::Done;
        };
        let next = |work: &mut Work| {
            work.ops.remove(0);
            work.op_at = tick;
            work.done += 1;
            work.clicks = 0;
            WorkStep::Running(down(w))
        };
        match op {
            Op::Centre => match centre(w, feet) {
                Some(c) => WorkStep::Running(c),
                None => next(work),
            },
            Op::Settle => {
                if body.on_ground {
                    next(work)
                } else {
                    WorkStep::Running(Controls {
                        sneak: true,
                        ..down(w)
                    })
                }
            }
            Op::Dig(c) => {
                // Open already: skipped in the same tick (a stair's cells are dug only when shut).
                if work.dig.is_none() && open(w, c) {
                    work.ops.remove(0);
                    work.op_at = tick;
                    work.done += 1;
                    return self.work_tick(w, tick, work);
                }
                let d = work.dig.get_or_insert_with(|| Dig::new(w, c, tick));
                let (ctl, act, status) = d.step(w, tick);
                self.acts.extend(act);
                match status {
                    DigStatus::Running => WorkStep::Running(ctl),
                    DigStatus::Done => {
                        work.dig = None;
                        next(work)
                    }
                    // The cell open: the dig did its work, whatever became of the drop.
                    DigStatus::Failed(_) if open(w, c) => {
                        work.dig = None;
                        next(work)
                    }
                    DigStatus::Failed(f) => WorkStep::Failed(format!(
                        "the dig of {c:?} failed {f:?} ({:?})",
                        kind(w, c)
                    )),
                }
            }
            Op::Step(c) => {
                if feet == c || (feet.1 > c.1 && body.on_ground) {
                    return next(work);
                }
                let (dx, dz) = (
                    f64::from(c.0) + 0.5 - body.pos[0],
                    f64::from(c.2) + 0.5 - body.pos[2],
                );
                WorkStep::Running(Controls {
                    forward: true,
                    jump: body.on_ground && c.1 > feet.1,
                    yaw: (-dx).atan2(dz).to_degrees(),
                    ..down(w)
                })
            }
            Op::Rise => {
                if let Some(j) = work.jump_from {
                    if body.on_ground && feet.1 > j.1 {
                        work.jump_from = None;
                        work.jumped_click = false;
                        return next(work);
                    }
                    if !body.on_ground {
                        if !work.jumped_click
                            && body.pos[1] >= f64::from(j.1) + 1.0
                            && open(w, j)
                            && self.acts.is_empty()
                            && w.click.is_none()
                        {
                            work.jumped_click = true;
                            self.acts.push(world::Act::UseOn {
                                pos: BlockPos::new(j.0, j.1 - 1, j.2),
                                face: 1,
                            });
                        }
                        return WorkStep::Running(down(w));
                    }
                    // Back on the ground where it began: the block did not go in; again.
                    work.jump_from = None;
                    work.jumped_click = false;
                }
                if !body.on_ground {
                    return WorkStep::Running(down(w));
                }
                if let Some(c) = centre(w, feet) {
                    return WorkStep::Running(c);
                }
                let Some(item) = lay_item(w) else {
                    return WorkStep::Failed("no block held to rise on".to_owned());
                };
                match hold::toward(w, item) {
                    hold::Hold::Held => {
                        work.jump_from = Some(feet);
                        WorkStep::Running(Controls {
                            jump: true,
                            ..down(w)
                        })
                    }
                    hold::Hold::Act(a) => {
                        if self.acts.is_empty() {
                            self.acts.push(a);
                        }
                        WorkStep::Running(down(w))
                    }
                    hold::Hold::Wait => WorkStep::Running(down(w)),
                    hold::Hold::Missing => WorkStep::Failed(format!("{item:?} went missing")),
                }
            }
            Op::Roof(cell) => {
                if !open(w, cell) {
                    self.end.roofs += 1;
                    return next(work);
                }
                let Some((against, face)) = support(w, cell, None) else {
                    return WorkStep::Failed(format!("no side block to roof {cell:?} from"));
                };
                match self.lay_block(w, tick, against, face, &mut work.clicks, &mut work.click_at) {
                    Ok(()) => WorkStep::Running(Controls {
                        sneak: true,
                        ..down(w)
                    }),
                    Err(why) => WorkStep::Failed(format!("{cell:?}: {why}")),
                }
            }
            Op::Place {
                cell,
                against,
                face,
            } => {
                if !open(w, cell) {
                    return next(work);
                }
                if crate::fortress_way::body_in_cell(w, cell) {
                    return WorkStep::Failed(format!("{cell:?} is in the body's box"));
                }
                match self.lay_block(w, tick, against, face, &mut work.clicks, &mut work.click_at) {
                    Ok(()) => WorkStep::Running(Controls {
                        sneak: true,
                        ..down(w)
                    }),
                    Err(why) => WorkStep::Failed(format!("{cell:?}: {why}")),
                }
            }
        }
    }

    /// Hold a block and click `against`'s `face`, every `PLACE_EVERY` ticks, `PLACE_TRIES` at most.
    fn lay_block(
        &mut self,
        w: &World,
        tick: u64,
        against: Cell,
        face: i8,
        clicks: &mut u32,
        click_at: &mut u64,
    ) -> Result<(), String> {
        let Some(item) = lay_item(w) else {
            return Err("no block held to lay".to_owned());
        };
        match hold::toward(w, item) {
            hold::Hold::Act(a) => {
                if self.acts.is_empty() {
                    self.acts.push(a);
                }
                Ok(())
            }
            hold::Hold::Wait => Ok(()),
            hold::Hold::Missing => Err(format!("{item:?} went missing")),
            hold::Hold::Held => {
                if (*clicks > 0 && tick.saturating_sub(*click_at) < PLACE_EVERY)
                    || w.click.is_some()
                {
                    return Ok(());
                }
                if *clicks >= PLACE_TRIES {
                    return Err(format!("{PLACE_TRIES} clicks on {against:?} face {face}"));
                }
                *clicks += 1;
                *click_at = tick;
                self.acts.push(world::Act::UseOn {
                    pos: BlockPos::new(against.0, against.1, against.2),
                    face,
                });
                Ok(())
            }
        }
    }

    /// One tick of the bridge; `None` once it has ended (noted).
    fn bridge_tick(&mut self, w: &World, tick: u64, b: &mut Bridge) -> Option<Controls> {
        let body = w.body?;
        let feet = path::stand_cell(w, body.pos);
        let (dx, dz) = BRIDGE_DIR;
        let floor = kind(w, (feet.0, feet.1 - 1, feet.2));
        let sneak = Controls {
            sneak: true,
            ..down(w)
        };
        // The progress invariant: a cell gained along the bridge, dragon waits not counted.
        let along = feet.0 * dx + feet.2 * dz;
        if along > b.best {
            b.best = along;
            b.best_at = tick;
        }
        if !body.on_ground {
            return Some(sneak);
        }
        // Over: on the island's end stone, or a cliff of it ahead.
        if floor == Some(BlockKind::EndStone) || self.cliff_ahead(w, feet) {
            self.note(
                tick,
                format!("end: bridge over at {feet:?}"),
                format!(
                    "floor {floor:?}, cliff ahead {}; {} laid, {} guards, {} waits ({} ticks) in {} ticks",
                    self.cliff_ahead(w, feet),
                    self.end.laid,
                    self.end.guards,
                    self.end.waits,
                    b.wait_ticks,
                    tick.saturating_sub(b.since)
                ),
            );
            return None;
        }
        // >>> seen End (issue 70): an island lower than the bridge (seeds.md wall 7: far-fortress's
        // edge is 4 under the platform, pale-garden's 5). No cliff ever comes, and the bridge ran
        // on over the whole island (probe 49002744322: 81 blocks laid, the last of 192 spent 18
        // from the fountain). Over ground seen under it the bridge ends, and the crystals' way
        // down from a pillar takes the bot off it (`end_task`'s row for a bot up a pillar).
        let ahead_ground = |k: i32| ground_under(w, (feet.0 + k * dx, feet.2 + k * dz), feet.1 - 1);
        if self.end.low_stop.is_none()
            && let (Some(a), Some(_)) = (ahead_ground(2), ahead_ground(3))
        {
            let stop = (feet.0 + LOW_IN * dx, feet.2 + LOW_IN * dz);
            self.end.low_stop = Some(stop);
            self.note(
                tick,
                format!("end: island seen under the bridge from {feet:?}"),
                format!(
                    "end stone seen at y {a} two and three columns ahead, {} under the bridge's floor; the bridge ends {LOW_IN} on, at {stop:?}",
                    feet.1 - 1 - a
                ),
            );
        }
        if let Some((sx, sz)) = self.end.low_stop
            && sx * dx + sz * dz <= along
            && let Some(top) = loaded_ground_under(w, (feet.0, feet.2), feet.1 - 1)
        {
            self.end.bridged = true;
            self.note(
                tick,
                format!("end: bridge over the island at {feet:?}, down from it"),
                format!(
                    "the ground {} under the feet (end stone at y {top}); {} laid, {} guards, {} blocks held; the way down is the crystals' task's",
                    feet.1 - 1 - top,
                    self.end.laid,
                    self.end.guards,
                    path::bridge_blocks(w)
                ),
            );
            return None;
        }
        // <<< seen End
        if tick.saturating_sub(b.best_at) > BRIDGE_STALL || self.end.laid >= BRIDGE_MAX {
            self.note(
                tick,
                format!("end: bridge failed at {feet:?}"),
                format!(
                    "no cell gained for {BRIDGE_STALL} ticks or {BRIDGE_MAX} laid ({} laid); floor {floor:?}, {} blocks held",
                    self.end.laid,
                    path::bridge_blocks(w)
                ),
            );
            self.retry_at = tick + crate::RETRY_TICKS;
            return None;
        }
        // The dragon near and flying: wait crouched in the cell's middle.
        if !dragon_calm(w) {
            if !b.waiting {
                b.waiting = true;
                self.end.waits += 1;
                let (pos, phase) = dragon(w).unwrap_or(([0.0; 3], None));
                self.note(
                    tick,
                    format!("end: bridge waits for the dragon at {feet:?}"),
                    format!(
                        "the dragon {:.0} off, phase {phase:?}; wait {}",
                        dist(pos, body.pos),
                        self.end.waits
                    ),
                );
            }
            b.wait_ticks += 1;
            b.best_at += 1;
            return Some(centre(w, feet).unwrap_or(sneak));
        }
        if b.waiting {
            b.waiting = false;
            self.note(
                tick,
                format!("end: bridge goes on from {feet:?}"),
                format!(
                    "the dragon far or perched after {} ticks waited",
                    b.wait_ticks
                ),
            );
        }
        // A block in hand being laid: shown, counted; else clicked again.
        if let Some(cell) = b.laying
            && !open(w, cell)
        {
            b.laying = None;
            b.clicks = 0;
            return Some(sneak);
        }
        // Rails first: the guards on both sides across the bridge (none on the platform's
        // obsidian: it is 5 wide).
        let guard = (floor != Some(BlockKind::Obsidian))
            .then(|| crate::home::guard_next(w, Some(BRIDGE_DIR), &self.end.guard_refused))
            .flatten();
        if let Some((cell, against, face)) = guard {
            if b.laying != Some(cell) {
                b.laying = Some(cell);
                b.clicks = 0;
                self.end.guards += 1;
                if self.end.guards % 10 == 1 {
                    self.note(
                        tick,
                        format!("end: guard into {cell:?}"),
                        format!(
                            "guard {} on the bridge; {} blocks held",
                            self.end.guards,
                            path::bridge_blocks(w)
                        ),
                    );
                }
            }
            if let Some(c) = centre(w, feet) {
                return Some(c);
            }
            if let Err(why) = self.lay_block(w, tick, against, face, &mut b.clicks, &mut b.click_at)
            {
                self.end.guard_refused.push(cell);
                b.laying = None;
                b.clicks = 0;
                self.note(tick, format!("end: guard given up at {cell:?}"), why);
            }
            return Some(sneak);
        }
        let ahead = (feet.0 + dx, feet.1, feet.2 + dz);
        let ahead_floor = (ahead.0, ahead.1 - 1, ahead.2);
        if !solid(w, ahead_floor) {
            if b.laying != Some(ahead_floor) {
                b.laying = Some(ahead_floor);
                b.clicks = 0;
                self.end.laid += 1;
                self.note(
                    tick,
                    format!("end: bridge block into {ahead_floor:?}"),
                    format!(
                        "{} on the bridge, {} blocks held, {:.0} from the fountain",
                        self.end.laid,
                        path::bridge_blocks(w),
                        flat_to_fountain(body.pos)
                    ),
                );
            }
            if let Some(c) = centre(w, feet) {
                return Some(c);
            }
            let under = (feet.0, feet.1 - 1, feet.2);
            if let Err(why) = self.lay_block(
                w,
                tick,
                under,
                face_to(BRIDGE_DIR),
                &mut b.clicks,
                &mut b.click_at,
            ) {
                self.note(
                    tick,
                    format!("end: bridge block at {ahead_floor:?} not laid"),
                    why,
                );
                self.retry_at = tick + crate::RETRY_TICKS;
                return None;
            }
            return Some(sneak);
        }
        // The floor ahead is there: a step onto it, sneaking.
        let to = [f64::from(ahead.0) + 0.5, f64::from(ahead.2) + 0.5];
        Some(Controls {
            forward: true,
            sneak: true,
            yaw: (-(to[0] - body.pos[0]))
                .atan2(to[1] - body.pos[2])
                .to_degrees(),
            ..down(w)
        })
    }

    /// In the End, covered (`covered`) with an angry enderman near: no pocket is sealed, the work
    /// goes on; noted every `COVERED_NOTE_EVERY` ticks with the count.
    pub(crate) fn end_covered(&mut self, w: &World, tick: u64) -> bool {
        // >>> pumpkin (issue 80): covered from an enderman angry at the bot only.
        if !in_end(w)
            || self
                .angry_at_bot(w, Some(crate::endermen::Skip::Cover))
                .is_none()
        {
            // <<< pumpkin
            return false;
        }
        // In or on the bunker, its stair too: it is the shelter, and a pocket sealed there shuts
        // its own door (race 45898928805 lanes 0 and 1: pocket blocks at (12, 60, 0) and
        // (13, 61, 0), the stair's steps, laid while the bunker opened; every way out refused).
        let at_bunker = self.at_bunker(w);
        if !at_bunker && !covered(w) {
            return false;
        }
        self.end.covered_ticks += 1;
        if self
            .end
            .covered_noted
            .is_none_or(|t| tick >= t + COVERED_NOTE_EVERY)
        {
            self.end.covered_noted = Some(tick);
            self.note(
                tick,
                "end: covered from an angry enderman, no pocket".to_owned(),
                format!(
                    "a roofed 2-high cell with 2-high sides; {} ticks covered in the run",
                    self.end.covered_ticks
                ),
            );
        }
        true
    }

    /// A dragon fireball or an area cloud within `STAIR_CLEAR` of the bunker's stair's top: the
    /// bunker is not left (race 45910659261 lane 1: a fireball on the stair, its cloud reached
    /// the bot under the end stone at 6 a second, 20 to dead in 4 s). Noted once a wait.
    fn fire_at_stair(&mut self, w: &World, top: Cell, tick: u64) -> bool {
        // A cloud only: a fireball aims its cloud at the nearest living thing within 4 of its hit,
        // walls or not (`DragonFireball.onHit`, E5's read), so the bunker is no shelter from it
        // and E5's dodge moves the bot instead (wall 15).
        let flying: Option<(EntityKind, [f64; 3])> = None;
        let threat =
            fire_near(w, top, STAIR_CLEAR).filter(|(k, _)| *k == EntityKind::AreaEffectCloud);
        let Some((kind, at)) = threat else {
            self.end.fire_waiting = false;
            self.end.fire_since = None;
            return false;
        };
        // A cloud alone by the stair during a strafe: held at most `STRAFE_HIDE_TICKS` (E5's),
        // then out so the dragon sees the bot and the strafe can end.
        let since = *self.end.fire_since.get_or_insert(tick);
        if flying.is_none()
            && strafing(w)
            && tick.saturating_sub(since) >= crate::dragon::STRAFE_HIDE_TICKS
        {
            if self.end.fire_waiting {
                self.end.fire_waiting = false;
                self.note(
                    tick,
                    "end: the bunker opens though a cloud is by its stair".to_owned(),
                    format!(
                        "held {} ticks under a strafe with no fireball in flight; to be seen",
                        crate::dragon::STRAFE_HIDE_TICKS
                    ),
                );
            }
            return false;
        }
        if !self.end.fire_waiting {
            self.end.fire_waiting = true;
            self.end.fire_waits += 1;
            self.note(
                tick,
                format!("end: the bunker stays shut for a {kind:?} near its stair at {top:?}"),
                format!(
                    "at {:.0}, {:.0}, {:.0}; wait {}",
                    at[0], at[1], at[2], self.end.fire_waits
                ),
            );
        }
        self.retry_at = tick + crate::RETRY_TICKS * 2;
        true
    }

    /// The feet in the bunker's column (its cell to its roof) or on its stair.
    pub fn at_bunker(&self, w: &World) -> bool {
        let (Some([x, y, z]), Some(door), Some(body)) = (self.bunker, self.end.door, w.body) else {
            return false;
        };
        let b = (x, y, z);
        let f = path::stand_cell(w, body.pos);
        let (_, _, door_cells) = bunker_cells(b, door);
        (f.0 == b.0 && f.2 == b.2 && (b.1..=b.1 + 3).contains(&f.1))
            || door_cells.contains(&f)
            || door_cells.contains(&(f.0, f.1 - 1, f.2))
    }

    /// The drowning guard (race 46045482138 lane 5: a breath notch, E4's clutch water left in it,
    /// 8 drown hits in 140 ticks sitting idle in water at (42, 51, 74), dead at 34,900; nothing
    /// reacted to the air running out). In the End, with the eye in water and the air under full,
    /// or a drown hit within `DROWN_RECENT` ticks: the head out at once. Up when the cell over the
    /// eye is open (a swim up, pressing into the side whose top is free for the bank's lift); with
    /// it shut, that cell dug. Every task but a live fireball dodge (E5's) waits on it.
    ///
    /// Issue 71: the one air rule in every dimension (docs/problems/swim.md: bots drowned in
    /// cave water while a task ran), its notes "air: …" outside the End and "end: …" in it.
    pub fn drown_guard(&mut self, w: &World, tick: u64) -> Option<Controls> {
        if self.dragon.dodge_walk.is_some() {
            return None;
        }
        let side = if in_end(w) { "end" } else { "air" };
        let body = w.body?;
        #[allow(clippy::cast_possible_truncation)]
        let eye = (
            body.pos[0].floor() as i32,
            (body.pos[1] + physics::EYE_HEIGHT).floor() as i32,
            body.pos[2].floor() as i32,
        );
        let wet = kind(w, eye) == Some(BlockKind::Water);
        let now = w.session.server_ticks;
        let hit = w.hits.iter().any(|h| {
            h.damage_type.contains("drown") && now.saturating_sub(h.at_tick) <= DROWN_RECENT
        });
        // Low air only (race 46103123144 lane 3: fired at 299 of 300 and held the bot in place
        // through 6.0 breath blows), and never with a cloud's reach on the feet: E5's breath walk
        // goes first (it presses out and up anyway).
        let short = w.player.air.is_some_and(|a| a < LOW_AIR);
        let cloud = cloud_on(w, &[path::stand_cell(w, body.pos)]).is_some();
        // Issue 170: outside the End, the eyes in water under a shut cell is no breath to wait
        // for: no rise reaches air, so the guard goes at once. Waiting for `LOW_AIR` left 100
        // ticks for a dig that takes 300 under water off the ground (race 47626280828: 11 bots
        // drowned in their own stairs cut into water, the guard firing at 99 air each time).
        // Shut over the eye only: a sealed pool deeper down is the escape's to rise in and dig
        // its lid (`a_shaft_under_a_lid_is_dug_out_of`) until the air runs short.
        // Issue 176: not a shut cell with water over it. That cell is never dug (below), so
        // fired early at full air the guard only swam a cell to air, let go, and the escape
        // went back under it: race 47718759350 lane 0 bot 0, stairs cut under a swamp, fired
        // 2,260 times in 24,000 ticks of escape. There the guard waits for the air to run short.
        let roofed_now = side == "air"
            && wet
            && solid(w, (eye.0, eye.1 + 1, eye.2))
            && kind(w, (eye.0, eye.1 + 2, eye.2)) != Some(BlockKind::Water);
        // Held while its own work is in hand: a body let sink to the floor or down a route
        // leaves the shut cell a cell or two over the eye, and dropping the guard there handed
        // the body back to a swim up under the roof (the guard and the walker in turn, stuck).
        let in_hand = side == "air"
            && wet
            && (self.end.drown_route.is_some() || self.end.drown_dig.is_some());
        if cloud || !((wet && (short || roofed_now || in_hand)) || hit) {
            self.end.drown_dig = None;
            self.end.drowning = false;
            self.end.drown_side = None;
            self.end.drown_route = None;
            self.end.drown_route_held = false;
            self.end.drown_route_sunk = false;
            return None;
        }
        if !self.end.drowning {
            self.end.drowning = true;
            self.end.drown_guards += 1;
            self.note(
                tick,
                format!("{side}: head out of the water at {eye:?}"),
                format!(
                    "air {:?} of {FULL_AIR}, drown hit {hit}; guard {}",
                    w.player.air, self.end.drown_guards
                ),
            );
        }
        let over = (eye.0, eye.1 + 1, eye.2);
        let roofed = solid(w, over);
        // Issue 170: no air straight up (shut over the eye, or a sealed pool whose water ends at
        // rock), the nearest air through the water the body is in is swum to before any dig
        // (race 47653656184 lane 0 bot 2: a strip broke into an aquifer roofed at y 20; the
        // tunnel it had dug, air at head height, was a cell down and a cell south, and the guard
        // dug up into the pool and drowned). The search walks only cells joined to the body's
        // own through water or air, so each has a face open to it: no X-ray.
        let feet = path::feet_cell(body.pos);
        // Issue 176: a route begun is held to the search's whole reach. The budget falls a cell
        // every 20 ticks of air, faster than a body sinks through deep water, so a route begun
        // at its edge ran out of budget on the way, the guard let go, the escape swam the body
        // back up under the roof and it drowned in the dig there (race 47701700122 lane 0 bot
        // 7: 13 cells at 219 air from (-65, 43, 149), dropped within 100 ticks; 102 air left).
        let begun = self.end.drown_route.is_some();
        let budget = if begun {
            AIR_ROUTE_CELLS
        } else {
            w.player.air.map_or(AIR_ROUTE_CELLS, |a| {
                ((a + AIR_ROUTE_GRACE) / AIR_ROUTE_TICKS_A_CELL).clamp(1, AIR_ROUTE_CELLS)
            })
        };
        // Fired early (shut over the eye, the air still high), the cell over it is dug as before
        // (an escape notching its way out keeps its notch: swimming back at full air undid it in
        // `water_far_from_any_bank_is_notched_beside_the_body`); the swim back is for the air
        // running short, a drown hit, a sealed pool over the eye, or a route already begun.
        // Afloat with no floor in reach, a dig is the 25-fold one (race 47690306120 bots 3 and 7
        // drowned in such digs begun at 266 and 222 air): the swim back goes first there too.
        let floor = floor_under(w, body.pos);
        // Issue 176: a shut cell with water over it is never dug: it holds a pool back, and
        // opened it lets the pool in over the head (race 47701700122 lane 0 bot 2 dug out
        // (-64, 34, 150), the seal its own escape had put under an aquifer 100 ticks before,
        // and drowned under the pool it let in). The escape's digs keep the same rule
        // (`holds_back_water`); here the swim back goes first, then the press to a side.
        let holds_water = roofed && kind(w, (over.0, over.1 + 1, over.2)) == Some(BlockKind::Water);
        let wanted =
            short || hit || !roofed || !floor || holds_water || self.end.drown_route.is_some();
        if holds_water && self.end.drown_held_back != Some(over) {
            self.end.drown_held_back = Some(over);
            self.end.drown_held_backs += 1;
            self.note(
                tick,
                format!("{side}: no dig up, water over {over:?}"),
                format!(
                    "it holds water back; air {:?}; refused {}",
                    w.player.air, self.end.drown_held_backs
                ),
            );
        }
        let route = (wanted && !air_straight_up(w, eye))
            .then(|| nearest_air(w, feet, budget))
            .flatten();
        // A dig in hand over the head: on with it, from the floor when there is one in reach.
        // Let go once its cell is open (the guard came for air, not the drop: race 47690306120
        // bot 1 broke (-65, 63, 156) and drowned on the floor walking its drop in, the jump let
        // go), or for the swim back once the air is short or a hit lands.
        if let Some(d) = self.end.drown_dig.as_ref() {
            let open = !solid(w, d.target);
            if open || (route.is_some() && (short || hit)) {
                let cell = d.target;
                self.end.drown_dig = None;
                self.end.drown_let_go += 1;
                self.note(
                    tick,
                    format!("{side}: dig over the head let go at {cell:?}"),
                    format!(
                        "{}; air {:?}; let go {}",
                        if open {
                            "its cell open"
                        } else {
                            "the air short, a way back in reach"
                        },
                        w.player.air,
                        self.end.drown_let_go
                    ),
                );
            }
        }
        if let Some(mut d) = self.end.drown_dig.take() {
            let (c, act, status) = d.step(w, tick);
            self.acts.extend(act);
            if matches!(status, DigStatus::Running) {
                self.end.drown_dig = Some(d);
            }
            return Some(Controls {
                jump: !floor_under(w, body.pos),
                ..c
            });
        }
        // Issue 170: shut over the eye, a side the body fits into with air over it is a swim of
        // a cell, quicker than any dig (race 47626280828 lane 4 bot 6 dug (117, 49, 28) at 99 air
        // and drowned with air at (117, 49, 29), a cell south of its eye).
        let breath = roofed
            .then(|| {
                SIDES.iter().copied().find(|(dx, dz)| {
                    let feet = path::feet_cell(body.pos);
                    (feet.1..=eye.1).all(|y| !solid(w, (eye.0 + dx, y, eye.2 + dz)))
                        && matches!(
                            kind(w, (eye.0 + dx, eye.1 + 1, eye.2 + dz)),
                            Some(BlockKind::Air | BlockKind::CaveAir)
                        )
                })
            })
            .flatten();
        if let Some((dx, dz)) = breath {
            if self.end.drown_side != Some((dx, dz)) {
                self.end.drown_side = Some((dx, dz));
                self.end.drown_swims += 1;
                self.note(
                    tick,
                    format!(
                        "{side}: swim to the air beside at {:?}",
                        (eye.0 + dx, eye.1 + 1, eye.2 + dz)
                    ),
                    format!(
                        "the cell over the eye {over:?} shut; air {:?}; swim {}",
                        w.player.air, self.end.drown_swims
                    ),
                );
            }
            return Some(Controls {
                forward: true,
                jump: true,
                sneak: false,
                yaw: f64::from(-dx).atan2(f64::from(dz)).to_degrees(),
                pitch: Some(crate::endermen::EYES_DOWN),
                sprint: false,
                ..Controls::default()
            });
        }
        if let Some(route) = route {
            let target = route.last().copied().unwrap_or(feet);
            let next = route.first().copied().unwrap_or(target);
            // Held past the budget the air alone gives it: noted, once a route, so its firings
            // count.
            let held = begun
                && w.player.air.is_some_and(|a| {
                    i32::try_from(route.len()).unwrap_or(i32::MAX)
                        > (a + AIR_ROUTE_GRACE) / AIR_ROUTE_TICKS_A_CELL
                });
            if held && !self.end.drown_route_held {
                self.end.drown_route_held = true;
                self.end.drown_holds += 1;
                self.note(
                    tick,
                    format!("{side}: swim back held past its budget to {target:?}"),
                    format!(
                        "{} cells left from {feet:?}; air {:?}; held {}",
                        route.len(),
                        w.player.air,
                        self.end.drown_holds
                    ),
                );
            }
            if self.end.drown_route != Some(target) {
                self.end.drown_route = Some(target);
                self.end.drown_route_held = false;
                self.end.drown_route_sunk = false;
                self.end.drown_routes += 1;
                self.note(
                    tick,
                    format!("{side}: swim back to the air at {target:?}"),
                    format!(
                        "{} cells through water from {feet:?}, budget {budget}; air {:?}; route {}",
                        route.len(),
                        w.player.air,
                        self.end.drown_routes
                    ),
                );
            }
            // Issue 172: a step across into a side shut a cell over its head is taken with the
            // feet down on its floor. Pressed into from higher, the box meets that cell; on a
            // ladder the press climbs, the feet leave the route's cell, the route is lost and the
            // guard digs up, then sinks and finds it again (case 172-water-ladder, race
            // 48148969598 rs-l01-b01: (96, 10, 69) to (96, 10, 70) under (96, 12, 70), every 20
            // ticks from 31360 to the cap, air about 100).
            if low_side(body.pos, feet, next, |c| solid(w, c)) {
                if !self.end.drown_route_sunk {
                    self.end.drown_route_sunk = true;
                    self.end.drown_sinks += 1;
                    self.note(
                        tick,
                        format!("{side}: sink to the floor before the step to {next:?}"),
                        format!(
                            "feet at {:.2}, the cell over its head {:?} shut; air {:?}; sink {}",
                            body.pos[1],
                            (next.0, next.1 + 2, next.2),
                            w.player.air,
                            self.end.drown_sinks
                        ),
                    );
                }
                let c = route_controls(body.pos, feet, next, f64::from(w.player.yaw));
                return Some(Controls {
                    forward: false,
                    jump: false,
                    sneak: false,
                    ..c
                });
            }
            return Some(route_controls(
                body.pos,
                feet,
                next,
                f64::from(w.player.yaw),
            ));
        }
        self.end.drown_route = None;
        if roofed && !holds_water {
            self.note(
                tick,
                format!("{side}: dig up out of the water at {over:?}"),
                // The block named, so a dig of sea ice (issue 176) is counted in the ledger.
                format!("the cell over the head shut: {:?}", kind(w, over)),
            );
            // Issue 170: a dig under water held afloat by the jump breaks at 25 times the dry
            // time (5 for the water, 5 off the ground), one stone in ~300 ticks, the whole air
            // (race 47653656184 lane 0 bot 2: (4, 18, 9) dug from 20380 to 20700, drowned
            // digging the next). Let go of the jump and the body sinks onto the floor: 5 times.
            if floor {
                self.end.drown_floor_digs += 1;
                self.note(
                    tick,
                    format!("{side}: dig from the floor, not afloat, at {over:?}"),
                    format!(
                        "air {:?}; floor digs {}",
                        w.player.air, self.end.drown_floor_digs
                    ),
                );
            }
            let mut d = Dig::new(w, over, tick);
            let (c, act, _) = d.step(w, tick);
            self.acts.extend(act);
            self.end.drown_dig = Some(d);
            return Some(Controls { jump: !floor, ..c });
        }
        // Up, pressing into a side whose cell over the eye is open (the bank's lift out).
        let bank = SIDES
            .iter()
            .find(|(dx, dz)| {
                solid(w, (eye.0 + dx, eye.1, eye.2 + dz))
                    && !solid(w, (eye.0 + dx, eye.1 + 1, eye.2 + dz))
            })
            .or_else(|| {
                SIDES
                    .iter()
                    .find(|(dx, dz)| !solid(w, (eye.0 + dx, eye.1 + 1, eye.2 + dz)))
            });
        let yaw = bank.map_or(f64::from(w.player.yaw), |(dx, dz)| {
            f64::from(-*dx).atan2(f64::from(*dz)).to_degrees()
        });
        Some(Controls {
            forward: bank.is_some(),
            jump: true,
            sneak: false,
            yaw,
            pitch: Some(crate::endermen::EYES_DOWN),
            sprint: false,
            ..Controls::default()
        })
    }

    /// The calm gate (the coordinator's rule, shared with E4): `calm_why` has no reason.
    pub fn calm(&mut self, w: &World, tick: u64) -> bool {
        self.calm_why(w, tick).is_none()
    }

    /// Why the dragon is not calm (`calm`), `None` when it is: the phase, or the distance. Calm
    /// is no dragon; the dragon holding (phase 0) at least `CALM_FROM` off; or strafing (phase 1)
    /// at least `STRAFE_RANGE` off (a strafe fires only within 64 in sight, and a climb has its own
    /// fireball stop: race 46099479836, five of sixteen stops a strafe 73 to 104 off). No closing
    /// test (race 46079924222: a holding circle closes on part of every arc).
    pub fn calm_why(&self, w: &World, tick: u64) -> Option<String> {
        let _ = tick;
        let body = w.body?;
        let (pos, phase) = dragon(w)?;
        let d = dist(pos, body.pos);
        match phase {
            Some(0) if d >= CALM_FROM => None,
            Some(0) => Some(format!("holding {d:.0} off, under {CALM_FROM:.0}")),
            Some(STRAFE_PHASE) if d >= STRAFE_RANGE => None,
            Some(STRAFE_PHASE) => Some(format!("strafing {d:.0} off, under {STRAFE_RANGE:.0}")),
            Some(p) => Some(format!(
                "phase {p}, {d:.0} off (neither holding nor strafing)"
            )),
            None => Some(format!("phase not sent, {d:.0} off")),
        }
    }

    /// In the End a look no act asked for is straight down (`end_look`); every look still goes
    /// through `keep_look` after this.
    pub(crate) fn end_gaze(&mut self, w: &World, c: Controls) -> Controls {
        if !in_end(w) {
            return c;
        }
        // The first ticks in the End, while the endermen round the platform are still being sent:
        // straight down whatever was asked (a look judged safe against endermen not yet heard of
        // is no look to trust).
        let since = *self.end.end_since.get_or_insert(w.ticks);
        if w.ticks.saturating_sub(since) < ARRIVAL_DOWN || w.body.is_none() {
            return Controls {
                pitch: Some(crate::endermen::EYES_DOWN),
                ..c
            };
        }
        // From the first End tick, the arrival's too: no look is left to the pitch the portal
        // brought (E5's race 45886819862 lane 1: "near miss: enderman 114 stared at … pitch 0" at
        // tick 60, killed by it at 140 to 180). A look an act asked for is sent only when it
        // stares at no enderman.
        #[allow(clippy::cast_possible_truncation)]
        let want = c.pitch.map(|p| (c.yaw as f32, p));
        let (_, pitch) = end_look(w, want);
        Controls {
            pitch: Some(pitch),
            ..c
        }
    }
    // <<< E3
}

impl Work {
    pub fn new(kind: WorkKind, ops: Vec<Op>, tick: u64) -> Self {
        Self {
            kind,
            ops,
            dig: None,
            clicks: 0,
            click_at: 0,
            op_at: tick,
            done: 0,
            jump_from: None,
            jumped_click: false,
        }
    }
}

#[cfg(test)]
mod low_side_tests {
    use super::*;

    /// Case 172-water-ladder: feet on the ladder at y 10.97 and 11.19 in (96, 10, 69) and
    /// (96, 11, 69), the step to (96, 10, 70) under (96, 12, 70). Down on the floor, open over
    /// the side, or the step up: no sink.
    #[test]
    fn a_side_shut_over_its_head_is_stepped_into_from_the_floor() {
        let shut = |c: Cell| c == (96, 12, 70);
        assert!(low_side(
            [96.5, 10.97, 69.7],
            (96, 10, 69),
            (96, 10, 70),
            shut
        ));
        assert!(!low_side(
            [96.5, 10.05, 69.7],
            (96, 10, 69),
            (96, 10, 70),
            shut
        ));
        assert!(!low_side(
            [96.5, 10.97, 69.7],
            (96, 10, 69),
            (96, 10, 70),
            |_| false
        ));
        assert!(!low_side(
            [96.5, 10.97, 69.7],
            (96, 10, 69),
            (96, 11, 69),
            shut
        ));
    }
}
