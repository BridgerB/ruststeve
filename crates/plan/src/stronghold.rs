//! Into the stronghold and its portal room (issue 19f, docs/problems/eyes-stronghold.md).
//!
//! The room is found by its frames: `end_portal_frame` blocks face the room's air, so memory
//! records them from chunk data within the view distance, as it did the fortress's nether bricks
//! 110 blocks off. From the frames' cells the ring's centre and the room's floor are computed
//! (`room`, pure), and the target is a standing cell on the floor inside the room, outside the
//! ring and away from the lava under it and in the room's corners (`stand_target`).
//!
//! The way in is dug, never walked through open caves: dry stairs down from the surface (the
//! staircase that turns from water beside, overworld-leg wall 7), out of the room's footprint,
//! to the floor's height; then the travel tunnel at the floor's level (`Plan::tunnel_toward`),
//! which breaks in through the room's wall; a short plain walk only at the floor's height within
//! `WALK_NEAR` of the target. No block a silverfish hides in is ever opened (`stairs::infested`:
//! the staircase refuses it and the tunnel's route takes it as a wall). In the room the spawner is
//! broken and the bot seals itself in a nook at the ring's side (issue 20 starts there).
//!
//! With no frame seen at the fix (the overland's arrival), dry stairs go down at the fix to the
//! stronghold's depth (`search_y`), then a square spiral of tunnel legs, toward stone bricks seen
//! exposed where there are any; memory is read again at every look.

use data::BlockKind;
use memory::Memory;
use world::{BlockPos, World};

use crate::path::{self, Cell, Goal};
use crate::stairs::{self, Stairs};
use crate::walk::{Arrive, Walk};
use crate::{Plan, Task};

/// The overworld's dimension name: frames are looked for there only.
pub const OVERWORLD: &str = "minecraft:overworld";

/// A plain walk to the target is taken only within this on the plane, at the floor's height: the
/// last steps through the hole the tunnel broke, never a walk across caves to the room.
pub const WALK_NEAR: f64 = 24.0;

/// The ring's shape (`EndPortalFrameBlock`'s portal pattern, the room's `PortalRoom` piece): three
/// frames a side, each side two from the centre on one axis.
pub const RING: i32 = 2;

/// The stairs begin within the floor's depth, `approach` and this of the room: a leg's
/// `leg_reach` (6) and a stair's turn of the heading (2).
pub const SURFACE_SLACK: f64 = 8.0;
/// Surface walks toward the room at most: 118 off (race 45698008920) is one leg of 128, so six
/// cover detours round water and hills.
pub const SURFACE_WALKS: u32 = 6;
/// The height a stairs leg cuts ("cut 6 stairs" in every leg of races 45695074789 and
/// 45698008920): within this of the floor the tunnel takes over.
pub const STAIR_LEG: i32 = 6;
/// Capped tunnels with no way (each turning to the room's side) before the uncapped one.
pub const CAP_TRIES: u32 = 2;
/// The side approach's point: off the ring's centre on z past the room's half-width (the room is
/// 11 by 16, the door in the east wall) and a wall.
pub const SIDE_OFF: i32 = 12;

/// The portal room as memory knows it.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Room {
    /// The ring's centre, at the frames' height.
    pub centre: [i32; 3],
    /// The frame cells seen.
    pub frames: Vec<[i32; 3]>,
    /// The feet's height standing on the room's floor.
    pub floor_y: i32,
}

/// `[stronghold]` in `config/goals.toml`: every number has its source there.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct StrongholdRules {
    pub frame_over_feet: i32,
    pub room_reach: i32,
    pub approach: i32,
    pub frame_chunks: i32,
    pub look_every: u64,
    pub search_y: i32,
    /// The start stairs' column from the fix, on both axes (`stair_column`).
    pub stair_off: i32,
    pub spiral_first: i32,
    pub spiral_step: i32,
    pub spiral_legs: u32,
    pub nook_max: u32,
    pub descent_stalls: u32,
    pub wall_breaks: u32,
    pub wall_stalls: u32,
    pub pick_tasks: u32,
    /// The Nether's leftovers, dropped like `[survival] junk` (item name, count kept) in the
    /// overworld while the stronghold is the aim.
    pub junk: Vec<(String, i32)>,
}

impl StrongholdRules {
    /// `junk` as item kinds; a name the game does not know is left out (the goal table's test
    /// reads every name).
    pub fn junk_kinds(&self) -> Vec<(data::ItemKind, i32)> {
        self.junk
            .iter()
            .filter_map(|(n, keep)| data::ItemKind::from_name(n).map(|k| (k, *keep)))
            .collect()
    }
}

impl Default for StrongholdRules {
    fn default() -> Self {
        Self {
            frame_over_feet: 2,
            room_reach: 7,
            approach: 10,
            frame_chunks: 8,
            look_every: 100,
            search_y: -20,
            stair_off: 4,
            spiral_first: 16,
            spiral_step: 8,
            spiral_legs: 12,
            nook_max: 24,
            descent_stalls: 4,
            wall_breaks: 4,
            wall_stalls: 8,
            pick_tasks: 8,
            junk: Vec::new(),
        }
    }
}

/// What the stronghold task holds between looks. Every field defaults.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct StrongholdState {
    /// The room computed from the frames seen, and when memory was last read for them.
    pub room: Option<Room>,
    pub looked: Option<u64>,
    /// The overland's arrival with no frame seen: the fix's point on the plane, for the search.
    pub at_fix: Option<[i32; 2]>,
    /// Stairs legs begun, and the feet cell the last began from with legs begun from it since.
    pub legs: u32,
    pub leg_from: Option<(Cell, u32)>,
    /// Turns of the descent's heading after legs that went nowhere.
    pub turns: u32,
    /// The search's spiral legs begun (no frame seen).
    pub spiral: u32,
    pub spiral_target: Option<Cell>,
    /// The search reached its depth once (the stairs down are never begun again after it).
    pub descended: bool,
    /// The last search stairs leg's heading (`column_dir` goes on along it inside the column).
    pub stair_dir: Option<(i32, i32)>,
    /// Inside the stronghold: the floor cells the corridor walks began from and went to
    /// (`corridor_target` keeps `CORRIDOR_GAP` from each), and the walks begun.
    pub corridor_seen: Vec<Cell>,
    pub corridor_walks: u32,
    /// The tunnels begun into the start stairs' middle (`WELL_TRIES` at most), and whether the
    /// feet stood in it.
    pub well_tries: u32,
    pub well_in: bool,
    /// The grates and doors across a corridor the search dug open or gave up (`corridor_bar`).
    pub bars: Vec<Cell>,
    /// The feet's height where the way down ended (the first brick, or `search_y`): the spiral's
    /// level.
    pub depth: Option<i32>,
    /// The stone bricks the wall's breaks dug: once the breaks are spent, a brick within
    /// `BROKEN_NEAR` of one is that wall again and no tunnel's target.
    pub broken: Vec<Cell>,
    /// The bot's own way down, the top first: the feet's cell each `WAY_MARK` blocks from the
    /// search's or the descent's first step to the room (`way_mark`). The End kit climbs it back
    /// (`Plan::end_rules`), and it is kept across a resume (`eyes::Kept::way_down`).
    pub way: Vec<Cell>,
    /// Said once: the way kept at the room.
    pub way_noted: bool,
    /// The way to a known room reached the floor's height once (the tunnel's from there).
    pub at_floor: bool,
    /// Surface walks toward a known room before the stairs.
    pub surface_walks: u32,
    /// Capped tunnels toward the room that had no way (`CAP_TRIES`, then uncapped).
    pub cap_fails: u32,
    /// The junk drop's memory (`Plan::junk_watch`): each kind's last drop (tick, count left), and
    /// the kinds held back after one came back (until the tick).
    pub junk_drops: Vec<(data::ItemKind, u64, i32)>,
    pub junk_held: Vec<(data::ItemKind, u64)>,
    /// Pickaxe uses the search wants held before its first stairs leg (`search_uses`; 0 before
    /// the search and once its stairs begin), read by `Plan::wood_wanted_uses`.
    pub tools_want: i32,
    /// The search's pickaxes-first note written (once).
    pub tools_noted: bool,
    /// Held-back kinds the base's drop has passed over and noted, once a hold.
    pub junk_base_skips: Vec<data::ItemKind>,
    /// Held-back blocks placed since the last release (`JUNK_PLACE_MAX` at most).
    pub junk_places: u32,
    /// Stone bricks broken in reach of the tunnel's end.
    pub wall_breaks: u32,
    /// The wall step's progress invariant: its brick, the nearest the feet came to it and the
    /// wall steps since with no block gained.
    pub wall_near: Option<(Cell, f64, u32)>,
    /// Stone pickaxes being made (`stronghold_pickaxes`), tasks begun for them in this round,
    /// and the tick before which no round begins after one ended short.
    pub picking: bool,
    pub pick_tasks: u32,
    pub picks_retry_at: u64,
    /// In the room: the spawner broken (or none), the nook sealed, and blocks placed for it.
    pub spawner_done: bool,
    pub sealed: bool,
    pub nook_blocks: u32,
    pub nook_at: u64,
    /// Said once: the room found, the room entered, the room reached.
    pub found_noted: bool,
    pub entered_noted: bool,
    pub waited_noted: bool,
}

/// The ring's centre from frame cells seen (some or all of its twelve): the one cell every frame
/// is a ring member of (three frames a side, `RING` from the centre). With frames from more than
/// one ring or none consistent, the middle of their bounds. Pure.
pub fn ring_centre(frames: &[[i32; 3]]) -> Option<[i32; 3]> {
    let first = frames.first()?;
    let y = first[1];
    let members = |c: [i32; 2], f: [i32; 3]| {
        let (dx, dz) = ((f[0] - c[0]).abs(), (f[2] - c[1]).abs());
        (dx == RING && dz <= 1) || (dz == RING && dx <= 1)
    };
    let candidates: Vec<[i32; 2]> = (-RING..=RING)
        .flat_map(|dx| (-RING..=RING).map(move |dz| [first[0] + dx, first[2] + dz]))
        .filter(|c| members(*c, *first))
        .collect();
    let fit: Vec<[i32; 2]> = candidates
        .iter()
        .copied()
        .filter(|c| frames.iter().all(|f| members(*c, *f)))
        .collect();
    if let [c] = fit.as_slice() {
        return Some([c[0], y, c[1]]);
    }
    // Ambiguous (a few frames of one side) or inconsistent: the middle of the bounds, which is
    // the centre once two opposite sides are seen.
    let (x0, x1) = frames
        .iter()
        .fold((i32::MAX, i32::MIN), |(a, b), f| (a.min(f[0]), b.max(f[0])));
    let (z0, z1) = frames
        .iter()
        .fold((i32::MAX, i32::MIN), |(a, b), f| (a.min(f[2]), b.max(f[2])));
    Some([(x0 + x1).div_euclid(2), y, (z0 + z1).div_euclid(2)])
}

