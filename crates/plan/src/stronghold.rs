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
    /// The lowest safe level the search's stairs go to with no stone brick seen (a bound, not
    /// the stronghold's depth: that is read from the bricks the stairs expose); `search_y` or
    /// over is off.
    pub search_floor: i32,
    /// Walks along the stronghold's open corridors before the tunnels, at most; 0 is off.
    pub corridor_walks: u32,
    /// Tunnels to a standing cell on masonry that no walk reaches, at most; 0 is off.
    pub corridor_tunnels: u32,
    /// doors: inside the stronghold a door seen is dug before the next corridor walk
    /// (`door_first`). Off: doors stay shut and no route passes one.
    pub doors: bool,
    /// How far a log may be for the search's pickaxes on the surface (`wood_reach`); 24 is
    /// the trip home's `WOOD_REACH`, as before.
    pub tools_wood_reach: i32,
    /// tools-tries: logs the search's pickaxes-first step asks for in one choice before its
    /// first stairs leg (`tools_again`). 1: one, as before.
    pub tools_tries: u32,
    /// tools-tries: pickaxe uses a block of the stairs down is counted at (`search_uses_at`).
    pub tools_uses_a_block: i32,
    pub spiral_first: i32,
    pub spiral_step: i32,
    pub spiral_legs: u32,
    /// After the spiral's first ring at a level picked from bricks, the search steps this far
    /// down (never under `search_floor`) and makes the ring again (`level_down`). 0: off.
    pub search_down: i32,
    /// Search stairs stalled at one cell past twice `descent_stalls` (the tunnel's own way
    /// down went nowhere too) take a level tunnel this far to a side and begin again
    /// (`sidestep_due`), `SIDESTEPS` a run at most. 0: off.
    pub search_sidestep: i32,
    pub nook_max: u32,
    pub descent_stalls: u32,
    pub wall_breaks: u32,
    /// The wall breaks wait for their drops (as every dig does); false leaves the bricks lying.
    pub wall_collect: bool,
    /// A brick under the feet's level is a wall to tunnel to and break (as before); false passes
    /// floors over (`wall_brick`).
    pub wall_floors: bool,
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
            search_y: 30,
            search_floor: 30,
            corridor_walks: 0,
            corridor_tunnels: 0,
            doors: false,
            tools_wood_reach: 24,
            tools_tries: 1,
            tools_uses_a_block: SEARCH_USES_A_BLOCK,
            spiral_first: 16,
            spiral_step: 8,
            spiral_legs: 12,
            search_down: 0,
            search_sidestep: 0,
            nook_max: 24,
            descent_stalls: 4,
            wall_breaks: 4,
            wall_collect: true,
            wall_floors: true,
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
    /// The feet cell the spiral leg's tunnel was last asked from, and asks from it in a row.
    pub spiral_from: Option<(Cell, u32)>,
    /// Spiral legs left for the next after `LEG_ASKS` asks from one cell.
    pub legs_left: u32,
    /// The search reached its depth once (the stairs down are never begun again after it).
    pub descended: bool,
    /// The height the descent ended at (the spiral's level); `None` is `search_y`.
    pub search_at: Option<i32>,
    /// The feet's height where the search's stairs began, and whether they ended at the bound
    /// with no brick seen (the spiral then steps up a level a round).
    pub search_from: Option<i32>,
    pub search_bottom: bool,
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
    /// tools-tries: the search's "pickaxes short" note written (once).
    #[serde(default)]
    pub tools_short_noted: bool,
    /// Held-back kinds the base's drop has passed over and noted, once a hold.
    pub junk_base_skips: Vec<data::ItemKind>,
    /// Held-back blocks placed since the last release (`JUNK_PLACE_MAX` at most).
    pub junk_places: u32,
    /// Stone bricks broken in reach of the tunnel's end.
    pub wall_breaks: u32,
    /// The tick floors were last noted as passed over (`wall_brick`), and how often.
    #[serde(default)]
    pub floors_passed: (u64, u32),
    /// Bricks left with the breaks spent (`wall_left`).
    pub walls_left: u32,
    /// The bricks left (`wall_left`), kept for the run: at most `LEFT_KEPT`, the oldest out.
    pub left_at: Vec<Cell>,
    /// Times the search's stairs stalled at one cell and the tunnel took the way down.
    pub stairs_stalls: u32,
    /// The sidestep in hand (its target and the cell it left), and sidesteps begun in the run.
    pub sidestep_to: Option<(Cell, Cell)>,
    pub sidesteps: u32,
    /// The corridor walk: walks begun, and the cells stood at or aimed for (never aimed for
    /// again within `CORRIDOR_MARK`).
    pub corridor_walks: u32,
    pub corridor_marks: Vec<Cell>,
    /// The corridor tunnel: tunnels begun, and the standing cell in hand with its first tick.
    pub corridor_tunnels: u32,
    pub corridor_goal: Option<(Cell, u64)>,
    /// doors: doors the search dug or walked to dig.
    #[serde(default)]
    pub doors_dug: u32,
    #[serde(default)]
    pub door_walks: u32,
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

/// A spiral leg's tunnel may rise this far over the spiral's level (a portal room's cap is its
/// floor + 6, `tunnel_toward_capped`), and a leg is reached no farther than this from it in height.
pub const SPIRAL_OVER: i32 = 6;

/// How far off a log is walked to for wood by hand: the trip home's reach, or the search's own
/// (`tools_wood_reach`) while the search wants pickaxes (`want` over 0). Races 50611492555 lane
/// 1 (mountain-portal) and 50609765561 lane 0 (jungle) began the stairs at the fix with 168 and
/// 175 wooden uses of 270 wanted, no log within 24, no table and under 4 planks; the pickaxes
/// wore out at y 35 and 41 and neither bot saw the search's level.
#[must_use]
pub fn wood_reach(want: i32, trip: i32, search: i32) -> i32 {
    if want > 0 { trip.max(search) } else { trip }
}