/// The room from frame cells (the nearest ring's): its centre, frames and floor. Pure.
pub fn room_of(frames: &[[i32; 3]], frame_over_feet: i32) -> Option<Room> {
    let first = *frames.first()?;
    // One ring: the frames within reach of the first.
    let ring: Vec<[i32; 3]> = frames
        .iter()
        .copied()
        .filter(|f| {
            (f[0] - first[0]).abs() <= 2 * RING
                && (f[2] - first[2]).abs() <= 2 * RING
                && f[1] == first[1]
        })
        .collect();
    let centre = ring_centre(&ring)?;
    Some(Room {
        centre,
        frames: ring,
        floor_y: centre[1] - frame_over_feet,
    })
}

/// The portal room from every frame on record in the overworld (the agreed signature; a scan of
/// memory's latest sightings: the planner reads the frames near the feet instead, `frames_near`).
pub fn room(mem: &Memory) -> Option<Room> {
    let mut frames: Vec<[i32; 3]> = mem
        .latest_index()
        .iter()
        .filter(|((dim, _), _)| dim == OVERWORLD)
        .filter_map(|(_, i)| mem.log().get(*i))
        .filter(|s| data::block_of_state(s.state) == Some(BlockKind::EndPortalFrame))
        .map(|s| [s.pos.0, s.pos.1, s.pos.2])
        .collect();
    frames.sort_unstable();
    room_of(&frames, StrongholdRules::default().frame_over_feet)
}

/// Frames on record within `chunks` columns of the feet, nearest first.
pub fn frames_near(w: &World, chunks: i32) -> Vec<[i32; 3]> {
    if !in_overworld(w) {
        return Vec::new();
    }
    world::stage::kind_near(w, BlockKind::EndPortalFrame, chunks)
        .into_iter()
        .map(|c| [c.0, c.1, c.2])
        .collect()
}

fn in_overworld(w: &World) -> bool {
    w.dimension.as_ref().is_some_and(|d| d.name == OVERWORLD)
}

fn kind(w: &World, (x, y, z): Cell) -> Option<BlockKind> {
    w.block_at(BlockPos::new(x, y, z))
}

fn lava(k: Option<BlockKind>) -> bool {
    k == Some(BlockKind::Lava)
}

/// Is `feet` inside the room: the `portal_room` stage's own box (`world::stage::ROOM_HALF` of the
/// ring's middle on each axis, the frames' y less `ROOM_BELOW` to plus `ROOM_ABOVE`), and within
/// `reach` on each axis. A radius of 7 took a bot one cell into the room's west wall, 5 off on
/// x, for inside: it sealed there and waited out of the stage (race 45714294764 lane 0).
pub fn inside(room: &Room, feet: Cell, reach: i32) -> bool {
    let half = ((world::stage::ROOM_HALF - 0.5).floor() as i32).min(reach);
    let (dx, dz) = (feet.0 - room.centre[0], feet.2 - room.centre[2]);
    dx.abs() <= half
        && dz.abs() <= half
        && feet.1 >= (room.centre[1] - world::stage::ROOM_BELOW).max(room.floor_y)
        && feet.1 <= room.centre[1] + world::stage::ROOM_ABOVE
}

/// A standing cell in the room for the bot: on a floor, inside the `portal_room` stage's box (and
/// `reach` on each axis) about the ring's centre and outside the ring itself, with no lava within two cells at the feet's and the floor's height
/// (the pool under the ring, the room's corner pools), at the floor's height up to the frames';
/// the nearest `from` first. Only cells of the room's air and the blocks facing it are read.
pub fn stand_target(w: &World, room: &Room, from: Cell, reach: i32) -> Option<Cell> {
    let [cx, fy, cz] = room.centre;
    // The stage's own box (`world::stage::in_portal_room`): the whole cell within `ROOM_HALF` of
    // the ring's middle (cx + 0.5, cz + 0.5) on each axis, and the feet's y within the frames' y
    // less `ROOM_BELOW` and plus `ROOM_ABOVE`; so the stage cannot miss the cell by rounding.
    let half = ((world::stage::ROOM_HALF - 0.5).floor() as i32).min(reach);
    let low = (fy - world::stage::ROOM_BELOW).max(room.floor_y);
    let high = fy + world::stage::ROOM_ABOVE;
    let mut cells = path::Cells::new(w);
    let mut best: Option<(i64, Cell)> = None;
    for y in low..=high {
        for dx in -half..=half {
            for dz in -half..=half {
                if dx.abs() <= RING + 1 && dz.abs() <= RING + 1 {
                    continue;
                }
                let c = (cx + dx, y, cz + dz);
                if !cells.standable(c) {
                    continue;
                }
                let hot = (-2..=2).any(|ax| {
                    (-2..=2)
                        .any(|az| (-1..=0).any(|ay| lava(kind(w, (c.0 + ax, c.1 + ay, c.2 + az)))))
                });
                if hot {
                    continue;
                }
                // The floor's height first (the room's floor is lowest), then the nearest.
                let d = i64::from((c.0 - from.0).abs() + (c.2 - from.2).abs())
                    + 1000 * i64::from(y - room.floor_y);
                if best.is_none_or(|(b, _)| d < b) {
                    best = Some((d, c));
                }
            }
        }
    }
    best.map(|(_, c)| c)
}

/// The compass axis nearest the direction from `a` to `b` on the plane (east on a tie).
pub fn axis_toward(a: Cell, b: Cell) -> (i32, i32) {
    let (dx, dz) = (b.0 - a.0, b.2 - a.2);
    if dx == 0 && dz == 0 {
        (1, 0)
    } else if dx.abs() >= dz.abs() {
        (dx.signum(), 0)
    } else {
        (0, dz.signum())
    }
}

fn quarter((dx, dz): (i32, i32)) -> (i32, i32) {
    (-dz, dx)
}

/// The descent's heading from `feet` toward a target at `target`, the room's centre `centre`:
/// toward the target while the stairs still end `approach` or more out from the centre (a stair
/// a block down is a block along), else away from the centre (never down through the room's
/// roof or over its lava). Pure.
pub fn descent_dir(feet: Cell, target: Cell, centre: Cell, approach: i32) -> (i32, i32) {
    let height = (feet.1 - target.1).max(0);
    let off = f64::from(feet.0 - centre.0).hypot(f64::from(feet.2 - centre.2));
    if off > f64::from(height + approach) {
        axis_toward(feet, target)
    } else {
        axis_toward(centre, feet)
    }
}

/// The search spiral's leg `n` from `centre` at height `y`: a square spiral east, south, west,
/// north, each pair of legs `step` longer. Pure.
pub fn spiral_point(centre: Cell, n: u32, first: i32, step: i32) -> Cell {
    let (mut x, mut z) = (centre.0, centre.2);
    let dirs = [(1, 0), (0, 1), (-1, 0), (0, -1)];
    for k in 0..=n {
        let (dx, dz) = dirs[(k % 4) as usize];
        let len = first + step * i32::try_from(k / 2).unwrap_or(0);
        x += dx * len;
        z += dz * len;
    }
    (x, centre.1, z)
}

/// The stronghold's bricks lie under this height: the jar moves the whole structure down until
/// its top is under the sea's level of 63 less 10 (`StructurePiecesBuilder.moveBelowSeaLevel(63,
/// -64, random, 10)`, probe 48960800692: the top is at most 52). Stone bricks seen over it are a
/// ruin's or a village's, never the search's.
pub const BRICKS_UNDER_Y: i32 = 53;

/// The way down ends among the bricks only where this many cells the walker reaches stand on a
/// seen stone-brick floor (a corridor 3 wide and 2 long; ours). Probe 49145152794 (race
/// 47824376629 lane 5's world): the stairs came down onto a room's ceiling at (1650, 24, -20),
/// the brick under the feet, the room 7 under it; the search took the ceiling for a floor,
/// walked to the start stairs' wall top and dug down through the wall.
pub const INSIDE_CELLS: usize = 6;

/// Tunnels into the start stairs' middle the search begins at most (ours).
pub const WELL_TRIES: u32 = 3;

/// The well is gone into only from this near its middle on the plane (two stairs legs; ours).
pub const WELL_NEAR: f64 = 12.0;

/// The cells the walker reaches from the feet (the corridor flood, `CORRIDOR_NODES` at most)
/// that stand on a seen stone-brick floor, up to `max`. Pure.
pub fn brick_floor_cells(w: &World, feet: Cell, max: usize) -> usize {
    let mut cells = path::Cells::new(w);
    let mut opened: std::collections::BTreeSet<Cell> = std::collections::BTreeSet::new();
    let mut queue: std::collections::VecDeque<Cell> = std::collections::VecDeque::new();
    opened.insert(feet);
    queue.push_back(feet);
    let mut n = 0;
    while let Some(c) = queue.pop_front() {
        if brick(crate::cast::seen(w, (c.0, c.1 - 1, c.2))) {
            n += 1;
            if n >= max {
                return n;
            }
        }
        if opened.len() >= CORRIDOR_NODES {
            continue;
        }
        for s in path::neighbors(&mut cells, c) {
            if opened.insert(s.node) {
                queue.push_back(s.node);
            }
        }
    }
    n
}

/// Half of the start stairs' footprint (a well 5 by 5): within it on both axes the feet are in
/// the well's own column.
pub const COLUMN_HALF: i32 = 2;

/// The column of the stronghold's start stairs from the eyes' fix: the fix is the lower corner
/// of the start's chunk (`locate`'s point, docs/problems/eyes-model.md) and the stairs' well is
/// the 5 by 5 from `off` - 2 to `off` + 2 past it on both axes. Pure.
pub fn stair_column(fix: [i32; 2], off: i32) -> (i32, i32) {
    (fix[0] + off, fix[1] + off)
}

/// The heading of the search's next stairs leg, so that the legs cross the start stairs' column
/// again and again on the way down: out of the column's footprint, toward it on the axis the
/// feet are further off; inside it, on along the last leg's heading (east with none). A leg that
/// began `again` times from one cell went nowhere: a quarter turn for each time after the first.
/// Pure.
pub fn column_dir(feet: Cell, col: (i32, i32), last: Option<(i32, i32)>, again: u32) -> (i32, i32) {
    let (dx, dz) = (col.0 - feet.0, col.1 - feet.2);
    let mut dir = if dx.abs().max(dz.abs()) > COLUMN_HALF {
        if dx.abs() >= dz.abs() {
            (dx.signum(), 0)
        } else {
            (0, dz.signum())
        }
    } else {
        last.filter(|d| *d != (0, 0)).unwrap_or((1, 0))
    };
    for _ in 1..again.min(4) {
        dir = quarter(dir);
    }
    dir
}

/// The feet's cell joins the bot's own way down every this many blocks: a stairs leg cuts 6, and
/// the End kit's climb takes a point for reached within 3 (ours).
pub const WAY_MARK: f64 = 5.0;

/// A step this far from the last mark is no part of the way (a death's respawn, a resume
/// elsewhere): not marked. Race 47774788181 took the world's spawn for a point of its own way.
pub const WAY_JUMP: f64 = 24.0;

/// Marks kept at most (a way of 2,000 blocks; ours).
pub const WAY_MARKS: usize = 400;

/// `way` with the feet's cell joined when it is `WAY_MARK` or more, and under `WAY_JUMP`, from
/// the last mark (the first mark is the top). Whether it was joined. Pure.
pub fn way_mark(way: &mut Vec<Cell>, feet: Cell) -> bool {
    let d = way.last().map(|l| {
        f64::from(l.0 - feet.0)
            .hypot(f64::from(l.2 - feet.2))
            .hypot(f64::from(l.1 - feet.1))
    });
    let join = match d {
        None => true,
        Some(d) => (WAY_MARK..WAY_JUMP).contains(&d),
    };
    if join && way.len() < WAY_MARKS {
        way.push(feet);
        return true;
    }
    false
}

/// Nodes the corridors' flood may open in one call (a stronghold's library is about 400 floor
/// cells; ours).
pub const CORRIDOR_NODES: usize = 1500;

/// A corridor walk goes to a floor cell this far or more from every cell a corridor walk began
/// from or went to: each walk then shows the eye a new stretch (a corridor piece is 5 to 7 long,
/// `StrongholdPieces`; ours).
pub const CORRIDOR_GAP: f64 = 6.0;

/// Corridor walks a search may begin (a first-ring stronghold has up to about 50 pieces; two
/// walks a piece; ours): the progress bound, with the gap.
pub const CORRIDOR_WALKS: u32 = 96;

/// Grates and doors the search may dig open (`Plan::stronghold_bars`; a stronghold has up to
/// about 50 pieces, most with one door; ours): the progress bound.
pub const BAR_BREAKS: usize = 24;

/// Once the wall's breaks are spent, a brick this near a broken one is the same wall (a corridor
/// piece is 5 wide; ours).
pub const BROKEN_NEAR: f64 = 8.0;

/// What closes a stronghold's corridor to the walker: iron bars, an iron door, a wooden door
/// (vanilla's small doors between pieces, as remembered; not read from the jar). Probe
/// 49006062747: bars across the corridor ended the corridor walks.
fn bar(k: Option<BlockKind>) -> bool {
    matches!(
        k,
        Some(BlockKind::IronBars | BlockKind::IronDoor | BlockKind::OakDoor)
    )
}

/// Inside the stronghold with no corridor floor left to walk to: the nearest grate or door cell
/// across the way, with the cell to stand at beside it. The same flood as `corridor_target`;
/// a cell on a seen brick floor with a seen bar beside it at the feet's or the head's height,
/// the cell past the bar not reached by the flood and seen as air or not seen at all (a window
/// in a wall has seen brick or rock behind it, a grate across a corridor has the corridor).
/// Bars in `done` are passed over. Nearest first by walking moves. Pure.
pub fn corridor_bar(w: &World, feet: Cell, done: &[Cell]) -> Option<(Cell, Cell)> {
    let mut cells = path::Cells::new(w);
    let mut opened: std::collections::BTreeSet<Cell> = std::collections::BTreeSet::new();
    let mut order: Vec<Cell> = Vec::new();
    let mut queue: std::collections::VecDeque<Cell> = std::collections::VecDeque::new();
    opened.insert(feet);
    queue.push_back(feet);
    while let Some(c) = queue.pop_front() {
        order.push(c);
        if opened.len() >= CORRIDOR_NODES {
            continue;
        }
        for s in path::neighbors(&mut cells, c) {
            if opened.insert(s.node) {
                queue.push_back(s.node);
            }
        }
    }
    for c in order {
        if !brick(crate::cast::seen(w, (c.0, c.1 - 1, c.2))) {
            continue;
        }
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let past = (c.0 + 2 * dx, c.1, c.2 + 2 * dz);
            let beyond = matches!(
                crate::cast::seen(w, past),
                None | Some(BlockKind::Air | BlockKind::CaveAir)
            );
            if opened.contains(&past) || !beyond {
                continue;
            }
            for dy in 0..=1 {
                let b = (c.0 + dx, c.1 + dy, c.2 + dz);
                if bar(crate::cast::seen(w, b)) && !done.contains(&b) {
                    return Some((c, b));
                }
            }
        }
    }
    None
}

fn brick(k: Option<BlockKind>) -> bool {
    matches!(
        k,
        Some(BlockKind::StoneBricks | BlockKind::MossyStoneBricks | BlockKind::CrackedStoneBricks)
    )
}

/// Inside the stronghold with no frame seen: the nearest cell by walking moves that stands on a
/// stone-brick floor the bot has seen and lies `CORRIDOR_GAP` or more from the feet and from
/// every cell of `been`, with the count of cells the flood opened. A flood over the walker's own
/// moves from the feet (`path::neighbors`), `CORRIDOR_NODES` at most; only a seen floor is a
/// target (no X-ray). `None` when the feet reach no such floor: nothing here is a corridor, or
/// all of it has been walked.
pub fn corridor_target(w: &World, feet: Cell, been: &[Cell]) -> Option<(Cell, usize)> {
    let mut cells = path::Cells::new(w);
    let mut opened: std::collections::BTreeSet<Cell> = std::collections::BTreeSet::new();
    let mut queue: std::collections::VecDeque<Cell> = std::collections::VecDeque::new();
    opened.insert(feet);
    queue.push_back(feet);
    let far = |a: Cell, b: Cell| {
        f64::from(a.0 - b.0)
            .hypot(f64::from(a.2 - b.2))
            .hypot(f64::from(a.1 - b.1))
            >= CORRIDOR_GAP
    };
    while let Some(c) = queue.pop_front() {
        if far(c, feet)
            && been.iter().all(|b| far(c, *b))
            && brick(crate::cast::seen(w, (c.0, c.1 - 1, c.2)))
        {
            return Some((c, opened.len()));
        }
        if opened.len() >= CORRIDOR_NODES {
            continue;
        }
        for s in path::neighbors(&mut cells, c) {
            if opened.insert(s.node) {
                queue.push_back(s.node);
            }
        }
    }
    None
}

impl Plan {
    pub(crate) fn stronghold_rules(&self) -> StrongholdRules {
        self.table
            .as_ref()
            .map(|t| t.stronghold.clone())
            .unwrap_or_default()
    }

    /// The room known from memory, read again every `look_every` ticks (frames come into view as
    /// the bot nears); a new or moved ring is noted.
    fn stronghold_room(&mut self, w: &World, rules: &StrongholdRules, tick: u64) -> Option<Room> {
        // Among the bricks every decision: a corridor walk is 20 to 70 ticks, and six of them
        // carried the bot from the well into the room inside one `look_every` (probe 49002524906:
        // the End kit began with no room on record and no way kept).
        let due = self.stronghold.descended
            || self
                .stronghold
                .looked
                .is_none_or(|t| tick.saturating_sub(t) >= rules.look_every);
        if due {
            self.stronghold.looked = Some(tick);
            let frames = frames_near(w, rules.frame_chunks);
            if let Some(room) = room_of(&frames, rules.frame_over_feet) {
                let moved = self
                    .stronghold
                    .room
                    .as_ref()
                    .is_none_or(|r| r.centre != room.centre);
                if moved {
                    self.note(
                        tick,
                        format!("portal room found: ring centre {:?}", room.centre),
                        format!(
                            "{} frames seen, floor feet y {}; {}",
                            room.frames.len(),
                            room.floor_y,
                            self.stronghold_state(w)
                        ),
                    );
                    self.stronghold.found_noted = true;
                    self.stronghold.room = Some(room);
                }
            }
        }
        self.stronghold.room.clone()
    }

    /// Before the search's first stairs leg, under the open sky: pickaxes for the way down made
    /// first (`Plan::home_surface_tools`, wood by hand and wooden pickaxes at the carried table),
    /// up to `search_uses` held. Race 47762261621 lane 2 began the spiral at the fix with 17
    /// uses beside the trees it had walked through; the pickaxe broke on the second leg, and each
    /// leg after it dug 6 stairs by hand in 3,280 ticks, to the cap at y 41. Noted once; `None`
    /// with the uses held, nothing to make them from, or the stairs begun.
    fn search_tools(
        &mut self,
        w: &World,
        rules: &StrongholdRules,
        feet: Cell,
        tick: u64,
    ) -> Option<Task> {
        if self.stronghold.legs > 0 || !world::stage::open_sky(w) {
            self.stronghold.tools_want = 0;
            return None;
        }
        let want = search_uses(feet.1, rules.search_y);
        self.stronghold.tools_want = want;
        let uses = crate::endermen::pickaxe_uses_left(w);
        let t = self.home_surface_tools(w, tick);
        if t.is_some() && !self.stronghold.tools_noted {
            self.stronghold.tools_noted = true;
            self.note(
                tick,
                format!("stronghold search: pickaxes first ({uses} uses, {want} wanted)"),
                format!(
                    "the stairs down from y {} to {} on the surface by the fix; {}",
                    feet.1,
                    rules.search_y,
                    self.stronghold_state(w)
                ),
            );
        }
        if t.is_none() {
            self.stronghold.tools_want = 0;
        }
        t
    }

    fn stronghold_state(&self, w: &World) -> String {
        let feet = w.body.map(|b| path::stand_cell(w, b.pos));
        format!(
            "feet {feet:?}, health {:?}, food {:?}, eyes {}, pickaxe uses {}",
            w.player.health,
            w.player.food,
            crate::craft::count(w, data::ItemKind::EnderEye),
            crate::endermen::pickaxe_uses_left(w)
        )
    }