/// Whether the search makes pickaxes on the surface before its stairs: under the open sky, and
/// before the first leg; with `on` (the corridor walk on) also after it once no pickaxe use is
/// left. Race 50609765561 lane 0 (jungle): the pickaxes wore out at y 41 with no table and no
/// planks, the bot climbed out for wood to (96, 83, -1623) with 0 uses, and the search asked for
/// stairs down 455 times there (legs begun, so no pickaxes), each held back, to the cap.
#[must_use]
pub fn tools_step(legs: u32, uses: i32, open_sky: bool, on: bool) -> bool {
    open_sky && (legs == 0 || (on && uses <= 0))
}

/// Ticks between notes of floor bricks passed over.
pub const FLOOR_NOTE_TICKS: u64 = 600;

/// Whether a brick seen is a wall for the search to tunnel to and break: any brick (as before),
/// or, with `floors` false, only one at the feet's level or over it. Races 50764449059 lane 1
/// and 50772920874 lane 0 (jungle), the same cell both times: every corridor cell walked, the
/// nearest brick left was the floor at (52, -47, -1629) under feet at y -46; broken ("1 of 24"),
/// it opened a zombie dungeon under the corridor and the bot was dead 1,100 and 500 ticks on.
#[must_use]
pub fn wall_brick(feet_y: i32, brick_y: i32, floors: bool) -> bool {
    floors || brick_y >= feet_y
}

/// tools-tries: whether the pickaxes-first step asks again in the same choice: nothing got, tries
/// left, and the uses still short. Each ask that finds no walk refuses its log, so the next takes
/// the next nearest. Race 50792971160 lane 0 (jungle): at the fix with 281 uses of 316 wanted the
/// step got nothing and wrote nothing (the nearest log on the plane was up a tree, (90, 103,
/// -1624) from feet at y 88), the first leg began, and the search went back up for wood three
/// times from y 34, 58 and 79: 19,000 ticks, two stone pickaxes made at 92,340, y 20 at the cap.
#[must_use]
pub fn tools_again(got: bool, tried: u32, tries: u32, uses: i32, want: i32) -> bool {
    !got && tried < tries && uses < want
}

/// Whether a brick the tunnel ends at is left (refused) instead of aimed at again: the wall
/// breaks are spent and the corridor walk is on (`on`). Race 50601961264 lane 0 (jungle): with
/// 4 of 4 broken the search tunnelled 3 steps to a brick at (89, -41, -1629), found it in reach
/// and unbreakable, tunnelled 3 steps back toward the spiral's leg, and so on: 1,081 tunnel
/// routes in 12,500 ticks, to the cap.
#[must_use]
pub fn wall_left(broken: u32, breaks: u32, on: bool) -> bool {
    on && broken >= breaks
}

/// Whether the search's stairs down are stalled where the feet are: more legs asked for from
/// one cell than `stalls` (`descent_stalls`, a full round of headings) with the corridor walk on
/// (`on`). The tunnel then routes its own way down. Race 50641114749 lane 2 (jungle) arrived at
/// the fix on a hilltop at (101, 87, -1620) and asked for 698 stairs legs from that cell, each
/// "StepFailed ... onto (101, 86, -1619) failed NoPath (its floor Some(Air))", for 23,000 ticks.
#[must_use]
pub fn stairs_stalled(again: u32, stalls: u32, on: bool) -> bool {
    on && again > stalls
}

/// Sidesteps of the search's stairs a run at most: one to each side.
pub const SIDESTEPS: u32 = 4;

/// Is a sidestep due: asked for (`step` over 0), under `SIDESTEPS` done, and more looks from
/// the one cell than twice `stalls`: the stairs' round of headings and as many looks again of
/// the tunnel's own way down moved the feet nowhere. Race 50679958333 lane 1 (mountain-portal)
/// stood at (-511, 14, -2404) one block over a dripstone cavern open to under y 10 (probe
/// 50692135029), 25 looks, and was taken 76 blocks back up by the plain log walk.
#[must_use]
pub fn sidestep_due(again: u32, stalls: u32, step: i32, done: u32) -> bool {
    step > 0 && done < SIDESTEPS && again > stalls.saturating_mul(2)
}

/// The side a sidestep goes to: away from the search's centre on the longer axis first (the
/// stairs head for the centre, so the cavern is that way), then a quarter turn each time.
#[must_use]
pub fn sidestep_dir(feet: Cell, centre: Cell, done: u32) -> (i32, i32) {
    let (dx, dz) = (feet.0 - centre.0, feet.2 - centre.2);
    let first = if dx.abs() >= dz.abs() {
        (if dx >= 0 { 1 } else { -1 }, 0)
    } else {
        (0, if dz >= 0 { 1 } else { -1 })
    };
    (0..done % 4).fold(first, |(x, z), _| (-z, x))
}

/// Bricks left that are kept (never aimed at again), the oldest forgotten first.
pub const LEFT_KEPT: usize = 64;

/// A brick left is kept in `left`: once each, at most `LEFT_KEPT`, the oldest out. Race
/// 50623928562 lane 1 (mountain-portal) left about 12 bricks 35 times each, 423 notes: the
/// refusal that left a brick ran out and the search aimed at it again.
pub fn keep_left(left: &mut Vec<Cell>, b: Cell) {
    if left.contains(&b) {
        return;
    }
    if left.len() >= LEFT_KEPT {
        left.remove(0);
    }
    left.push(b);
}

/// Asks for one spiral leg's tunnel from the same feet cell before the leg is left.
pub const LEG_ASKS: u32 = 6;

/// Whether a spiral leg is left for the next: its tunnel was asked for more than `LEG_ASKS`
/// times in a row from one cell and the corridor walk is on (`on`). Race 50623928562 lane 1
/// (mountain-portal): at (-485, -16, -2402) the leg toward (-480, -16, -2400) was asked for 420
/// times, each "stairs failed: Boxed after 0 stairs" under a falling block, to the cap.
#[must_use]
pub fn leg_left(asks: u32, on: bool) -> bool {
    on && asks > LEG_ASKS
}

/// Whether a spiral leg toward `t` is reached at `feet`: within 4 on the plane; with `level`
/// (the level read from sight) also within `SPIRAL_OVER` of its height. Race 50584521107 lane 3
/// (mountain-portal): the level was y -39, the first leg's tunnel climbed to the surface and
/// legs 2 to 8 were "reached" at y 62 to 72, 100 over the level, with nothing seen.
#[must_use]
pub fn leg_reached(feet: Cell, t: Cell, level: bool) -> bool {
    path::octile(feet, t) <= 4.0 && (!level || (feet.1 - t.1).abs() <= SPIRAL_OVER)
}

/// The search's stairs stay within this of the fix on the plane (`stairs_dir`): the look for
/// bricks reaches `SEARCH_RADIUS` 24, so half of it keeps the fix's column in sight.
pub const STAIRS_HOLD: i32 = 12;

/// The heading of the search's stairs leg `legs`: a quarter turn a leg (a spiral staircase);
/// with `hold` (the level read from sight), straight back toward the fix once the feet are
/// more than `STAIRS_HOLD` off it on the plane. Race 50583617050 lane 0 went down 27 legs from
/// y 87, ended 43 off the fix and saw no brick; race 50570884587 lane 2 saw them near the fix.
/// `again` is how many times in a row the leg was asked for from this same cell (1 the first).
#[must_use]
pub fn stairs_dir(feet: Cell, centre: Cell, legs: u32, hold: bool, again: u32) -> (i32, i32) {
    let mut dir = axis_toward(feet, centre);
    let off = (feet.0 - centre.0).abs().max((feet.2 - centre.2).abs());
    if hold && off > STAIRS_HOLD {
        // Asked again from the same cell (the leg toward the fix cut nothing): a quarter turn
        // for each time. Race 50619402035 lane 0 (mountain-portal) stood at (-512, 9, -2412) in
        // a dripstone cave, 16 off the fix, and asked for the leg on (1, 0) 180 times to the cap.
        for _ in 0..(again.saturating_sub(1) % 4) {
            dir = quarter(dir);
        }
        return dir;
    }
    for _ in 0..(legs % 4) {
        dir = quarter(dir);
    }
    dir
}

/// The lowest the search's stairs go: `search_floor`, never over `search_y`.
#[must_use]
pub fn search_floor(rules: &StrongholdRules) -> i32 {
    rules.search_floor.min(rules.search_y)
}

/// A brick counts as the stronghold's once it lies this far under where the stairs began (a
/// ruined portal's stone bricks stand on the surface).
pub const SIGHT_UNDER: i32 = 8;

/// Why the search's descent ends at a level.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LevelWhy {
    /// The switch off: `search_y`, bricks or none, as before.
    Fixed,
    /// A stone brick seen exposed from the stairs.
    Bricks,
    /// The lowest safe level with no brick seen on the way down.
    Bottom,
}

/// The first stone brick the stairs exposed that is the stronghold's: `SIGHT_UNDER` or more
/// under `from` (the feet's height where the stairs began).
#[must_use]
pub fn brick_under(bricks: &[Cell], from: i32) -> Option<Cell> {
    bricks.iter().copied().find(|b| b.1 <= from - SIGHT_UNDER)
}

/// Whether the search's descent ends at `y`, and why. Off (`floor` at `search_y`): at
/// `search_y`. On: wherever a stronghold brick is seen (`brick_under`), at any depth; with
/// none, at the bound.
#[must_use]
pub fn descent_ends(y: i32, search_y: i32, floor: i32, brick: bool) -> Option<LevelWhy> {
    if floor >= search_y {
        return (y <= search_y + 1).then_some(LevelWhy::Fixed);
    }
    if brick {
        return Some(LevelWhy::Bricks);
    }
    (y <= floor + 1).then_some(LevelWhy::Bottom)
}

/// The spiral's next level up after a round with nothing seen: twice the search's sight in
/// height over `level` (a round sees `SEARCH_HEIGHT` up and down), while that stays
/// `SIGHT_UNDER` under where the stairs began.
#[must_use]
pub fn level_up(level: i32, from: i32) -> Option<i32> {
    let next = level + 2 * crate::SEARCH_HEIGHT;
    (next <= from - SIGHT_UNDER).then_some(next)
}

/// The spiral's first ring: its first four legs, the square `spiral_first` out round the fix.
pub const RING_LEGS: u32 = 4;

/// The spiral's next level down: after the first ring (`RING_LEGS` legs) at `level` with no
/// frame seen, `step` lower, never under `floor`; `None` with the step off (0), the ring not
/// done, or the level at the floor already. The first bricks the stairs expose are a
/// stronghold's top: race 50641114749 (jungle) lanes 0 and 1 picked y -28 and y -25, spent all
/// 12 legs there (29 and 31 walls left, 21 and 20 corridor walks with no way) and ended "search
/// over"; the one bot that found this portal room (race 50615546019 lane 2) had picked y -38.
#[must_use]
pub fn level_down(level: i32, floor: i32, step: i32, legs: u32) -> Option<i32> {
    (step > 0 && legs == RING_LEGS && level > floor).then(|| (level - step).max(floor))
}