    // >>> stronghold (Q4, issue 19f): the planner's one entry to the stronghold.
    /// The next step into the portal room: dry stairs down out of the room's footprint, the
    /// tunnel at the floor's level, a short walk in, then the spawner broken and a nook sealed at
    /// the ring's side (then `Task::Idle`: issue 20 starts there). With no frame seen and the
    /// overland arrived at the fix, the search: stairs down to `search_y` and a spiral of tunnel
    /// legs. `None` when neither a room nor an arrival is known (the overland's turn), or outside
    /// the overworld.
    pub fn stronghold_task(&mut self, w: &World, tick: u64) -> Option<Task> {
        if !in_overworld(w) {
            return None;
        }
        let rules = self.stronghold_rules();
        let body = w.body?;
        let feet = path::stand_cell(w, body.pos);
        let room = self.stronghold_room(w, &rules, tick);
        // The bot's own way down, marked from the search's or the descent's first step to the
        // room: what the End kit climbs back, in any world.
        if (self.stronghold.at_fix.is_some() || room.is_some()) && !self.stronghold.entered_noted {
            way_mark(&mut self.stronghold.way, feet);
        }
        let Some(room) = room else {
            return self.stronghold_search(w, &rules, feet, tick);
        };
        if inside(&room, feet, rules.room_reach) {
            return self.stronghold_inside(w, &room, &rules, feet, tick);
        }
        let centre = (room.centre[0], room.centre[1], room.centre[2]);
        let stand = stand_target(w, &room, feet, rules.room_reach);
        // A standing cell is walked onto, not to within one of it: the cell is inside the
        // stage's box and the one beside it may not be (probe 49007057109: the room found from
        // (6, 18, 32), the cell (6, 18, 33), and 6,617 walks of 0 cells, one a tick, to the end).
        let range = if stand.is_some() { 0.0 } else { 1.0 };
        let target = stand.unwrap_or_else(|| {
            // No standing cell seen yet: the floor beside the ring, on the bot's side.
            let (dx, dz) = axis_toward(centre, feet);
            (
                centre.0 + dx * (RING + 2),
                room.floor_y,
                centre.2 + dz * (RING + 2),
            )
        });
        // At the floor's height and near: the last steps by a plain walk on a found route.
        if (feet.1 - target.1).abs() <= 1 && path::octile(feet, target) <= WALK_NEAR {
            let mut walk = Walk::new(
                target,
                Goal::Near { pos: target, range },
                Arrive::Goal,
                tick,
            );
            if feet != target && walk.route_now(w, tick) && walk.route == Some(path::Status::Found)
            {
                self.walks += 1;
                self.note(
                    tick,
                    format!("stronghold walk to {target:?}"),
                    format!(
                        "the room's floor, {} cells on a found route",
                        walk.waypoints.as_ref().map_or(0, Vec::len)
                    ),
                );
                return Some(Task::Explore(walk));
            }
        }
        // At the floor's height once, the tunnel has the way from there: its route may climb (up to
        // `tunnel::RISE`), and stairs down again from its first leg undid it (race 45695074789
        // lane 0 at (1591, 24, 34), 103 off). Within a stairs leg's cut of it, not only on it: a
        // leg of 6 from 19 ended at 13 under a floor at 17, the next up at 19 again, and the bot
        // went up and down from tick 8,820 to the cap (race 45698008920 lane 1).
        if (feet.1 - target.1).abs() <= STAIR_LEG && !self.stronghold.at_floor {
            self.stronghold.at_floor = true;
            self.note(
                tick,
                format!("stronghold at the floor's height y {}", feet.1),
                format!(
                    "{:.0} off the target {target:?} on the plane; the tunnel from here; {}",
                    path::octile(feet, target),
                    self.stronghold_state(w)
                ),
            );
        }
        // Once at the floor, the stairs are the tunnel's fallback only: its route climbs (to 22
        // over the floor under a river), and stairs down from there alternated with it from tick
        // 7,780 to the cap (race 45703184922 lane 1).
        let climb = if self.stronghold.at_floor {
            i32::MAX / 2
        } else {
            1
        };
        // Far out on the surface: walked nearer first. A stair moves one across for one down, so
        // stairs begun 112 to 118 off ended 78 to 92 off at the floor's height and left the tunnel
        // the rest (race 45698008920); a surface walk costs no pickaxe uses.
        if self.stronghold.legs == 0
            && !self.stronghold.at_floor
            && let Some(t) = self.stronghold_surface(w, feet, target, &rules, tick)
        {
            return Some(t);
        }
        // Over the floor's height: dry stairs down, out of the room's footprint.
        if feet.1 > target.1 + climb {
            return Some(self.stronghold_stairs(w, feet, target, centre, &rules, tick, false));
        }
        // Under it (a stair overshot): stairs up.
        if feet.1 < target.1 - climb {
            return Some(self.stronghold_stairs(w, feet, target, centre, &rules, tick, true));
        }
        // At the floor's level: the tunnel in, through the room's wall.
        let why = format!(
            "the portal room's floor at {target:?}, ring centre {:?}",
            room.centre
        );
        // The route kept within a stairs leg over the floor (`tunnel::Limits::max_y`): uncapped it
        // rose to y 40 under a river into its water (races 45703184922, 45706776687).
        let cap = room.floor_y + STAIR_LEG;
        if let Some(t) = self.tunnel_toward_capped(w, target, cap, ("the portal room", &why), tick)
        {
            return Some(t);
        }
        if path::octile(feet, target) > crate::tunnel::REACH + 2.0 {
            self.stronghold.cap_fails += 1;
            if self.stronghold.cap_fails <= CAP_TRIES {
                // In from the room's north or south side, the bot's: the door is in the east wall.
                let dz = if feet.2 <= centre.2 { -1 } else { 1 };
                let side = (centre.0, room.floor_y, centre.2 + dz * SIDE_OFF);
                self.note(
                    tick,
                    format!(
                        "stronghold capped tunnel has no way ({} of {CAP_TRIES})",
                        self.stronghold.cap_fails
                    ),
                    format!("toward {target:?} under y {cap}; in from the side at {side:?}"),
                );
                let why = format!("the portal room's side at {side:?}, under y {cap}");
                if let Some(t) =
                    self.tunnel_toward_capped(w, side, cap, ("the room's side", &why), tick)
                {
                    return Some(t);
                }
            } else {
                if self.stronghold.cap_fails == CAP_TRIES + 1 {
                    self.note(
                        tick,
                        "stronghold tunnel uncapped".to_owned(),
                        format!("{CAP_TRIES} capped tries had no way toward {target:?}"),
                    );
                }
                if let Some(t) = self.tunnel_toward(w, target, ("the portal room", &why), tick) {
                    return Some(t);
                }
            }
        }
        // The tunnel's route ends within `tunnel::REACH` of the target and goes no further: the
        // last blocks by a walk (a drop into the room) or a wall step (race 45703184922 lane 0
        // stood at (1620, 20, -30), 4 across and 3 over (1624, 17, -30), for 6,500 ticks).
        if path::octile(feet, target) <= crate::tunnel::REACH + 2.0 {
            let mut walk = Walk::new(
                target,
                Goal::Near {
                    pos: target,
                    range: 1.0,
                },
                Arrive::Goal,
                tick,
            );
            if walk.route_now(w, tick) && walk.route == Some(path::Status::Found) {
                self.walks += 1;
                self.note(
                    tick,
                    format!("stronghold last steps: walk to {target:?}"),
                    format!("from {feet:?}, the tunnel's end"),
                );
                return Some(Task::Explore(walk));
            }
            if let Some(t) = self.wall_step(w, feet, target, tick) {
                self.note(
                    tick,
                    format!("stronghold last steps: dug toward {target:?}"),
                    format!("from {feet:?}, the tunnel's end"),
                );
                return Some(t);
            }
        }
        // No tunnel and no last steps, off the floor's height: a stairs leg toward it.
        if feet.1 > target.1 + 1 {
            return Some(self.stronghold_stairs(w, feet, target, centre, &rules, tick, false));
        }
        if feet.1 < target.1 - 1 {
            return Some(self.stronghold_stairs(w, feet, target, centre, &rules, tick, true));
        }
        self.note(
            tick,
            "stronghold tunnel has no way".to_owned(),
            format!("toward {target:?} from {feet:?}; waits a look"),
        );
        self.retry_at = tick + crate::RETRY_TICKS;
        Some(Task::Idle)
    }
    // <<< stronghold

    /// A leg of dry stairs (down, or up after an overshoot) toward the room: the heading out of
    /// its footprint (`descent_dir`), turned a quarter after a leg from the same cell went
    /// nowhere (`descent_stalls` of them in all end the stairs: the tunnel takes over).
    #[allow(clippy::too_many_arguments)]
    fn stronghold_stairs(
        &mut self,
        w: &World,
        feet: Cell,
        target: Cell,
        centre: Cell,
        rules: &StrongholdRules,
        tick: u64,
        up: bool,
    ) -> Task {
        let again = match self.stronghold.leg_from {
            Some((c, n)) if c == feet => n + 1,
            Some(_) | None => 1,
        };
        self.stronghold.leg_from = Some((feet, again));
        let mut dir = descent_dir(feet, target, centre, rules.approach);
        if again > 1 {
            self.stronghold.turns += 1;
            for _ in 1..again {
                dir = quarter(dir);
            }
            self.note(
                tick,
                format!("stronghold stairs turned to ({}, {})", dir.0, dir.1),
                format!("{} legs from {feet:?} went nowhere", again - 1),
            );
        }
        if again > rules.descent_stalls {
            let why = format!("stairs boxed at {feet:?}: the tunnel toward {target:?}");
            if let Some(t) = self.tunnel_toward(w, target, ("the portal room", &why), tick) {
                return t;
            }
            self.retry_at = tick + crate::RETRY_TICKS;
            return Task::Idle;
        }
        self.stronghold.legs += 1;
        let mut st = if up {
            Stairs::up(dir, tick)
        } else {
            Stairs::new(dir, tick)
        };
        st.dry = true;
        self.note(
            tick,
            format!(
                "stronghold stairs {} leg {} on ({}, {})",
                if up { "up" } else { "down" },
                self.stronghold.legs,
                dir.0,
                dir.1
            ),
            format!(
                "from {feet:?} to the floor's height {} at {target:?}, {:.0} off the ring's centre \
                 on the plane; {}",
                target.1,
                f64::from(feet.0 - centre.0).hypot(f64::from(feet.2 - centre.2)),
                self.stronghold_state(w)
            ),
        );
        Task::Stairs(Box::new(st))
    }

    /// The way down closed at the room and said once ("stronghold way kept").
    fn stronghold_way_kept(&mut self, feet: Cell, tick: u64) {
        if self.stronghold.way_noted || self.stronghold.way.len() < 2 {
            return;
        }
        self.stronghold.way_noted = true;
        if self.stronghold.way.last() != Some(&feet) && self.stronghold.way.len() < WAY_MARKS {
            self.stronghold.way.push(feet);
        }
        self.note(
            tick,
            format!("stronghold way kept: {} marks", self.stronghold.way.len()),
            format!(
                "the bot's own way down from {:?} to {feet:?}, for the End kit's climb",
                self.stronghold.way.first()
            ),
        );
    }

    /// The End kit beginning (the world's stage says portal room) with the search still running:
    /// a corridor walk carried the bot in, and the kit's task comes before the search's next
    /// look (probe 49003582158: the kit began mid-walk, no room on record, no way kept). The
    /// room is read here and the way closed.
    pub(crate) fn stronghold_arrived(&mut self, w: &World, tick: u64) {
        let rules = self.stronghold_rules();
        if self.stronghold.room.is_none() {
            self.stronghold.looked = None;
            self.stronghold_room(w, &rules, tick);
        }
        if let Some(b) = w.body {
            self.stronghold_way_kept(path::stand_cell(w, b.pos), tick);
        }
    }