/// Does a wall break leave its drop lying (the dig ends when the block is gone)? Pure.
pub fn wall_drop_left(collect: bool) -> bool {
    !collect
}

/// A corridor's floor: the stronghold's own masonry (a cave's stone floor is not one).
pub fn corridor_floor(k: Option<BlockKind>) -> bool {
    matches!(
        k,
        Some(
            BlockKind::StoneBricks
                | BlockKind::MossyStoneBricks
                | BlockKind::CrackedStoneBricks
                | BlockKind::ChiseledStoneBricks
                | BlockKind::InfestedStoneBricks
                | BlockKind::InfestedMossyStoneBricks
                | BlockKind::InfestedCrackedStoneBricks
                | BlockKind::InfestedChiseledStoneBricks
                | BlockKind::StoneBrickStairs
                | BlockKind::StoneBrickSlab
                | BlockKind::SmoothStoneSlab
                | BlockKind::CobblestoneStairs
        )
    )
}

/// The corridor walk looks this far on the plane and this far up or down for standing cells.
pub const CORRIDOR_RADIUS: i32 = 14;
pub const CORRIDOR_HEIGHT: i32 = 5;
/// A target is this far from the feet at least, and from every mark.
pub const CORRIDOR_MIN: f64 = 5.0;
pub const CORRIDOR_MARK: f64 = 5.0;
/// Targets routed to in one choice at most (a route is a search).
pub const CORRIDOR_TRIES: usize = 3;
/// A corridor tunnel's goal is held this long at most (a progress bound: race 50719279084 lane 1
/// spent its 24 wall breaks in 1,180 ticks; a tunnel of 5 to 14 blocks is cut in far less).
pub const CORRIDOR_TUNNEL_TICKS: u64 = 1200;

/// Is the corridor tunnel's goal still to be dug toward: the feet not yet within `CORRIDOR_MIN`
/// of it and its time not spent? Pure.
pub fn corridor_goal_kept(feet: Cell, goal: Cell, since: u64, tick: u64) -> bool {
    let (dx, dy, dz) = (
        f64::from(goal.0 - feet.0),
        f64::from(goal.1 - feet.1),
        f64::from(goal.2 - feet.2),
    );
    (dx * dx + dy * dy + dz * dz).sqrt() >= CORRIDOR_MIN
        && tick.saturating_sub(since) < CORRIDOR_TUNNEL_TICKS
}

/// May a corridor tunnel begin: the switch's budget (0 is off) not spent? Pure.
pub fn corridor_tunnel_on(budget: u32, begun: u32) -> bool {
    begun < budget
}
/// Marks kept (the oldest go first).
pub const CORRIDOR_MARKS_MAX: usize = 256;

/// doors: a door is gone for on the plane this far from the feet, and this far over or under.
pub const DOOR_REACH: i32 = 24;
pub const DOOR_RISE: i32 = 6;

/// doors: the door the search digs next: of the doors seen, the nearest the feet within
/// `DOOR_REACH` on the plane and `DOOR_RISE` in height (ties by cell). A route never passes a door
/// (path.rs counts one as neither floor nor clear), so a stronghold's doors closed every way
/// behind them. Race 50809419864 (jungle), three bots, 96 wall breaks and 84 to 100 corridor
/// walks each: no walk or tunnel was ever aimed north of z -1602. Probe 50827029418: from the
/// corridor at z -1614 an oak door at (99, -40, -1612) opens a hall, a second room and the portal
/// room behind them, the frame at (101, -38, -1581); the one bot that passed (race 50783191345)
/// had tunnelled into that hall.
#[must_use]
pub fn door_first(doors: &[Cell], feet: Cell) -> Option<Cell> {
    doors
        .iter()
        .copied()
        .filter(|d| {
            (d.0 - feet.0).abs().max((d.2 - feet.2).abs()) <= DOOR_REACH
                && (d.1 - feet.1).abs() <= DOOR_RISE
        })
        .min_by_key(|d| {
            (
                (d.0 - feet.0).pow(2) + (d.1 - feet.1).pow(2) + (d.2 - feet.2).pow(2),
                *d,
            )
        })
}

/// Standing cells on stronghold masonry near the feet: two open cells over a corridor floor.
pub fn corridor_cells(w: &World, feet: Cell) -> Vec<Cell> {
    let mut out = Vec::new();
    for dx in -CORRIDOR_RADIUS..=CORRIDOR_RADIUS {
        for dz in -CORRIDOR_RADIUS..=CORRIDOR_RADIUS {
            for dy in -CORRIDOR_HEIGHT..=CORRIDOR_HEIGHT {
                let c = (feet.0 + dx, feet.1 + dy, feet.2 + dz);
                if corridor_floor(kind(w, (c.0, c.1 - 1, c.2)))
                    && open(kind(w, c))
                    && open(kind(w, (c.0, c.1 + 1, c.2)))
                {
                    out.push(c);
                }
            }
        }
    }
    out
}

/// The corridor walk's targets from the standing cells: `CORRIDOR_MIN` or more from the feet,
/// `CORRIDOR_MARK` or more from every mark, nearest the feet first (the frontier of what was
/// walked; ties by cell).
pub fn corridor_targets(cells: &[Cell], feet: Cell, marks: &[Cell]) -> Vec<Cell> {
    let far = |a: Cell, b: Cell| {
        let (dx, dy, dz) = (
            f64::from(a.0 - b.0),
            f64::from(a.1 - b.1),
            f64::from(a.2 - b.2),
        );
        (dx * dx + dy * dy + dz * dz).sqrt()
    };
    let mut out: Vec<(f64, Cell)> = cells
        .iter()
        .filter(|c| far(**c, feet) >= CORRIDOR_MIN)
        .filter(|c| marks.iter().all(|m| far(**c, *m) >= CORRIDOR_MARK))
        .map(|c| (far(*c, feet), *c))
        .collect();
    out.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    out.into_iter().map(|(_, c)| c).collect()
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
        let due = self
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
        let uses = crate::endermen::pickaxe_uses_left(w);
        if !tools_step(
            self.stronghold.legs,
            uses,
            world::stage::open_sky(w),
            rules.corridor_walks > 0,
        ) {
            self.stronghold.tools_want = 0;
            return None;
        }
        let want = search_uses_at(feet.1, search_floor(rules), rules.tools_uses_a_block);
        self.stronghold.tools_want = want;
        let mut t = self.home_surface_tools(w, tick);
        let mut tried = 1;
        while tools_again(t.is_some(), tried, rules.tools_tries, uses, want) {
            t = self.home_surface_tools(w, tick);
            tried += 1;
        }
        // Short and nothing to do about it: said once, with what the step saw (it wrote nothing
        // on any of its ways out before).
        if t.is_none() && uses < want && !self.stronghold.tools_short_noted {
            self.stronghold.tools_short_noted = true;
            let log = w.body.and_then(|b| self.nearest_log(w, b.pos, 0.0, tick));
            self.note(
                tick,
                format!("stronghold search: pickaxes short ({uses} uses, {want} wanted)"),
                format!(
                    "nothing made on the surface in {tried} asks; the nearest log not refused {log:?}, reach {}; wood walks {} of {}; {}",
                    wood_reach(want, crate::home::WOOD_REACH, rules.tools_wood_reach),
                    self.ender.home.wood_walks,
                    crate::home::WOOD_WALKS,
                    self.stronghold_state(w)
                ),
            );
        }
        if t.is_some() && !self.stronghold.tools_noted {
            self.stronghold.tools_noted = true;
            self.note(
                tick,
                format!("stronghold search: pickaxes first ({uses} uses, {want} wanted)"),
                format!(
                    "the stairs down from y {} to {} on the surface by the fix; {}",
                    feet.1,
                    search_floor(rules),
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
        let Some(room) = self.stronghold_room(w, &rules, tick) else {
            return self.stronghold_search(w, &rules, feet, tick);
        };
        if inside(&room, feet, rules.room_reach) {
            return self.stronghold_inside(w, &room, &rules, feet, tick);
        }
        let centre = (room.centre[0], room.centre[1], room.centre[2]);
        let target = stand_target(w, &room, feet, rules.room_reach).unwrap_or_else(|| {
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

    /// In the room: the spawner broken, then the nook sealed, then the wait.
    fn stronghold_inside(
        &mut self,
        w: &World,
        room: &Room,
        rules: &StrongholdRules,
        feet: Cell,
        tick: u64,
    ) -> Option<Task> {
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
    /// Inside the stronghold the search walks its open corridors before it tunnels: to the
    /// nearest standing cell on masonry not yet stood at or aimed for, with a route (race
    /// 50570884587 lane 2 broke in at y -39 and stood idle at a corridor junction, its tunnel
    /// routes "0 steps", the 12 frames within 64 never seen). `corridor_walks` at most; the
    /// frames are looked for at every look as before.
    fn corridor_walk(
        &mut self,
        w: &World,
        rules: &StrongholdRules,
        feet: Cell,
        tick: u64,
    ) -> Option<Task> {
        if rules.corridor_walks == 0 {
            return None;
        }
        // A corridor tunnel in hand goes on to its standing cell, or is given up by its bound.
        if let Some((g, since)) = self.stronghold.corridor_goal {
            if corridor_goal_kept(feet, g, since, tick) {
                let why = format!("a standing cell on masonry at {g:?} with no walk to it");
                if let Some(t) = self.tunnel_toward(w, g, ("the corridor", &why), tick) {
                    return Some(t);
                }
            }
            self.stronghold.corridor_goal = None;
            self.note(
                tick,
                format!("stronghold corridor tunnel to {g:?} over"),
                format!(
                    "feet {feet:?}, {} ticks after it began; the corridor walk from here",
                    tick.saturating_sub(since)
                ),
            );
        }
        let cells = corridor_cells(w, feet);
        if cells.is_empty() {
            return None;
        }
        // doors: a door seen is a way on the walks cannot take: dug first, walks spent or not.
        if rules.doors
            && let Some(t) = self.corridor_door(w, feet, tick)
        {
            return Some(t);
        }
        if self.stronghold.corridor_walks >= rules.corridor_walks {
            return None;
        }
        self.corridor_mark(feet);
        let targets = corridor_targets(&cells, feet, &self.stronghold.corridor_marks);
        let seen = targets.len();
        let nearest = targets.first().copied();
        for t in targets.into_iter().take(CORRIDOR_TRIES) {
            self.corridor_mark(t);
            let mut walk = Walk::new(
                t,
                Goal::Near {
                    pos: t,
                    range: crate::walk::GOAL_RANGE,
                },
                Arrive::Goal,
                tick,
            );
            if walk.route_now(w, tick) && walk.route == Some(path::Status::Found) {
                self.walks += 1;
                self.stronghold.corridor_walks += 1;
                self.note(
                    tick,
                    format!(
                        "stronghold corridor walk {} to {t:?}",
                        self.stronghold.corridor_walks
                    ),
                    format!(
                        "no frame seen; {seen} standing cells on masonry not walked yet, {} \
                         marks; {}",
                        self.stronghold.corridor_marks.len(),
                        self.stronghold_state(w)
                    ),
                );
                return Some(Task::Explore(walk));
            }
        }
        // No walk to the nearest standing cells: the tunnel is cut to the nearest one instead of
        // the nearest brick being broken (race 50719279084 lane 1 stood in its own shaft three
        // under a room's floor, the room open beside it, and spent 24 wall breaks on the wall's
        // thickness: probe 50729511738).
        if let Some(g) = nearest
            && corridor_tunnel_on(rules.corridor_tunnels, self.stronghold.corridor_tunnels)
        {
            let why = format!("a standing cell on masonry at {g:?} with no walk to it");
            if let Some(t) = self.tunnel_toward(w, g, ("the corridor", &why), tick) {
                self.stronghold.corridor_tunnels += 1;
                self.stronghold.corridor_goal = Some((g, tick));
                self.note(
                    tick,
                    format!(
                        "stronghold corridor tunnel {} toward {g:?}",
                        self.stronghold.corridor_tunnels
                    ),
                    format!(
                        "{seen} standing cells on masonry not walked yet, none of the nearest \
                         {CORRIDOR_TRIES} with a route; {}",
                        self.stronghold_state(w)
                    ),
                );
                return Some(t);
            }
        }
        if seen > 0 {
            self.note(
                tick,
                "stronghold corridor walk has no way".to_owned(),
                format!(
                    "{seen} standing cells on masonry not walked yet, none of the nearest \
                     {CORRIDOR_TRIES} with a route; the bricks and the spiral from here"
                ),
            );
        }
        None
    }

    /// doors: the nearest door seen (memory's sightings, still a door in the world's view) is
    /// dug when in reach, else walked to; one with no walk is refused a while. Noted, counted.
    fn corridor_door(&mut self, w: &World, feet: Cell, tick: u64) -> Option<Task> {
        let body = w.body?;
        let dim = w.dimension.as_ref()?.name.clone();
        let tag = data::generated::tags::block_tag("doors")?;
        let (cx, cz) = (feet.0 >> 4, feet.2 >> 4);
        let mut seen: Vec<Cell> = Vec::new();
        for dx in -2..=2 {
            for dz in -2..=2 {
                for s in w.memory.in_column(&dim, cx + dx, cz + dz) {
                    if data::block_of_state(s.state).is_some_and(|k| tag.contains(&k))
                        && kind(w, s.pos).is_some_and(|k| tag.contains(&k))
                        && !self.refused_now(s.pos, tick)
                    {
                        seen.push(s.pos);
                    }
                }
            }
        }
        let door = door_first(&seen, feet)?;
        let eye = [body.pos[0], body.pos[1] + physics::EYE_HEIGHT, body.pos[2]];
        let d = ((eye[0] - (f64::from(door.0) + 0.5)).powi(2)
            + (eye[1] - (f64::from(door.1) + 0.5)).powi(2)
            + (eye[2] - (f64::from(door.2) + 0.5)).powi(2))
        .sqrt();
        if d <= crate::walk::REACH {
            // Refused for a while from the dig on: a door that does not break is not asked for
            // again at once, and one that breaks is no door after.
            self.refuse(door, tick);
            self.stronghold.doors_dug += 1;
            self.note(
                tick,
                format!("stronghold door dug at {door:?}"),
                format!(
                    "{:?} seen in the masonry, {} doors seen near: no route passes a door; {} in the run; {}",
                    kind(w, door),
                    seen.len(),
                    self.stronghold.doors_dug,
                    self.stronghold_state(w)
                ),
            );
            return Some(Task::Dig(crate::dig::Dig::new(w, door, tick)));
        }
        let mut walk = Walk::to_dig(door, tick);
        let found = walk.route_now(w, tick) && walk.route == Some(path::Status::Found);
        self.expanded += walk.expanded;
        if !found {
            self.refuse(door, tick);
            self.note(
                tick,
                format!("stronghold door at {door:?}: no walk"),
                format!("{:?}; refused a while; {d:.0} off", walk.route),
            );
            return None;
        }
        self.walks += 1;
        self.stronghold.door_walks += 1;
        self.note(
            tick,
            format!("stronghold door walk to {door:?}"),
            format!(
                "{:?} seen {d:.0} off; walk {} in the run; {}",
                kind(w, door),
                self.stronghold.door_walks,
                self.stronghold_state(w)
            ),
        );
        Some(Task::Explore(walk))
    }

    fn corridor_mark(&mut self, c: Cell) {
        let marks = &mut self.stronghold.corridor_marks;
        if !marks.contains(&c) {
            if marks.len() >= CORRIDOR_MARKS_MAX {
                marks.remove(0);
            }
            marks.push(c);
        }
    }

    fn stronghold_search(
        &mut self,
        w: &World,
        rules: &StrongholdRules,
        feet: Cell,
        tick: u64,
    ) -> Option<Task> {
        let [fx, fz] = self.stronghold.at_fix?;
        let floor = search_floor(rules);
        // The level comes from what the stairs expose (`search_floor`): the first stronghold
        // brick seen ends the descent there, at any depth; with none, the bound does.
        let from = *self.stronghold.search_from.get_or_insert(feet.1);
        let seen_under = if self.stronghold.descended {
            None
        } else {
            brick_under(
                &crate::exposed_near(
                    w,
                    &[
                        BlockKind::StoneBricks,
                        BlockKind::MossyStoneBricks,
                        BlockKind::CrackedStoneBricks,
                    ],
                ),
                from,
            )
        };
        let ends = if self.stronghold.descended {
            None
        } else {
            descent_ends(feet.1, rules.search_y, floor, seen_under.is_some())
        };
        // Down once: a spiral leg's tunnel may climb a few blocks over the search's depth, and
        // stairs down again from there went down and up at the wall (race 45689919380 lane 0).
        if let Some(why) = ends {
            self.stronghold.descended = true;
            self.stronghold.search_at = (floor < rules.search_y).then_some(feet.1);
            self.stronghold.search_bottom = why == LevelWhy::Bottom;
            let said = match (why, seen_under) {
                (LevelWhy::Bricks, Some(b)) => format!(
                    "level picked: stone bricks seen at {b:?} from the stairs begun at y {from}"
                ),
                (LevelWhy::Bottom, _) => format!(
                    "level picked: the lowest safe level, no stone brick seen from the stairs \
                     begun at y {from}; a level up each round"
                ),
                (LevelWhy::Fixed | LevelWhy::Bricks, _) => {
                    "level picked: the search's set level".to_owned()
                }
            };
            self.note(
                tick,
                format!("stronghold search at depth y {}", feet.1),
                format!(
                    "{said}; the spiral and the bricks from here; {}",
                    self.stronghold_state(w)
                ),
            );
        }
        let centre = (fx, self.stronghold.search_at.unwrap_or(rules.search_y), fz);
        if !self.stronghold.descended {
            if let Some(t) = self.search_tools(w, rules, feet, tick) {
                return Some(t);
            }
            // A spiral down near the fix: each leg turns a quarter.
            let again = match self.stronghold.leg_from {
                Some((c, n)) if c == feet => n + 1,
                Some(_) | None => 1,
            };
            self.stronghold.leg_from = Some((feet, again));
            // A sidestep in hand: its level tunnel until the feet are within 2 of its end or the
            // tunnel has no step; one due begins here.
            if let Some((to, _)) = self.stronghold.sidestep_to {
                let near = (to.0 - feet.0).abs().max((to.2 - feet.2).abs()) <= 2;
                let why = "the search's stairs begin again clear of the cavern";
                match (!near)
                    .then(|| self.tunnel_toward(w, to, ("the sidestep", why), tick))
                    .flatten()
                {
                    Some(t) => return Some(t),
                    None => {
                        self.stronghold.sidestep_to = None;
                        self.stronghold.leg_from = None;
                    }
                }
            } else if sidestep_due(
                again,
                rules.descent_stalls,
                rules.search_sidestep,
                self.stronghold.sidesteps,
            ) {
                let (dx, dz) = sidestep_dir(feet, centre, self.stronghold.sidesteps);
                let to = (
                    feet.0 + dx * rules.search_sidestep,
                    feet.1,
                    feet.2 + dz * rules.search_sidestep,
                );
                self.stronghold.sidesteps += 1;
                self.stronghold.sidestep_to = Some((to, feet));
                self.note(
                    tick,
                    format!("stronghold search stairs sidestep to {to:?}"),
                    format!(
                        "{} looks from {feet:?} moved the feet nowhere, the stairs and the \
                         tunnel's way down both: a level tunnel {} to the side ({dx}, {dz}), \
                         then the stairs again; sidestep {} of {SIDESTEPS}",
                        again - 1,
                        rules.search_sidestep,
                        self.stronghold.sidesteps
                    ),
                );
                let why = "the search's stairs begin again clear of the cavern";
                if let Some(t) = self.tunnel_toward(w, to, ("the sidestep", why), tick) {
                    return Some(t);
                }
                self.stronghold.sidestep_to = None;
            }
            if stairs_stalled(again, rules.descent_stalls, rules.corridor_walks > 0) {
                let down = (fx, floor, fz);
                let why = format!(
                    "{} stairs legs from {feet:?} cut nothing: the tunnel's own way down",
                    again - 1
                );
                if let Some(t) = self.tunnel_toward(w, down, ("the search's depth", &why), tick) {
                    self.stronghold.stairs_stalls += 1;
                    self.note(
                        tick,
                        format!("stronghold search stairs stalled at {feet:?}"),
                        format!(
                            "{why}; toward {down:?}; {} in the run",
                            self.stronghold.stairs_stalls
                        ),
                    );
                    return Some(t);
                }
            }
            self.stronghold.legs += 1;
            let dir = stairs_dir(
                feet,
                centre,
                self.stronghold.legs,
                floor < rules.search_y,
                again,
            );
            let mut st = Stairs::new(dir, tick);
            st.dry = true;
            self.note(
                tick,
                format!(
                    "stronghold search stairs down leg {} on ({}, {})",
                    self.stronghold.legs, dir.0, dir.1
                ),
                format!(
                    "no frame seen at the fix ({fx}, {fz}); down to y {}; {}",
                    floor,
                    self.stronghold_state(w)
                ),
            );
            return Some(Task::Stairs(Box::new(st)));
        }
        // Stone bricks seen exposed: the stronghold's walls; tunnel to the nearest.
        let bricks = crate::exposed_near(
            w,
            &[
                BlockKind::StoneBricks,
                BlockKind::MossyStoneBricks,
                BlockKind::CrackedStoneBricks,
            ],
        );
        let seen = bricks.len();
        // The corridors are walked only with masonry in sight (no X-ray: race 50583617050 lane 0
        // counted 22 standing cells on masonry behind rock with "0 stone bricks seen exposed").
        if seen > 0
            && let Some(t) = self.corridor_walk(w, rules, feet, tick)
        {
            return Some(t);
        }
        // wall-not-floor: a floor's brick opens the room under the corridor, not its side.
        let floors = bricks
            .iter()
            .filter(|b| !wall_brick(feet.1, b.1, rules.wall_floors))
            .count();
        if floors > 0 && tick >= self.stronghold.floors_passed.0 + FLOOR_NOTE_TICKS {
            self.stronghold.floors_passed = (tick, self.stronghold.floors_passed.1 + 1);
            self.note(
                tick,
                "stronghold floor bricks passed over".to_owned(),
                format!(
                    "{floors} of {seen} bricks seen lie under the feet's level (y {}): no wall; {} in the run",
                    feet.1, self.stronghold.floors_passed.1
                ),
            );
        }
        if let Some(b) = bricks.into_iter().find(|b| {
            !self.refused_now(*b, tick)
                && !self.stronghold.left_at.contains(b)
                && wall_brick(feet.1, b.1, rules.wall_floors)
        }) {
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
                let mut d = crate::dig::Dig::new(w, b, tick);
                // A brick is nothing the run needs, and with the pack full its drop is never
                // picked up: the dig then waits its whole collect time (race 50751516723 lane 1:
                // 15 of 24 breaks "failed: Uncollected" after 300 to 320 ticks each).
                if wall_drop_left(rules.wall_collect) {
                    d.drop = None;
                }
                return Some(Task::Dig(d));
            }
            // The breaks spent and the tunnel with no step further: the brick is left, so the
            // next one or the spiral's leg is not undone by a tunnel back to it.
            if wall_left(
                self.stronghold.wall_breaks,
                rules.wall_breaks,
                rules.corridor_walks > 0,
            ) {
                self.refuse(b, tick);
                keep_left(&mut self.stronghold.left_at, b);
                self.stronghold.walls_left += 1;
                self.note(
                    tick,
                    format!("stronghold wall left at {b:?}"),
                    format!(
                        "the {} wall breaks are spent and the tunnel ends at it; {} left in the \
                         run; the next brick or the spiral",
                        rules.wall_breaks, self.stronghold.walls_left
                    ),
                );
            }
        }
        // A round at the bottom with no brick seen: the next level up, a new round.
        if self.stronghold.spiral >= rules.spiral_legs
            && self.stronghold.search_bottom
            && seen == 0
            && let (Some(level), Some(from)) =
                (self.stronghold.search_at, self.stronghold.search_from)
            && let Some(next) = level_up(level, from)
        {
            self.stronghold.search_at = Some(next);
            self.stronghold.spiral = 0;
            self.stronghold.spiral_target = None;
            self.note(
                tick,
                format!("stronghold search steps up to y {next}"),
                format!(
                    "level picked: {} spiral legs at y {level} with no stone brick seen; the \
                     stairs began at y {from}",
                    rules.spiral_legs
                ),
            );
            return self.stronghold_search(w, rules, feet, tick);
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
        // The first ring done at a level picked from bricks: the same ring a step lower.
        let ring_due = self.stronghold.spiral_target.is_none_or(|t| {
            leg_reached(feet, t, floor < rules.search_y) || self.refused_now(t, tick)
        });
        if ring_due
            && !self.stronghold.search_bottom
            && let Some(level) = self.stronghold.search_at
            && let Some(next) = level_down(level, floor, rules.search_down, self.stronghold.spiral)
        {
            self.stronghold.search_at = Some(next);
            self.stronghold.spiral = 0;
            self.stronghold.spiral_target = None;
            self.note(
                tick,
                format!("stronghold search steps down to y {next}"),
                format!(
                    "level picked: the first ring of {RING_LEGS} legs at y {level}, where bricks \
                     were first seen, showed no frame; the bound is y {floor}"
                ),
            );
            return self.stronghold_search(w, rules, feet, tick);
        }
        let asks = match self.stronghold.spiral_from {
            Some((from, n)) if from == feet => n + 1,
            _ => 1,
        };
        self.stronghold.spiral_from = Some((feet, asks));
        let left = leg_left(asks, rules.corridor_walks > 0);
        if left {
            self.stronghold.spiral_from = Some((feet, 1));
            self.stronghold.legs_left += 1;
            self.note(
                tick,
                format!("stronghold search leg left at {feet:?}"),
                format!(
                    "{LEG_ASKS} tunnels asked for from this cell toward {:?} went nowhere; {} \
                     legs left in the run; the next leg",
                    self.stronghold.spiral_target, self.stronghold.legs_left
                ),
            );
        }
        let target = match self.stronghold.spiral_target {
            Some(t)
                if !left
                    && !leg_reached(feet, t, floor < rules.search_y)
                    && !self.refused_now(t, tick) =>
            {
                t
            }
            Some(_) | None => {
                let n = self.stronghold.spiral;
                self.stronghold.spiral += 1;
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
        // With the level read from sight the leg's tunnel is topped `SPIRAL_OVER` over it: a
        // free route climbed to the surface and the legs were walked there.
        let tunnel = if floor < rules.search_y {
            self.tunnel_toward_capped(
                w,
                target,
                centre.1 + SPIRAL_OVER,
                ("the search", &why),
                tick,
            )
        } else {
            self.tunnel_toward(w, target, ("the search", &why), tick)
        };
        if let Some(t) = tunnel {
            return Some(t);
        }
        self.stronghold.spiral_target = None;
        self.retry_at = tick + crate::RETRY_TICKS;
        Some(Task::Idle)
    }
}

impl Plan {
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
    search_uses_at(surface_y, search_y, SEARCH_USES_A_BLOCK)
}

/// `search_uses` at `a_block` uses a block (`[stronghold] tools_uses_a_block`). Race 50792971160
/// lane 0 (jungle) went from 281 uses at y 88 to 124 at y 34: 157 uses for 54 blocks, 2.9 a block.
#[must_use]
pub fn search_uses_at(surface_y: i32, search_y: i32, a_block: i32) -> i32 {
    (surface_y - search_y).max(0) * a_block + crate::home::WOOD_SHORT_USES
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