    /// In the room: the spawner broken, then the nook sealed, then the wait.
    fn stronghold_inside(
        &mut self,
        w: &World,
        room: &Room,
        rules: &StrongholdRules,
        feet: Cell,
        tick: u64,
    ) -> Option<Task> {
        self.stronghold_way_kept(feet, tick);
        if !self.stronghold.entered_noted {
            self.stronghold.entered_noted = true;
            self.note(
                tick,
                "in the portal room".to_owned(),
                format!(
                    "ring centre {:?}, floor feet y {}; {}",
                    room.centre,
                    room.floor_y,
                    self.stronghold_state(w)
                ),
            );
        }
        let centre = (room.centre[0], room.centre[1], room.centre[2]);
        // The spawner: broken with the pickaxe once inside (it wakes silverfish within 16).
        if !self.stronghold.spawner_done {
            let spawner = world::stage::kind_near(w, BlockKind::Spawner, 1)
                .into_iter()
                .find(|s| path::octile(*s, centre) <= 12.0 && (s.1 - centre.1).abs() <= 4);
            match spawner {
                Some(s) if kind(w, s) == Some(BlockKind::Spawner) => {
                    let eye = [body_x(w), body_y(w) + physics::EYE_HEIGHT, body_z(w)];
                    let c = [
                        f64::from(s.0) + 0.5,
                        f64::from(s.1) + 0.5,
                        f64::from(s.2) + 0.5,
                    ];
                    let d = ((eye[0] - c[0]).powi(2)
                        + (eye[1] - c[1]).powi(2)
                        + (eye[2] - c[2]).powi(2))
                    .sqrt();
                    if d <= crate::walk::REACH {
                        self.note(
                            tick,
                            format!("break the room's spawner at {s:?}"),
                            "it wakes silverfish within 16; issue 20 lights the portal beside it"
                                .to_owned(),
                        );
                        return Some(Task::Dig(crate::dig::Dig::new(w, s, tick)));
                    }
                    let mut walk = Walk::new(
                        s,
                        Goal::Near {
                            pos: s,
                            range: crate::walk::GOAL_RANGE,
                        },
                        Arrive::Reach,
                        tick,
                    );
                    if walk.route_now(w, tick) && walk.route == Some(path::Status::Found) {
                        self.walks += 1;
                        self.note(
                            tick,
                            format!("walk to the room's spawner at {s:?}"),
                            "to break it".to_owned(),
                        );
                        return Some(Task::Explore(walk));
                    }
                    self.stronghold.spawner_done = true;
                    self.note(
                        tick,
                        format!("the room's spawner at {s:?} left"),
                        "no route to within reach of it".to_owned(),
                    );
                }
                Some(_) | None => {
                    self.stronghold.spawner_done = true;
                    self.note(
                        tick,
                        "the room's spawner is gone".to_owned(),
                        "broken, or none on record near the ring".to_owned(),
                    );
                }
            }
        }
        // To the standing cell at the ring's side, then the nook.
        if !self.stronghold.sealed {
            if let Some(t) = stand_target(w, room, feet, rules.room_reach).filter(|t| *t != feet) {
                let mut walk = Walk::new(t, Goal::Block { pos: t }, Arrive::Goal, tick);
                if path::octile(feet, t) > 1.5
                    && walk.route_now(w, tick)
                    && walk.route == Some(path::Status::Found)
                {
                    self.walks += 1;
                    self.note(
                        tick,
                        format!("stand at the ring's side at {t:?}"),
                        "the floor clear of the lava, beside the ring".to_owned(),
                    );
                    return Some(Task::Explore(walk));
                }
            }
            return Some(self.stronghold_seal(w, rules, tick));
        }
        if !self.stronghold.waited_noted {
            self.stronghold.waited_noted = true;
            self.note(
                tick,
                "waits sealed in the portal room".to_owned(),
                format!("at {feet:?}; {}", self.stronghold_state(w)),
            );
        }
        Some(Task::Idle)
    }

    /// One block of the nook round the body (`cover::hut_block`), or its end noted.
    fn stronghold_seal(&mut self, w: &World, rules: &StrongholdRules, tick: u64) -> Task {
        let Some(body) = w.body else {
            return Task::Idle;
        };
        let next = crate::cover::hut_block(w, body.pos);
        let item = crate::SHELTER_BLOCKS
            .iter()
            .copied()
            .find(|k| crate::craft::count(w, *k) > 0);
        let end = match (item, next) {
            (_, None) => Some("nook sealed"),
            (None, Some(_)) => Some("no block held for the nook"),
            _ if self.stronghold.nook_blocks >= rules.nook_max => Some("nook given up"),
            _ => None,
        };
        if let Some(why) = end {
            self.stronghold.sealed = true;
            self.note(
                tick,
                format!("{why} ({} blocks placed)", self.stronghold.nook_blocks),
                "at the ring's side in the portal room".to_owned(),
            );
            return Task::Idle;
        }
        let Some((item, (cell, click, face))) = item.zip(next) else {
            return Task::Idle;
        };
        if w.window.is_some()
            || w.click.is_some()
            || !self.acts.is_empty()
            || tick < self.stronghold.nook_at
        {
            return Task::Idle;
        }
        match crate::hold::toward(w, item) {
            crate::hold::Hold::Held => {
                self.stronghold.nook_at = tick + crate::SHELTER_EVERY_TICKS;
                self.stronghold.nook_blocks += 1;
                self.acts.push(world::Act::UseOn {
                    pos: BlockPos::new(click.0, click.1, click.2),
                    face,
                });
                self.note(
                    tick,
                    format!("nook block {} at {cell:?}", self.stronghold.nook_blocks),
                    format!("on {click:?} face {face}"),
                );
            }
            crate::hold::Hold::Act(a) => self.acts.push(a),
            crate::hold::Hold::Wait => {}
            crate::hold::Hold::Missing => self.stronghold.sealed = true,
        }
        Task::Idle
    }

    /// No frame seen, the overland arrived at the fix: stairs down at the fix to `search_y`, then
    /// a spiral of tunnel legs toward stone bricks seen exposed, else the spiral's next point.
    fn stronghold_search(
        &mut self,
        w: &World,
        rules: &StrongholdRules,
        feet: Cell,
        tick: u64,
    ) -> Option<Task> {
        let [fx, fz] = self.stronghold.at_fix?;
        let col = stair_column([fx, fz], rules.stair_off);
        // Stone bricks seen exposed: the stronghold's walls.
        let bricks = crate::exposed_near(
            w,
            &[
                BlockKind::StoneBricks,
                BlockKind::MossyStoneBricks,
                BlockKind::CrackedStoneBricks,
            ],
        );
        // The way down ends at the first brick it lays open, whatever the height: the start
        // stairs' well. Race 47824376629's three bots in the search went down to y 30 beside the
        // fix, 3 over the well's bricks at y 27 (race 45689919380), and tunnelled 5 to 11 spiral
        // legs in rock for 20,000 ticks each with "0 stone bricks seen exposed" on every one.
        // Among them, not on them: a brick seen from the stairs may be a room's ceiling under the
        // feet, and the stairs go on down through it (they lay their own steps over the room).
        if !self.stronghold.descended
            && let Some(b) = bricks.iter().find(|b| b.1 <= BRICKS_UNDER_Y)
            && brick_floor_cells(w, feet, INSIDE_CELLS) >= INSIDE_CELLS
        {
            self.stronghold.descended = true;
            self.stronghold.depth = Some(feet.1);
            self.note(
                tick,
                format!("stronghold search: stone bricks seen at {b:?} on the way down"),
                format!(
                    "the start stairs' column ({}, {}), {} stairs legs; the wall from here; {}",
                    col.0,
                    col.1,
                    self.stronghold.legs,
                    self.stronghold_state(w)
                ),
            );
        }
        // Down once: a spiral leg's tunnel may climb a few blocks over the search's depth, and
        // stairs down again from there went down and up at the wall (race 45689919380 lane 0).
        if feet.1 <= rules.search_y + 1 && !self.stronghold.descended {
            self.stronghold.descended = true;
            self.stronghold.depth = Some(feet.1);
            self.note(
                tick,
                format!("stronghold search at depth y {}", feet.1),
                format!(
                    "the spiral and the bricks from here; {}",
                    self.stronghold_state(w)
                ),
            );
        }
        if !self.stronghold.descended {
            if let Some(t) = self.search_tools(w, rules, feet, tick) {
                return Some(t);
            }
            // Down through the start stairs' column, back and forth across it (`column_dir`): a
            // quarter turn a leg went round the column and never through it.
            let again = match self.stronghold.leg_from {
                Some((c, n)) if c == feet => n + 1,
                Some(_) | None => 1,
            };
            self.stronghold.leg_from = Some((feet, again));
            self.stronghold.legs += 1;
            let dir = column_dir(feet, col, self.stronghold.stair_dir, again);
            self.stronghold.stair_dir = Some(dir);
            let mut st = Stairs::new(dir, tick);
            st.dry = true;
            self.note(
                tick,
                format!(
                    "stronghold search stairs down leg {} on ({}, {})",
                    self.stronghold.legs, dir.0, dir.1
                ),
                format!(
                    "no frame seen at the fix ({fx}, {fz}); through the start stairs' column \
                     ({}, {}), {} off, down to the first stone brick or y {}; {}",
                    col.0,
                    col.1,
                    (col.0 - feet.0).abs().max((col.1 - feet.2).abs()),
                    rules.search_y,
                    self.stronghold_state(w)
                ),
            );
            return Some(Task::Stairs(Box::new(st)));
        }
        // Among the bricks beside the start stairs: into their middle first, at the feet's
        // height. The well is hollow (its steps go round a 3 by 3 inside) and its foot opens into
        // the first corridor or room (probe 49145152794: the real well at 2 to 6 past the fix, its
        // foot through an oak door into a room); its wall from outside is solid brick, and the
        // stairs and the wall's breaks went round and through the wall (probe 49147699593).
        if self.stronghold.descended
            && !self.stronghold.well_in
            && feet.1 <= BRICKS_UNDER_Y
            && let Some(t) = self.stronghold_well(w, col, feet, tick)
        {
            return Some(t);
        }
        // Inside: the corridors walked, a stretch at a time, until a frame is seen. Before the
        // bricks' tunnel and the wall's breaks, which are for a bot still in rock: once a wall is
        // open the nearest brick is always in reach, and four breaks later the spiral went back
        // into the rock.
        if self.stronghold.descended
            && let Some(t) = self.stronghold_corridor(w, feet, tick)
        {
            return Some(t);
        }
        // The bricks seen: tunnel to the nearest.
        let seen = bricks.len();
        // The breaks spent: the wall they opened is no target again (probe 49006062747: 47 turns
        // between stairs up to the same bricks and the spiral's stairs away).
        let spent = self.stronghold.wall_breaks >= rules.wall_breaks;
        let same_wall = |b: &Cell| {
            spent
                && self.stronghold.broken.iter().any(|k| {
                    f64::from(k.0 - b.0)
                        .hypot(f64::from(k.2 - b.2))
                        .hypot(f64::from(k.1 - b.1))
                        <= BROKEN_NEAR
                })
        };
        // Standing on the bricks, the floor's own bricks are no wall: breaking them opens rock
        // (probe 49006062747: all four breaks went on the corridor's floor under the feet).
        let on_bricks = brick(crate::cast::seen(w, (feet.0, feet.1 - 1, feet.2)));
        let floor = |b: &Cell| on_bricks && b.1 < feet.1;
        if let Some(b) = bricks
            .into_iter()
            .find(|b| !self.refused_now(*b, tick) && !same_wall(b) && !floor(b))
        {
            let why = format!("stone bricks seen at {b:?}: the stronghold's wall");
            if let Some(t) = self.tunnel_toward(w, b, ("stone bricks", &why), tick) {
                return Some(t);
            }
            // The tunnel ends within reach of the wall and goes no further: the brick is broken
            // and the corridor behind it opened to the eye (race 45689919380 lane 0 stood at the
            // wall and turned away). At most `wall_breaks` of them, then the spiral.
            if self.stronghold.wall_breaks < rules.wall_breaks
                && !within_reach(w, b)
                && let Some(t) = self.wall_step(w, feet, b, tick)
            {
                return Some(t);
            }
            if self.stronghold.wall_breaks < rules.wall_breaks && within_reach(w, b) {
                self.stronghold.wall_breaks += 1;
                self.stronghold.broken.push(b);
                self.note(
                    tick,
                    format!(
                        "stronghold wall broken at {b:?} ({} of {})",
                        self.stronghold.wall_breaks, rules.wall_breaks
                    ),
                    format!(
                        "stone bricks in reach, the tunnel at its end; {}",
                        self.stronghold_state(w)
                    ),
                );
                return Some(Task::Dig(crate::dig::Dig::new(w, b, tick)));
            }
        }
        if self.stronghold.spiral >= rules.spiral_legs {
            self.note(
                tick,
                "stronghold search over".to_owned(),
                format!(
                    "{} spiral legs round ({fx}, {fz}) with no frame seen",
                    self.stronghold.spiral
                ),
            );
            self.stronghold.at_fix = None;
            return None;
        }
        let target = match self.stronghold.spiral_target {
            Some(t) if path::octile(feet, t) > 4.0 && !self.refused_now(t, tick) => t,
            Some(_) | None => {
                let n = self.stronghold.spiral;
                self.stronghold.spiral += 1;
                // The height the way down ended at (the bricks' own), not `search_y` under them
                // (probe 49006062747), read here: the way down may have ended in this same call
                // (probe 49143444722 lane 1: the first leg went for y -20 from the bricks at 27).
                let centre = (fx, self.stronghold.depth.unwrap_or(rules.search_y), fz);
                let t = spiral_point(centre, n, rules.spiral_first, rules.spiral_step);
                self.stronghold.spiral_target = Some(t);
                self.note(
                    tick,
                    format!("stronghold search leg {} toward {t:?}", n + 1),
                    format!(
                        "no frame seen; {seen} stone bricks seen exposed, none with a way or in \
                         reach ({} broken); {}",
                        self.stronghold.wall_breaks,
                        self.stronghold_state(w)
                    ),
                );
                t
            }
        };
        let why = "the stronghold search's spiral".to_owned();
        if let Some(t) = self.tunnel_toward(w, target, ("the search", &why), tick) {
            return Some(t);
        }
        self.stronghold.spiral_target = None;
        self.retry_at = tick + crate::RETRY_TICKS;
        Some(Task::Idle)
    }
}

impl Plan {
    /// A walk along the stronghold's corridors to the nearest seen brick floor not yet walked
    /// (`corridor_target`), `CORRIDOR_WALKS` at most. The feet's cell and the target are kept,
    /// so no stretch is walked twice. `None` with no such floor in reach of a walk or no route:
    /// the bricks' tunnel and the wall then.
    fn stronghold_corridor(&mut self, w: &World, feet: Cell, tick: u64) -> Option<Task> {
        if self.stronghold.corridor_walks >= CORRIDOR_WALKS {
            return None;
        }
        let Some((target, opened)) = corridor_target(w, feet, &self.stronghold.corridor_seen)
        else {
            return self.stronghold_bars(w, feet, tick);
        };
        let mut walk = Walk::new(
            target,
            Goal::Near {
                pos: target,
                range: 1.0,
            },
            Arrive::Goal,
            tick,
        );
        let ok = walk.route_now(w, tick) && walk.route == Some(path::Status::Found);
        self.expanded += walk.expanded;
        // Kept either way: a floor with no route is not asked for again.
        self.stronghold.corridor_seen.push(target);
        if !ok {
            self.note(
                tick,
                format!("stronghold corridor: no route to {target:?}"),
                format!("{:?}; {opened} cells opened from the feet", walk.route),
            );
            return None;
        }
        if !self.stronghold.corridor_seen.contains(&feet) {
            self.stronghold.corridor_seen.push(feet);
        }
        self.stronghold.corridor_walks += 1;
        self.walks += 1;
        self.note(
            tick,
            format!(
                "stronghold corridor walk {} to {target:?}",
                self.stronghold.corridor_walks
            ),
            format!(
                "a brick floor seen, {} cells on a found route, {opened} opened, {} kept; no frame \
                 seen yet; {}",
                walk.waypoints.as_ref().map_or(0, Vec::len),
                self.stronghold.corridor_seen.len(),
                self.stronghold_state(w)
            ),
        );
        Some(Task::Explore(walk))
    }

    /// Into the start stairs' middle (`col`) at the feet's height: a tunnel, `WELL_TRIES` at
    /// most, from `WELL_NEAR` or nearer. `None` once in it (noted), out of tries, or too far.
    fn stronghold_well(
        &mut self,
        w: &World,
        col: (i32, i32),
        feet: Cell,
        tick: u64,
    ) -> Option<Task> {
        let off = f64::from(feet.0 - col.0).hypot(f64::from(feet.2 - col.1));
        if off <= 1.5 {
            self.stronghold.well_in = true;
            self.note(
                tick,
                format!("stronghold well: in the start stairs at {feet:?}"),
                format!(
                    "{} tunnels; {}",
                    self.stronghold.well_tries,
                    self.stronghold_state(w)
                ),
            );
            return None;
        }
        if off > WELL_NEAR || self.stronghold.well_tries >= WELL_TRIES {
            return None;
        }
        let target = (col.0, feet.1, col.1);
        let why = format!("the start stairs' middle {target:?}, {off:.0} off");
        let t = self.tunnel_toward(w, target, ("the start stairs", &why), tick)?;
        self.stronghold.well_tries += 1;
        self.note(
            tick,
            format!(
                "stronghold well: in toward the start stairs' middle ({} of {WELL_TRIES})",
                self.stronghold.well_tries
            ),
            format!("{why}; {}", self.stronghold_state(w)),
        );
        Some(t)
    }

    /// No corridor floor left to walk to: the nearest grate or door across the way
    /// (`corridor_bar`) dug open, a cell a decision, from the floor beside it; `BAR_BREAKS` at
    /// most. The corridor walks go on through it. `None` with none seen or no route to it.
    fn stronghold_bars(&mut self, w: &World, feet: Cell, tick: u64) -> Option<Task> {
        if self.stronghold.bars.len() >= BAR_BREAKS {
            return None;
        }
        let (stand, b) = corridor_bar(w, feet, &self.stronghold.bars)?;
        if within_reach(w, b) {
            self.stronghold.bars.push(b);
            self.note(
                tick,
                format!(
                    "stronghold corridor: bars opened at {b:?} ({} of {BAR_BREAKS})",
                    self.stronghold.bars.len()
                ),
                format!(
                    "{:?} across the corridor, no brick floor left to walk to; {}",
                    crate::cast::seen(w, b),
                    self.stronghold_state(w)
                ),
            );
            return Some(Task::Dig(crate::dig::Dig::new(w, b, tick)));
        }
        let mut walk = Walk::new(
            stand,
            Goal::Near {
                pos: stand,
                range: 1.0,
            },
            Arrive::Goal,
            tick,
        );
        let ok = walk.route_now(w, tick) && walk.route == Some(path::Status::Found);
        self.expanded += walk.expanded;
        if !ok {
            // Given up: not asked for again.
            self.stronghold.bars.push(b);
            self.note(
                tick,
                format!("stronghold corridor: no route to the bars at {b:?}"),
                format!("{:?} to {stand:?}", walk.route),
            );
            return None;
        }
        self.walks += 1;
        self.note(
            tick,
            format!("stronghold corridor: to the bars at {b:?}"),
            format!(
                "standing at {stand:?}, {} cells on a found route",
                walk.waypoints.as_ref().map_or(0, Vec::len)
            ),
        );
        Some(Task::Explore(walk))
    }

    /// A far walk on the surface toward the room while it is more than the floor's depth and
    /// `approach` and `SURFACE_SLACK` off: a leg of up to `[overland] leg_max` to seen ground on
    /// the bearing, ending that far off at the nearest; `SURFACE_WALKS` at most. `None` when near
    /// enough, out of walks, or with no route (the stairs then).
    fn stronghold_surface(
        &mut self,
        w: &World,
        feet: Cell,
        target: Cell,
        rules: &StrongholdRules,
        tick: u64,
    ) -> Option<Task> {
        let height = (feet.1 - target.1).max(0);
        let near = f64::from(height + rules.approach) + SURFACE_SLACK;
        let off = f64::from(feet.0 - target.0).hypot(f64::from(feet.2 - target.2));
        if off <= near || self.stronghold.surface_walks >= SURFACE_WALKS {
            return None;
        }
        let over = self.overland_rules();
        let deg = crate::overland::bearing(
            [f64::from(feet.0), f64::from(feet.2)],
            [f64::from(target.0), f64::from(target.2)],
        );
        let len = ((off - near).round() as i32).min(over.leg_max);
        let to = crate::overland::leg_target(w, feet, deg, len, 16, over.scan_step)?;
        self.stronghold.surface_walks += 1;
        let goal = Goal::Plane {
            pos: to,
            range: over.leg_reach - 1.0,
        };
        let mut walk = Walk::far_to(to, goal, tick);
        walk.more.keep = Some(over.bridge_keep);
        walk.more.water = true;
        let ok = walk.route_now(w, tick);
        self.expanded += walk.expanded;
        if !ok || walk.bridges_ahead() > over.bridge_max {
            self.note(
                tick,
                format!(
                    "stronghold surface walk {} refused",
                    self.stronghold.surface_walks
                ),
                format!("toward {to:?}: {:?}; the stairs from here", walk.route),
            );
            self.stronghold.surface_walks = SURFACE_WALKS;
            return None;
        }
        self.walks += 1;
        self.note(
            tick,
            format!(
                "stronghold surface walk {} to {to:?}",
                self.stronghold.surface_walks
            ),
            format!(
                "{off:.0} off the room's floor at {target:?}, the stairs within {near:.0}; {}",
                self.stronghold_state(w)
            ),
        );
        Some(Task::Explore(walk))
    }

    /// Stone pickaxes made from the stairs' cobblestone, the pack's sticks and its table, where
    /// the bot stands, between the overland's and the stronghold's tasks: `spare_pickaxes` held
    /// with `spare_uses` or more each (overworld-leg wall 2's row, which `spares_wanted` closes
    /// once a portal is known). Race 45689919380 lane 0 came down the stairs to 13 uses on its one
    /// stone pickaxe with 67 cobblestone in the pack. The table is placed beside the feet and dug
    /// again once the round is done. `None` with nothing to do or nothing to make it from.
    pub fn stronghold_pickaxes(&mut self, w: &World, tick: u64) -> Option<Task> {
        let table = self.table.clone()?;
        let rules = &table.survival;
        let shrules = self.stronghold_rules();
        if rules.spare_pickaxes <= 0 || !in_overworld(w) {
            return None;
        }
        let fresh = crate::fresh_pickaxes(w, rules.spare_uses);
        let table_cell = self.at_hand(w, BlockKind::CraftingTable, tick);
        if fresh >= rules.spare_pickaxes {
            if !self.stronghold.picking {
                return None;
            }
            self.stronghold.picking = false;
            self.stronghold.pick_tasks = 0;
            self.note(
                tick,
                "stronghold pickaxes held".to_owned(),
                format!(
                    "{fresh} stone pickaxes with {} uses or more",
                    rules.spare_uses
                ),
            );
            return self.carry_table(w, tick);
        }
        if tick < self.stronghold.picks_retry_at {
            return None;
        }
        // A craft into a full pack fails with its stack left on the cursor (race 45695074789
        // lane 1: eight of them): none begun until the junk drop has made room.
        if (9i16..=44).all(|s| w.inventory.slots.contains_key(&s)) {
            return None;
        }
        let end = |p: &mut Self, why: String| {
            p.stronghold.picking = false;
            p.stronghold.pick_tasks = 0;
            p.stronghold.picks_retry_at = tick + crate::SPARES_RETRY_TICKS;
            p.note(tick, "stronghold pickaxes not made".to_owned(), why);
        };
        if !crate::pickaxe_makeable(w, table_cell.is_some()) {
            if self.stronghold.picking {
                end(self, format!("{fresh} fresh held; no makings left"));
            }
            return None;
        }
        if self.stronghold.pick_tasks >= shrules.pick_tasks {
            end(
                self,
                format!("{} tasks begun this round", self.stronghold.pick_tasks),
            );
            return self.carry_table(w, tick);
        }
        if !self.stronghold.picking {
            self.stronghold.picking = true;
            self.note(
                tick,
                "stronghold pickaxes".to_owned(),
                format!(
                    "{fresh} stone pickaxes with {} uses or more, under {}: made here; {}",
                    rules.spare_uses,
                    rules.spare_pickaxes,
                    self.stronghold_state(w)
                ),
            );
        }
        // One more wanted: the row's one pickaxe counted from none held.
        let mut counts = crate::held(w);
        counts.insert(data::ItemKind::StonePickaxe, 0);
        let near_table = table_cell.is_some();
        let near = move |b: BlockKind| b == BlockKind::CraftingTable && near_table;
        let Some(goal) = table.until("stone-pickaxe") else {
            end(self, "no stone-pickaxe row".to_owned());
            return None;
        };
        let wear = crate::make::Wear::default();
        let traced = crate::make::make_traced(&table, &counts, &near, false, &wear, goal);
        let task = match self.traced_want(crate::keep::Sub::Stronghold, &goal.id, tick, traced) {
            crate::make::Choice::Act(row) => match row.act {
                Some(crate::make::Act::Craft(r)) if !crate::make::fits_grid(r) => {
                    table_cell.map(|t| Task::Craft(crate::craft::Craft::at_table(r, t, tick)))
                }
                Some(crate::make::Act::Craft(r)) => {
                    Some(Task::Craft(crate::craft::Craft::new(r, tick)))
                }
                Some(crate::make::Act::Place(b)) => {
                    crate::place::Place::new(b, tick).map(Task::Place)
                }
                Some(_) | None => None,
            },
            crate::make::Choice::Done | crate::make::Choice::Stuck => None,
        };
        match task {
            Some(t) => {
                self.stronghold.pick_tasks += 1;
                self.note(
                    tick,
                    format!("stronghold pickaxes step {}", self.stronghold.pick_tasks),
                    match &t {
                        Task::Place(_) => "the table placed beside the feet".to_owned(),
                        _ => format!("a craft toward a stone pickaxe ({fresh} fresh held)"),
                    },
                );
                Some(t)
            }
            None => {
                end(
                    self,
                    format!("{fresh} fresh held; the row's next step is no craft here"),
                );
                self.carry_table(w, tick)
            }
        }
    }

    /// One step nearer a brick the tunnel ended short of (its reach is 5 to the cell, a dig's 4
    /// from the eye): the head's cell then the feet's on the axis toward it dug, then a walk into
    /// them. `None` at a liquid or a block a silverfish hides in (never opened), at a brick
    /// straight overhead, and after `wall_stalls` steps no nearer the brick.
    pub fn wall_step(&mut self, w: &World, feet: Cell, brick: Cell, tick: u64) -> Option<Task> {
        // Straight overhead there is no axis to take: a step off it is walked back by the next
        // (docs/problems/end-kit-down.md wall 3: race 46943280938, 6,000 walks). The caller's
        // stairs up take the height.
        if (brick.0, brick.2) == (feet.0, feet.2) && brick.1 > feet.1 + 1 {
            self.note(
                tick,
                "stronghold wall step: brick overhead".to_owned(),
                format!("stone bricks at {brick:?} straight over {feet:?}: no axis to take"),
            );
            return None;
        }
        let stalls = self.stronghold_rules().wall_stalls;
        let d = path::octile(feet, brick);
        let no_nearer = match self.stronghold.wall_near {
            Some((b, best, n)) if b == brick && d >= best => {
                self.stronghold.wall_near = Some((b, best, n.saturating_add(1)));
                n + 1
            }
            Some(_) | None => {
                self.stronghold.wall_near = Some((brick, d, 0));
                0
            }
        };
        if no_nearer > stalls {
            if no_nearer == stalls + 1 {
                self.note(
                    tick,
                    "stronghold wall step stalled".to_owned(),
                    format!("{no_nearer} steps no nearer stone bricks at {brick:?} from {feet:?}"),
                );
            }
            return None;
        }
        // Bricks under the feet (race 45689919380 lane 1: 5 under, at (1660, 22, -18), in the
        // tunnel's reach and out of a dig's): the block under the feet dug while the one under it
        // holds, a drop of one each time.
        let flat = (brick.0 - feet.0).abs().max((brick.2 - feet.2).abs());
        if brick.1 < feet.1 - 1 && flat <= 1 {
            let under = (feet.0, feet.1 - 1, feet.2);
            let below = (feet.0, feet.1 - 2, feet.2);
            let firm = |p: &Self, c: Cell| {
                let k = kind(w, c);
                k.is_some()
                    && !open(k)
                    && !lava(k)
                    && k != Some(BlockKind::Water)
                    && !stairs::infested(k)
                    && !p.refused_now(c, tick)
            };
            if !firm(self, under) || !(firm(self, below) || below == brick) {
                return None;
            }
            self.note(
                tick,
                format!("stronghold wall step down: dig {under:?}"),
                format!("stone bricks at {brick:?} under the feet {feet:?}, out of a dig's reach"),
            );
            return Some(Task::Dig(crate::dig::Dig::new(w, under, tick)));
        }
        let (dx, dz) = axis_toward(feet, brick);
        let next = (feet.0 + dx, feet.1, feet.2 + dz);
        for c in [(next.0, next.1 + 1, next.2), next] {
            let k = kind(w, c);
            if open(k) {
                continue;
            }
            if stairs::infested(k)
                || lava(k)
                || k == Some(BlockKind::Water)
                || k.is_none()
                || self.refused_now(c, tick)
            {
                return None;
            }
            self.note(
                tick,
                format!("stronghold wall step: dig {c:?}"),
                format!("toward stone bricks at {brick:?} out of a dig's reach from {feet:?}"),
            );
            return Some(Task::Dig(crate::dig::Dig::new(w, c, tick)));
        }
        let mut walk = Walk::new(next, Goal::Block { pos: next }, Arrive::Goal, tick);
        if walk.route_now(w, tick) && walk.route == Some(path::Status::Found) {
            self.walks += 1;
            self.note(
                tick,
                format!("stronghold wall step: walk to {next:?}"),
                format!("toward stone bricks at {brick:?}"),
            );
            return Some(Task::Explore(walk));
        }
        None
    }
}

/// Pickaxe uses a block of the search's stairs down costs: race 47762261621 lane 2's first leg
/// cut 6 stairs (6 down) for 10 uses (17 to 7), 1.7 a block, rounded up.
pub const SEARCH_USES_A_BLOCK: i32 = 2;

/// Pickaxe uses the search wants held before its stairs from `surface_y` down to `search_y`: the
/// stairs at `SEARCH_USES_A_BLOCK` and, for the spiral's tunnels and the way into the bricks
/// after them, the trip's own floor (`home::WOOD_SHORT_USES`).
pub fn search_uses(surface_y: i32, search_y: i32) -> i32 {
    (surface_y - search_y).max(0) * SEARCH_USES_A_BLOCK + crate::home::WOOD_SHORT_USES
}

/// A junk kind that came back is held back this long (the coordinator's rule, 2026-11-25): the
/// spares' retry, two game minutes.
pub const JUNK_BACK_TICKS: u64 = 2400;
/// A held-back block is placed for room only from a stack this small (eight tasks at most to free
/// a slot); a bigger one is released and dropped whole.
pub const JUNK_PLACE_MAX: i32 = 8;

/// The block an item places, if any (cobblestone, netherrack; never leather).
pub fn block_of(k: data::ItemKind) -> Option<BlockKind> {
    k.name().and_then(BlockKind::from_name)
}

/// The junk that may be dropped now: a kind held back (it came back within `REPICKUP_TICKS` of
/// its drop) is not, except a kind with no block form while a walk is the task (the bot walks off
/// before the pick-up delay ends). Pure.
pub fn junk_now(
    junk: &[(data::ItemKind, i32)],
    held: &[(data::ItemKind, u64)],
    tick: u64,
    walking: bool,
) -> Vec<(data::ItemKind, i32)> {
    junk.iter()
        .copied()
        .filter(|(k, _)| {
            let back = held.iter().any(|(h, until)| h == k && *until > tick);
            !back || (walking && block_of(*k).is_none())
        })
        .collect()
}

impl Plan {
    /// The junk drop's churn (race 45703184922 lane 0: 167 leather drops, one every 40 ticks to a
    /// bot standing still, overworld-leg wall 12's measure): a kind back by `REPICKUP_JUMP` or
    /// more within `REPICKUP_TICKS` of its drop is held back for `JUNK_BACK_TICKS`, noted.
    pub(crate) fn junk_watch(&mut self, w: &World, tick: u64) {
        let drops = std::mem::take(&mut self.stronghold.junk_drops);
        for (k, at, after) in drops {
            if tick.saturating_sub(at) > crate::REPICKUP_TICKS {
                continue;
            }
            let now = crate::craft::count(w, k);
            if now >= after + crate::REPICKUP_JUMP {
                self.stronghold.junk_held.retain(|(h, _)| *h != k);
                self.stronghold.junk_held.push((k, tick + JUNK_BACK_TICKS));
                self.note(
                    tick,
                    format!("junk held back: {k:?}"),
                    format!(
                        "{now} held, {after} after its drop {} ticks before: not dropped for \
                         {JUNK_BACK_TICKS} ticks",
                        tick.saturating_sub(at)
                    ),
                );
            } else {
                self.stronghold.junk_drops.push((k, at, after));
            }
        }
        self.stronghold.junk_held.retain(|(_, until)| *until > tick);
        let held = &self.stronghold.junk_held;
        self.stronghold
            .junk_base_skips
            .retain(|k| held.iter().any(|(h, _)| h == k));
    }

    /// The kinds held back from every drop now.
    pub(crate) fn junk_back(&self, tick: u64) -> Vec<data::ItemKind> {
        self.stronghold
            .junk_held
            .iter()
            .filter(|(_, until)| *until > tick)
            .map(|(k, _)| *k)
            .collect()
    }

    /// The base's drop would have thrown out `k`, held back: noted once a hold.
    pub(crate) fn junk_base_skip(&mut self, k: data::ItemKind, tick: u64) {
        if self.stronghold.junk_base_skips.contains(&k) {
            return;
        }
        self.stronghold.junk_base_skips.push(k);
        self.note(
            tick,
            format!("base: drop passes over held-back {k:?}"),
            "it came back right after a drop: the base drops another kind or none".to_owned(),
        );
    }

    /// A junk stack dropped: its kind and the count left, for `junk_watch`.
    /// A kind dropped again within `REPICKUP_TICKS` of its last drop came back (or was found
    /// again) in between: held back like a counted re-pickup. Race 47752643988 lane 0 dropped
    /// granite 1,209 times from two drops, every 20 ticks, and the count check (made between two
    /// drops that each reset the kind's record) never held it back.
    pub(crate) fn junk_dropped(&mut self, k: data::ItemKind, left: i32, tick: u64) {
        let again = self
            .stronghold
            .junk_drops
            .iter()
            .find(|(d, at, _)| *d == k && tick.saturating_sub(*at) <= crate::REPICKUP_TICKS)
            .map(|(_, at, _)| tick.saturating_sub(*at));
        if let Some(since) = again
            && !self.stronghold.junk_held.iter().any(|(h, _)| *h == k)
        {
            self.stronghold.junk_held.push((k, tick + JUNK_BACK_TICKS));
            self.note(
                tick,
                format!("junk held back: {k:?}"),
                format!(
                    "dropped again {since} ticks after its last drop: not dropped for \
                     {JUNK_BACK_TICKS} ticks"
                ),
            );
        }
        self.stronghold.junk_drops.retain(|(d, _, _)| *d != k);
        self.stronghold.junk_drops.push((k, tick, left));
    }

    /// No main slot free and only held-back junk to make room with: a held-back block put down
    /// beside the feet (backfill) when its smallest stack is `JUNK_PLACE_MAX` or under, so a few
    /// placings free a slot. A bigger stack is released from the hold instead, and the drop takes
    /// the whole stack: race 45719263137 lane 0 placed cobblestone 270 times, one a task against
    /// stacks of 64, a cell from the room, to the cap. `None` with a slot free or no such block.
    pub(crate) fn junk_place(&mut self, w: &World, tick: u64) -> Option<Task> {
        if (9i16..=44).any(|s| !w.inventory.slots.contains_key(&s)) {
            return None;
        }
        let smallest = |k: data::ItemKind| {
            w.inventory
                .slots
                .iter()
                .filter(|(s, (j, _))| (9..=44).contains(*s) && *j == k)
                .map(|(_, (_, n))| *n)
                .min()
                .unwrap_or(0)
        };
        let (k, b) = self
            .stronghold
            .junk_held
            .iter()
            .filter(|(_, until)| *until > tick)
            .find_map(|(k, _)| {
                if crate::craft::count(w, *k) > 0 {
                    block_of(*k).map(|b| (*k, b))
                } else {
                    None
                }
            })?;
        // A small stack placed and dug back again by the way on (race 45732530352 lane 1: 6,000
        // ticks 4 off its standing cell): `JUNK_PLACE_MAX` placings in a hold, then released too.
        if smallest(k) > JUNK_PLACE_MAX || self.stronghold.junk_places >= JUNK_PLACE_MAX as u32 {
            self.stronghold.junk_held.retain(|(h, _)| *h != k);
            self.note(
                tick,
                format!("junk released: {k:?}"),
                format!(
                    "no main slot free, its smallest stack {} and {} placed in this hold: \
                     dropped whole",
                    smallest(k),
                    self.stronghold.junk_places
                ),
            );
            self.stronghold.junk_places = 0;
            return None;
        }
        self.stronghold.junk_places += 1;
        let p = crate::place::Place::new(b, tick)?;
        self.note(
            tick,
            format!("junk placed: {k:?}"),
            "no main slot free and the kind held back: put down, not dropped".to_owned(),
        );
        Some(Task::Place(p))
    }
}

/// Air of any kind: nothing to dig.
fn open(k: Option<BlockKind>) -> bool {
    matches!(
        k,
        Some(BlockKind::Air | BlockKind::CaveAir | BlockKind::VoidAir)
    )
}

/// A block within a dig's reach of the eye.
fn within_reach(w: &World, (x, y, z): Cell) -> bool {
    let eye = [body_x(w), body_y(w) + physics::EYE_HEIGHT, body_z(w)];
    let c = [f64::from(x) + 0.5, f64::from(y) + 0.5, f64::from(z) + 0.5];
    let d = (0..3).map(|i| (eye[i] - c[i]).powi(2)).sum::<f64>().sqrt();
    d <= crate::walk::REACH
}

fn body_x(w: &World) -> f64 {
    w.body.map_or(0.0, |b| b.pos[0])
}
fn body_y(w: &World) -> f64 {
    w.body.map_or(0.0, |b| b.pos[1])
}
fn body_z(w: &World) -> f64 {
    w.body.map_or(0.0, |b| b.pos[2])
}

/// Never dug: an infested block (`stairs::infested`), for the tests and the ledger.
pub fn never_dug(w: &World, c: Cell) -> bool {
    stairs::infested(kind(w, c))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ring(c: [i32; 3]) -> Vec<[i32; 3]> {
        let mut v = Vec::new();
        for k in -1..=1 {
            v.push([c[0] + k, c[1], c[2] - 2]);
            v.push([c[0] + k, c[1], c[2] + 2]);
            v.push([c[0] - 2, c[1], c[2] + k]);
            v.push([c[0] + 2, c[1], c[2] + k]);
        }
        v
    }

    /// From anywhere within the overland's arrival of the fix, stairs legs of `STAIR_LEG` on
    /// `column_dir`'s headings stand in the start stairs' 5 by 5 column, or in the cells beside
    /// its wall (a cut there lays a brick open), at least once in every 11 heights once they have
    /// reached it: the well is 11 tall, so no well is passed unseen. Legs of 6 from 3 off on both
    /// axes go round the well's wall and never in, which is why beside counts.
    #[test]
    fn the_legs_cross_the_start_stairs_column_all_the_way_down() {
        let col = stair_column([1648, -16], 4);
        assert_eq!(col, (1652, -12));
        let mut starts = vec![(0, 0), (-14, 9), (21, -3), (5, 17), (-2, -24), (13, 13)];
        for a in -24..=24 {
            for b in -24..=24 {
                starts.push((a, b));
            }
        }
        for (sx, sz) in starts {
            let mut feet: Cell = (col.0 + sx, 120, col.1 + sz);
            let mut last = None;
            let mut inside: Vec<i32> = Vec::new();
            while feet.1 > 0 {
                let dir = column_dir(feet, col, last, 1);
                last = Some(dir);
                for _ in 0..STAIR_LEG {
                    feet = (feet.0 + dir.0, feet.1 - 1, feet.2 + dir.1);
                    if (feet.0 - col.0).abs() <= COLUMN_HALF + 1
                        && (feet.2 - col.1).abs() <= COLUMN_HALF + 1
                    {
                        inside.push(feet.1);
                    }
                }
            }
            let first = inside.first().copied().unwrap_or(-1);
            assert!(
                first >= 120 - 48,
                "from ({sx}, {sz}): first inside at y {first}"
            );
            for pair in inside.windows(2) {
                assert!(
                    pair[0] - pair[1] <= 10,
                    "from ({sx}, {sz}): no step in the column from y {} to {}",
                    pair[0],
                    pair[1]
                );
            }
        }
    }

    /// The way down is marked every 5 blocks from its top, never at a jump (a respawn).
    #[test]
    fn the_way_down_is_marked_every_five_blocks_and_never_at_a_jump() {
        let mut way = Vec::new();
        assert!(way_mark(&mut way, (0, 64, 0)));
        assert!(!way_mark(&mut way, (2, 62, 0)));
        assert!(way_mark(&mut way, (4, 60, 0)));
        // A respawn 200 off joins nothing.
        assert!(!way_mark(&mut way, (200, 70, 0)));
        assert!(way_mark(&mut way, (4, 55, 0)));
        assert_eq!(way, vec![(0, 64, 0), (4, 60, 0), (4, 55, 0)]);
    }

    /// A leg that went nowhere turns a quarter each time it begins again from the same cell.
    #[test]
    fn a_leg_that_went_nowhere_turns() {
        let col = (4, 4);
        assert_eq!(column_dir((10, 40, 4), col, None, 1), (-1, 0));
        assert_eq!(column_dir((10, 40, 4), col, None, 2), quarter((-1, 0)));
        assert_eq!(column_dir((4, 40, 4), col, Some((0, -1)), 1), (0, -1));
        assert_eq!(column_dir((4, 40, 4), col, None, 1), (1, 0));
    }

    #[test]
    fn the_whole_ring_gives_its_centre() {
        let c = [100, 30, -40];
        assert_eq!(ring_centre(&ring(c)), Some(c));
        let r = room_of(&ring(c), 2).unwrap();
        assert_eq!(r.floor_y, 28);
        assert_eq!(r.frames.len(), 12);
    }

    #[test]
    fn two_sides_seen_give_the_centre() {
        let c = [7, 20, 9];
        let some: Vec<[i32; 3]> = ring(c)
            .into_iter()
            .filter(|f| f[2] == c[2] - 2 || f[0] == c[0] + 2)
            .collect();
        assert_eq!(ring_centre(&some), Some(c));
    }

    #[test]
    fn a_side_and_one_more_frame_fit_one_centre() {
        // The north side whole and one frame of the east side fit one centre.
        let c = [0, 10, 0];
        let some = vec![[-1, 10, -2], [0, 10, -2], [1, 10, -2], [2, 10, 0]];
        assert_eq!(ring_centre(&some), Some(c));
    }

    #[test]
    fn the_descent_heads_out_of_the_footprint_when_near() {
        // Far out: toward the target.
        assert_eq!(
            descent_dir((100, 70, 0), (5, 28, 0), (0, 30, 0), 10),
            (-1, 0)
        );
        // Over the room: away from the centre.
        assert_eq!(descent_dir((20, 70, 3), (5, 28, 0), (0, 30, 0), 10), (1, 0));
        assert_eq!(
            descent_dir((2, 70, -9), (5, 28, 0), (0, 30, 0), 10),
            (0, -1)
        );
    }

    #[test]
    fn the_spiral_widens() {
        let c = (0, 30, 0);
        assert_eq!(spiral_point(c, 0, 16, 8), (16, 30, 0));
        assert_eq!(spiral_point(c, 1, 16, 8), (16, 30, 16));
        assert_eq!(spiral_point(c, 2, 16, 8), (-8, 30, 16));
        assert_eq!(spiral_point(c, 3, 16, 8), (-8, 30, -8));
    }

    #[test]
    fn infested_kinds_are_never_dug() {
        assert!(stairs::infested(Some(BlockKind::InfestedStoneBricks)));
        assert!(stairs::infested(Some(BlockKind::InfestedDeepslate)));
        assert!(!stairs::infested(Some(BlockKind::StoneBricks)));
        assert!(!stairs::infested(None));
    }
}
