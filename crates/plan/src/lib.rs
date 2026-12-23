//! The planner (brain/ruststeve/design/planner.md): what the bot does next, as a pure function of
//! the world and its own held task. Issue 09 begins it with one goal row, "reach a log", the
//! pathfinder (`path`, a port of clojurecraft's `path.clj`) and the walk (`walk`) with its progress
//! invariant. Every task it starts or ends is an event with its reason. Issue 10 adds the goal
//! table and the needs planner (`make`), and the tasks that change the world: `dig` and
//! `craft`; they act through `Act`s the shell takes with `take_acts`.

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

// >>> Q7 (issue 19, the overworld arrival)
pub mod armour; // armour after the kit (config/route.toml armour_after_kit)
pub mod arrival;
pub mod close_in;
pub mod shield_arrival; // the Nether-arrival shield steps off its portal (config/shield.toml)
pub mod shot; // #175: a band where arrows landed, kept clear of
pub mod trial; // #168: leave an active trial chamber
pub mod warden; // #201: leave the deep dark when a warden is called // #168: close in on a lone archer
// <<< Q7
// >>> base (P5, issue 18d)
pub mod base;
pub mod bed; // beds (79)
pub mod boat_leg; // boats (73c): a boat on any route that swims far
pub mod boat_trip; // boats (73b)
// <<< base
// >>> barter (82)
pub mod barter;
// <<< barter
// >>> E8 (issue 20, the bow line)
pub mod bow;
pub mod cache; // recovery (81): the pickaxe cache
pub mod spawn_bed; // recovery (81): the bed at the work
// <<< E8
// >>> potions (issue 85)
pub mod brew;
// <<< potions
pub mod build;
// >>> pearls (P3, issue 18e/f)
pub mod burrow;
// <<< pearls
pub mod cast;
pub mod cast_site;
pub mod cover;
pub mod craft;
pub mod defend;
pub mod dig;
pub mod dig_in; // footwork (75): dug in from a swarm
pub mod fire_hold; // #168: held in cover after fire
pub mod standoff; // #178: a creeper held after a standoff
// >>> E5 (issue 20g, the dragon and the win)
pub mod dragon;
// <<< E5
pub mod eat;
// >>> E3 (issue 20e, the End's arrival and island)
pub mod end;
// <<< E3
pub mod endermen;
// >>> E2 (issue 20c/20d): the End kit and the portal.
pub mod end_portal;
// <<< E2
pub mod escape;
// >>> eyes (Q3, issue 19c)
pub mod explore;
pub mod eyes;
pub mod fan; // fx-gear: one batch over several furnaces // wood explore (G2)
// <<< eyes
// >>> barter (82): `Task::Give`'s step.
pub mod give;
// <<< barter
pub mod footwork; // footwork (75)
// >>> food (78): the food plan per leg (docs/problems/food.md).
pub mod food;
// <<< food (78)
// >>> heading (E2, issue 17d)
pub mod heading;
// >>> home (Q2, issue 19d)
pub mod home;
// <<< home
// <<< heading
// >>> Q11 (issue 19): the way home's fortress stretch.
pub mod fortress_way;
// <<< Q11
// >>> G4 (docs/problems/fortress-search.md): the fortress search and the tool reserve.
pub mod fortress_search;
// >>> gen-g4
pub mod explore_stuck;
pub mod fortress_breach; // gen-g4: explore legs that stop getting farther
// <<< gen-g4
pub mod reserve;
// <<< G4
pub mod heal_pocket; // fx-late (#277): walled in to eat with the rods held, hurt, in sight
pub mod hold;
pub mod hunt;
pub mod hunt_wood; // fx-ready (#167): the lava hunt's wood reserve
// >>> lane seed (gen)
pub mod lane_seed;
// <<< lane seed
// >>> keep (issue 77): the keep rule, config/keep.toml.
pub mod keep;
pub mod ladders; // climbing (72b): ladders made ahead of need
// <<< keep
// >>> iron search (gen)
pub mod iron;
// <<< iron search (gen)
pub mod ledger;
pub mod look;
pub mod make;
// >>> strafe (70): a move while looking elsewhere.
pub mod moves;
// <<< strafe
// >>> overland (Q4, issue 19e)
pub mod overland;
// <<< overland
pub mod path;
// >>> pearls (P3, issue 18f)
pub mod pearls;
// <<< pearls
pub mod place;
// >>> Q6 (issue 19): the last leg to the portal's front.
pub mod portal_gate; // the portal step's gate (config/route.toml portal_gate)
pub mod portal_way;
// <<< Q6
pub mod portal_shape;
pub mod redig;
pub mod retreat_loop; // strafe (70): wall L1
pub mod retreat_out; // strafe (70): wall L3's way out
pub mod scoop;
// >>> seen (gen)
pub mod seen;
// <<< seen (gen)
// >>> seeded (gen)
pub mod seeded;
// <<< seeded (gen)
pub mod shield;
pub mod smelt;
// Issue 77: the chest tasks.
pub mod stash;
// Issue 81: the walk back for a death's drops.
pub mod recover;
// >>> E4 (issue 20f): the crystals by pillar and strike.
pub mod spikes;
// <<< E4
// >>> sprint (issue 56): the pace policy.
pub mod sprint;
// <<< sprint
pub mod stairs;
pub mod station;
// >>> structures (84): seen structures read from their markers, the loot detour, traps.
pub mod structures;
// <<< structures (84)
// >>> crit (74): when a strike is a critical one.
pub mod strike;
// <<< crit (74)
// >>> stronghold (Q4, issue 19f)
pub mod stronghold;
// <<< stronghold
pub mod toss; // fx-gear (#207): a junk drop thrown clear of the feet
pub mod tunnel;
// >>> 76 (volley)
pub mod volley;
// <<< 76
// >>> 76 (bow_kit)
pub mod bow_kit;
// <<< 76
pub mod walk;

use std::collections::BTreeMap;
use std::sync::Arc;

use data::generated::tags::block_tag;
use physics::Controls;
use world::World;

use crate::craft::{Craft, CraftStatus};
use crate::dig::{Dig, DigStatus};
use crate::path::{Cell, Goal};
use crate::place::{Place, PlaceStatus};
use crate::stairs::{Stairs, StairsFailure, StairsStatus};
use crate::walk::{Arrive, TaskStatus, Walk};

/// Stairs near a target whose stairs were cut into water keep dry when the feet are within this
/// many blocks of it on the plane (issue 259: the log tree's stairs began 3 to 10 blocks apart).
pub const WATER_CUT_NEAR: i32 = 24;

/// Whether the feet's column `(x, z)` is within `WATER_CUT_NEAR` of a water-cut target.
fn near_cut(cut: Cell, (fx, fz): (i32, i32)) -> bool {
    (cut.0 - fx).abs().max((cut.2 - fz).abs()) <= WATER_CUT_NEAR
}

/// A failed target is refused for this long (clojurecraft's `failure-memory-ms`, 30 s).
pub const FAILURE_MEMORY_TICKS: u64 = 600;
/// After this many failures a target is refused for good (`blocked-after`).
pub const BLOCKED_AFTER: u32 = 3;
/// An explore walks this far on its heading (`explore-distance`).
pub const EXPLORE_DISTANCE: i32 = 48;

/// #218 (wall 34): legs of the look for animals with no food gained before the look moves to
/// another region (the case bot walked 26 legs round one spot, 0 animals found).
pub const ANIMAL_EMPTY_LEGS: u32 = 10;
/// One relocation hop's distances, the longest a route reaches first: the server's view holds
/// about 8 chunks, so a hop must end inside it; `ANIMAL_HOPS` of them make 200+ blocks (the
/// director, 2026-12-11: "200+ blocks").
pub const ANIMAL_HOP: [f64; 3] = [80.0, 64.0, 48.0];
/// Hops in one relocation.
pub const ANIMAL_HOPS: u32 = 3;
/// Relocations of the look a run.
pub const ANIMAL_MOVES: u32 = 2;
/// Columns out from the bot a target search looks (a ring query on memory's column index,
/// never a scan of the world).
pub const SEARCH_COLUMNS: i32 = 8;
/// After a failed task the planner waits this long before choosing again: a choice that fails at
/// once must not be made every tick (the churn invariant).
pub const RETRY_TICKS: u64 = 20;
/// #187: idle choices in a row before each waits `RETRY_TICKS`: a second of choosing nothing at
/// every tick, longer than any planner chain that idles a tick or two between its steps.
pub const IDLE_RUN: u64 = 20;
/// #187: the wait after each idle choice past `IDLE_RUN`: a quarter second. Short, because a long
/// idle can end on a world change the choice reads (a bed woken from, a portal reached past sealed
/// lava): `RETRY_TICKS` (20) here delayed the bed pick-up and the portal walk of two plan tests
/// (probe 49051847628); five cuts the choices of a long idle fivefold.
pub const IDLE_WAIT: u64 = 5;
/// In the Nether, a dig toward a target farther than this on the plane is a travel tunnel
/// (`tunnel::route`); nearer, the plain cut: a route's reach is 5.
pub const TUNNEL_FROM: i32 = 8;
/// Times a cast out of water keeps its site to fetch water (wall 43): enough for a cast's spare
/// water lost twice, never a site worked forever.
pub const WATER_TRIPS: u32 = 2;
/// Chunk columns round the feet a portal is looked for in (issue 15c).
const PORTAL_CHUNKS: i32 = 8;
/// Ticks stood in a portal before the walk into it counts as failed: a survival player crosses
/// after 80 (`Player.getPortalWaitTime`), and the dimension's load takes a while more.
const PORTAL_WAIT_TICKS: u64 = 400;

/// Walking into a portal cell, then standing in it (issue 15c).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Enter {
    walk: Walk,
    cell: Cell,
    /// The tick the feet were first in a portal block.
    inside_since: Option<u64>,
    // >>> home (Q2, issue 19d): the dimension the walk began in; done once it differs. A task
    // from before the field (none: tasks are not in a snapshot) reads as the overworld's.
    #[serde(default)]
    from: Option<String>,
    // <<< home
}

impl Enter {
    /// Done once the world is in another dimension than the portal's; while the feet are in a
    /// portal block, stand still (a step out resets the game's count); else walk on.
    fn step(&mut self, w: &World, tick: u64) -> (Controls, TaskStatus) {
        // >>> home (Q2, issue 19d): done in any dimension other than the one it began in (the
        // way home enters from the Nether).
        let from = self.from.as_deref().unwrap_or("minecraft:overworld");
        if w.dimension.as_ref().is_some_and(|d| d.name != from) {
            return (Controls::default(), TaskStatus::Done);
        }
        // <<< home
        // Between dimensions the world holds no body: wait for it.
        let Some(body) = w.body else {
            return (Controls::default(), TaskStatus::Running);
        };
        let f = path::feet_cell(body.pos);
        let in_portal = w
            .block_at(world::BlockPos::new(f.0, f.1, f.2))
            .is_some_and(|k| k == data::BlockKind::NetherPortal);
        if in_portal {
            let since = *self.inside_since.get_or_insert(tick);
            if tick.saturating_sub(since) > PORTAL_WAIT_TICKS {
                return (
                    Controls::default(),
                    TaskStatus::Failed(walk::Failure::Deadline),
                );
            }
            return (Controls::default(), TaskStatus::Running);
        }
        let (c, status) = self.walk.step(w, tick);
        match status {
            // At the cell but not in a portal block (the frame went out): the portal is gone.
            TaskStatus::Done => (c, TaskStatus::Failed(walk::Failure::TargetLost)),
            TaskStatus::Running | TaskStatus::Failed(_) => (c, status),
        }
    }
}
/// Chunk columns round the feet a fortress walk looks for bricks in (16: a view's 256 blocks).
const FORTRESS_CHUNKS: i32 = 16;
/// Blaze rods the race wants (clojurecraft's `rods-wanted`: six for twelve eyes, one spare).
pub const RODS_WANTED: i32 = 7;
/// With the rods held, the bot walks this far from the spawner by the route's measure (a blaze
/// shoots from 48), at most `LEAVE_TRIES` walks, before the aim is met.
pub const LEAVE_RANGE: f64 = 50.0;
pub const LEAVE_TRIES: u32 = 12;
/// Ticks a fruitless search for a cover cell is not made again.
pub const COVER_SEARCH_TICKS: u64 = 20;
/// Ticks between putting on one piece of armour and the next.
const EQUIP_TICKS: u64 = 20;

/// Ticks between looks for food animals seen and not hunted (`Plan::game_sighted`): a second,
/// the count's grain, not a threshold of the bot's choice.
const GAME_SIGHT_TICKS: u64 = 20;

/// Ids kept of animals already noted as seen and not hunted, so each is counted once.
const GAME_SEEN_KEPT: usize = 256;
/// An escape this long writes its trail to the ledger, and again each time as long (16e).
const ESCAPE_REPORT_TICKS: u64 = 2400;
/// Blocks from the feet a lying blaze rod is walked to (issue 16d).
const ROD_REACH: f64 = 8.0;
/// A brick within this of a trail mark has been visited (issue 16b, the spawner search).
const VISITED_NEAR: f64 = 8.0;
/// What a shelter is made of, the first held: cobblestone does not burn on; netherrack burns for
/// ever once a fireball lights it, so it is the last.
const SHELTER_BLOCKS: &[data::ItemKind] = &[
    data::ItemKind::Cobblestone,
    data::ItemKind::CobbledDeepslate,
    data::ItemKind::NetherBricks,
    data::ItemKind::Netherrack,
    // >>> E3 (issue 20e): in the End the pack may hold only end stone (E5's race 45886819862
    // lane 1: "no block held for a pocket" with 192 end stone, killed by an enderman). Last, so
    // the pillars' end stone goes only when nothing else is held.
    data::ItemKind::EndStone,
    data::ItemKind::Obsidian,
    // <<< E3
];
/// Ticks between two shelter blocks: the block update arrives in a tick or two (the escape's
/// `SEAL_EVERY_TICKS`).
const SHELTER_EVERY_TICKS: u64 = 10;
/// Ticks a stack may sit on the cursor with no window and no click before it is put down: a swap
/// through the cursor is a few ticks (a click and its answer), five seconds is stuck.
const CURSOR_STUCK_TICKS: u64 = 100;
/// Ticks a click may go unanswered before window 0 is asked for again (#213): an answer is a
/// tick or two; a click that changes nothing (a number-key swap of two like tools) draws none,
/// and every gate on `w.click` (a hold, a strike, a seal block) waited on it for good.
const CLICK_STALE_TICKS: u64 = 200;
/// Shelter blocks in one run before the bot stops building: a closed box round one cell is 10
/// (eight wall cells, one more for the roof to hang on, the roof); eight boxes.
const SHELTER_MAX: u32 = 80;
/// Blocks a cook's hut may take: ten round a body in one column (eight walls and a roof, the
/// table and furnace among the walls), more where the body spans two columns or a floor is
/// missing (overworld-leg wall 11).
const HUT_MAX: u32 = 24;
/// Blocks the sealed rest places at most in a run (fortress-search wall 26): a pocket is ten (the
/// feet's and the head's four sides and the roof, less those already solid); six more for blocks
/// a mob stood in or a click that missed.
pub const SEALED_MAX: u32 = 16;
/// Ticks before dusk at which the surface walks stop: a walk back of up to 48 blocks and a hut
/// of ten blocks, with room (overworld-leg wall 16).
const DUSK_MARGIN: i64 = 1200;
/// Ticks after a junk drop in which its kind coming back counts as the drop picked up again: the
/// 40 ticks of a thrown stack's pick-up delay and the walk back over it.
const REPICKUP_TICKS: u64 = 200;
/// Stone over the junk keep at which the carried table is put down to press it: a stack, a slot
/// (wall 12).
const PRESS_AT: i32 = 64;
/// Presses failed in a row that stop pressing for `PRESS_REST` ticks: the same craft repeated
/// at one table ran a bot into "stuck (12 tasks failed in a row)" (race 47493236587 lane 0, three
/// bots); three is a press retried twice, well short of `MAX_UNWALKABLE`.
const PRESS_FAILS: u32 = 3;
/// A minute without pressing after `PRESS_FAILS`: the junk keep's drop holds the stone meanwhile.
const PRESS_REST: u64 = 1200;
/// Looks at one far lava target that come no nearer than the best before it is given up: a leg
/// of stairs or a walk each (overworld-leg wall 13).
const LAVA_AIM_STALLS: u32 = 4;
// >>> lava hunt (issue 83)
/// Hunt targets one look may give up for lying over the feet with no walk to them, each after a
/// walk's route is tried: the site choice's `MAX_SOURCES` (3), the same bound on a look's work.
const HUNT_PICKS: usize = 3;
// <<< lava hunt
/// Items of the dropped kind coming back at once that count as the stack picked up again: a dig
/// brings one.
const REPICKUP_JUMP: i32 = 4;
/// Ticks a full pack holds tasks back while its junk is dropped: three drops at `EQUIP_TICKS`
/// and their resyncs, with room (overworld-leg wall 10).
const FULL_WAIT_TICKS: u64 = 200;
// >>> overland and stronghold (Q4)
/// A throw's walk point (`eyes_way`, read from the feet each call) that moved more than this is
/// a new target for the overland: a quarter of the shortest leg (`[overland] leg_min` 64), so a
/// leg is not begun again for the point's drift as the bot walks.
const WAY_MOVED: f64 = 16.0;
/// A throw waiting this long at its spot (`eyes_task` blocked: a canopy or a cliff on the
/// bearing) moves the spot: half a minute.
const WAY_WAIT: u64 = 600;
/// The spot moved this far, east, south, west, north in turn: past a tree's crown (the canopy
/// Q3 reads is 10 to 14 out) and within the baseline's slack.
const WAY_NUDGE: f64 = 20.0;
/// Twelve moves: three rings of four, each ring `WAY_NUDGE` farther out (race 45747459284 lane 0
/// used its four of 20 under one wide canopy).
const WAY_NUDGES: u32 = 12;
// <<< overland and stronghold
/// A trail mark counts as toward the spawner when it is at least this much nearer to it than the
/// feet are (two trail steps: a mark beside the bot is no way on).
pub const TRAIL_TOWARD: f64 = 4.0;
/// Ticks between looks while a spawner on record is refused and no trail mark is nearer (a
/// refusal lasts `FAILURE_MEMORY_TICKS` 600: six looks).
const SPAWNER_WAIT_TICKS: u64 = 100;

/// Whether a rest can bring health back: food to eat, or a food bar natural healing runs on
/// (`eat::HEALS_FROM`).
pub fn can_heal(food: Option<i32>, food_held: bool) -> bool {
    food_held || food.is_none_or(|f| f >= eat::HEALS_FROM)
}

/// Blocks behind the nearest it came to a dig's target at which the bot counts as pushed back:
/// a stairs leg is six steps, so from six back no one leg comes nearer than the mark.
pub const PUSHED_BACK: f64 = 6.0;

/// Whether feet at `pos` are `PUSHED_BACK` or more farther from `target` than `best`, the
/// nearest a dig toward it has come (cell to cell, as `dig_toward` measures).
pub fn pushed_back(pos: [f64; 3], target: Cell, best: f64) -> bool {
    let f = path::feet_cell(pos);
    let d = f64::from((target.0 - f.0).pow(2) + (target.1 - f.1).pow(2) + (target.2 - f.2).pow(2))
        .sqrt();
    d >= best + PUSHED_BACK
}

/// The trail marks at least `TRAIL_TOWARD` nearer to `target` than `feet`, the nearest to the
/// target first: where the bot itself has stood, so no cell it has not seen.
pub fn trail_toward(trail: &[[f64; 3]], feet: [f64; 3], target: Cell) -> Vec<[f64; 3]> {
    let to = |p: [f64; 3]| {
        let d = [
            f64::from(target.0) + 0.5 - p[0],
            f64::from(target.1) + 0.5 - p[1],
            f64::from(target.2) + 0.5 - p[2],
        ];
        (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
    };
    let here = to(feet);
    let mut marks: Vec<(f64, [f64; 3])> = trail
        .iter()
        .map(|m| (to(*m), *m))
        .filter(|(d, _)| *d + TRAIL_TOWARD <= here)
        .collect();
    marks.sort_by(|a, b| a.0.total_cmp(&b.0));
    marks.into_iter().map(|(_, m)| m).collect()
}
/// Chunk columns a spawner search looks for bricks in: 48 blocks, farther is another fortress
/// (clojurecraft's `corridor-reach`).
const CORRIDOR_CHUNKS: i32 = 3;
/// Corridor walks and digs before the floors go first (wall 23): the fresh-seed fortress's
/// bots that found the spawner nearest first took 4, 14, 15 and 40 (races 47805150428,
/// 47815232152); the far-stronghold bots made 113 to 181 with none found, their 40th at ticks
/// 6,920 to 18,680 (races 47766201536, 47775230740, 47797433517). 48 is past the longest find.
pub const CORRIDOR_FLOOR_WALKS: u32 = 48;
/// Times a cast out of lava keeps its site to fetch lava from further off (wall 44).
pub const LAVA_TRIPS: u32 = 2;
/// Lava sources a fetch asks a scoop route of, nearest first.
const LAVA_FETCH_TRIES: usize = 8;
/// Eye to a source's centre within which a fetch walks toward it no more: a walk to within
/// `scoop::REACH` of it ends at once (cast.md wall 2). A block over the reach, for the walk's
/// own range measured from the feet.
const FETCH_NEAR: f64 = scoop::REACH + 1.0;
/// Walks toward lava a fetch takes for one site when no scoop routes (wall 47).
const LAVA_FETCH_WALKS: u32 = 4;
/// Failed walks in a row, with nothing done between, after which the planner stops: stuck,
/// said so, and the run ends there (clojurecraft's `max-unwalkable`, 12).
pub const MAX_UNWALKABLE: u32 = 12;
/// A goal aim that fails `MAX_UNWALKABLE` tasks in a row moves elsewhere (refusals cleared, an
/// explore walk on a turned heading) this many times before it stops (issue 13b: 13 of 56 bots
/// stopped for good on a ledge, a lake or out of reach of the trees, and idled out the cap).
pub const MAX_RELOCATIONS: u32 = 6;
/// fx-late (#197): stairs failing Boxed this many times since the last cut stair dig one cell
/// straight down (a last resort, the 1-block shaft), and at most `BOXED_SHAFT_MAX` such cells a
/// stretch. Race 48629294167 lane 3 stood 24,000 ticks on a ledge over a gravel cave: every
/// heading refused for gravel over it or no floor, 20 stairs failures a minute, nothing dug.
pub const BOXED_DIG_DOWN_AFTER: u32 = 4;
pub const BOXED_SHAFT_MAX: u32 = 8;

/// fx-late (#197): whether the cell `under` the feet may be dug as a shaft cell of a ledge every
/// heading was refused on: plain rock only, nothing that falls or flows in the cell `below` it
/// (the head is not buried; air or rock there is fine), and not past `BOXED_SHAFT_MAX` cells.
#[must_use]
pub fn shaft_cell_ok(
    under: Option<data::BlockKind>,
    below: Option<data::BlockKind>,
    shaft: u32,
) -> bool {
    shaft_cell_ok_laid(under, below, shaft, false)
}

/// `shaft_cell_ok`, with `laid` taking a floor the bot laid itself as well (cobblestone,
/// cobbled deepslate): arm C's run 51029833364 rs-l00-b00 stood on cobblestone under a lake,
/// its stairs Boxed 235 times, and the shaft was never dug.
#[must_use]
pub fn shaft_cell_ok_laid(
    under: Option<data::BlockKind>,
    below: Option<data::BlockKind>,
    shaft: u32,
    laid: bool,
) -> bool {
    use data::BlockKind as K;
    let rock = matches!(
        under,
        Some(K::Stone | K::Granite | K::Andesite | K::Diorite | K::Tuff | K::Deepslate)
    ) || (laid && matches!(under, Some(K::Cobblestone | K::CobbledDeepslate)));
    let bad_below = stairs::falls(below) || matches!(below, Some(K::Water | K::Lava | K::Bedrock));
    shaft < BOXED_SHAFT_MAX && rock && !bad_below
}
/// After its relocations, a goal aim rests this long and starts again.
pub const REST_TICKS: u64 = 600;
/// A task with no progress this long (the body not a block from where it was, the items held
/// unchanged, no planner event) is cut: one hung a bot for 33,000 ticks after a stair's digs
/// (docs/problems/iron-kit.md wall 14).
pub const STALL_TICKS: u64 = 1200;
/// The trail: a mark this often, when the body has moved `TRAIL_STEP` since the last; this many
/// kept; a relocation walks back to one at least `TRAIL_BACK` blocks away.
pub const TRAIL_EVERY: u64 = 200;
pub const TRAIL_STEP: f64 = 2.0;
pub const TRAIL_KEPT: usize = 60;
pub const TRAIL_BACK: f64 = 10.0;
/// The feet height the lava hunt goes down to: a block over the lava sea (clojurecraft's
/// `lava-depth`; below y -54 the game fills its aquifers with lava).
pub const LAVA_DEPTH: i32 = -50;
/// Explore targets reached that are kept, and how near a new one may aim to one of them.
pub const EXPLORED_KEPT: usize = 24;
pub const EXPLORED_NEAR: f64 = 12.0;
/// The most a swim off an island takes.
pub const SWIM_TICKS: u64 = 1200;
/// fx-stall (#173): blocks round where a relocation's swim began within which its end counts as
/// having gone nowhere, and the swims in a row that may before the relocation skips the swim.
pub const SWIM_NOWHERE: i32 = 2;
pub const SWIM_NOWHERE_MAX: u32 = 2;
/// A target that failed `NoPath` refuses every target within this of it: one unreachable tree
/// is not tried log by log (clojurecraft's `area-radius`).
pub const AREA_RADIUS: f64 = 6.0;
/// Banks this near the one held (blocks, on x or z, at one height) are the same bank to the
/// stall count of `stairs_to_bank` (fx-gear, ready-leg.md wall 1): rs-l07-b08 of race 47778094173
/// swapped between two sources 3 apart, rs-l00-b06 between two 2 apart. Under `AREA_RADIUS`, so
/// the pool given up covers the cells it stands for.
pub const BANK_SAME: i32 = 4;
/// Targets the planner routes to in one tick before it waits: a choice is checked for a way
/// before it is made, and the check is bounded (brain/ruststeve/design/progress-invariants.md).
pub const CANDIDATES_PER_TICK: usize = 2;
/// How far a remembered table or furnace counts as near: 64, where clojurecraft's `table-search`
/// is 24. A miner 30 blocks from its table and with no wood left planned a new one from logs it
/// could not reach; one too far to walk to fails `Unopened` and is refused, and a new one is
/// placed (docs/problems/iron-kit.md wall 22).
pub const TABLE_SEARCH: f64 = 64.0;
/// Events kept for `why` and the case file.
const EVENTS_KEPT: usize = 64;

/// A cast's account when it ends, for its note: the ops done, where it stood (the op, its
/// regressions, the buckets held, the refill's last steps) and its bucket uses.
struct CastAccount {
    ops: u32,
    at: String,
    uses: String,
    /// Water and lava buckets held when the cast ended.
    water: i32,
    lava: i32,
}

/// What the planner is for: issue 09's "reach a log at least `min_distance` blocks from where
/// the planner began", or since issue 10 a goal row of the table put in play by its name
/// (`table`: the `kit` row, four sticks and a crafting table).
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Aim {
    ReachLog {
        min_distance: f64,
    },
    Table,
    /// Issue 11's rows: a wooden pickaxe, three cobblestone, a stone pickaxe, and a stone
    /// pickaxe then a sword.
    Pickaxe,
    Cobblestone,
    StonePickaxe,
    StoneTools,
    /// Issue 13's rows: a furnace placed, four ingots, an iron pickaxe, a bucket, flint and
    /// steel, and the kit (all three).
    Furnace,
    Ingots,
    IronPickaxe,
    Bucket,
    FlintAndSteel,
    IronKit,
    /// Issue 14b's rows: a water bucket filled, and what a portal cast spends (a water bucket
    /// and a bucket).
    WaterBucket,
    PortalKit,
    /// Issue 14c's: a portal cast and lit.
    Portal,
    /// Issue 15's: a fortress reached, nether bricks seen with an exposed face (strict no X-ray).
    Fortress,
    /// Issue 15c's: in the Nether through a portal: the nearest seen walked into, else one cast.
    Nether,
    /// Every stage built so far, in order (the marathon's aim): a portal cast and entered, then a
    /// fortress reached. Each issue that adds a stage extends it.
    Race,
    // >>> base (P5, issue 18d): a development aim, the forest base where the bot stands.
    Base,
    // <<< base
    // >>> stash (issue 77)
    /// A development aim for parity only, never a frontier start nor a race's evidence: the
    /// chest held put down, `stash::TRIP` stashed in it and fetched back, each through the
    /// planner's own `Task::Place`, `Task::Stash` and `Task::Fetch` (`stash::Plan::chest_trip_aim`).
    ChestTrip,
    // <<< stash
    /// No goal: only the always-rows run (issue 12b's escape rows, 12e's hold after the aim).
    Hold,
}

impl Aim {
    /// `log` or `log:<min>`.
    pub fn parse(s: &str) -> Option<Aim> {
        match s.split_once(':') {
            None if s == "log" => Some(Aim::ReachLog { min_distance: 0.0 }),
            None if s == "table" => Some(Aim::Table),
            None if s == "pickaxe" => Some(Aim::Pickaxe),
            None if s == "cobblestone" => Some(Aim::Cobblestone),
            None if s == "stone-pickaxe" => Some(Aim::StonePickaxe),
            None if s == "stone-tools" => Some(Aim::StoneTools),
            None if s == "furnace" => Some(Aim::Furnace),
            None if s == "ingots" => Some(Aim::Ingots),
            None if s == "iron-pickaxe" => Some(Aim::IronPickaxe),
            None if s == "bucket" => Some(Aim::Bucket),
            None if s == "flint-and-steel" => Some(Aim::FlintAndSteel),
            None if s == "iron-kit" => Some(Aim::IronKit),
            None if s == "water-bucket" => Some(Aim::WaterBucket),
            None if s == "portal-kit" => Some(Aim::PortalKit),
            None if s == "portal" => Some(Aim::Portal),
            None if s == "fortress" => Some(Aim::Fortress),
            None if s == "nether" => Some(Aim::Nether),
            None if s == "race" => Some(Aim::Race),
            None if s == "base" => Some(Aim::Base),
            // >>> stash (issue 77)
            None if s == "chest-trip" => Some(Aim::ChestTrip),
            // <<< stash
            None if s == "hold" => Some(Aim::Hold),
            Some(("log", m)) => m
                .parse()
                .ok()
                .map(|min_distance| Aim::ReachLog { min_distance }),
            _ => None,
        }
    }

    pub fn name(&self) -> String {
        match self {
            Aim::ReachLog { min_distance } => format!("log:{min_distance}"),
            Aim::Table => "table".to_owned(),
            Aim::Pickaxe => "pickaxe".to_owned(),
            Aim::Cobblestone => "cobblestone".to_owned(),
            Aim::StonePickaxe => "stone-pickaxe".to_owned(),
            Aim::StoneTools => "stone-tools".to_owned(),
            Aim::Furnace => "furnace".to_owned(),
            Aim::Ingots => "ingots".to_owned(),
            Aim::IronPickaxe => "iron-pickaxe".to_owned(),
            Aim::Bucket => "bucket".to_owned(),
            Aim::FlintAndSteel => "flint-and-steel".to_owned(),
            Aim::IronKit => "iron-kit".to_owned(),
            Aim::WaterBucket => "water-bucket".to_owned(),
            Aim::PortalKit => "portal-kit".to_owned(),
            Aim::Portal => "portal".to_owned(),
            Aim::Fortress => "fortress".to_owned(),
            Aim::Nether => "nether".to_owned(),
            Aim::Race => "race".to_owned(),
            Aim::Base => "base".to_owned(),
            // >>> stash (issue 77)
            Aim::ChestTrip => "chest-trip".to_owned(),
            // <<< stash
            Aim::Hold => "hold".to_owned(),
        }
    }

    /// Whether the aim is a goal row of the table (decided by the needs planner).
    pub fn is_goal(&self) -> bool {
        match self {
            Aim::ReachLog { .. } => false,
            Aim::Table
            | Aim::Pickaxe
            | Aim::Cobblestone
            | Aim::StonePickaxe
            | Aim::StoneTools
            | Aim::Furnace
            | Aim::Ingots
            | Aim::IronPickaxe
            | Aim::Bucket
            | Aim::FlintAndSteel
            | Aim::IronKit
            | Aim::WaterBucket
            | Aim::PortalKit
            | Aim::Portal
            | Aim::Fortress
            | Aim::Nether
            | Aim::Race
            | Aim::Base
            // >>> stash (issue 77)
            | Aim::ChestTrip
            // <<< stash
            | Aim::Hold => true,
        }
    }
}

/// The task the planner holds.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Task {
    Idle,
    /// Walking to a log seen with an exposed face.
    ToLog(Walk),
    /// No log in view: walking out on a held heading to see more.
    Explore(Walk),
    /// Digging a block in reach and collecting its drop.
    Dig(Dig),
    /// One run of a recipe: in window 0, or at a crafting table.
    Craft(Craft),
    /// Putting a held block down beside the feet (issue 11b).
    Place(Place),
    /// Cutting stairs down (issue 11b).
    Stairs(Box<Stairs>),
    /// A batch in a furnace, or the results of one left loaded (issue 13b).
    Smelt(Box<smelt::Smelt>),
    // >>> stash (issue 77)
    /// Stacks put into a known chest, or taken out of one (`stash`).
    Stash(Box<stash::Stash>),
    Fetch(Box<stash::Fetch>),
    // <<< stash
    // >>> potions (issue 85)
    /// One brew at a placed brewing stand (`brew`).
    Brew(Box<brew::Brew>),
    // <<< potions
    /// Place a block and dig it again for its chance drop (flint, issue 13b).
    Redig(Box<redig::Redig>),
    /// A bucket filled at a surface water source (issue 14b).
    Scoop(Box<scoop::Scoop>),
    /// A portal cast at a site (issue 14c).
    Cast(Box<cast::Cast>),
    /// Walking into a lit portal and standing in it until the dimension changes (issue 15c).
    Enter(Box<Enter>),
    /// Out of water, lava or fire: an always-row in force (issue 12b).
    Escape(Box<escape::Escape>),
    /// Across water to a far shore: a relocation off an island (issue 13b), and its start.
    Swim(Box<escape::Escape>, u64),
    /// Across water by boat: placed, boarded, paddled, left, broken and picked up (issue 73b).
    Boat(Box<boat_trip::Trip>),
    /// A hostile mob near: fight it or back away (issue 12d).
    Defend(Box<defend::Defend>),
    /// Eating something held (issue 12c).
    Eat(eat::Eat),
    /// Killing an animal for its meat (issue 12c).
    Hunt(Box<hunt::Hunt>),
    // >>> eyes (Q3, issue 19c)
    /// An eye of ender thrown, followed, read and picked up again (`eyes`).
    Throw(Box<eyes::Throw>),
    // <<< eyes
    // >>> E5 (issue 20g)
    /// The fight with the dragon and the way into the exit portal (`dragon`).
    Dragon(Box<dragon::Fight>),
    // <<< E5
    // >>> barter (82)
    /// One item given to a mob: held, looked along, dropped or right-clicked (`give`).
    Give(give::Give),
    // <<< barter
}

impl Task {
    pub fn name(&self) -> &'static str {
        match self {
            Task::Idle => "idle",
            Task::ToLog(_) => "walk-to-log",
            Task::Explore(_) => "explore",
            Task::Dig(_) => "dig",
            Task::Craft(_) => "craft",
            Task::Place(_) => "place",
            Task::Stairs(_) => "stairs",
            Task::Smelt(_) => "smelt",
            // >>> stash (issue 77)
            Task::Stash(_) => "stash",
            Task::Fetch(_) => "fetch",
            // <<< stash
            // >>> potions (issue 85)
            Task::Brew(_) => "brew",
            // <<< potions
            Task::Redig(_) => "redig",
            Task::Scoop(_) => "scoop",
            Task::Cast(_) => "cast",
            Task::Enter(_) => "enter-portal",
            Task::Escape(_) => "escape",
            Task::Swim(..) => "swim",
            Task::Boat(_) => "boat",
            Task::Defend(_) => "defend",
            Task::Eat(_) => "eat",
            Task::Hunt(_) => "hunt",
            // >>> eyes
            Task::Throw(_) => "throw-eye",
            // <<< eyes
            // >>> E5
            Task::Dragon(_) => "dragon",
            // <<< E5
            Task::Give(_) => "give", // barter (82)
        }
    }

    pub fn walk(&self) -> Option<&Walk> {
        match self {
            Task::Idle
            | Task::Dig(_)
            | Task::Craft(_)
            | Task::Place(_)
            | Task::Stairs(_)
            | Task::Smelt(_)
            // >>> stash (issue 77)
            | Task::Stash(_)
            | Task::Brew(_)
            | Task::Fetch(_)
            // <<< stash
            | Task::Redig(_)
            | Task::Scoop(_)
            | Task::Cast(_)
            | Task::Enter(_)
            | Task::Escape(_)
            | Task::Boat(_)
            | Task::Swim(..)
            | Task::Defend(_)
            | Task::Eat(_)
            | Task::Hunt(_) => None,
            // >>> eyes
            Task::Throw(_) => None,
            // <<< eyes
            // >>> E5
            Task::Dragon(_) => None,
            // <<< E5
            Task::Give(_) => None, // barter (82)
            Task::ToLog(w) | Task::Explore(w) => Some(w),
        }
    }
}

pub use ledger::{Open, TaskCounts, TaskRecord};

/// What happened, with why: the planner's decisions as data (brain/ruststeve/design/brain-events.md).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PlanEvent {
    pub tick: u64,
    pub what: String,
    pub why: String,
}

/// The planner's state.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Plan {
    pub aim: Aim,
    pub task: Task,
    /// Where the planner began: distances for the aim count from here.
    pub origin: Option<[f64; 3]>,
    /// The log reached, once the aim is met.
    pub reached: Option<Cell>,
    /// Failed targets: until when they are refused, and how often they failed.
    pub refused: BTreeMap<Cell, (u64, u32)>,
    /// The explore heading, held across explores and turned a quarter on each failure.
    pub heading: f64,
    pub events: Vec<PlanEvent>,
    /// For the batch: walks started, how many failed and why, the longest stall of any walk,
    /// searches' expansions.
    pub walks: u64,
    /// Swings sent and swings that took health off a foe, over every fight (issue 16: the case
    /// file wrote 0 for both, so blaze wall 3's "0 swings" was no reading).
    #[serde(default)]
    pub swings_sent: u64,
    #[serde(default)]
    pub swings_landed: u64,
    pub failures: BTreeMap<String, u64>,
    pub longest_stall: u64,
    pub expanded: u64,
    /// The planner chooses again only from this tick (`RETRY_TICKS` after a failure).
    pub retry_at: u64,
    /// Failed walks since the last one done, and whether the planner has stopped.
    pub failed_in_row: u32,
    /// fx-late (#197): stairs failed Boxed since the last stair cut, and the shaft cells dug down
    /// from a ledge every heading was refused on since then.
    #[serde(default)]
    pub boxed_row: u32,
    #[serde(default)]
    pub boxed_shaft: u32,
    /// Dry level tunnels still owed after a boxed dig down near a water cut
    /// (config/goals.toml `boxed_tunnels`): `dig_toward` cuts them before the next stair.
    #[serde(default)]
    pub boxed_tunnels_left: u32,
    /// Failed crafts and places since the last one done: the barter's craft guard counts these,
    /// not every task's (issue 82 wall 27: the bastion search's failed legs reached
    /// `craft_fails_max` and 83 nuggets were never made into ingots).
    #[serde(default)]
    pub crafts_failed_in_row: u32,
    pub stuck: bool,
    /// Areas refused after a `NoPath`: their centre and until when.
    pub refused_areas: Vec<(Cell, u64)>,
    /// Targets whose stairs were cut by water (issue 259): later stairs near them keep dry.
    #[serde(default)]
    pub water_cuts: Vec<Cell>,
    /// Targets whose walks stopped getting closer (`NoProgress`), cleared on a relocation.
    pub stalled: Vec<Cell>,
    /// Where a `never_fight` mob was fled from, until when, and how far round it work waits.
    pub dangers: Vec<(Cell, u64, f64)>,
    /// The cast's site, kept while it is worked (issue 14c).
    #[serde(default)]
    pub site: Option<cast::Site>,
    /// Water fetched for the site in hand after a cast ran out of it (wall 43); at most
    /// `WATER_TRIPS`, then the site is given up as before.
    #[serde(default)]
    pub water_trips: u32,
    /// Lava fetched for the site in hand after its refill failed (wall 44), and whether a fetch
    /// is due before the cast resumes.
    #[serde(default)]
    pub lava_trips: u32,
    #[serde(default)]
    pub fetch_lava: bool,
    /// Walks toward lava taken for the site in hand (wall 47).
    #[serde(default)]
    pub fetch_walks: u32,
    /// When armour may next be put on (issue 16).
    #[serde(default)]
    pub equip_at: u64,
    /// When the next shelter block may be placed, and how many have been (spawner wall 3).
    #[serde(default)]
    pub shelter_at: u64,
    #[serde(default)]
    pub shelter_blocks: u32,
    /// Fortress-search wall 26 (#218): blocks placed for the sealed rest, and whether its close
    /// (or its giving up) was noted (`sealed_rest_step`).
    #[serde(default)]
    pub sealed_blocks: u32,
    #[serde(default)]
    pub sealed_noted: bool,
    /// When "no rest: nothing to heal with" may next be noted.
    #[serde(default)]
    pub unhealed_at: u64,
    /// When "meal kept: the last food is for a bar under 18" may next be noted (#218).
    #[serde(default)]
    pub floor_noted_at: u64,
    /// When "no fight post: hurt, no cover found" may next be noted.
    #[serde(default)]
    pub unposted_at: u64,
    /// No cover cell with a route was found: the search waits until this tick.
    #[serde(default)]
    pub cover_none_until: u64,
    /// Walks away from the spawner begun with 7 rods held.
    #[serde(default)]
    pub leave_tries: u32,
    /// The rod count last noted as held past `RODS_WANTED` for the brewing (wall 17's count).
    #[serde(default)]
    pub brew_rods_noted: i32,
    /// Issue 17: after the rods, on to an enderman (`endermen`; E3's state, one field).
    #[serde(default)]
    pub ender: endermen::EnderState,
    /// Origins of sites given up: no new site within `cast::GIVE_UP_RADIUS`.
    #[serde(default)]
    pub given_up_sites: Vec<Cell>,
    /// Explore targets reached, the newest `EXPLORED_KEPT`: a new explore never aims within
    /// `EXPLORED_NEAR` of one (clojurecraft's hunt never walks back over its ground; two bots
    /// cycled six targets a whole race looking for water: docs/problems/portal.md wall 3).
    #[serde(default)]
    pub explored: Vec<Cell>,
    // >>> wood explore (G2)
    /// The wood explore's legs begun, and the farthest the feet stood from `origin` on the
    /// plane when one began (`explore::wood_explore` notes both on every leg).
    #[serde(default)]
    pub explore_legs: u32,
    #[serde(default)]
    pub explore_reach: f64,
    // <<< wood explore (G2)
    /// fx-idle (#174): wood legs begun in a row without the farthest reach growing, and the reach
    /// when the run began (`explore::wood_explore`).
    #[serde(default)]
    pub wood_flat: (u32, f64),
    /// fx-idle (#174): the climb out begun by `wood_flat`, from this feet height; held till the
    /// feet stand under the open sky `WOOD_CLIMB_RISE` over it.
    #[serde(default)]
    pub wood_climb_from: Option<i32>,
    /// The lit portal's inside cell, once seen (issue 14c; issue 15 walks back to it).
    #[serde(default)]
    pub portal: Option<Cell>,
    /// Ranged foes a fight landed nothing on, and until when they are left alone (wall 30).
    pub ignored_foes: Vec<(i32, u64)>,
    /// gen-g4 wall 16: a shooter kind a fight found no way to, until when, and the health then.
    /// Every one of that kind out of a strike's reach is left alone meanwhile, while unhurt.
    #[serde(default)]
    pub no_way_hold: Option<(data::EntityKind, u64, f32)>,
    /// Events ever made (`events` keeps the last few): the shell records the new ones.
    pub event_count: u64,
    /// The task ledger (issue 16e): the serial `begin` gives each task, the one open, the records
    /// not yet taken by the shell, and the counts coverage reads.
    #[serde(default)]
    pub task_serial: u64,
    #[serde(default)]
    pub open: Option<Open>,
    #[serde(skip)]
    pub records: Vec<TaskRecord>,
    #[serde(default)]
    pub task_counts: TaskCounts,
    /// The "low on digs" note was made (once a run).
    #[serde(default)]
    pub low_digs_noted: bool,
    /// The kept log reserve changed a choice and was noted (lean-gate wall 8).
    #[serde(default)]
    pub log_reserve_noted: bool,
    /// The goal table (issue 10), for a goal aim.
    #[serde(skip)]
    pub table: Option<Arc<make::Table>>,
    // >>> keep (issue 77)
    /// The keep table (`plan::keep`): config/keep.toml, compiled in, parsed here.
    #[serde(skip)]
    pub keep: keep::Loaded,
    /// The "keep table unreadable" note was made (once a run).
    #[serde(default)]
    pub keep_noted: bool,
    /// The goal the needs planner's want lines were last written for, and the keys written.
    #[serde(default)]
    pub keep_wants: (String, Vec<String>),
    /// The same for each sub-planner's want lines, by `keep::Sub::name`.
    #[serde(default)]
    pub keep_sub_wants: std::collections::BTreeMap<String, (String, Vec<String>)>,
    // <<< keep
    /// A goal aim is met.
    #[serde(default)]
    pub met: bool,
    /// Digs and crafts done, and their failures by reason (in `failures`).
    #[serde(default)]
    pub digs: u64,
    #[serde(default)]
    pub crafts: u64,
    /// The trap counters the always-rows read, and escapes started (issue 12b).
    #[serde(default)]
    pub traps: escape::Traps,
    #[serde(default)]
    pub escapes: u64,
    /// #178: never-fought foes held after a standoff (id, until, the nearest it came, where a
    /// still one inside the blast reach stood), the holds begun and the holds broken.
    #[serde(default)]
    pub standoff_holds: Vec<(i32, u64, f64, Option<[f64; 3]>)>,
    #[serde(default)]
    pub standoffs: u64,
    #[serde(default)]
    pub standoff_breaks: u64,
    /// Defends begun under fire (#168): shot at with no other answer, a retreat to cover.
    #[serde(default)]
    pub under_fire: u64,
    /// Close-ins on a lone archer under fire (#168, `close_in`), and archers a close-in found
    /// no way to, until when (none is closed in on twice in that span).
    #[serde(default)]
    pub close_ins: u64,
    #[serde(default)]
    pub close_in_refused: Vec<(i32, u64)>,
    /// Fights on a lone archer at hand under its retreat line (`close_in::at_hand`).
    #[serde(default)]
    pub at_hands: u64,
    /// Leaves from a group of archers with a line (`close_in::group`), and the tick the next
    /// may begin.
    #[serde(default)]
    pub group_leaves: u64,
    #[serde(default)]
    pub group_retry_at: u64,
    /// The hold after fire (`fire_hold`, #168): (begun, a bow shooter last near), the holds
    /// begun, and the ticks held with no task.
    #[serde(default)]
    pub fire_hold: Option<(u64, u64)>,
    #[serde(default)]
    pub fire_holds: u64,
    /// A defend that ended behind a wall it placed (under-fire wall 9): the shooter, its kind,
    /// its cell, the tick, and whether the meal behind the wall was begun. The next choice eats,
    /// then leaves by a level tunnel away from the shooter (`wall_leave`).
    #[serde(default)]
    pub wall_left: Option<(i32, data::EntityKind, Cell, u64, bool)>,
    #[serde(default)]
    pub fire_held_ticks: u64,
    /// The clean flow (issue 16, Bridger 2026-11-22): wood and food stocked on the surface before
    /// the first descent; then, the kit made, back up under the open sky and stocked again before
    /// the cast (`world::stage::Stage::Ready`). Each is done once; the clocks bound the food hunt.
    #[serde(default)]
    pub stocked: bool,
    #[serde(default)]
    pub readied: bool,
    /// fx-ready (#167): the cast-first switch (config/route.toml `cast_first`), on the plan so a
    /// test of the second stocking can turn it off: with the kit whole on the lean route, no
    /// second stocking, straight to the descent and the cast.
    #[serde(default = "cast_first_default")]
    pub cast_first: bool,
    /// Armour after the kit (config/route.toml `armour_after_kit`, plan::armour): the switch, on
    /// the plan so a test can set it.
    #[serde(default = "armour_after_kit_default")]
    pub armour_after_kit: bool,
    /// The first tick the armour-after-kit row was chosen (its clock, config/armour.toml).
    #[serde(default)]
    pub armour_since: Option<u64>,
    /// The armour-after-kit row is done: made, or its clock ran out (noted once).
    #[serde(default)]
    pub armour_over: bool,
    /// The portal step's gate (config/route.toml `portal_gate`, plan::portal_gate): the switch,
    /// on the plan so a test can set it.
    #[serde(default = "portal_gate_default")]
    pub portal_gate: bool,
    /// What the gate keeps between ticks: each row's first tick and its end.
    #[serde(default)]
    pub gate: portal_gate::GateState,
    /// Ids of food animals already noted as seen and not hunted (the last `GAME_SEEN_KEPT`).
    #[serde(default)]
    pub game_seen: Vec<i32>,
    /// Ids of food animals noted "portal gate: food animal passed" (the last `GAME_SEEN_KEPT`).
    #[serde(default)]
    pub gate_passed_seen: Vec<i32>,
    /// fx-ready (#167): "cast first: logs before the descent" was noted.
    #[serde(default)]
    pub cast_logs_noted: bool,
    /// fx-ready (#167, wall 5): "remake refused: stone pickaxe" was noted since the spare row
    /// last began.
    #[serde(default)]
    pub spare_remake_noted: bool,
    /// The lean route's gate was noted once (config/route.toml).
    #[serde(default)]
    pub lean_noted: bool,
    /// The lean gate kept with its iron pickaxe gone was noted once (`world::stage::gear_passed`).
    #[serde(default)]
    pub lean_kept_noted: bool,
    #[serde(default)]
    pub provision_since: Option<u64>,
    /// #218 (wall 34): legs of the stocking's look for animals that gained no food since the last
    /// relocation, the food points held at the last leg, and the relocations made.
    #[serde(default)]
    pub animal_empty: u32,
    #[serde(default)]
    pub animal_food: i32,
    #[serde(default)]
    pub animal_moves: u32,
    #[serde(default)]
    pub animal_hops: u32,
    /// The relocation's own heading, set when it starts: the explore code turns `heading`
    /// between legs (sim probe 48771612804: hops at 90, 0 and 270 degrees walked a loop).
    #[serde(default)]
    pub animal_heading: f64,
    /// The cell the climb to the surface heads for, and how many headings were refused.
    #[serde(default)]
    pub surface_target: Option<Cell>,
    #[serde(default)]
    pub surface_tries: u8,
    /// Where the climb's headings were all refused (#193): the tries are per place, so they
    /// begin again once the bot stands `SURFACE_PLACE_SPAN` from there.
    #[serde(default)]
    pub surface_spent_at: Option<Cell>,
    /// Rungs the server refused, with the tick (#193): no walk lays a ladder there for
    /// `UNLADDERED_TICKS`, so a heading turned does not plan the same refused rung again.
    #[serde(default)]
    pub unladdered: BTreeMap<Cell, u64>,
    /// Feet cells where a bow shooter's arrow hit the bot, and the tick of the last one there
    /// (#175, `shot.rs`): walks keep clear of them for `shot::SHOT_MEMORY_TICKS`.
    #[serde(default)]
    pub shot_cells: Vec<(Cell, u64)>,
    /// The latest hit tick read by `learn_shots`.
    #[serde(default)]
    pub shot_seen: u64,
    /// When "arrows land, no shooter named" was last noted (#168, `defend::fire_unanswered`),
    /// and how often in the run.
    #[serde(default)]
    pub fire_unanswered_at: Option<u64>,
    #[serde(default)]
    pub fire_unanswered: u64,
    /// Under-fire defends on a shooter seen only past a partial block (#168).
    #[serde(default)]
    pub fire_thin: u64,
    /// Feet cells where a crowd of melee mobs hurt the bot (#171, `shot::learn_crowd`), and the
    /// tick of the last blow there: walks keep clear, and targets near them are refused.
    #[serde(default)]
    pub crowd_cells: Vec<(Cell, u64)>,
    /// When "crowd in view" may next be noted (#171, `shot::crowd_seen`).
    #[serde(default)]
    pub crowd_seen_noted_at: u64,
    /// The Nether kit (the `nether-kit` row: spare pickaxes and a table) was made, or could not
    /// be, before the portal was entered (blaze.md wall 18); `kit_row` is set while the needs
    /// planner is asked for that row.
    #[serde(default)]
    pub kit_done: bool,
    #[serde(skip)]
    kit_row: bool,
    /// Tasks begun for the kit: past `KIT_TASKS` it is given up.
    #[serde(default)]
    pub kit_tasks: u32,
    /// The last tick `kit_tasks` was counted in (potions.md wall 10).
    #[serde(default)]
    pub kit_tick: Option<u64>,
    /// #258: the highest feet cell's y at a kit task counted: a task that rose is a climb that
    /// is getting somewhere and is not counted against `KIT_TASKS`.
    #[serde(default)]
    pub kit_top: Option<i32>,
    /// #258: the kit tasks not counted for a rise.
    #[serde(default)]
    pub kit_rises: u64,
    /// #258: the kit's stairs tasks not counted.
    #[serde(default)]
    pub kit_stairs: u64,
    /// Spare pickaxes are being made (overworld-leg wall 2): the `nether-kit` row is worked
    /// until its pickaxes are held; not asked again before `spares_retry_at` once it could not be.
    #[serde(default)]
    pub sparing: bool,
    #[serde(default)]
    pub spares_retry_at: u64,
    /// 72b: ladders are being made (the `ladders` row), not asked again before
    /// `ladders_retry_at` once they could not be.
    #[serde(default)]
    pub laddering: bool,
    #[serde(default)]
    pub ladders_retry_at: u64,
    /// #171: a stone sword is being made ahead of the iron leg (the `stone-sword` row), not
    /// asked again before `sword_retry_at` once it could not be.
    #[serde(default)]
    pub swording: bool,
    #[serde(default)]
    pub sword_retry_at: u64,
    /// Legs of the lava hunt's own stairs cut so far: the spiral's next heading (wall 1).
    #[serde(default)]
    pub descent_legs: u32,
    /// The cook phase (overworld-leg wall 4): tasks begun for it, whether it is over (done or
    /// given up), and whether its end was noted.
    #[serde(default)]
    pub cook_tasks: u32,
    #[serde(default)]
    pub cook_over: bool,
    /// The way home's cook (issue 19d): set only around one `decide` call from Home's night in
    /// the hut, which then takes the cook row as the clean flow's cook phase does.
    #[serde(default)]
    pub home_cook: bool,
    /// A stack on the cursor since (no window, no click), and the stacks put down from it.
    #[serde(default)]
    pub cursor_since: Option<u64>,
    #[serde(default)]
    pub cursor_puts: u32,
    /// Stale clicks resynced by `click_watch` (#213).
    #[serde(default)]
    pub click_resyncs: u32,
    // >>> iron pickaxe (issue 83)
    /// The pickaxe kind last seen in the hand, noted at each change (lava-portal wall 2).
    #[serde(default)]
    pub pick_held: Option<data::ItemKind>,
    /// The cook site's iron pickaxe skipped for want of fuel, noted once.
    #[serde(default)]
    pub pick_fuel_noted: bool,
    // <<< iron pickaxe
    /// The cook walled in (wall 11): blocks placed for its hut, and whether the hut is done
    /// (closed, or none could be built).
    #[serde(default)]
    pub hut_blocks: u32,
    #[serde(default)]
    pub hut_done: bool,
    /// Furnaces pressed from junk stone (wall 12), and junk stacks picked up again after a drop:
    /// the kind, the count left after the drop, and when.
    #[serde(default)]
    pub pressed: u32,
    /// Far lava targets of the hunt with the nearest the feet came and the looks since that came
    /// no nearer (wall 13).
    #[serde(default)]
    pub lava_aims: Vec<(Cell, f64, u32)>,
    // >>> lava hunt (issue 83)
    /// The hunt's lava target, held until reached, refused or given up by its stalls
    /// (lava-portal wall 5).
    #[serde(default)]
    pub lava_hold: Option<cast::HuntHold>,
    // <<< lava hunt
    /// A table put down to press stone at, to be taken along after (wall 12).
    #[serde(default)]
    pub press_table: bool,
    /// The task running is a press (wall 12), its failures in a row, and the tick pressing may
    /// start again after `PRESS_FAILS` of them stopped it.
    #[serde(default)]
    pub press_task: bool,
    #[serde(default)]
    pub press_fails: u32,
    #[serde(default)]
    pub press_rest_until: u64,
    #[serde(default)]
    pub repickups: u32,
    #[serde(default)]
    pub dropped: Option<(data::ItemKind, i32, u64)>,
    /// Whether dusk has stopped the surface walks, noted (wall 16).
    #[serde(default)]
    pub dusk_noted: bool,
    /// When the pack was first seen with no main slot free (wall 10).
    #[serde(default)]
    pub full_since: Option<u64>,
    /// Whether `equip`'s drop rule (keep.toml, the bed's wool kept) had a stack to drop when it
    /// last looked: the full pack's wait holds only for that (potions.md wall 28).
    #[serde(default)]
    pub drop_due: bool,
    /// The full pack's start and drop state whose wait (or its skip) is noted, once each.
    #[serde(default)]
    pub full_noted: Option<(u64, bool)>,
    /// Heal-eats held back with the rods held on unsafe ground (potions.md wall 28), and when
    /// that may next be noted.
    #[serde(default)]
    pub heal_holds: u32,
    #[serde(default)]
    pub heal_hold_noted_at: u64,
    /// fx-late (#277): the heal pocket's state.
    #[serde(default)]
    pub heal_pocket: heal_pocket::HealPocket,
    /// fx-late (blaze defend): number-key swaps made with no main slot free.
    #[serde(default)]
    pub full_swaps: u32,
    /// The second stocking's look for animals is over: its walks failed `HUNT_WALK_FAILS` times
    /// running (overworld-leg wall 4: twelve failed walks cost a relocation, and six end the run).
    #[serde(default)]
    pub hunt_over: bool,
    /// Wall 27 of fortress-search: the day whose night the second stocking waited out, short of
    /// meat (one night a run).
    #[serde(default)]
    pub stock_night: Option<i64>,
    /// The feet cell the last leg of own stairs began from, and legs begun from it since: a leg
    /// that leaves the feet where they were made no way down (wall 1).
    #[serde(default)]
    pub own_from: Option<(Cell, u32)>,
    /// The last leg of own stairs begun (its feet cell and heading), the leg that led to the
    /// cell the feet are on, and a cell walked back to with the heading it must not take again
    /// (wall 9: a leg cut onto a ledge over a cave, every heading's floor air).
    #[serde(default)]
    pub own_leg: Option<(Cell, (i32, i32))>,
    #[serde(default)]
    pub own_into: Option<(Cell, (i32, i32))>,
    #[serde(default)]
    pub own_back: Option<(Cell, (i32, i32))>,
    /// fx-ready (#167, ready-wood.md wall 5): cells already walked back to from a ledge. The walk
    /// back is once a cell: race 48115460963's rs-l00-b02 walked back to (-7, 25, -140) and
    /// cut down onto the same ledge 209 times, 16,000 ticks to the cap.
    #[serde(default)]
    pub own_backed: Vec<Cell>,
    /// fx-ready (#167, ready-wood.md wall 6): where the last stairs down were boxed over a drop
    /// (`Stairs::over_drop`), and the cells already climbed out of, once a cell. Race
    /// 48129825984's rs-l01-b00 was boxed 529 times at (64, 7, 47/48), a cave under y 5, from
    /// 27,900 to its idle end.
    #[serde(default)]
    pub drop_boxed: Option<Cell>,
    #[serde(default)]
    pub drop_climbed: Vec<Cell>,
    /// fx-ready (#342 lane 7, ready-wood.md wall 6): after the climb out of a pocket boxed over
    /// a drop, where it was boxed, the climb's heading, and the stairs tasks up toward the sky left
    /// before the descent begins elsewhere (`DROP_BACK_HOPS`).
    #[serde(default)]
    pub drop_away: Option<(Cell, (i32, i32), u8)>,
    /// When the portal's food check first found the bot short, and whether it has said the bot
    /// goes in short (wall 3).
    #[serde(default)]
    pub portal_food_since: Option<u64>,
    #[serde(default)]
    pub portal_food_noted: bool,
    /// Meals eaten and hunts that ended in a kill (issue 12c); an eat or hunt row is not
    /// chosen again before `always_retry_at` after it failed, and animals a hunt failed on are
    /// refused until then too.
    #[serde(default)]
    pub meals: u64,
    #[serde(default)]
    pub kills: u64,
    #[serde(default)]
    pub always_retry_at: u64,
    /// A batch left cooking (issue 13b): the furnace, its result and how many. The planner goes
    /// back for it before anything else, and never mines for what is already in it.
    #[serde(default)]
    pub batch: Option<(Cell, data::ItemKind, i32)>,
    /// fx-gear: the fan's places, its batches left after a cut, and its counts (`fan`).
    #[serde(default)]
    pub fan: fan::FanState,
    #[serde(default)]
    pub smelts: u64,
    // >>> stash (issue 77): the home chest, the legs stashed for, a fetch due (`stash`).
    #[serde(default)]
    pub stash: stash::StashState,
    // <<< stash
    // >>> potions (issue 85): the drink under way, the brewing and the bottle detour (`brew`).
    #[serde(default)]
    pub potions: brew::Leg,
    // <<< potions
    // >>> structures (84): the structures seen and noted, the detours weighed, the trip in hand
    // (`structures`).
    #[serde(default)]
    pub structures: structures::StructuresState,
    // <<< structures (84)
    // >>> recovery (issue 81): the deaths judged and the trip back in hand (`recover`).
    #[serde(default)]
    pub recover: recover::RecoverState,
    // <<< recovery (issue 81)
    // >>> G4: the tool reserve's round (`reserve`).
    #[serde(default)]
    pub reserve: reserve::ReserveState,
    /// #258: the tick an idle bot last said why.
    #[serde(default)]
    pub idle_noted: u64,
    /// #187: choices that came to nothing and waited `RETRY_TICKS` before the next (`step_inner`).
    #[serde(default)]
    pub idle_waits: u64,
    /// #187: idle choices in a row (reset by any other choice).
    #[serde(default)]
    pub idle_run: u64,
    // <<< G4
    // >>> boats (73c): the boat gate's counts (`boat_leg`).
    #[serde(default)]
    pub boats: boat_leg::BoatState,
    // <<< boats (73c)
    /// Relocations made, and whether the next choice is one (issue 13b).
    #[serde(default)]
    pub relocations: u32,
    /// The block a dig-toward heads for, the nearest it has come, and cuts made without coming
    /// nearer (a progress invariant, issue 13b).
    #[serde(default)]
    pub toward: Option<(Cell, f64, u32)>,
    /// The bank `stairs_to_bank` last aimed at: `toward` is shared with every dig-toward (ore,
    /// logs, the lava hunt), and only a held bank takes a nearby bank as itself.
    #[serde(default)]
    pub bank_aim: Option<Cell>,
    /// The travel tunnel in hand: its target, route and the cells found bad
    /// (docs/problems/nether-tunnel.md).
    #[serde(default)]
    pub travel: tunnel::Travel,
    /// The same count for each cast landing looked at, the newest last (blaze.md wall 19: the
    /// site choice flipped between two landings and each flip forgot the other).
    #[serde(default)]
    pub landings: Vec<(Cell, f64, u32)>,
    /// The tick the next far search may run (A2, nether-walk.md): one costs tens of thousands
    /// of expansions, so it is run once, its route held by the walk, and not again for
    /// `walk::FAR_RETRY_TICKS`.
    #[serde(default)]
    pub far_search_at: u64,
    /// Far walks begun on a found route that failed, in a row: each doubles the wait before the
    /// next far search, so a route found and not walkable gives way to the tunnel (the model's
    /// lake: the same 50-cell route found and failed every 80 ticks for a whole run).
    #[serde(default)]
    pub far_fails: u32,
    /// The watchdog's mark: where the body was, how many items were held, the events made, and
    /// when (issue 13b).
    #[serde(default)]
    pub mark: Option<([f64; 3], i64, u64, u64)>,
    #[serde(default)]
    pub stalls: u64,
    /// Where the body has stood, every `TRAIL_EVERY` ticks, newest last: the way back out of a
    /// dead end (issue 13b).
    #[serde(default)]
    pub trail: Vec<[f64; 3]>,
    #[serde(default)]
    pub relocate: bool,
    /// Walks failed in a row with water beside the feet: the next relocation swims (wall 24).
    pub maroon: bool,
    /// fx-stall (#173): where the last relocation's swim began, and the swims in a row that
    /// ended within `SWIM_NOWHERE` blocks of it (a pocket of air over a lake: the swim ends
    /// "swum across" in place, 170 times in race 48700650329 lane 0).
    #[serde(default)]
    pub swim_from: Option<path::Cell>,
    #[serde(default)]
    pub swim_nowhere: u32,
    #[serde(default)]
    pub refused_prey: Vec<i32>,
    /// The animal whose hunt the water escape last cut, and how many times in a row
    /// (`hunt::water_cut`).
    #[serde(default)]
    pub hunt_water_cut: Option<(i32, u32)>,
    /// The shield's raise and lower, and what it met (docs/problems/shield.md).
    #[serde(default)]
    pub shield: shield::Shield,
    /// The shield made in the Nether from what is held: over (made, skipped or given up), the
    /// tasks begun for it, and set while the needs planner is asked for it alone.
    #[serde(default)]
    pub shield_done: bool,
    #[serde(default)]
    pub shield_tasks: u32,
    /// After the shield: cook rounds and table digs begun, and the whole stop over.
    #[serde(default)]
    pub shield_cooks: u32,
    #[serde(default)]
    pub shield_carries: u32,
    #[serde(default)]
    pub shield_over: bool,
    /// When "shield waits for safe ground" may next be noted.
    #[serde(default)]
    pub shield_wait_at: u64,
    /// Choices the shield row has waited by the arrival portal (config/shield.toml); 0 once clear.
    #[serde(default)]
    pub shield_off_portal: u32,
    #[serde(skip)]
    shield_only: bool,
    // >>> heading (E2, issue 17d): the heading held (docs/problems/heading.md).
    #[serde(default)]
    pub headed: Option<heading::Heading>,
    // <<< heading
    // >>> pearls (P3, issue 18e/f): the burrow and the hunt (docs/problems/pearls-hunt.md).
    #[serde(default)]
    pub pearls: pearls::PearlState,
    // <<< pearls
    // >>> barter (82): the barter's stand, gives and counts (docs/problems/barter.md).
    #[serde(default)]
    pub barter: barter::BarterState,
    // <<< barter
    // >>> base (P5, issue 18d): the forest base's steps.
    #[serde(default)]
    pub base: base::BaseState,
    // <<< base
    // >>> overland and stronghold (Q4, issue 19e/f, docs/problems/eyes-stronghold.md).
    #[serde(default)]
    pub overland: overland::OverlandState,
    #[serde(default)]
    pub stronghold: stronghold::StrongholdState,
    // <<< overland and stronghold
    // >>> eyes (Q3, issue 19c): the lines read, their fix, and the throws' record
    // (docs/problems/eyes-throw.md).
    #[serde(default)]
    pub fix: Option<eyes::Fix>,
    #[serde(default)]
    pub throws: Vec<eyes::Line>,
    #[serde(default)]
    pub eyes: eyes::EyeState,
    // <<< eyes
    // >>> E5 (issue 20g): the dragon's record, its death and the credits (docs/problems/end-dragon.md).
    #[serde(default)]
    pub dragon: dragon::DragonState,
    // <<< E5
    // >>> E2 (issue 20c/20d, docs/problems/end-portal.md): the End kit and the portal.
    #[serde(default)]
    pub end_portal: end_portal::EndPortalState,
    /// The dimension the last tick was in (`end_dimension_watch`).
    #[serde(default)]
    pub last_dimension: Option<String>,
    // <<< E2
    // >>> E4 (issue 20f): the crystals' state (docs/problems/end-crystals.md).
    #[serde(default)]
    pub spikes: spikes::SpikeState,
    // <<< E4
    // >>> E3 (issue 20e, docs/problems/end-island.md): the bunker's feet cell and the End's state.
    #[serde(default)]
    pub bunker: Option<[i32; 3]>,
    #[serde(default)]
    pub end: end::EndState,
    // <<< E3
    // >>> E8 (issue 20, the bow line, docs/problems/end-bow.md): the shot in hand and its counts.
    #[serde(default)]
    pub bow: bow::BowState,
    // <<< E8
    // >>> 76 (the bow against mobs, docs/problems/bow-mobs.md): the shot at a mob and its counts.
    #[serde(default)]
    pub volley: volley::VolleyState,
    // <<< 76
    // >>> 76 (bow_kit): the pre-Nether bow kit's clock, tries and notes (bow-mobs.md wall 1).
    #[serde(default)]
    pub bow_kit: bow_kit::BowKitState,
    // <<< 76
    // >>> seen (gen): blocks refused for an unseen open face, each said once (newest last).
    #[serde(default)]
    pub unseen_faces: Vec<Cell>,
    /// The seen rule's counts for the run's note (`close`): blocks refused, the ore the mine
    /// weighed by the source that saw it (each block once, `seen_ore_cells` the last
    /// `UNSEEN_KEPT`), and memory's admissions as the world last held them and at the run's
    /// first tick (a snapshot's resume counts from there).
    #[serde(default)]
    pub unseen_refused: u64,
    #[serde(default)]
    pub seen_ore: memory::sight::Admitted,
    #[serde(default)]
    pub seen_ore_cells: Vec<Cell>,
    #[serde(default)]
    pub seen_memory: memory::sight::Admitted,
    #[serde(default)]
    pub seen_memory_start: Option<memory::sight::Admitted>,
    // <<< seen (gen)
    // >>> sight (issue 76): entities a picker refused for want of sight, each noted once.
    #[serde(default)]
    pub unseen_targets: Vec<i32>,
    // <<< sight
    // >>> lane seed (gen): the run's tick seed, held for tie-breaks (`lane_seed`).
    #[serde(default)]
    pub lane: lane_seed::Draw,
    // <<< lane seed
    // >>> sprint (issue 56): the pace gate's state for the task in hand (`sprint::PaceState`).
    #[serde(default)]
    pub pace: sprint::PaceState,
    // <<< sprint
    // >>> iron search (gen): the strip, the caves taken and the counts
    // (docs/problems/iron-search.md).
    #[serde(default)]
    pub iron: iron::IronSearch,
    // <<< iron search (gen)
    // >>> food (78): the opening look for food and its progress invariant (`food::Look`).
    #[serde(default)]
    pub food_look: food::Look,
    // Wall 2: a hungry bot gone up from under rock for food (`food::Up`).
    #[serde(default)]
    pub food_up: food::Up,
    // <<< food (78)
    // >>> strafe (70): wall L1, returns to a foe's work site counted (`retreat_loop`).
    #[serde(default)]
    pub retreat: retreat_loop::RetreatLoop,
    // <<< strafe (70)
    // >>> #201: the last warden alarm noted (its tick), so each is noted once.
    #[serde(default)]
    pub warden_noted: u64,
    /// #168: the last trial alarm noted (its tick), so each is noted once.
    #[serde(default)]
    pub trial_noted: u64,
    // <<< #201
    // >>> strafe (70): a never-fight retreat with no sprint backs off facing its foe.
    #[serde(default)]
    pub facing: moves::RetreatFacing,
    // <<< strafe
    // >>> seeded (gen): the notes of a snapshot's seeded memory (`seeded_watch`).
    #[serde(default)]
    pub seeded: seeded::SeededNotes,
    // <<< seeded (gen)
    // >>> beds (79): the bed's wool, craft, night and morning (`bed::Beds`).
    #[serde(default)]
    pub beds: bed::Beds,
    // <<< beds (79)
    /// Acts made this tick, for the shell (`take_acts`).
    #[serde(skip)]
    acts: Vec<world::Act>,
    /// fx-gear (#207): a junk drop's click held one tick for its look (`toss`).
    #[serde(default)]
    pub toss: Option<toss::Held>,
}

impl Plan {
    pub fn new(aim: Aim) -> Self {
        Self {
            aim,
            task: Task::Idle,
            origin: None,
            reached: None,
            refused: BTreeMap::new(),
            heading: 0.0,
            events: Vec::new(),
            walks: 0,
            swings_sent: 0,
            swings_landed: 0,
            failures: BTreeMap::new(),
            longest_stall: 0,
            expanded: 0,
            retry_at: 0,
            failed_in_row: 0,
            boxed_row: 0,
            boxed_shaft: 0,
            boxed_tunnels_left: 0,
            crafts_failed_in_row: 0,
            stuck: false,
            refused_areas: Vec::new(),
            water_cuts: Vec::new(),
            stalled: Vec::new(),
            dangers: Vec::new(),
            site: None,
            water_trips: 0,
            lava_trips: 0,
            fetch_lava: false,
            fetch_walks: 0,
            equip_at: 0,
            shelter_at: 0,
            shelter_blocks: 0,
            sealed_blocks: 0,
            sealed_noted: false,
            unhealed_at: 0,
            floor_noted_at: 0,
            unposted_at: 0,
            cover_none_until: 0,
            leave_tries: 0,
            brew_rods_noted: 0,
            ender: endermen::EnderState::default(),
            given_up_sites: Vec::new(),
            explored: Vec::new(),
            explore_legs: 0,    // wood explore (G2)
            explore_reach: 0.0, // wood explore (G2)
            wood_flat: (0, 0.0),
            wood_climb_from: None,
            portal: None,
            ignored_foes: Vec::new(),
            no_way_hold: None,
            event_count: 0,
            task_serial: 0,
            open: None,
            records: Vec::new(),
            task_counts: TaskCounts::default(),
            low_digs_noted: false,
            log_reserve_noted: false,
            table: None,
            // >>> keep (issue 77)
            keep: keep::Loaded::compiled(),
            keep_noted: false,
            keep_wants: (String::new(), Vec::new()),
            keep_sub_wants: std::collections::BTreeMap::new(),
            // <<< keep
            met: false,
            digs: 0,
            crafts: 0,
            traps: escape::Traps::default(),
            escapes: 0,
            standoff_holds: Vec::new(), // #178
            standoffs: 0,
            standoff_breaks: 0,
            under_fire: 0, // #168
            close_ins: 0,
            at_hands: 0,
            group_leaves: 0,
            group_retry_at: 0,
            close_in_refused: Vec::new(),
            fire_hold: None,
            fire_holds: 0,
            wall_left: None,
            fire_held_ticks: 0,
            stocked: false,
            readied: false,
            cast_first: cast_first_default(),
            armour_after_kit: armour_after_kit_default(),
            armour_since: None,
            armour_over: false,
            portal_gate: portal_gate_default(),
            gate: portal_gate::GateState::default(),
            game_seen: Vec::new(),
            gate_passed_seen: Vec::new(),
            cast_logs_noted: false,
            spare_remake_noted: false,
            lean_noted: false,
            lean_kept_noted: false,
            kit_done: false,
            kit_row: false,
            kit_tasks: 0,
            kit_tick: None,
            kit_top: None,
            kit_rises: 0,
            kit_stairs: 0,
            sparing: false,
            spares_retry_at: 0,
            laddering: false,
            swording: false,
            sword_retry_at: 0,
            ladders_retry_at: 0,
            descent_legs: 0,
            portal_food_since: None,
            portal_food_noted: false,
            cook_tasks: 0,
            cook_over: false,
            home_cook: false,
            cursor_since: None,
            cursor_puts: 0,
            click_resyncs: 0,
            // >>> iron pickaxe (issue 83)
            pick_held: None,
            pick_fuel_noted: false,
            // <<< iron pickaxe
            hut_blocks: 0,
            hut_done: false,
            full_since: None,
            drop_due: false,
            full_noted: None,
            heal_holds: 0,
            heal_pocket: heal_pocket::HealPocket::default(),
            full_swaps: 0,
            heal_hold_noted_at: 0,
            dusk_noted: false,
            pressed: 0,
            press_task: false,
            press_fails: 0,
            press_rest_until: 0,
            lava_aims: Vec::new(),
            // >>> lava hunt (issue 83)
            lava_hold: None,
            // <<< lava hunt
            press_table: false,
            repickups: 0,
            dropped: None,
            hunt_over: false,
            stock_night: None,
            own_from: None,
            own_leg: None,
            own_into: None,
            own_back: None,
            own_backed: Vec::new(),
            drop_boxed: None,
            drop_climbed: Vec::new(),
            drop_away: None,
            provision_since: None,
            animal_empty: 0,
            animal_food: 0,
            animal_moves: 0,
            animal_hops: 0,
            animal_heading: 0.0,
            surface_target: None,
            surface_tries: 0,
            surface_spent_at: None,
            unladdered: BTreeMap::new(),
            shot_cells: Vec::new(),
            shot_seen: 0,
            fire_unanswered_at: None,
            fire_unanswered: 0,
            fire_thin: 0,
            crowd_cells: Vec::new(),
            crowd_seen_noted_at: 0,
            meals: 0,
            kills: 0,
            always_retry_at: 0,
            batch: None,
            fan: fan::FanState::default(),
            smelts: 0,
            // >>> stash (issue 77)
            stash: stash::StashState::default(),
            // <<< stash
            // >>> potions (issue 85)
            potions: brew::Leg::new(),
            // <<< potions
            // >>> structures (84)
            structures: structures::StructuresState::default(),
            // >>> G4
            reserve: reserve::ReserveState::default(),
            idle_noted: 0,
            idle_waits: 0,
            idle_run: 0,
            boats: boat_leg::BoatState::default(), // boats (73c)
            // <<< G4
            // <<< structures (84)
            recover: recover::RecoverState::default(), // recovery (issue 81)
            relocations: 0,
            toward: None,
            bank_aim: None,
            travel: tunnel::Travel::default(),
            landings: Vec::new(),
            far_search_at: 0,
            far_fails: 0,
            mark: None,
            stalls: 0,
            trail: Vec::new(),
            relocate: false,
            maroon: false,
            swim_from: None,
            swim_nowhere: 0,
            refused_prey: Vec::new(),
            hunt_water_cut: None,
            shield: shield::Shield::default(),
            shield_done: false,
            shield_tasks: 0,
            shield_cooks: 0,
            shield_carries: 0,
            shield_over: false,
            shield_wait_at: 0,
            shield_off_portal: 0,
            shield_only: false,
            // >>> heading (E2)
            headed: None,
            // <<< heading
            // >>> pearls
            pearls: pearls::PearlState::default(),
            // <<< pearls
            // >>> barter (82)
            barter: barter::BarterState::default(),
            // <<< barter
            // >>> base
            base: base::BaseState::default(),
            // <<< base
            // >>> overland and stronghold (Q4)
            overland: overland::OverlandState::default(),
            stronghold: stronghold::StrongholdState::default(),
            // <<< overland and stronghold
            // >>> eyes
            fix: None,
            throws: Vec::new(),
            eyes: eyes::EyeState::default(),
            // <<< eyes
            // >>> E5
            dragon: dragon::DragonState::default(),
            // <<< E5
            // >>> E2
            end_portal: end_portal::EndPortalState::default(),
            last_dimension: None,
            // <<< E2
            // >>> E4
            spikes: spikes::SpikeState::default(),
            // <<< E4
            // >>> E3
            bunker: None,
            end: end::EndState::default(),
            // <<< E3
            // >>> E8
            bow: bow::BowState::default(),
            // <<< E8
            // >>> 76
            volley: volley::VolleyState::default(),
            // <<< 76
            // >>> 76 (bow_kit)
            bow_kit: bow_kit::BowKitState::default(),
            // <<< 76
            // >>> seen (gen)
            unseen_faces: Vec::new(),
            unseen_refused: 0,
            seen_ore: memory::sight::Admitted::default(),
            seen_ore_cells: Vec::new(),
            seen_memory: memory::sight::Admitted::default(),
            seen_memory_start: None,
            // <<< seen (gen)
            // >>> sight (issue 76)
            unseen_targets: Vec::new(),
            // <<< sight
            // >>> lane seed (gen)
            lane: lane_seed::Draw::default(),
            // <<< lane seed
            // >>> sprint
            pace: sprint::PaceState::default(),
            // <<< sprint
            // >>> iron search (gen)
            iron: iron::IronSearch::default(),
            // <<< iron search (gen)
            // >>> food (78)
            food_look: food::Look::default(),
            food_up: food::Up::default(),
            // <<< food (78)
            retreat: retreat_loop::RetreatLoop::default(), // strafe (70)
            trial_noted: 0,                                // #168
            warden_noted: 0,                               // #201
            facing: moves::RetreatFacing::default(),       // strafe (70)
            // >>> seeded (gen)
            seeded: seeded::SeededNotes::default(),
            // <<< seeded (gen)
            beds: bed::Beds::default(), // beds (79)
            acts: Vec::new(),
            toss: None,
        }
    }

    /// A planner for a goal aim, with the goal table.
    pub fn with_table(aim: Aim, table: Arc<make::Table>) -> Self {
        let mut p = Self::new(aim);
        p.table = Some(table);
        p
    }

    // >>> exact resume (repro-snap)
    /// A planner resumed from a snapshot's `plan.rsw` (`race --exact`): the saved state whole,
    /// task, refusals, retry timers and counters, so the bot continues the task it had instead
    /// of choosing afresh. The parts never saved (the goal and keep tables, this tick's acts and
    /// unwritten records) come from `fresh`, a planner made for the same run.
    pub fn resumed(saved: Plan, fresh: Plan) -> Self {
        Self {
            table: fresh.table,
            keep: fresh.keep,
            records: Vec::new(),
            acts: Vec::new(),
            ..saved
        }
    }
    // <<< exact resume

    /// After a death and a respawn (the marathon's revive): drop the task in hand, whose targets
    /// were where the body was, and say so; the aim and what memory holds carry on.
    pub fn revived(&mut self, tick: u64, killer: &str, deaths: u32) {
        self.task = Task::Idle;
        self.retry_at = tick;
        self.failed_in_row = 0;
        // >>> stash (issue 77): what is wanted is fetched from the home chest.
        self.stash.fetch_due = true;
        // <<< stash
        self.beds.respawn_due = true; // beds (79)
        self.note(
            tick,
            format!("died ({killer}) and respawned"),
            format!("death {deaths}; the aim carries on, the drops judged for recovery (issue 81)"),
        );
    }

    /// The aim is met, or the planner has stopped.
    pub fn finished(&self) -> bool {
        self.reached.is_some() || self.met || self.stuck
    }

    /// The acts made since the last call, in order: the shell sends them.
    pub fn take_acts(&mut self) -> Vec<world::Act> {
        std::mem::take(&mut self.acts)
    }

    fn note(&mut self, tick: u64, what: String, why: String) {
        // >>> home: the way home keeps the bridge blocks it lays, to dig back when stranded.
        if self.ender.phase == endermen::EnderPhase::Home
            && let Some(c) = what
                .strip_prefix("bridge block laid at ")
                .and_then(home::parse_cell)
        {
            self.ender.home.laid.push(c);
            if self.ender.home.laid.len() > home::LAID_KEPT {
                self.ender.home.laid.remove(0);
            }
        }
        // <<< home
        self.events.push(PlanEvent { tick, what, why });
        self.event_count += 1;
        if self.events.len() > EVENTS_KEPT {
            self.events.remove(0);
        }
    }

    /// The events made since `seen` of them were taken, oldest first.
    pub fn events_since(&self, seen: u64) -> &[PlanEvent] {
        let new = usize::try_from(self.event_count.saturating_sub(seen)).unwrap_or(usize::MAX);
        let from = self.events.len().saturating_sub(new);
        self.events.get(from..).unwrap_or_default()
    }

    /// Why the current task runs, for the case file and the live stream.
    pub fn why(&self) -> String {
        self.last_task_event()
            .map_or_else(|| "no task yet".to_owned(), |e| e.why.clone())
    }

    /// The newest event about the task, not its pace: what the bot is doing, for the case
    /// file's "doing" and the progress rows. The pace gate's notes (`sprint::is_note`) come
    /// after the task's own event and are skipped.
    pub fn last_task_event(&self) -> Option<&PlanEvent> {
        self.events.iter().rev().find(|e| !sprint::is_note(&e.what))
    }

    /// One tick: the controls to press. The world is read, never changed. Every task begun or
    /// dropped in the tick goes into the task ledger (issue 16e).
    pub fn step(&mut self, w: &World) -> Controls {
        let notes_before = self.event_count;
        // >>> seen (gen): memory's admissions by source, for the run's count note.
        self.seen_memory = w.memory.admitted();
        self.seen_memory_start.get_or_insert(self.seen_memory);
        // <<< seen (gen)
        // >>> lane seed (gen)
        self.lane_seed_watch(w);
        // <<< lane seed
        // >>> seeded (gen)
        self.seeded_watch(w);
        // <<< seeded (gen)
        // >>> beds (79): where a respawn put the body, against the bed's respawn point.
        self.bed_respawn_watch(w);
        // <<< beds (79)
        // >>> shield (docs/problems/shield.md): the one call site of `plan::shield`. The defend's
        // swing count before the tick: a strike the raised shield drops is given back.
        let swings_before = self.swing_count();
        let acts_before = self.acts.len();
        self.learn_shots(w, w.session.server_ticks);
        self.learn_crowd(w, w.session.server_ticks);
        self.note_fire_unanswered(w, w.session.server_ticks);
        let c = self.step_inner(w);
        // fx-late (blaze defend): `hold::toward`'s number-key swaps with no main slot free,
        // counted, the first and every tenth noted.
        let full_main = (9i16..=35).all(|m| w.inventory.slots.contains_key(&m));
        if full_main {
            let swaps: Vec<i16> = self.acts[acts_before.min(self.acts.len())..]
                .iter()
                .filter_map(|a| match a {
                    world::Act::Click { slot, mode: 2, .. } if (9..=35).contains(slot) => {
                        Some(*slot)
                    }
                    _ => None,
                })
                .collect();
            for slot in swaps {
                self.full_swaps += 1;
                if self.full_swaps % 10 == 1 {
                    self.note(
                        w.session.server_ticks,
                        format!("full pack: number-key swap from slot {slot}"),
                        format!(
                            "no main slot free: no cursor; {} in the run",
                            self.full_swaps
                        ),
                    );
                }
            }
        }
        self.cursor_watch(w);
        self.click_watch(w);
        // >>> iron pickaxe (issue 83): the pickaxe in the hand, noted at each change.
        self.pick_watch(w);
        // <<< iron pickaxe
        self.count_repickup(w);
        // fx-gear (#207): a drop's click waits a tick for a look along an open heading.
        let c = self.toss_gate(w, c);
        // >>> pumpkin (issue 80c): the switch off on every tick; `equip` rarely runs in the End.
        self.pumpkin_switch_off(w, w.session.server_ticks);
        // <<< pumpkin
        let c = self.shield_step(w, c, swings_before);
        // <<< shield
        // >>> E5 (issue 20g): no walk steps into a breath's reach; it waits (`breath_ahead`).
        let c = self.breath_ahead(w, c);
        // <<< E5
        // >>> E3 (issue 20e): in the End a look no act asked for is straight down.
        let c = self.end_gaze(w, c);
        // <<< E3
        // Never stare (issue 17e): every look the planner sends leaves here, kept off endermen.
        let c = self.keep_look(w, c);
        self.track(w.session.server_ticks, notes_before);
        // >>> sprint (issue 56): the pace gate, last, on the controls as sent. Its notes come after
        // `track`, so they are never read as a task's reason.
        let c = self.pace_gate(w, c);
        // <<< sprint
        // >>> strafe (70): a never-fight retreat the gate left walking faces its foe
        // (`moves`); after the gate, so it reads the verdict.
        self.retreat_facing(w, c)
        // <<< strafe
    }

    /// Arrows land and the under-fire check names no shooter: said with what the check sees,
    /// at most once in `defend::UNDER_FIRE_TICKS` (#168).
    fn note_fire_unanswered(&mut self, w: &World, tick: u64) {
        if self
            .fire_unanswered_at
            .is_some_and(|at| tick < at + defend::UNDER_FIRE_TICKS)
        {
            return;
        }
        let Some(rules) = self.table.as_ref().map(|t| t.survival.clone()) else {
            return;
        };
        let Some(why) = defend::fire_unanswered(w, &rules) else {
            return;
        };
        self.fire_unanswered_at = Some(tick);
        self.fire_unanswered += 1;
        self.note(
            tick,
            "arrows land, no shooter named".to_owned(),
            format!(
                "{why}; task {}; {} in the run",
                self.task.name(),
                self.fire_unanswered
            ),
        );
    }

    // >>> lane seed (gen)
    /// The first non-zero tick seed is held for the run, and the ties it breaks once a run are
    /// broken then: the explore heading's first quarter (only while the heading is still the
    /// default 0, so a heading a task already set is kept) and the turn's side. Noted once, with
    /// whether each changed from the old default (`lane_seed::DEFAULT_START`).
    fn lane_seed_watch(&mut self, w: &World) {
        let Some(start) = self.lane.from_tick(w.seed) else {
            return;
        };
        let heading_free = self.heading == lane_seed::DEFAULT_START.heading;
        if heading_free {
            self.heading = start.heading;
        }
        let said = |changed: bool| if changed { "changed" } else { "the default" };
        self.note(
            w.ticks,
            format!(
                "tie broken by the lane seed: explore heading starts at {}, turns of {}",
                self.heading, start.turn
            ),
            format!(
                "seed {:#018x}; heading {} ({}), turn {}",
                self.lane.seed.unwrap_or(0),
                if heading_free {
                    said(start.heading != lane_seed::DEFAULT_START.heading)
                } else {
                    "held"
                },
                start.heading,
                said(start.turn != lane_seed::DEFAULT_START.turn),
            ),
        );
    }

    /// The heading turned a quarter, to the lane seed's side (+90 with no seed).
    fn turned(&self) -> f64 {
        (self.heading + self.lane.turn()) % 360.0
    }
    // <<< lane seed

    /// A click unanswered for `CLICK_STALE_TICKS`: window 0 asked for again (a full resend moves
    /// the state id, which answers it), noted. Race 47953082320 lane 0: a number-key swap of two
    /// stone pickaxes of 131 uses drew no reply; no strike, hold or seal block went out for
    /// 23,000 ticks with an angry enderman at the mouth.
    fn click_watch(&mut self, w: &World) {
        let Some(c) = w.click else {
            return;
        };
        let waited = w.ticks.saturating_sub(c.at_tick);
        if waited < CLICK_STALE_TICKS || self.acts.contains(&world::Act::Resync) {
            return;
        }
        self.click_resyncs += 1;
        self.acts.insert(0, world::Act::Resync);
        self.note(
            w.session.server_ticks,
            "resync an unanswered click".to_owned(),
            format!(
                "slot {} of window {} unanswered {waited} ticks; {} in the run",
                c.slot, c.window, self.click_resyncs
            ),
        );
    }

    /// A stack left on the cursor with no window and no click pending for `CURSOR_STUCK_TICKS` is
    /// put down in a free main slot (else the window is asked for again), noted: every task
    /// begins with an empty cursor (race 45715674818 lane 0: netherrack 33 on the cursor, a
    /// tunnel's stairs at (418, 40, 158) stood 1,200 ticks twice with no dig begun).
    fn cursor_watch(&mut self, w: &World) {
        let tick = w.session.server_ticks;
        let Some((kind, n)) = w.inventory.carried else {
            self.cursor_since = None;
            return;
        };
        if w.window.is_some() || w.click.is_some() {
            return;
        }
        let since = *self.cursor_since.get_or_insert(tick);
        let stuck = tick.saturating_sub(since);
        // fx-late: a task that acts every tick (a dig) left the cursor alone forever: twice the
        // wait, and the put-down goes ahead of the task's acts (race 47818249291 lane 1: a stone
        // pickaxe on the cursor from 6,120 with a slot free, a shaft and 14 stairs tasks of
        // "1 digs begun" to past 24,000).
        let ahead = stuck >= 2 * CURSOR_STUCK_TICKS && !self.acts.is_empty();
        if stuck < CURSOR_STUCK_TICKS || (!self.acts.is_empty() && !ahead) {
            return;
        }
        self.cursor_since = None;
        self.cursor_puts += 1;
        let act = match hold::put_down_slot(w) {
            Some(slot) => world::Act::Click {
                slot,
                button: 0,
                mode: 0,
            },
            None => world::Act::Resync,
        };
        self.note(
            tick,
            format!("cursor put down ({kind:?} {n})"),
            format!(
                "on the cursor {} ticks with no window and no click; {act:?}; {} in the run{}",
                stuck,
                self.cursor_puts,
                if ahead {
                    "; ahead of the task's acts"
                } else {
                    ""
                }
            ),
        );
        if ahead {
            self.acts.insert(0, act);
        } else {
            self.acts.push(act);
        }
    }

    // >>> iron pickaxe (issue 83)
    /// The pickaxe in the hand, noted once at each change of its kind (lava-portal wall 2): the
    /// dig's own choice (`data::dig::best_tool`) takes the fastest held, so this says when an
    /// iron pickaxe cuts over a stone one, and with the stairs' task ticks and the "tool broke"
    /// facts it counts digs and pickaxes on the leg.
    fn pick_watch(&mut self, w: &World) {
        let picks = data::generated::tags::item_tag("pickaxes").unwrap_or(&[]);
        let Some(kind) = hold::held_item(w).filter(|k| picks.contains(k)) else {
            return;
        };
        if self.pick_held == Some(kind) {
            return;
        }
        let was = self.pick_held.replace(kind);
        let slot = 36 + i16::from(w.held);
        let uses = w
            .inventory
            .uses_left(slot)
            .map_or_else(|| "?".to_owned(), |u| u.to_string());
        let others: Vec<&str> = picks
            .iter()
            .filter(|k| **k != kind && craft::count(w, **k) > 0)
            .filter_map(|k| k.name())
            .collect();
        let name = kind.name().unwrap_or("pickaxe");
        self.note(
            w.session.server_ticks,
            format!("pickaxe in hand: {name}"),
            format!(
                "{uses} uses left; was {}; other pickaxes held: {}",
                was.and_then(|k| k.name()).unwrap_or("none"),
                if others.is_empty() {
                    "none".to_owned()
                } else {
                    others.join(", ")
                }
            ),
        );
    }
    // <<< iron pickaxe

    /// A junk stack dropped and its kind back by `REPICKUP_JUMP` or more at once within
    /// `REPICKUP_TICKS`: a
    /// pick-up of the drop, noted and counted (overworld-leg wall 12; the run's count is to be 0).
    fn count_repickup(&mut self, w: &World) {
        let Some((kind, left, at)) = self.dropped else {
            return;
        };
        let tick = w.session.server_ticks;
        if tick.saturating_sub(at) > REPICKUP_TICKS {
            self.dropped = None;
            return;
        }
        // `left` is negative until the drop shows (minus one less the count it must fall to); then the
        // lowest count seen since. A stack back in one look, not a block or two dug since (a
        // stair's digs come one by one), is the drop picked up again.
        let now = craft::count(w, kind);
        if left < 0 {
            if now < -left {
                self.dropped = Some((kind, now, at));
            }
            return;
        }
        if now < left + REPICKUP_JUMP {
            self.dropped = Some((kind, now.min(left), at));
            return;
        }
        {
            self.dropped = None;
            self.repickups += 1;
            self.note(
                tick,
                format!("junk picked up again: {kind:?}"),
                format!(
                    "{now} held, {left} after the drop {} ticks before; {} in the run",
                    tick.saturating_sub(at),
                    self.repickups
                ),
            );
        }
    }

    /// The shield row waits while a portal block is near (plan::shield_arrival): by a portal no
    /// table or furnace is placed, so the row's place failed NoRoom where the bot arrived. The
    /// first wait is noted; the leg goes on and the row begins once clear.
    fn shield_waits_portal(&mut self, w: &World, row: bool, tick: u64) -> bool {
        let rules = shield_arrival::ArrivalRules::compiled();
        if rules.portal_clear <= 0 || !row || self.shield_tasks > 0 {
            return false;
        }
        let Some(body) = w.body else {
            return false;
        };
        let feet = path::feet_cell(body.pos);
        let near = shield_arrival::portal_near(w, feet, rules.portal_clear);
        if !shield_arrival::waits(row, self.shield_tasks > 0, near.is_some(), &rules) {
            if self.shield_off_portal > 0 {
                self.note(
                    tick,
                    "shield: clear of the portal".to_owned(),
                    format!(
                        "at {feet:?} after {} waits: the row begins",
                        self.shield_off_portal
                    ),
                );
                self.shield_off_portal = 0;
            }
            return false;
        }
        if self.shield_off_portal == 0 {
            self.note(
                tick,
                "shield waits: by the portal".to_owned(),
                format!(
                    "a portal block at {near:?} within {} of the feet {feet:?}: no table or furnace goes down there; the leg goes on",
                    rules.portal_clear
                ),
            );
        }
        self.shield_off_portal = self.shield_off_portal.saturating_add(1);
        true
    }

    /// A shield made in the Nether from what the bot holds (docs/problems/shield.md): a real bot
    /// that came through its portal before the kit made shields holds raw iron, a log or two and
    /// a table, which is one shield. The needs planner is asked for the shield row alone, work
    /// where the bot stands only (`decide` ends it on anything else), at most `SHIELD_TASKS`
    /// tasks; then the table is taken along again.
    fn nether_shield(&mut self, w: &World, origin: [f64; 3], tick: u64) -> Option<Task> {
        if self.shield_over {
            return None;
        }
        // Never beside a spawner or in a shooter's sight: the shield waits for safe ground (the
        // travel tunnel, a rest out of sight beyond the spawner's range), and the leg goes on.
        if !self.shield_done
            && let Some(why) = cover::unsafe_to_work(w)
        {
            if tick >= self.shield_wait_at {
                self.shield_wait_at = tick + FAILURE_MEMORY_TICKS;
                self.note(
                    tick,
                    "shield waits for safe ground".to_owned(),
                    format!("{why}; made where neither holds"),
                );
            }
            return None;
        }
        if !self.shield_done {
            // Only a bot holding no shield begins: one made at the surface is never made again.
            let row = if self.shield_tasks == 0 {
                shield::nether_row(&held(w))
            } else {
                shield::kit_row(&held(w))
            };
            // fx-nether (fortress-search.md wall 21): the crafts need a main slot free. Race
            // 47726290416 resumed 8 bots at a fortress with 0 free slots (1,024 netherrack); each
            // failed 12 plank crafts StaleWindow, and "stuck" ended all 8 runs at tick 1,960. A
            // stack dropped to free one (Q8's way home) was picked up again where the bot stood
            // and dropped again every choice (race 47732269469 b00, 2,000 ticks), so with no slot
            // free the shield is given up and the leg goes on.
            let full = row.is_some() && base::free_slots(w) == 0;
            if full {
                self.travel.shield_full += 1;
                self.note(
                    tick,
                    "shield given up: no main slot free".to_owned(),
                    format!(
                        "after {} shield tasks; the crafts would fail StaleWindow",
                        self.shield_tasks
                    ),
                );
            }
            if !full && self.shield_waits_portal(w, row.is_some(), tick) {
                return None;
            }
            if !full && row.is_some() && self.shield_tasks < SHIELD_TASKS {
                self.shield_tasks += 1;
                if self.shield_tasks == 1 {
                    self.note(
                        tick,
                        format!("make a shield here ({})", row.unwrap_or_default()),
                        "iron and wood for one are held; none of the kit's is".to_owned(),
                    );
                }
                self.kit_row = true;
                self.shield_only = true;
                let t = self.decide(w, origin, tick);
                self.kit_row = false;
                self.shield_only = false;
                if !self.shield_done {
                    return Some(t);
                }
            }
            self.shield_done = true;
            if self.shield_tasks > 0 {
                self.note(
                    tick,
                    format!(
                        "shield making over: {} held after {} tasks",
                        craft::count(w, data::ItemKind::Shield),
                        self.shield_tasks
                    ),
                    "cook what the fuel left allows, then on to the fortress".to_owned(),
                );
            }
        }
        // Nothing was made here: no furnace or table of this bot's stands near.
        if self.shield_tasks == 0 {
            self.shield_over = true;
            return None;
        }
        // The furnace stands: the held raw meat cooked with the fuel left, a round or two (a
        // round ends at the first fuel kind's end only when the smelt cannot refuel).
        if self.shield_cooks < SHIELD_COOKS {
            self.shield_cooks += 1;
            if let Some(t) = self.cook_held(w, tick) {
                return Some(t);
            }
            self.shield_cooks = SHIELD_COOKS;
        }
        // Then the table is taken along again, with a bound on the digs for it.
        self.shield_carries += 1;
        if self.shield_carries <= SHIELD_CARRIES
            && let Some(t) = self.carry_table(w, tick)
        {
            return Some(t);
        }
        self.shield_over = true;
        self.note(
            tick,
            format!(
                "shield stop over: {} shield, {} cooked food, {} tables held",
                craft::count(w, data::ItemKind::Shield),
                shield::COOKED
                    .iter()
                    .map(|k| craft::count(w, *k))
                    .sum::<i32>(),
                craft::count(w, data::ItemKind::CraftingTable)
            ),
            "on to the fortress".to_owned(),
        );
        None
    }

    /// A smelt of the raw meat held at the furnace near, as far as the fuel held burns
    /// (`shield::cook_choice`), or `None`.
    fn cook_held(&mut self, w: &World, tick: u64) -> Option<Task> {
        let counts = held(w);
        let (r, count) = shield::cook_choice(&counts)?;
        let Some(f) = self.near_block(w, data::BlockKind::Furnace, tick) else {
            self.note(
                tick,
                "no cooking: no furnace near".to_owned(),
                format!("{count} {} would cook", r.id),
            );
            return None;
        };
        let sm = smelt::Smelt::new(w, f, r, count, tick)?;
        self.note(
            tick,
            format!("cook {count} for {} at {f:?}", r.id),
            format!(
                "raw meat held and {} ticks of fuel left after the shield",
                shield::fuel_ticks_held(&counts)
            ),
        );
        Some(Task::Smelt(Box::new(sm)))
    }

    /// The shield over whatever the tick chose: a held shield goes to the off hand; with a
    /// fireball coming or a blaze about to shoot it is raised, and while it is up the bot strikes
    /// nothing and walks slowed, toward the threat only (`shield::controls`: what a client using
    /// an item can do). An escape, a meal or any work of the hands comes first.
    fn shield_step(
        &mut self,
        w: &World,
        c: Controls,
        swings_before: Option<shield::SwingCount>,
    ) -> Controls {
        let tick = w.ticks;
        if self.acts.is_empty()
            && tick >= self.equip_at
            && let Some((slot, act)) = shield::to_off_hand(w)
        {
            self.equip_at = tick + EQUIP_TICKS;
            self.acts.push(act);
            self.note(
                tick,
                format!("shield to the off hand from slot {slot}"),
                "a shield held, the off hand without one".to_owned(),
            );
            return c;
        }
        let task_free = match &self.task {
            Task::Defend(_) | Task::Idle | Task::ToLog(_) | Task::Explore(_) => true,
            Task::Escape(_)
            | Task::Eat(_)
            | Task::Hunt(_)
            | Task::Dig(_)
            | Task::Craft(_)
            | Task::Place(_)
            | Task::Stairs(_)
            | Task::Smelt(_)
            // >>> stash (issue 77)
            | Task::Stash(_)
            | Task::Brew(_)
            | Task::Fetch(_)
            // <<< stash
            | Task::Redig(_)
            | Task::Scoop(_)
            | Task::Cast(_)
            | Task::Enter(_)
            // >>> eyes
            | Task::Throw(_)
            // <<< eyes
            // >>> E5
            | Task::Dragon(_)
            // <<< E5
            | Task::Give(_) // barter (82)
            | Task::Boat(_)
            | Task::Swim(..) => false,
        };
        // A strike, a change of the held slot or a click to place a block is weighed by the
        // shield; any other act is work.
        let hands_free = self.acts.iter().all(|a| {
            matches!(
                a,
                world::Act::Attack { .. }
                    | world::Act::Swing
                    | world::Act::Hold { .. }
                    | world::Act::UseOn { .. }
            )
        });
        let placing = self
            .acts
            .iter()
            .any(|a| matches!(a, world::Act::UseOn { .. }));
        let duty = shield::Duty {
            free: task_free && hands_free,
            placing,
            striking: match &self.task {
                Task::Defend(d) => shield::striking(
                    w,
                    d,
                    self.table
                        .as_ref()
                        .map_or(&[][..], |t| &t.survival.ranged[..]),
                ),
                _ => None,
            },
            // footwork (75): a melee blow the fight cannot step out of.
            guard: match &self.task {
                Task::Defend(d) => d.guard_yaw.map(|yaw| shield::Guard {
                    yaw,
                    why: format!("{:?} {}", d.kind, d.foe),
                }),
                _ => None,
            },
        };
        let step = self.shield.step(w, tick, &duty);
        for what in step.notes {
            self.note(tick, what, "shield".to_owned());
        }
        // A placing click held for the shield is not sent: its try is given back to the task
        // that made it (the shelter's count, the bridge's tries), which clicks again.
        if step.hold_place {
            self.acts.retain(|a| !matches!(a, world::Act::UseOn { .. }));
            match &mut self.task {
                Task::Idle => self.shelter_blocks = self.shelter_blocks.saturating_sub(1),
                Task::Explore(walk) if walk.more.place_tick == tick => {
                    walk.more.place_tries = walk.more.place_tries.saturating_sub(1);
                }
                _ => {}
            }
        }
        if step.yaw.is_some() {
            let dropped = self
                .acts
                .iter()
                .filter(|a| matches!(a, world::Act::Attack { .. }))
                .count();
            self.acts
                .retain(|a| !matches!(a, world::Act::Attack { .. } | world::Act::Swing));
            // The defend counted the swing and set its cooldown when it chose it: the strike
            // was never sent, so both are put back (the fight's swing evidence, and the next
            // swing at once when the shield lowers, not a full cooldown later).
            if dropped > 0
                && let Task::Defend(d) = &mut self.task
            {
                let back = swings_before.unwrap_or_default().restore(d);
                self.swings_sent = self.swings_sent.saturating_sub(u64::from(back));
                self.shield.strikes_held += back;
            }
        }
        // First: a lowering goes ahead of a meal's own `use_item` in the same tick.
        if let Some(act) = step.act {
            self.acts.insert(0, act);
        }
        match step.yaw {
            Some(yaw) => shield::controls(c, yaw, tick),
            None => c,
        }
    }

    /// The defend's swing count, for `shield_step` to give a dropped strike back.
    fn swing_count(&self) -> Option<shield::SwingCount> {
        match &self.task {
            Task::Defend(d) => Some(shield::SwingCount::of(d)),
            _ => None,
        }
    }

    /// The task records made since the last call, oldest first: the shell writes them.
    pub fn take_records(&mut self) -> Vec<TaskRecord> {
        std::mem::take(&mut self.records)
    }

    /// The makings of a stone pickaxe held: two sticks' worth of wood, three stone, and a table
    /// held or remembered near (clojurecraft's `build/pickaxe-at-hand?`; blaze wall 8).
    fn pickaxe_at_hand(&self, w: &World, tick: u64) -> bool {
        let table_near = self
            .near_block(w, data::BlockKind::CraftingTable, tick)
            .is_some();
        pickaxe_makeable(w, table_near)
    }

    /// Ends the open task with the run (the ledger then holds an end for every start).
    pub fn close(&mut self, at: u64, why: &str) {
        // >>> beds (79): the run's bed counts, once.
        let beds = self.bed_counts();
        self.note(
            at,
            format!("beds: {beds}"),
            "the run's bed counts (issue 79)".to_owned(),
        );
        // <<< beds (79)
        // >>> recovery (81): the bed at the work's counts, once.
        let home = self.spawn_bed_counts();
        self.note(
            at,
            home,
            "the run's bed at the work counts (issue 81)".to_owned(),
        );
        // <<< recovery (81)
        // >>> seeded (gen): the seeded cells no source of this run ever admitted.
        if self.seeded.told.is_some() {
            self.note(
                at,
                format!(
                    "memory: seeded sightings untrusted at the end: {}",
                    self.seeded.left
                ),
                "seeded from the snapshot and never seen this run: no planner acted on them"
                    .to_owned(),
            );
        }
        // <<< seeded (gen)
        // >>> seen (gen): the run's one count note of the seen rule's sources.
        let m = self
            .seen_memory
            .since(&self.seen_memory_start.unwrap_or_default());
        let o = self.seen_ore;
        self.note(
            at,
            format!(
                "seen cells admitted: eye flood {}, ray {}, walked {}",
                m.flood, m.ray, m.walked
            ),
            format!(
                "memory's sightings this run, by the source that saw them; the ore the mine \
                 weighed: eye flood {}, ray {}, walked {}; refused unseen {}",
                o.flood, o.ray, o.walked, self.unseen_refused
            ),
        );
        // <<< seen (gen)
        // >>> iron search (gen): the run's one total of the search (G3).
        self.iron_close(at);
        // <<< iron search (gen)
        // An escape cut by the run's end says what it tried (nether-walk.md: three bots died in
        // lava with the escape's seals and targets in no file).
        if let Task::Escape(e) = &self.task {
            let said = e.report();
            self.note(
                at,
                format!("escape-{} ended with the run", e.kind.name()),
                said,
            );
        }
        if let Some(o) = self.open.take() {
            self.task_counts.ended += 1;
            self.records.push(TaskRecord::Ended {
                id: o.id,
                at,
                task: o.task,
                ticks: at.saturating_sub(o.at),
                outcome: Some("the run ended".to_owned()),
                why: Some(why.to_owned()),
            });
        }
    }

    /// The held tools' wear for the needs planner: the worn tools (fewer than `spare_uses` left)
    /// and whether the digs held are under the travel reserve (blaze wall 7).
    fn wear(&self, w: &World, rules: &make::SurvivalRules, table_near: bool) -> make::Wear {
        let mut worn = make::Counts::new();
        for (slot, (k, _)) in &w.inventory.slots {
            if *slot >= 1
                && let Some(u) = w.inventory.uses_left(*slot)
                && u < rules.spare_uses
            {
                *worn.entry(*k).or_default() += 1;
            }
        }
        make::Wear {
            worn,
            low_on_digs: dig_budget(w, table_near) < rules.travel_reserve_digs,
            log_reserve: 0,
        }
    }

    /// Sets a task the planner has chosen, numbering it for the ledger. `Idle` is no task.
    fn begin(&mut self, task: Task) {
        if !matches!(task, Task::Idle) {
            self.task_serial += 1;
        }
        self.task = task;
    }

    /// Closes the open task if it was dropped or replaced this tick, and opens the one begun. The
    /// notes made this tick give the outcome (the one before a start, when both happened) and
    /// the reason (the last).
    fn track(&mut self, at: u64, notes_before: u64) {
        let made = usize::try_from(self.event_count.saturating_sub(notes_before)).unwrap_or(0);
        let notes: Vec<PlanEvent> = self.events.iter().rev().take(made).rev().cloned().collect();
        let idle = matches!(self.task, Task::Idle);
        let begun = !idle && self.open.as_ref().is_none_or(|o| o.id != self.task_serial);
        let ended = self.open.is_some() && (idle || begun);
        if ended && let Some(o) = self.open.take() {
            let note = if begun {
                notes.len().checked_sub(2).and_then(|i| notes.get(i))
            } else {
                notes.last()
            };
            self.task_counts.ended += 1;
            self.records.push(TaskRecord::Ended {
                id: o.id,
                at,
                task: o.task,
                ticks: at.saturating_sub(o.at),
                outcome: note.map(|n| n.what.clone()),
                why: note.map(|n| n.why.clone()),
            });
        }
        if begun {
            let note = notes.last();
            let name = self.task.name().to_owned();
            self.task_counts.started += 1;
            if note.is_some() {
                self.task_counts.with_reason += 1;
            }
            self.records.push(TaskRecord::Started {
                id: self.task_serial,
                at,
                task: name.clone(),
                what: note.map(|n| n.what.clone()),
                why: note.map(|n| n.why.clone()),
            });
            self.open = Some(Open {
                id: self.task_serial,
                task: name,
                at,
            });
        }
    }

    fn step_inner(&mut self, w: &World) -> Controls {
        let tick = w.ticks;
        // >>> E5 (issue 20g): the dragon's record every tick, and the credits answered with the
        // respawn (`dragon::Plan::dragon_watch`), ahead of everything: the body is gone then.
        if let Some(c) = self.dragon_watch(w, tick) {
            return c;
        }
        // The backstop (coordinator, wall 27): idle in the End with no note for 600 ticks, noted
        // and handed back to the planner.
        self.end_idle_watch(w, tick);
        // >>> E2 (issue 20d, docs/problems/end-portal.md wall 11): a dimension change ends the task
        // in hand and the traps' belief from the old dimension (race 45887747475 lane 1: an
        // overworld lava escape carried into the End walked the bot off the platform).
        self.end_dimension_watch(w, tick);
        // <<< E2
        // <<< E5
        let Some(body) = w.body else {
            return Controls::default();
        };
        // The trail, the way back out of a dead end.
        if tick.is_multiple_of(TRAIL_EVERY) {
            let far = self.trail.last().is_none_or(|t| {
                (0..3)
                    .map(|i| (t[i] - body.pos[i]).powi(2))
                    .sum::<f64>()
                    .sqrt()
                    >= TRAIL_STEP
            });
            if far {
                self.trail.push(body.pos);
                if self.trail.len() > TRAIL_KEPT {
                    self.trail.remove(0);
                }
            }
        }
        // The watchdog: a task with no progress for STALL_TICKS is cut.
        let items: i64 = w.inventory.slots.values().map(|(_, n)| i64::from(*n)).sum();
        let moved = |m: [f64; 3]| (0..3).map(|i| (m[i] - body.pos[i]).powi(2)).sum::<f64>() > 1.0;
        match self.mark {
            Some((at, n, ev, since)) if !moved(at) && n == items && ev == self.event_count => {
                if !matches!(self.task, Task::Idle) && tick.saturating_sub(since) > STALL_TICKS {
                    // A cast cut here gives its site up, or the next choice resumes it stuck
                    // (wall 6).
                    if let Task::Cast(k) = &self.task {
                        self.given_up_sites.push(k.site.frame.origin);
                        self.site = None;
                    }
                    let cut = self.task.name();
                    // An escape says what it tried (16e: an escape held 25,000 ticks beside a
                    // dry cell with nothing in the ledger to say why).
                    let trail = if let Task::Escape(e) = &self.task {
                        format!("; trail: {}", e.trail.join(" / "))
                    } else {
                        String::new()
                    };
                    self.stalls += 1;
                    // >>> 85 (wall 24): a stalled smelt drops the batch it was collecting, or the
                    // next choice collects it again for ever (race 47472584550 b02: "collect 6
                    // CookedBeef" stalled 16 times, ~24,000 ticks; a furnace emptied by another
                    // bot, or lost, holds no count to come).
                    if matches!(self.task, Task::Smelt(_))
                        && let Some((furnace, result, count)) = self.batch.take()
                    {
                        self.note(
                            tick,
                            "smelt collect dropped: stalled".to_owned(),
                            format!("{count} {result:?} at {furnace:?} never came"),
                        );
                        self.batch = self.fan.left.pop(); // fx-gear: a cut fan's next furnace
                    }
                    // <<< 85
                    self.task = Task::Idle;
                    self.retry_at = tick;
                    self.failed_in_row += 1;
                    *self.failures.entry("Stalled".to_owned()).or_default() += 1;
                    self.note(
                        tick,
                        format!("{cut} stalled"),
                        format!("no progress for {STALL_TICKS} ticks; choose again{trail}"),
                    );
                    self.mark = Some((body.pos, items, self.event_count, tick));
                }
            }
            Some(_) | None => self.mark = Some((body.pos, items, self.event_count, tick)),
        }
        // >>> E4 (issue 20f): the water clutch ahead of everything: a fall waits for no row (race
        // 45890149072 lane 0: struck off its pillar while an enderman's pocket held the planner,
        // the clutch never ran, a fall of 22).
        if let Some(c) = self.spikes_clutch(w, tick) {
            return self.held("spikes_clutch", c);
        }
        // <<< E4
        // >>> E3 (issue 20e): the head out of water before it drowns, ahead of every row and task
        // but a live dodge (`end::Plan::drown_guard`; race 46045482138 lane 5 drowned in a pit).
        if let Some(c) = self.drown_guard(w, tick) {
            return self.held("drown_guard", c);
        }
        // <<< E3
        // >>> E5 (issue 20g): in the End, out of a breath cloud on the feet, ahead of every row
        // and task (`dragon::Plan::breath_step`, the one rule for every agent's work there).
        if let Some(c) = self.charge_step(w, tick) {
            return self.held("charge_step", c);
        }
        if let Some(c) = self.breath_step(w, tick) {
            return self.held("breath_step", c);
        }
        // <<< E5
        // The always-rows come first, ahead of every goal and after the aim is met.
        if let Some(c) = self.always(w, &body, tick) {
            return self.held("always", c);
        }
        // >>> E5 (wall 46): recovery first at low health in the End.
        if let Some(c) = self.recover_step(w, tick) {
            return self.held("recover_step", c);
        }
        // <<< E5
        // >>> barter (82): the top-up barter ahead of the hunt (docs/problems/barter.md,
        // brain/ruststeve/design/barter.md); its boots rule runs out of a barter too. While a
        // barter is on, the hunt's rows (and their piglin pocket) wait: they would fight it.
        if let Some(c) = self.barter_step(w, tick) {
            return self.held("barter_step", c);
        }
        let barter_on = self.barter_on();
        // <<< barter
        // >>> pearls (P3, issue 18f): the hunt's rule table, in the warped forest
        // (docs/problems/pearls-hunt.md). `None` lets the task in hand run.
        // barter (82): not while a barter is on; the hunt is the barter's fallback.
        if !barter_on && let Some(c) = self.pearls_step(w, tick) {
            return self.held("pearls_step", c);
        }
        // <<< pearls
        // A provoked enderman (issue 17e): sealed in where the bot stands, never a swing.
        // >>> E5 (issue 20g): not while a breath reaches the feet or the dragon sits near.
        let dragon_first = self.dragon_first_step(w, tick);
        // In the End no pocket is ever sealed (they held bots in the dragon's reach and a breath
        // came through the walls): `dragon::Plan::end_enderman_step` answers instead.
        let in_the_end = w
            .dimension
            .as_ref()
            .is_some_and(|d| d.name == dragon::THE_END);
        if in_the_end
            && !dragon_first
            && let Some(c) = self.end_enderman_step(w, tick)
        {
            return self.held("end_enderman_step", c);
        }
        // <<< E5
        if !dragon_first
            && !in_the_end
            && let Some(c) = self.ender_threat(w, tick)
        {
            return self.held("ender_threat", c);
        }
        // >>> Q7: the arrival's shaft up, a tick at a time while no task runs.
        if let Some(c) = self.arrival_step(w, tick) {
            return self.held("arrival_step", c);
        }
        // <<< Q7
        // >>> E5 (issue 20g, wall 39): a perch the standing crystals cannot heal is fought, ahead
        // of the crystals' own rows.
        self.perch_fight_step(w, tick);
        // <<< E5
        // >>> E8 (issue 20, the bow line): the shot in hand, while no task runs (ahead of the
        // pillar's driver: an open crystal is shot from the ground, docs/problems/end-bow.md).
        if let Some(c) = self.bow_step(w, tick) {
            return self.held("bow_step", c);
        }
        // <<< E8
        // >>> E4 (issue 20f): the crystals' climb, block, strike or hold, while no task runs.
        if let Some(c) = self.spikes_step(w, tick) {
            return self.held("spikes_step", c);
        }
        // <<< E4
        // >>> E3 (issue 20e): the End's bridge, bunker and stock, and its choice of task.
        if let Some(c) = self.end_step(w, tick) {
            return self.held("end_step", c);
        }
        // <<< E3
        if self.finished() {
            return Controls::default();
        }
        let origin = *self.origin.get_or_insert(body.pos);
        if matches!(self.task, Task::Idle) {
            if tick < self.retry_at {
                // #258: an idle bot says why, once in 1,200 ticks (the cap's idle rows named
                // nothing: the ledger held only the last junk drop).
                if tick >= self.idle_noted + IDLE_NOTE_TICKS {
                    self.idle_noted = tick;
                    self.note(
                        tick,
                        "idle: waiting for retry".to_owned(),
                        format!("retry_at {} (now {tick})", self.retry_at),
                    );
                }
                return Controls::default();
            }
            // #168: held where the retreat from fire left it (`fire_hold`).
            if self.fire_hold_step(w, tick) {
                return Controls::default();
            }
            let chosen = match self.aim {
                Aim::ReachLog { .. } => self.choose(w, origin, tick),
                Aim::Table
                | Aim::Pickaxe
                | Aim::Cobblestone
                | Aim::StonePickaxe
                | Aim::Furnace
                | Aim::Ingots
                | Aim::IronPickaxe
                | Aim::Bucket
                | Aim::FlintAndSteel
                | Aim::IronKit
                | Aim::WaterBucket
                | Aim::PortalKit
                | Aim::Portal
                | Aim::StoneTools => self.decide(w, origin, tick),
                Aim::Fortress => self.fortress_task(w, tick),
                Aim::Nether | Aim::Race => self.nether_task(w, origin, tick),
                Aim::Base => self.base_aim(w, tick),
                // >>> stash (issue 77)
                Aim::ChestTrip => self.chest_trip_aim(w, tick),
                // <<< stash
                Aim::Hold => Task::Idle,
            };
            // >>> recovery (issue 81): the walk back for a death's drops, ahead of the chest
            // fetch and the structures (drops despawn; a chest keeps).
            let (chosen, recovering) = self.recover_gate(w, chosen, tick);
            if !recovering {
                // <<< recovery (issue 81)
                // >>> stash (issue 77): a fetch after a respawn, a stash before a leg's portal.
                let chosen = self.stash_gate(w, chosen, tick);
                // <<< stash
                // >>> recovery (issue 81): the pickaxe cache put down, or fetched after a death.
                let chosen = self.cache_gate(w, chosen, tick);
                // <<< recovery (issue 81)
                // >>> structures (84): a detour to a seen structure when its loot is worth the
                // walk.
                let chosen = self.structures_gate(w, chosen, tick);
                // >>> G4: no pickaxe and the makings of one: made before a digging task.
                let pre_gate = chosen.name();
                let chosen = self.reserve_gate(w, chosen, tick);
                // <<< G4
                // >>> boats (73c): a route that swims far goes by boat.
                let chosen = self.boat_gate(w, chosen, tick);
                // <<< boats (73c)
                // <<< structures (84)
                if matches!(chosen, Task::Idle) && tick >= self.idle_noted + IDLE_NOTE_TICKS {
                    self.idle_noted = tick;
                    self.note(
                        tick,
                        "idle: nothing chosen".to_owned(),
                        format!(
                            "aim {:?}, chosen before the reserve gate {pre_gate}, climbing {}, reserve retry_at {}, kit_done {}, {} pickaxe uses; {} idle choices waited {IDLE_WAIT} ticks",
                            self.aim,
                            self.reserve.climbing,
                            self.reserve.retry_at,
                            self.kit_done,
                            reserve::pick_uses(w),
                            self.idle_waits
                        ),
                    );
                }
                // #187 (docs/problems/reserve-idle.md wall 2): choices that came to nothing
                // `IDLE_RUN` times in a row wait `RETRY_TICKS` before the next, as the choices
                // that wait set for themselves. Asked at every tick, the whole choice ran again each
                // time (the nether task's scans, the bow kit's string search, the cache gate): case
                // 187-idle ran 29,439 ticks in 1,481 s on #415's head, 174 s before it, its stacks in
                // those scans. A short idle (a window closing, a bed's turn) chooses again at the
                // next tick as before (a wait on every idle broke 12 plan tests of beds, the portal
                // way and the spawner pocket, probe 49048045455). The always-rows (defend, eat,
                // escape) run before the choice and are not held by it.
                if matches!(chosen, Task::Idle) {
                    self.idle_run += 1;
                    if self.idle_run >= IDLE_RUN && self.retry_at <= tick {
                        self.retry_at = tick + IDLE_WAIT;
                        self.idle_waits += 1;
                    }
                } else {
                    self.idle_run = 0;
                }
                self.begin(chosen);
            } else {
                self.begin(chosen); // recovery (issue 81)
            }
        }
        // fx-stall (#196): a fall on a log's climb ends it, the area refused for good.
        if let Some(c) = self.climb_fall(w, tick) {
            return c;
        }
        // Read before the task is borrowed: a cast with no pickaxe and the makings of one pauses.
        let remake = matches!(self.task, Task::Cast(_))
            && !holds_pickaxe(w)
            && self.pickaxe_at_hand(w, tick);
        // >>> Q8 (issue 19): idle at a lava edge (a rail laid, a hold), sneak: the server keeps a
        // sneaking body on its block, a knock-back too (`walk::lava_edge`).
        let idle_sneak = matches!(self.task, Task::Idle) && crate::home::at_lava_edge(w);
        // <<< Q8
        // #171: a crowd of zombies in view is noted, once in 600 ticks, while a walk runs.
        if matches!(self.task, Task::ToLog(_) | Task::Explore(_)) {
            let seen = shot::crowd_seen(w);
            if !seen.is_empty() && tick >= self.crowd_seen_noted_at {
                self.crowd_seen_noted_at = tick + 600;
                self.note(
                    tick,
                    format!(
                        "crowd in view: walks keep {} blocks from each of {} zombies",
                        shot::CROWD_MOB_RADIUS,
                        seen.len()
                    ),
                    format!(
                        "{} or more zombies within {} blocks",
                        shot::CROWD_SEEN,
                        shot::CROWD_SEEN_RANGE
                    ),
                );
            }
        }
        let (controls, status) = match &mut self.task {
            Task::Idle => (
                Controls {
                    sneak: idle_sneak,
                    // >>> beds (79): the look a bed is placed along.
                    yaw: self.beds.face.unwrap_or_default(),
                    // <<< beds (79)
                    ..Controls::default()
                },
                TaskStatus::Running,
            ),
            Task::ToLog(walk) | Task::Explore(walk) => {
                // #193: the rungs refused lately are no walk's to lay (`Cells::unladdering`).
                self.unladdered
                    .retain(|_, at| tick.saturating_sub(*at) < UNLADDERED_TICKS);
                if !walk.more.no_ladder.iter().eq(self.unladdered.keys()) {
                    walk.more.no_ladder = self.unladdered.keys().copied().collect();
                }
                let shot: Vec<Cell> = self
                    .shot_cells
                    .iter()
                    .chain(self.crowd_cells.iter())
                    .map(|(c, _)| *c)
                    .collect();
                if walk.more.shot != shot {
                    walk.more.shot = shot;
                }
                let out = walk.step(w, tick);
                let refused = walk.more.refused_rung.take();
                // A walk's bridge move lays blocks: its acts are sent and each block laid is
                // written to the ledger (docs/problems/nether-walk.md).
                let (acts, said) = walk.take_out();
                self.acts.extend(acts);
                for (what, why) in said {
                    self.note(tick, what, why);
                }
                if let Some(c) = refused {
                    self.unladdered.insert(c, tick);
                    self.note(
                        tick,
                        format!("rung refused at {c:?}: no ladder laid there"),
                        format!(
                            "for {UNLADDERED_TICKS} ticks; {} rungs refused in all",
                            self.unladdered.len()
                        ),
                    );
                }
                out
            }
            Task::Dig(d) => {
                let (c, act, status) = d.step(w, tick);
                self.acts.extend(act);
                return self.after_dig(c, status, tick);
            }
            // A craft in the hands (window 0) clicks window 0's slots: with another window open
            // the clicks land in that one. The watchdog cuts a stalled smelt and leaves its
            // furnace open; races 51017267567 (rs-l03-b00) and 51020823148 (rs-l00-b00) each
            // ended "stuck" on 12 crafts of planks in a row, "TooManyClicks", begun the tick a
            // "smelt stalled". The place's close (#195) and the stairs' (#342), for a hand craft.
            Task::Craft(cr)
                if cr.table.is_none()
                    && w.window.is_some()
                    && w.click.is_none()
                    && self
                        .table
                        .as_ref()
                        .is_some_and(|t| t.survival.craft_closes_window) =>
            {
                let (id, menu) = w.window.as_ref().map_or((0, 0), |win| (win.id, win.menu));
                self.acts.push(world::Act::CloseWindow);
                self.note(
                    tick,
                    "craft: a window left open closed".to_owned(),
                    format!("window {id}, menu {menu}: a craft in the hands clicks window 0"),
                );
                return Controls::default();
            }
            Task::Craft(cr) => {
                let (c, act, status) = cr.step(w, tick);
                self.acts.extend(act);
                self.after_craft(w, status, tick);
                return c;
            }
            // fx-stall (#195): a placing never uses a window, and every hand-swap waits while one is
            // open (`hold::toward`). Race 47781902570's rs-l01-b00 cut a smelt's collect with the
            // furnace open (window 36, menu 14, open from 28,800 past 33,000: why probe
            // 47794622466); its table's place then stalled 1,200 ticks at a time, three times.
            Task::Place(_) if w.window.is_some() && w.click.is_none() => {
                let (id, menu) = w.window.as_ref().map_or((0, 0), |win| (win.id, win.menu));
                self.acts.push(world::Act::CloseWindow);
                self.note(
                    tick,
                    "place: a window left open closed".to_owned(),
                    format!("window {id}, menu {menu}: the block cannot be held with it open"),
                );
                return Controls::default();
            }
            Task::Place(p) => {
                let (act, status) = p.step(w, tick);
                let look = p.bucket_look(w);
                self.acts.extend(act);
                let c = self.after_place(status, tick);
                // Issue 85c: a bucket's pour goes along the look.
                return look.map_or(c, |(yaw, pitch)| Controls {
                    yaw,
                    pitch: Some(pitch),
                    ..c
                });
            }
            // fx-stall (#342): a stairs lays and digs by hand, and every hand-swap and block laid
            // waits while a window is open (`hotbar_floor`, `hold::toward`). Race 48629294167's
            // rs-l00-b00 stood on its furnace with the smelt's window (id 10, menu 14) open from
            // tick 8,860: "a block laid did not show", then 1,200 ticks with the feet still, 46
            // stairs tasks, NoProgress at 32,860. The place's close (#195), for a stairs.
            Task::Stairs(_) if w.window.is_some() && w.click.is_none() => {
                let (id, menu) = w.window.as_ref().map_or((0, 0), |win| (win.id, win.menu));
                self.acts.push(world::Act::CloseWindow);
                self.note(
                    tick,
                    "stairs: a window left open closed".to_owned(),
                    format!(
                        "window {id}, menu {menu}: no block can be laid or swapped with it open"
                    ),
                );
                return Controls::default();
            }
            Task::Stairs(st) => {
                st.feet_dig = self
                    .table
                    .as_ref()
                    .is_some_and(|t| t.survival.stairs_feet_dig);
                // The gate's armour row keeps the iron pickaxe out of its stairs' cuts
                // (config/portal_gate.toml `stone_digs`).
                let row_runs =
                    self.portal_gate && self.gate.armour_since.is_some() && !self.gate.armour_ended;
                st.spare = if row_runs {
                    portal_gate::dig_spare(&portal_gate::GateRules::compiled(), row_runs)
                } else {
                    None
                };
                let (c, act, status) = st.step(w, tick);
                let spared = st.spared;
                self.acts.extend(act);
                if spared > 0 && !self.gate.spare_noted {
                    self.gate.spare_noted = true;
                    self.note(
                        tick,
                        "portal gate: armour stone by other pickaxes".to_owned(),
                        format!(
                            "a stair's cut took another pickaxe held; the iron one ({} held) is kept for what needs it",
                            craft::count(w, data::ItemKind::IronPickaxe)
                        ),
                    );
                }
                return self.after_stairs(c, status, tick);
            }
            Task::Smelt(sm) => {
                let (c, act, status) = sm.step(w, tick);
                self.acts.extend(act);
                return self.after_smelt(w, c, status, tick);
            }
            // >>> stash (issue 77): the one call site of `stash::Plan::chest_step`.
            Task::Stash(_) | Task::Fetch(_) => return self.chest_step(w, tick),
            // <<< stash
            // >>> potions (issue 85): the one call site of `brew::Plan::brew_step`.
            Task::Brew(_) => return self.brew_step(w, tick),
            // <<< potions
            Task::Redig(r) => {
                let (c, act, status) = r.step(w, tick);
                self.acts.extend(act);
                return self.after_redig(c, status, tick);
            }
            Task::Scoop(s) => {
                let (c, act, status) = s.step(w, tick);
                self.acts.extend(act);
                let target = s.target;
                return self.after_scoop(c, status, target, tick);
            }
            Task::Enter(e) => {
                let (c, status) = e.step(w, tick);
                let cell = e.cell;
                return self.after_enter(c, status, cell, tick);
            }
            // No pickaxe left mid-cast but the makings of one held: pause it, the site kept, so the
            // planner crafts one and the cast resumes there (blaze wall 8: one cast ran 104,600
            // ticks by hand with 24 sticks and 49 stone held).
            Task::Cast(_) if remake => {
                self.task = Task::Idle;
                self.note(
                    tick,
                    "cast paused: no pickaxe".to_owned(),
                    "the site is kept; make a pickaxe, then cast again".to_owned(),
                );
                return Controls::default();
            }
            Task::Cast(k) => {
                let (c, act, status) = k.step(w, tick);
                self.acts.extend(act);
                let first = k.take_note();
                let site = k.site;
                let ops = k.done_ops;
                let uses = k.uses_text();
                // The buckets held when the cast ended: a cast that lost its water says so here.
                let held = |i| craft::count(w, i);
                let at = format!(
                    "{}; {}; {}; buckets water {} lava {} empty {}; {uses}; {}; {}",
                    k.current().map(build::op_text).unwrap_or_default(),
                    k.tries_text(),
                    k.regression_text(),
                    held(data::ItemKind::WaterBucket),
                    held(data::ItemKind::LavaBucket),
                    held(data::ItemKind::Bucket),
                    k.refused_text(),
                    k.refill_text()
                );
                let refused = k.refused_sources().to_vec();
                let water = held(data::ItemKind::WaterBucket);
                let lava = held(data::ItemKind::LavaBucket);
                if let Some((what, why)) = first {
                    self.note(tick, what, why);
                }
                // A source the cast's scoop failed at is refused for the fetch too: the fetch
                // took the very source the refill had failed at four times (cast.md wall 1).
                if !matches!(status, cast::CastStatus::Running) {
                    for c in refused {
                        self.refuse(c, tick);
                    }
                }
                let account = CastAccount {
                    ops,
                    at,
                    uses,
                    water,
                    lava,
                };
                return self.after_cast(c, status, site, account, tick);
            }
            Task::Boat(t) => {
                let (c, status) = t.step(w, tick);
                let (acts, said) = t.take_out();
                let (end, water) = (t.end, t.water);
                self.acts.extend(acts);
                for (what, why) in said {
                    self.note(tick, what, why);
                }
                if status != TaskStatus::Running {
                    self.boat_ended(end, water); // boats (73c)
                    self.task = Task::Idle;
                    self.retry_at = tick;
                }
                return c;
            }
            Task::Swim(e, since) => {
                let (c, act) = e.step(w, tick);
                self.acts.extend(act);
                let target = e.target;
                let since = *since;
                // Issue 326: the swim's escape notes (a ledge refused) reach the ledger.
                let own = std::mem::take(&mut e.notes);
                for (what, why) in own {
                    self.note(tick, what, why);
                }
                // Done on dry land at the far shore; over after SWIM_TICKS whatever.
                let landed = target.zip(w.body).is_some_and(|(t, b)| {
                    escape::dry_land(w, &b)
                        && (f64::from(t.0) + 0.5 - b.pos[0]).abs() < 2.0
                        && (f64::from(t.2) + 0.5 - b.pos[2]).abs() < 2.0
                });
                if landed || tick.saturating_sub(since) > SWIM_TICKS {
                    self.task = Task::Idle;
                    self.retry_at = tick;
                    // Where it ended against where it began: a swim that went nowhere is counted.
                    if let (Some(from), Some(b)) = (self.swim_from, w.body) {
                        let at = path::feet_cell(b.pos);
                        if (from.0 - at.0).abs().max((from.2 - at.2).abs()) <= SWIM_NOWHERE
                            && (from.1 - at.1).abs() <= 2
                        {
                            self.swim_nowhere += 1;
                        } else {
                            self.swim_nowhere = 0;
                        }
                    }
                    self.note(
                        tick,
                        if landed { "swum across" } else { "swim over" }.to_owned(),
                        "plan again from here".to_owned(),
                    );
                    return Controls::default();
                }
                return c;
            }
            // >>> eyes (Q3, issue 19c): the one call site of `eyes::Plan::throw_step`.
            Task::Throw(_) => return self.throw_step(w, tick),
            // <<< eyes
            // >>> E5 (issue 20g): the one call site of `dragon::Plan::dragon_step`.
            Task::Dragon(_) => return self.dragon_step(w, tick),
            // <<< E5
            Task::Give(_) => return self.give_step(w, tick), // barter (82)
            // `always` runs these (and ends them).
            Task::Escape(_) | Task::Defend(_) | Task::Eat(_) | Task::Hunt(_) => {
                return Controls::default();
            }
        };
        match status {
            TaskStatus::Running => controls,
            TaskStatus::Done => {
                self.finish_walk();
                self.failed_in_row = 0;
                match std::mem::replace(&mut self.task, Task::Idle) {
                    Task::ToLog(walk) if self.aim.is_goal() => {
                        self.note(
                            tick,
                            format!("dig {:?}", walk.target),
                            "beside the block the needs planner gathers or mines".to_owned(),
                        );
                        self.begin(Task::Dig(Dig::new(w, walk.target, tick)));
                    }
                    Task::ToLog(walk) => {
                        self.reached = Some(walk.target);
                        self.note(
                            tick,
                            format!("reached log {:?}", walk.target),
                            "the aim is met".to_owned(),
                        );
                    }
                    Task::Explore(walk) => {
                        self.travel.stuck.walked(); // gen-g4
                        if walk.more.far {
                            self.far_fails = 0;
                        }
                        self.explored.push(walk.target);
                        if self.explored.len() > EXPLORED_KEPT {
                            self.explored.remove(0);
                        }
                        self.note(
                            tick,
                            format!("explored to {:?}", walk.target),
                            "look again for a log".to_owned(),
                        );
                    }
                    Task::Idle
                    | Task::Dig(_)
                    | Task::Craft(_)
                    | Task::Place(_)
                    | Task::Stairs(_)
                    | Task::Smelt(_)
                    // >>> stash (issue 77)
                    | Task::Stash(_)
                    | Task::Brew(_)
                    | Task::Fetch(_)
                    // <<< stash
                    | Task::Redig(_)
                    | Task::Scoop(_)
                    | Task::Cast(_)
                    | Task::Enter(_)
                    | Task::Escape(_)
                    | Task::Boat(_)
                    | Task::Swim(..)
                    | Task::Defend(_)
                    | Task::Eat(_)
                    | Task::Hunt(_) => {}
                    // >>> eyes
                    Task::Throw(_) => {} // <<< eyes
                    // >>> E5
                    Task::Dragon(_) => {} // <<< E5
                    Task::Give(_) => {} // barter (82)
                }
                Controls::default()
            }
            TaskStatus::Failed(f) => {
                self.finish_walk();
                *self.failures.entry(format!("{f:?}")).or_default() += 1;
                self.retry_at = tick + RETRY_TICKS;
                self.failed_in_row += 1;
                let give_up = self.failed_in_row >= MAX_UNWALKABLE;
                match std::mem::replace(&mut self.task, Task::Idle) {
                    // >>> walk short (G3): a dig walk that stops within reach digs from there
                    // (judge race 46231410438, rs-l00-b00 at 8220: its route ran out 2 blocks
                    // from iron ore, the walk failed NoPath, and the ore's area was refused).
                    Task::ToLog(walk)
                        if self.aim.is_goal()
                            && w.body.is_some_and(|b| {
                                walk::in_reach_from(path::feet_cell(b.pos), walk.target)
                            })
                            && w
                                .block_at(world::BlockPos::new(
                                    walk.target.0,
                                    walk.target.1,
                                    walk.target.2,
                                ))
                                .is_some_and(|k| {
                                    !matches!(k, data::BlockKind::Air | data::BlockKind::CaveAir)
                                }) =>
                    {
                        self.note(
                            tick,
                            format!("dig {:?} from the walk's end", walk.target),
                            format!("the walk failed {f:?} with the block within reach"),
                        );
                        self.begin(Task::Dig(Dig::new(w, walk.target, tick)));
                    }
                    // <<< walk short
                    Task::ToLog(walk) => {
                        self.refuse(walk.target, tick);
                        match f {
                            // A way found and not followed is found again: the area, escalating
                            // (a coal vein tried cell by cell held a bot 8,000 ticks: wall 25).
                            // fx-idle (#179): a route found at the choice and lost on the way
                            // (NoPath) is the same: race 47626280828 (typecraft) rs-l00-b07 and
                            // b08 walked to the logs of the same five trees 60 times, each failing
                            // NoPath 20 to 120 ticks in, the area refused only 600 ticks.
                            walk::Failure::NoPath | walk::Failure::NoProgress => {
                                let for_good = self.stalled_area(walk.target, tick);
                                self.note_area_for_good(for_good, walk.target, f, tick);
                            }
                            _ => {}
                        }
                        self.note(
                            tick,
                            format!("walk to {:?} failed: {f:?}", walk.target),
                            "refused for a while; choose again".to_owned(),
                        );
                    }
                    Task::Explore(walk) => {
                        self.explore_leg_failed(w); // gen-g4
                        self.heading = self.turned(); // >>> lane seed (gen): the seed's side
                        self.note(
                            tick,
                            format!("explore to {:?} failed: {f:?}", walk.target),
                            "turn the heading a quarter".to_owned(),
                        );
                        // A2: a far walk found and not walked is not searched again at once.
                        if walk.more.far {
                            self.far_fails += 1;
                            let wait = walk::FAR_RETRY_TICKS << self.far_fails.min(5);
                            self.far_search_at = tick + wait;
                            self.note(
                                tick,
                                format!("far walk refused for {wait} ticks"),
                                format!(
                                    "{} far walks failed in a row, this one at cell {} of {} with {} blocks laid",
                                    self.far_fails,
                                    walk.at,
                                    walk.waypoints.as_ref().map_or(0, Vec::len),
                                    walk.more.placed
                                ),
                            );
                        }
                    }
                    Task::Idle
                    | Task::Dig(_)
                    | Task::Craft(_)
                    | Task::Place(_)
                    | Task::Stairs(_)
                    | Task::Smelt(_)
                    // >>> stash (issue 77)
                    | Task::Stash(_)
                    | Task::Brew(_)
                    | Task::Fetch(_)
                    // <<< stash
                    | Task::Redig(_)
                    | Task::Scoop(_)
                    | Task::Cast(_)
                    | Task::Enter(_)
                    | Task::Escape(_)
                    | Task::Boat(_)
                    | Task::Swim(..)
                    | Task::Defend(_)
                    | Task::Eat(_)
                    | Task::Hunt(_) => {}
                    // >>> eyes
                    Task::Throw(_) => {} // <<< eyes
                    // >>> E5
                    Task::Dragon(_) => {} // <<< E5
                    Task::Give(_) => {} // barter (82)
                }
                if give_up {
                    self.maroon = w.body.is_some_and(|b| wet(w, &b));
                    self.give_up(
                        tick,
                        format!("{MAX_UNWALKABLE} walks failed in a row with none done"),
                    );
                }
                Controls::default()
            }
        }
    }

    /// The always-rows (issues 12b, 12c), in the table's order: an escape answers a trap of its
    /// kind and holds until it clears; `eat` answers hunger with food held, `hunt` hunger with
    /// none and an animal a route reaches, each running to its own end. A row in force cuts the
    /// task in hand (nothing of it is kept: the needs planner re-derives what to do from what is
    /// held); an escape cuts an eat or a hunt too.
    fn always(&mut self, w: &World, body: &physics::Body, tick: u64) -> Option<Controls> {
        let table = self.table.clone()?;
        if table.always.is_empty() {
            return None;
        }
        // >>> potions (issue 85): a potion that saves a death is drunk ahead of every row.
        if let Some(c) = self.drink_step(w, tick) {
            return Some(c);
        }
        // <<< potions
        self.game_sighted(w, &table.survival, tick);
        self.gate_passed(w, &table.survival, tick);
        // Armour held and not worn goes on here in the Nether, ahead of the rows: `equip` runs
        // only when a task is chosen, and a defend cuts in before that (blaze-fight wall 1: three
        // bots fought their first blazes bare and put the armour on 220 ticks later).
        if tick >= self.equip_at
            && w.window.is_none()
            && w.click.is_none()
            && w.inventory.carried.is_none()
            && w.dimension
                .as_ref()
                .is_some_and(|d| d.name == "minecraft:the_nether")
            // >>> pumpkin (issue 80): the helmet stays off while the pumpkin is wanted.
            && let Some(slot) = unworn_armour_kept(&w.inventory.slots, self.helmet_off(w))
        // <<< pumpkin
        {
            self.equip_at = tick + EQUIP_TICKS;
            self.acts.push(world::Act::Click {
                slot,
                button: 0,
                mode: 1,
            });
            self.note(
                tick,
                format!("armour on from slot {slot}"),
                "armour held, not worn; ahead of the always-rows".to_owned(),
            );
        }
        // A cast and a scoop stand beside lava on purpose; anything else answers lava at the door.
        let door = !matches!(self.task, Task::Cast(_) | Task::Scoop(_))
            // >>> E2 (wall 11): lava under the lit end portal's cells is not at the door.
            && !end_portal::over_portal(w, body.pos);
        // <<< E2
        let trap = self.traps.tick(w, body, door);
        // Issue 71: in water too long without dry land is a trap however it swims.
        if self.traps.soaked == escape::SOAK_AFTER_TICKS {
            self.note(
                tick,
                "escape: soaked, in water too long".to_owned(),
                format!(
                    "{} ticks in water without dry land at {:?}",
                    escape::SOAK_AFTER_TICKS,
                    path::feet_cell(body.pos)
                ),
            );
        }
        // Issue 71: afloat but swimming on with the eyes out is no trap; each such swim is noted.
        if self.traps.swimming == 1 {
            self.note(
                tick,
                "escape: afloat but swimming on, no trap".to_owned(),
                format!(
                    "eyes out, {:.3} a tick on the plane (at least {})",
                    body.vel[0].hypot(body.vel[2]),
                    escape::SWIM_PACE
                ),
            );
        }
        // Blazes are fought until the rods the spawner task stays for are held (wall 17).
        let survival = crate::make::SurvivalRules {
            rods_wanted: self.rods_wanted(w),
            ..table.survival.clone()
        };
        let rules = &survival;
        let mut ignored: Vec<i32> = self
            .ignored_foes
            .iter()
            .filter(|(_, until)| tick < *until)
            .map(|(id, _)| *id)
            .collect();
        // #178: a never-fought foe held after a standoff is not fled from while it stays out;
        // closing past its line (or the blast reach) breaks the hold, noted.
        let held = self.standoff_held(w, rules, tick);
        // gen-g4 wall 16 (docs/problems/fortress-search.md): after a "no way to" give-up, every
        // foe of that kind out of a strike's reach waits too, while the bot is unhurt. A blaze
        // spawner keeps ten blazes under a ledge; each one, left alone only by its own id, began
        // a 20-tick defend in turn and cut the dig to the deck every 20 to 120 ticks (race
        // 47292172752: the deck reached at 11,000 ticks).
        if let Some((kind, until, health)) = self.no_way_hold {
            let hurt = w.player.health.is_some_and(|h| h < health);
            if tick >= until || hurt {
                self.no_way_hold = None;
            } else {
                ignored.extend(defend::out_of_reach_of_kind(w, kind));
            }
        }
        // >>> 76 (volley): wall 30's leave-alone, kept apart: a foe the melee left is the bow's.
        // The arrows loosed are judged every tick, whatever runs (a hit is the mob's hurt).
        let soft = ignored.clone();
        self.volley.watch(w, rules, tick);
        if !matches!(self.task, Task::Defend(_)) {
            self.volley.let_go_outside(self.task.name());
            self.acts.append(&mut self.volley.acts);
        }
        for (what, why) in std::mem::take(&mut self.volley.notes) {
            self.note(tick, what, why);
        }
        // <<< 76
        // Seven rods held: no blaze is gone after any more (the spawner task walks away).
        if craft::count(w, data::ItemKind::BlazeRod) >= self.rods_wanted(w) {
            ignored.extend(
                w.entities
                    .iter()
                    .filter(|(_, e)| e.kind == data::EntityKind::Blaze)
                    .map(|(id, _)| *id),
            );
        }
        // >>> pearls (P3, the orchestrator 2026-11-25): in the hunt a magma cube is never fought
        // by choice (a no-heal bot loses every trade, and they split): the hunt seals a pocket.
        // The way home (issue 19d) is not the hunt, though the top-up started it: on the trip a
        // magma cube that strikes is fought (race 45698618366 lane 3 walked on through five
        // magma cube hits, 19.8 to 1.8 health in 140 ticks, its defence ignoring every cube).
        let home_trip =
            self.ender.phase == endermen::EnderPhase::Home && self.ender.home.top_up_over;
        let hunt_pocket =
            (self.pearls.started && !home_trip) || self.ender.phase == endermen::EnderPhase::Hunt;
        // >>> Q8: on the trip a cube the rules say not to fight is never fought, even one that
        // struck (`defend::foe_except` lets a provoked kind through `ignored`: race 45758211666
        // lane 1 began and dropped a cube fight every tick for 420 ticks on the west span, still,
        // until a hit knocked it off).
        let mut home_never_cubes = false;
        // <<< Q8
        if hunt_pocket {
            ignored.extend(
                w.entities
                    .iter()
                    .filter(|(_, e)| e.kind == data::EntityKind::MagmaCube)
                    .map(|(id, _)| *id),
            );
        } else if home_trip {
            // On the trip a cube is fought only when it is on the bot (within
            // `home::CUBE_FIGHT`) and the health is over the danger line: a large one splits and
            // a no-heal bot loses a long fight; further off the legs shun it, and under the line
            // or with two near the trip seals a pocket (`home_recover`).
            // Two within `CUBE_NEAR`, or a cube pocket in hand: the pocket, no fight.
            let crowd = w
                .entities
                .values()
                .filter(|e| {
                    !e.dead
                        && e.kind == data::EntityKind::MagmaCube
                        && crate::home::dist(e.pos, body.pos) <= crate::home::CUBE_NEAR
                })
                .count();
            // After a pocket given up (`home::CUBE_HOLD_MAX`) the near one is fought though
            // two are near: the pocket waits `CUBE_RESUME_TICKS`.
            let resting = self.ender.home.cube_resume_at.is_some_and(|t| tick < t);
            // A fight begun on one cube that split (race 45722775712 lane 2: a large one struck
            // at (418, 40, 154) became three, the defence switched among them for 280 ticks, 16.2
            // to dead) ends once two are near: the pocket takes over.
            if crowd >= crate::home::CUBE_CROWD && !resting && matches!(self.task, Task::Defend(_))
            {
                self.task = Task::Idle;
                self.note(
                    tick,
                    "home: the cube fight dropped for the pocket".to_owned(),
                    format!("{crowd} magma cubes within {}", crate::home::CUBE_NEAR),
                );
            }
            let over = w.player.health.is_some_and(|h| h > rules.danger_health)
                && (crowd < crate::home::CUBE_CROWD || resting)
                && self.ender.home.cube_pocket.is_none()
                && self.ender.home.cube_tunnel.is_none();
            // >>> Q8: by a lava edge a large or medium cube is never struck: a split puts two to
            // four cubes by the edge (race 45749508716 lane 3 split one on the west span, knocked
            // into lava 40 ticks later). The rails and the sneak hold the bot; it goes on.
            let edge = crate::home::near_lava_edge(w);
            let big: Vec<i32> = w
                .entities
                .iter()
                .filter(|(_, e)| {
                    edge && !e.dead
                        && e.kind == data::EntityKind::MagmaCube
                        // Any size (race 45783532164 lane 0 fought a small one on the west span and was
                        // knocked into the sea: a knock-back lifts the body, which sneaking does not hold).
                        && crate::home::cube_size(e) >= 1
                        && crate::home::dist(e.pos, body.pos) <= crate::home::CUBE_FIGHT
                })
                .map(|(id, _)| *id)
                .collect();
            if !big.is_empty()
                && self
                    .ender
                    .home
                    .big_cube_noted_at
                    .is_none_or(|t| tick >= t + 200)
            {
                self.ender.home.big_cube_noted_at = Some(tick);
                self.ender.home.big_cubes_spared += 1;
                self.note(
                    tick,
                    "home: a large cube not struck by a lava edge".to_owned(),
                    format!(
                        "{} within {} (sizes {:?}); spared {}",
                        big.len(),
                        crate::home::CUBE_FIGHT,
                        big.iter()
                            .filter_map(|id| w.entities.get(id))
                            .map(crate::home::cube_size)
                            .collect::<Vec<_>>(),
                        self.ender.home.big_cubes_spared
                    ),
                );
            }
            home_never_cubes = !over || !big.is_empty();
            ignored.extend(big);
            // <<< Q8
            ignored.extend(
                w.entities
                    .iter()
                    .filter(|(_, e)| {
                        e.kind == data::EntityKind::MagmaCube
                            && (!over
                                || crate::home::dist(e.pos, body.pos) > crate::home::CUBE_FIGHT)
                    })
                    .map(|(id, _)| *id),
            );
        }
        // On the way home a blaze or a ghast is never fought, at any health (a fireball costs 6 to
        // 9 through iron and nothing heals): the trip's cover takes it (`home_recover`).
        // A rail wanted with a knocker near (`home::rail_wanted`) cuts a walk under way: the
        // planner lays the floor beside the feet before the next step.
        if home_trip
            // Q8: the Nether only: the rails and the guard are laid by the Nether's recovery, and an
            // overworld walk cut for them was cut again every tick.
            && w
                .dimension
                .as_ref()
                .is_some_and(|d| d.name == crate::home::NETHER)
            && matches!(
                self.task,
                // Not a tunnel's stairs (Q8: race 45779137282, the guard filled its own stair).
                Task::Explore(_) | Task::ToLog(_)
            )
            && (crate::home::rail_wanted(w).is_some()
                // >>> Q8
                || (crate::home::guard_next(w, self.ender.home.axis, &self.ender.home.guard_refused)
                    .is_some()
                    && self.headed.as_ref().is_none_or(|h| h.restock.is_none())))
                // <<< Q8
            && craft::count(w, data::ItemKind::Netherrack)
                + craft::count(w, data::ItemKind::Basalt)
                + craft::count(w, data::ItemKind::Cobblestone)
                > 0
        {
            let cut = self.task.name();
            self.task = Task::Idle;
            self.retry_at = tick;
            self.note(
                tick,
                format!("home: {cut} cut for a rail"),
                "a mob that knocks back near and no floor beside the feet".to_owned(),
            );
        }
        // >>> Q8 (issue 19): a shooter that first sees the bot on the trip cuts a walk or a tunnel
        // under way, so the trip's cover runs (Q10's race 45768707240 lane 1: three ghast fireballs
        // in a level tunnel at (75, 33, 179), 15.6 to dead, no cover note). Once a sighting; in the
        // Nether only (F3, race 45800967549: the overland legs cut 131 times in one tick by a
        // skeleton, the sighting never recorded outside the Nether's recovery).
        if home_trip
            && w.dimension
                .as_ref()
                .is_some_and(|d| d.name == crate::home::NETHER)
            && matches!(
                self.task,
                Task::Explore(_) | Task::ToLog(_) | Task::Stairs(_)
            )
            && self
                .ender
                .home
                .shooter_seen_at
                .is_none_or(|t| tick >= t + crate::home::SHOOTER_CLEAR_TICKS)
            && (crate::home::ghast_sees(w)
                || crate::home::skeleton_sees(w)
                || endermen::seen_by_far_shooter(w))
        {
            let cut = self.task.name();
            self.task = Task::Idle;
            self.retry_at = tick;
            self.ender.home.shooter_cuts += 1;
            self.ender.home.shooter_seen_at = Some(tick);
            self.note(
                tick,
                format!("home: {cut} cut for cover"),
                format!(
                    "a ghast, blaze or skeleton has the bot in sight; cut {}",
                    self.ender.home.shooter_cuts
                ),
            );
        }
        // <<< Q8
        if home_trip {
            ignored.extend(
                w.entities
                    .iter()
                    .filter(|(_, e)| {
                        matches!(
                            e.kind,
                            data::EntityKind::Blaze
                                | data::EntityKind::Ghast
                                | data::EntityKind::Skeleton
                        )
                    })
                    .map(|(id, _)| *id),
            );
        }
        let never_kinds: &[data::EntityKind] = if hunt_pocket || home_never_cubes {
            &[data::EntityKind::MagmaCube]
        } else {
            &[]
        };
        // >>> 76 (volley): ignored for any reason but the leave-alone; on the way home no shooter
        // is gone after at all (the trip's cover takes it).
        let hard: Vec<i32> = ignored
            .iter()
            .copied()
            .filter(|id| !soft.contains(id))
            .collect();
        let shot = |state: &volley::VolleyState| {
            (!home_trip)
                .then(|| volley::shot_foe(w, rules, state, &soft, &hard, tick))
                .flatten()
        };
        // Wall 12 (bow-mobs.md): a shooter passed with a bow and arrows held, noted once.
        if !home_trip
            && let Some((id, k, d, why)) =
                volley::passed_shooter(w, rules, &self.volley, &soft, &hard, tick)
        {
            self.volley.passed.push(id);
            self.note(
                tick,
                format!("volley: passed {k:?} {id}"),
                format!("{why}; {d:.0} off, during {}", self.task.name()),
            );
        }
        // <<< 76
        // <<< pearls
        // A swim off an island is in water on purpose: only another trap (lava, fire, a wall)
        // cuts it, and a foe or hunger waits for the far shore (wall 24).
        if matches!(self.task, Task::Swim(..) | Task::Boat(_))
            && matches!(trap, None | Some(escape::TrapKind::Water))
        {
            return None;
        }
        // A sunk deck's dig and the fetch under it are in water on purpose (structures wall 12).
        if trap == Some(escape::TrapKind::Water) && self.structures.in_deck_work(&self.task) {
            if !self.structures.deck_waited {
                self.structures.deck_waited = true;
                self.note(
                    tick,
                    format!("structure chest: {} stays in the water", self.task.name()),
                    "a sunk deck's work is in water on purpose; a water trap waits".to_owned(),
                );
            }
            return None;
        }
        // What is running: an escape whose trap holds, an eat or a hunt, else nothing.
        let running = match &self.task {
            Task::Escape(e) => Some(make::Always::Escape(e.kind)),
            Task::Defend(_) => Some(make::Always::Defend),
            Task::Eat(_) => Some(make::Always::Eat),
            Task::Hunt(_) => Some(make::Always::Hunt),
            Task::Idle
            | Task::ToLog(_)
            | Task::Explore(_)
            | Task::Dig(_)
            | Task::Craft(_)
            | Task::Place(_)
            | Task::Stairs(_)
            | Task::Smelt(_)
            // >>> stash (issue 77)
            | Task::Stash(_)
            | Task::Brew(_)
            | Task::Fetch(_)
            // <<< stash
            | Task::Redig(_)
            | Task::Scoop(_)
            | Task::Cast(_)
            | Task::Enter(_)
            // >>> eyes
            | Task::Throw(_)
            // <<< eyes
            // >>> E5
            | Task::Dragon(_)
            // <<< E5
            | Task::Give(_) // barter (82)
            | Task::Boat(_)
            | Task::Swim(..) => None,
        };
        // >>> E5 (walls 39, 44): a meal in hand is cut when the dragon comes in the End, and any
        // meal past its cap (dev race 46048455555 lane 1: an eat held 2,360 ticks).
        let running = self.meal_cut(w, tick, running);
        // <<< E5
        // Wall 28 (potions.md): with the rods held, a meal only to heal (not hungry) waits while a
        // spawner is awake beside the bot or a shooter sees it: the leave walk is the cure. Race
        // 47511076420's bots ate at food 16 to 17 among three blazes and a second meal cut the
        // walk away at tick 320 (food 17, health 5); 12 of 16 burned to death by the spawner.
        // #218: the pack's last meals are kept for a food bar under 18 (`heal_eat_floor`).
        if eat::floor_holds(w, rules) && tick >= self.floor_noted_at {
            self.floor_noted_at = tick + FAILURE_MEMORY_TICKS;
            self.note(
                tick,
                "meal kept: the last food is for a bar under 18".to_owned(),
                format!(
                    "health {:?} under {}, food {:?} already heals, {} points held at the floor {}",
                    w.player.health,
                    rules.engage_health,
                    w.player.food,
                    eat::food_points(w, rules),
                    rules.heal_eat_floor
                ),
            );
        }
        let heal_held = running != Some(make::Always::Eat)
            && !eat::hungry(w, rules)
            && eat::eat_to_heal(w, rules)
            // The leave walk's span only: the endermen leg rests out of sight by its own rules.
            && !self.ender.left
            && craft::count(w, data::ItemKind::BlazeRod) >= self.rods_wanted(w)
            // fx-late (#277): sealed in a heal pocket, the meal goes.
            && !self.heal_pocket.sealed
            && cover::unsafe_to_work(w).is_some();
        let mut heal_blocked = false;
        let mut cook_kept = false;
        // The first row in force, in order; a running eat or hunt stays in force until it ends.
        let mut chosen: Option<(String, make::Always)> = None;
        for (id, row) in &table.always {
            let in_force = match row {
                make::Always::Escape(k) => trap == Some(*k),
                // fx-late (#277): no retreat out of a heal pocket going up or rested in.
                make::Always::Defend if self.heal_pocket.holds() => false,
                make::Always::Defend => {
                    running == Some(make::Always::Defend)
                        || defend::foe_except_held(w, rules, &ignored, never_kinds, &held).is_some()
                        // >>> 76
                        || shot(&self.volley).is_some()
                        // <<< 76
                        || defend::under_fire(w, rules).is_some() // under fire (#168)
                        // Under-fire wall 9: a group of archers with a line, before any arrow.
                        || (tick >= self.group_retry_at && close_in::group(w, rules).is_some())
                }
                make::Always::Eat | make::Always::Hunt if running == Some(*row) => true,
                // fx-late (#277): no meal while a heal pocket goes up (its swap through the
                // cursor dropped the pocket's cobblestone, lane 1 of race 48223310586).
                make::Always::Eat if self.heal_pocket.holds() && !self.heal_pocket.sealed => false,
                // A hunt picks up all its drops before the meal: only an escape cuts it.
                make::Always::Eat => {
                    running != Some(make::Always::Hunt)
                        // >>> E5: never a meal in the perched dragon's reach.
                        && !self.dragon_holds_meal(w)
                        // <<< E5
                        && tick >= self.always_retry_at
                        && (eat::hungry(w, rules) || eat::eat_to_heal(w, rules))
                        && eat::best_food(w, rules).is_some()
                        && {
                            heal_blocked |= heal_held;
                            !heal_held
                        }
                }
                // Never into a cast, a scoop or a portal's entry (a lava bucket in hand, a frame
                // half built): the review of 2026-11-24 found a hunt could cut them.
                make::Always::Hunt => {
                    let hungry_hunt = hunt_may_cut(&self.task)
                        && tick >= self.always_retry_at
                        && ((eat::hungry(w, rules) && eat::best_food(w, rules).is_none())
                            || self.provisioning(w, rules))
                        && !hunt::prey(w, rules, self.hunt_radius(w, rules), &self.refused_prey)
                            .is_empty();
                    // The gate's cook is the food: a hunt does not cut it
                    // (`portal_gate::hunt_cuts_cook`).
                    let smelting = if let Task::Smelt(sm) = &self.task {
                        Some(sm.result)
                    } else {
                        None
                    };
                    let kept = hungry_hunt
                        && !portal_gate::hunt_cuts_cook(
                            self.portal_gate && !self.gate.ended,
                            smelting,
                        );
                    cook_kept |= kept;
                    (hungry_hunt && !kept)
                        // >>> string (76, 4d): a seen spider in the dark, during any task.
                        || (hunt_may_cut(&self.task)
                            && tick >= self.always_retry_at
                            && (self.string_chance(w, tick).is_some()
                                || self.bow_kit.heard.is_some()))
                    // <<< string
                }
            };
            if in_force {
                chosen = Some((id.clone(), *row));
                break;
            }
        }
        // The gate's stock asked for no hunt, hurt (`portal_gate::stock_hunts`): noted once.
        if self.portal_gate
            && !self.gate.ended
            && !self.gate.hurt_noted
            && !portal_gate::stock_hunts(
                &portal_gate::GateRules::compiled(),
                w.player.health,
                rules.danger_health,
            )
        {
            self.gate.hurt_noted = true;
            self.note(
                tick,
                "portal gate: no stocking hunt hurt".to_owned(),
                format!(
                    "health {:?} at or under danger health {}: the food row's stock waits; the hungry hunt as before",
                    w.player.health, rules.danger_health
                ),
            );
        }
        if cook_kept && !self.gate.cook_kept_noted {
            self.gate.cook_kept_noted = true;
            self.note(
                tick,
                "portal gate: the cook kept from a hunt".to_owned(),
                format!(
                    "food {:?} with a cook of food running: the hunt waits for it",
                    w.player.food
                ),
            );
        }
        // Wall 28: each hold counted, noted at most once in `FAILURE_MEMORY_TICKS`.
        if heal_blocked {
            self.heal_holds += 1;
            if tick >= self.heal_hold_noted_at {
                self.heal_hold_noted_at = tick + FAILURE_MEMORY_TICKS;
                self.note(
                    tick,
                    "heal-eat held: rods held, unsafe ground".to_owned(),
                    format!(
                        "health {:?}, food {:?}; {}; {} ticks held in the run",
                        w.player.health,
                        w.player.food,
                        cover::unsafe_to_work(w).unwrap_or_default(),
                        self.heal_holds
                    ),
                );
            }
        }
        let Some((id, row)) = chosen else {
            if let Some(make::Always::Escape(k)) = running {
                let said = match std::mem::replace(&mut self.task, Task::Idle) {
                    Task::Escape(e) => {
                        // A lava door fled unsealed and unhurt, counted; at
                        // `DOOR_STILL_AFTER` it is still lava, no longer a trap (barter.md:
                        // escape and explorer took turns at one door for 11,000 ticks).
                        if let Some(door) = escape::unsealed_flee(&e, w) {
                            let n = self.traps.fled_unsealed(door);
                            let what = if n == escape::DOOR_STILL_AFTER {
                                format!("lava door {door:?} held still")
                            } else {
                                format!("lava door {door:?} fled unsealed")
                            };
                            self.note(
                                tick,
                                what,
                                format!(
                                    "{n} of {} flees with no seal and no health lost; at {} \
                                     it is no longer a trap",
                                    escape::DOOR_STILL_AFTER,
                                    escape::DOOR_STILL_AFTER
                                ),
                            );
                        }
                        e.report()
                    }
                    Task::Idle
                    | Task::ToLog(_)
                    | Task::Explore(_)
                    | Task::Dig(_)
                    | Task::Craft(_)
                    | Task::Place(_)
                    | Task::Stairs(_)
                    | Task::Smelt(_)
                    // >>> stash (issue 77)
                    | Task::Stash(_)
                    | Task::Brew(_)
                    | Task::Fetch(_)
                    // <<< stash
                    | Task::Redig(_)
                    | Task::Scoop(_)
                    | Task::Cast(_)
                    | Task::Enter(_)
                    | Task::Boat(_)
                    | Task::Swim(..)
                    | Task::Defend(_)
                    | Task::Eat(_)
                    | Task::Hunt(_) => String::new(),
                    // >>> eyes
                    Task::Throw(_) => String::new(),
                    // <<< eyes
                    // >>> E5
                    Task::Dragon(_) => String::new(),
                    // <<< E5
                    Task::Give(_) => String::new(), // barter (82)
                };
                self.retry_at = tick;
                self.note(
                    tick,
                    format!("out of the {}", k.name()),
                    format!("dry land held; back to the goal; {said}"),
                );
            }
            return None;
        };
        if running != Some(row) {
            // Starting a row: what it cuts.
            if running == Some(make::Always::Eat) {
                self.acts.push(world::Act::ReleaseUse);
            }
            self.finish_walk();
            self.keep_batch();
            let cut = self.task.name();
            self.recover_cut(cut, tick); // recovery (issue 81): a cut walk is not a strike
            let task = match row {
                make::Always::Escape(k) => {
                    self.escapes += 1;
                    // Which lava: on the body, or at the door and where (nether-walk.md).
                    let door_cell = (k == escape::TrapKind::Lava && !body.in_lava)
                        .then(|| self.traps.door_at(w, path::feet_cell(body.pos)))
                        .flatten();
                    let door = door_cell
                        .map(|c| format!(" (at the door, {c:?}, the body not in it)"))
                        .unwrap_or_default();
                    self.note(
                        tick,
                        id,
                        format!("trapped in {}{door}; cut {cut}", k.name()),
                    );
                    // Stairs that cut into water: their target waits, or the next choice cuts the
                    // same stairs into the same water (blaze wall 16: 72 escapes in one run, each
                    // after "stairs up toward the log at (36, 88, 7)").
                    if k == escape::TrapKind::Water
                        && matches!(self.task, Task::Stairs(_))
                        && let Some((target, _, _)) = self.toward.take()
                    {
                        self.refuse(target, tick);
                        self.water_cuts.push(target);
                        self.note(
                            tick,
                            format!("refused {target:?}"),
                            "its stairs cut into water".to_owned(),
                        );
                    }
                    // fx-idle (#179): an explore leg that ends in a water escape is a leg with no
                    // way: the heading turns, as for a failed leg. Race 47626280828 (shore)
                    // rs-l07-b11 walked heading 270 into the sea 15 times, soaked after 600
                    // ticks each, swam back and took the same leg, until no-progress at 33,280.
                    if k == escape::TrapKind::Water
                        && let Task::Explore(walk) = &self.task
                    {
                        let target = walk.target;
                        let was = self.heading;
                        self.heading = self.turned(); // >>> lane seed (gen): the seed's side
                        self.note(
                            tick,
                            format!("explore leg into water: {target:?}"),
                            format!("cut by the water escape; heading {was} turned"),
                        );
                    }
                    // A hunt the water escape cuts is begun again on the same animal the tick the
                    // bot is out (config/goals.toml `hunt_water_cuts`): after that many in a row
                    // the animal is refused, as a failed hunt's is.
                    if k == escape::TrapKind::Water
                        && let Task::Hunt(h) = &self.task
                    {
                        let prey = h.prey;
                        let max = self
                            .table
                            .as_ref()
                            .map_or(0, |t| t.survival.hunt_water_cuts);
                        let (count, refuse) = hunt::water_cut(self.hunt_water_cut, prey, max);
                        self.hunt_water_cut = Some(count);
                        if refuse {
                            self.hunt_water_cut = None;
                            self.refused_prey.push(prey);
                            self.note(
                                tick,
                                format!("hunt refused: cut by the water escape, animal {prey}"),
                                format!(
                                    "{} hunts of it in a row ended in the water; another animal or none",
                                    count.1
                                ),
                            );
                        }
                    }
                    // fx-stall (#231, docs/problems/water-dig.md): a dig whose only stand is in
                    // the water never finishes (25 times slower afloat) before the water escape
                    // cuts it, and the escape lands the bot back by the same block. Race
                    // 47744845996's rs-l00-b12 cut the dig of (-644, 62, -12) 433 times, then
                    // no-progress. The block is refused as stairs cut into water are. A walk to a
                    // block (log, ore, stone) cut the same way is the same loop one step earlier
                    // (#223: race 47744845996's rs-l01-b02 swam toward the coal at
                    // (-100, 63, -19) 169 times).
                    let cut_at = if let Task::Dig(d) = &self.task {
                        Some(("dig", d.target))
                    } else if let Task::ToLog(walk) = &self.task {
                        Some(("walk to a block", walk.target))
                    } else {
                        None
                    };
                    if k == escape::TrapKind::Water
                        && let Some((what, target)) = cut_at
                    {
                        self.refuse(target, tick);
                        self.note(
                            tick,
                            format!("{what} cut by water: refused {target:?}"),
                            "its way or stand is in the water; the escape cut it".to_owned(),
                        );
                    }
                    let mut e = escape::Escape::new(k, w, tick);
                    e.door = door_cell;
                    Some(Task::Escape(Box::new(e)))
                }
                make::Always::Defend => {
                    // >>> sight (issue 76): hostiles in range the defend may not choose, noted.
                    self.note_unseen(w, tick, rules.ranged_radius, "a foe", &|e| {
                        defend::hostile(e.kind)
                    });
                    // <<< sight
                    // Under-fire wall 9: a group of archers with a line is left, not fought:
                    // neither the melee nor the bow takes one of them up (at full health the
                    // radius's own defend chose the nearest and fought it).
                    let grouped =
                        tick >= self.group_retry_at && close_in::group(w, rules).is_some();
                    match defend::foe_except_held(w, rules, &ignored, never_kinds, &held)
                        .filter(|(_, k)| !(grouped && defend::BOW_SHOOTERS.contains(k)))
                    {
                        Some((foe, kind)) => {
                            let mut d = defend::Defend::new(w, foe, kind, rules, tick);
                            // Under-fire wall 9: one archer at hand under its retreat line
                            // and over the danger line is struck, not backed away from.
                            let hand = d.stance == defend::Stance::Retreat
                                && close_in::at_hand_of(w, rules, foe)
                                && defend::at_hand_stance(w, kind, rules) == defend::Stance::Fight;
                            if hand {
                                d.stance = defend::Stance::Fight;
                                d.closing = true;
                                self.at_hands += 1;
                            }
                            let label = if hand {
                                "at hand".to_owned()
                            } else {
                                format!("{:?}", d.stance)
                            };
                            self.note(
                                tick,
                                format!("defend {kind:?} {foe} ({label})"),
                                format!(
                                    "a hostile within {}; health {:?}; {} at hand in the run; cut {cut}",
                                    rules.defend_radius, w.player.health, self.at_hands
                                ),
                            );
                            Some(Task::Defend(Box::new(d)))
                        }
                        // >>> 76 (volley): a shooter the melee leaves, shot from here.
                        None => shot(&self.volley)
                            .filter(|(_, k)| !(grouped && defend::BOW_SHOOTERS.contains(k)))
                            .map(|(foe, kind)| {
                            let mut d = defend::Defend::new(w, foe, kind, rules, tick);
                            d.by_bow = true;
                            // >>> 76 (bow-mobs wall 21): a shooter the melee leaves for health.
                            if volley::answers(w, rules, foe) {
                                self.note(
                                    tick,
                                    format!("volley: the bow answers {kind:?} {foe}"),
                                    format!(
                                        "health {:?}, {} arrows: shot back, not closed on",
                                        w.player.health,
                                        bow::arrows(w)
                                    ),
                                );
                            }
                            // <<< 76
                            self.note(
                                tick,
                                format!("defend {kind:?} {foe} (by the bow)"),
                                format!(
                                    "a shooter the melee cannot reach (or a shot_only kind) within {}; health {:?}; {} arrows; cut {cut}",
                                    volley::max_range(kind, rules),
                                    w.player.health,
                                    bow::arrows(w)
                                ),
                            );
                            Task::Defend(Box::new(d))
                        })
                        // <<< 76
                        // >>> under fire (#168, #175): shot at with no other answer, to cover.
                        // >>> close in (#168): one archer near and health over its line: fought.
                        .or_else(|| {
                            let fire = close_in::lone(w, rules).filter(|(foe, ..)| {
                                !self
                                    .close_in_refused
                                    .iter()
                                    .any(|(f, until)| f == foe && tick < *until)
                            })?;
                            let mut d = defend::Defend::new(w, fire.0, fire.1, rules, tick);
                            if d.stance != defend::Stance::Fight {
                                return None;
                            }
                            d.closing = true;
                            self.close_ins += 1;
                            self.note(
                                tick,
                                format!("defend {:?} {} (close in)", fire.1, fire.0),
                                format!(
                                    "under fire from one archer {:.1} off; health {:?} over {}: \
                                     closed in on, held to {}; {} in the run; cut {cut}",
                                    fire.2,
                                    w.player.health,
                                    rules.shooter_retreat_health,
                                    close_in::closing_line(rules),
                                    self.close_ins
                                ),
                            );
                            Some(Task::Defend(Box::new(d)))
                        })
                        // <<< close in
                        // Under-fire wall 9: one archer at hand, health over the danger line:
                        // struck where it stands, not walled against.
                        .or_else(|| {
                            let fire = close_in::at_hand(w, rules).filter(|(foe, ..)| {
                                !self
                                    .close_in_refused
                                    .iter()
                                    .any(|(f, until)| f == foe && tick < *until)
                            })?;
                            if defend::at_hand_stance(w, fire.1, rules) != defend::Stance::Fight {
                                return None;
                            }
                            let mut d = defend::Defend::new(w, fire.0, fire.1, rules, tick);
                            d.stance = defend::Stance::Fight;
                            d.closing = true;
                            self.at_hands += 1;
                            self.note(
                                tick,
                                format!("defend {:?} {} (at hand)", fire.1, fire.0),
                                format!(
                                    "under fire from one archer {:.1} off, within {}; health {:?} \
                                     over {}: struck where it stands; {} in the run; cut {cut}",
                                    fire.2,
                                    close_in::AT_HAND,
                                    w.player.health,
                                    close_in::closing_line(rules),
                                    self.at_hands
                                ),
                            );
                            Some(Task::Defend(Box::new(d)))
                        })
                        // Under-fire wall 9: two or more archers with a line: left at once,
                        // arrows or none yet; their ground waits.
                        .or_else(|| {
                            if tick < self.group_retry_at {
                                return None;
                            }
                            let g = close_in::group(w, rules)?;
                            self.group_retry_at = tick + close_in::GROUP_RETRY_TICKS;
                            self.group_leaves += 1;
                            if let Some(e) = w.entities.get(&g.0) {
                                self.dangers.retain(|(_, until, _)| tick < *until);
                                self.dangers.push((
                                    path::feet_cell(e.pos),
                                    tick + FAILURE_MEMORY_TICKS,
                                    close_in::GROUP_RANGE,
                                ));
                            }
                            self.note(
                                tick,
                                format!("defend {:?} {} (a group of archers)", g.1, g.0),
                                format!(
                                    "{} bow shooters with a line within {}, the nearest {:.1} off; \
                                     health {:?}: left before the next arrow, its ground waits \
                                     {FAILURE_MEMORY_TICKS} ticks; {} in the run; cut {cut}",
                                    g.3,
                                    close_in::GROUP_RANGE,
                                    g.2,
                                    w.player.health,
                                    self.group_leaves
                                ),
                            );
                            Some(Task::Defend(Box::new(defend::Defend::from_group(
                                w, g, rules, tick,
                            ))))
                        })
                        .or_else(|| {
                            let fire = defend::under_fire(w, rules)?;
                            self.under_fire += 1;
                            // #168: a shooter the plain sight check does not see.
                            if defend::past_a_thin_block(w, fire.0) {
                                self.fire_thin += 1;
                                self.note(
                                    tick,
                                    format!(
                                        "under fire past a thin block: {:?} {}",
                                        fire.1, fire.0
                                    ),
                                    format!(
                                        "its arrows land and its line passes a partial block: \
                                         cover is looked for behind full blocks; {} in the run",
                                        self.fire_thin
                                    ),
                                );
                            }
                            self.fire_hold_begin(tick);
                            self.note(
                                tick,
                                format!("defend {:?} {} (under fire)", fire.1, fire.0),
                                format!(
                                    "shot within {} ticks, {:.1} off with a line to the bot; \
                                     health {:?}; to cover; {} in the run; cut {cut}",
                                    defend::UNDER_FIRE_TICKS,
                                    fire.2,
                                    w.player.health,
                                    self.under_fire
                                ),
                            );
                            Some(Task::Defend(Box::new(defend::Defend::under_fire(
                                w, fire, rules, tick,
                            ))))
                        }),
                        // <<< under fire
                    }
                }
                make::Always::Eat => eat::best_food(w, rules).map(|f| {
                    self.note(
                        tick,
                        format!("eat {}", f.name().unwrap_or_default()),
                        format!(
                            "food {:?} under {}; cut {cut}",
                            w.player.food, rules.hungry_below
                        ),
                    );
                    Task::Eat(eat::Eat::new(w, f, tick))
                }),
                // >>> string (76, 4d): the string chance first, noted by the kit.
                make::Always::Hunt => match self.string_hunt(w, tick) {
                    Some(t) => t,
                    // <<< string
                    None => self.choose_prey(w, rules, tick).map(|h| {
                        self.note(
                            tick,
                            format!("hunt {:?} {}", h.kind, h.prey),
                            format!(
                                "food {:?} and nothing edible held; cut {cut}",
                                w.player.food
                            ),
                        );
                        Task::Hunt(Box::new(h))
                    }),
                },
            };
            let Some(task) = task else {
                self.always_retry_at = tick + RETRY_TICKS;
                return None;
            };
            self.begin(task);
        }
        // What a defend did this tick, for the ledger (blaze-fight walls 2 and 3).
        let mut said: Vec<String> = Vec::new();
        let (c, act, ended) = match &mut self.task {
            Task::Escape(e) => {
                let (c, act) = e.step(w, tick);
                // A window the cut task left open is closed (config/goals.toml
                // `escape_closes_window`): every tool hold waits while one is open, so a notch's
                // dig never began. Arm E's run 51096476077 rs-l00-b00 was cut from a smelt in a
                // pool one block deep with the furnace's window open (probe 51127608607: "window
                // Some(Window { id: 17, menu: 14"), and 15 escapes each sat 1,200 ticks on
                // "dig (-209, 21, -147)" to the no-progress stop.
                let on = self
                    .table
                    .as_ref()
                    .is_some_and(|t| t.survival.escape_closes_window);
                let stray = escape::stray_window(w, on, act.is_some());
                let act = if stray.is_some() {
                    Some(world::Act::CloseWindow)
                } else {
                    act
                };
                // Issue 172: the escape's own notes (a lift lid dug, a rise to the lift).
                let own = std::mem::take(&mut e.notes);
                // A long escape says what it tries, though it never stalls (16e: two ran 23,000
                // ticks, moving, with nothing in the ledger).
                let ran = tick.saturating_sub(e.started);
                let due = ran >= ESCAPE_REPORT_TICKS * (e.reports + 1);
                if due {
                    e.reports += 1;
                }
                let say = due.then(|| format!("{} ticks; trail: {}", ran, e.trail.join(" / ")));
                for (what, why) in own {
                    self.note(tick, what, why);
                }
                if let Some(why) = say {
                    self.note(tick, "escape still trapped".to_owned(), why);
                }
                if let Some(window) = stray {
                    self.note(
                        tick,
                        "escape: a window left open closed".to_owned(),
                        format!("{window}: no tool reaches the hand with it open"),
                    );
                }
                (c, act, None)
            }
            Task::Defend(d) => {
                let (sent, landed) = (d.swings, d.landed);
                // >>> 76 (volley): an arrow that hurt the foe is a blow landed (its patience and
                // wall 30's leave-alone read it); the volley takes the tick when it has a shot.
                if self.volley.hit_now.contains(&d.foe) {
                    d.last_hit_at = tick;
                }
                // >>> 171 (open-window): a window the cut task left open is closed first. A
                // stash's chest opened in the tick a defend cut it (race 47668462141's
                // rs-l02-b06): every weapon hold waits while a window is open, so the bot held
                // the chest, swung 0 times and stood through 7 zombie blows to its death.
                let stray = w.window.as_ref().filter(|_| w.click.is_none());
                let (c, act, status) = match stray {
                    Some(win) => {
                        said.push(format!(
                            "a window left open closed (window {}, menu {}): the weapon cannot \
                             be held with it open",
                            win.id, win.menu
                        ));
                        (
                            physics::Controls {
                                yaw: f64::from(w.player.yaw),
                                ..physics::Controls::default()
                            },
                            Some(world::Act::CloseWindow),
                            defend::DefendStatus::Running,
                        )
                    }
                    None => match self.volley.step(w, rules, d, tick) {
                        Some(r) => r,
                        None => d.step(w, rules, tick),
                    },
                };
                // <<< 171
                // After the fight, with no foe near, arrows and bows lying in sight are picked up
                // on a found route, the defend held until the walk ends.
                let (mut c, act, status) = if status == defend::DefendStatus::Done {
                    let quiet = defend::foe_except_held(w, rules, &ignored, never_kinds, &held).is_none()
                        && defend::nearest_foe(w, rules.ranged_radius).is_none();
                    match self.volley.collect(w, rules, quiet, tick) {
                        Some(c) => (c, act, defend::DefendStatus::Running),
                        None => (c, act, status),
                    }
                } else {
                    (c, act, status)
                };
                self.acts.append(&mut self.volley.acts);
                said.extend(
                    std::mem::take(&mut self.volley.notes)
                        .into_iter()
                        .map(|(what, why)| format!("{what}: {why}")),
                );
                // <<< 76
                // >>> Q8 (issue 19): a fight at a lava edge sneaks: the server holds a sneaking
                // body on its block, its own steps and a knock-back (race 45758211666 lane 2 was
                // hit into the lava sea fighting small cubes on the island by the join).
                if !c.jump && crate::home::at_lava_edge(w) {
                    c.sneak = true;
                    d.edge_sneak_ticks += 1;
                }
                // <<< Q8
                said.extend(std::mem::take(&mut d.notes));
                self.swings_sent += u64::from(d.swings.saturating_sub(sent));
                self.swings_landed += u64::from(d.landed.saturating_sub(landed));
                let ended = match status {
                    defend::DefendStatus::Running => None,
                    defend::DefendStatus::Done => {
                        // Fled a creeper: its ground waits, or the next walk goes straight back
                        // to it (wall 29).
                        // A ranged foe no strike reached: left alone a while, or it is chosen
                        // again at once (one bot fought one skeleton 51 times: wall 30).
                        // Any foe never struck that never hurt the bot, too: a spider in a pit
                        // under the eye was fought 96 times in one run (blaze wall 15).
                        let unhurt = d
                            .health_start
                            .zip(w.player.health)
                            .is_some_and(|(was, now)| now >= was);
                        // gen-g4 wall 16: no way to a shooter and no hurt: its whole kind out
                        // of reach waits (the hold is read where `ignored` is built).
                        // close in (#168): an archer a close-in found no way to is not closed
                        // in on again a while.
                        // Under-fire wall 9: behind a wall it placed, the next choice eats and
                        // leaves away from the shooter, not past it.
                        if d.wall_blocks > 0 {
                            self.wall_left =
                                Some((d.foe, d.kind, path::feet_cell(d.last_seen), tick, false));
                        }
                        if d.closing && d.given_up {
                            self.close_in_refused.retain(|(_, until)| tick < *until);
                            self.close_in_refused
                                .push((d.foe, tick + FAILURE_MEMORY_TICKS));
                            said.push(format!(
                                "close in on {:?} {}: no way, left {FAILURE_MEMORY_TICKS} ticks",
                                d.kind, d.foe
                            ));
                        }
                        if d.given_up
                            && d.landed == 0
                            && unhurt
                            && rules.ranged.contains(&d.kind)
                            && self.no_way_hold.is_none()
                            && let Some(h) = w.player.health
                        {
                            self.no_way_hold = Some((d.kind, tick + FAILURE_MEMORY_TICKS, h));
                            self.travel.no_way_holds += 1;
                            said.push(format!(
                                "no way to {:?}: its kind out of reach waits {FAILURE_MEMORY_TICKS} ticks while health holds at {h:.1}; {} in the run",
                                d.kind, self.travel.no_way_holds
                            ));
                        }
                        if !rules.never_fight.contains(&d.kind)
                            && d.last_hit_at == d.started
                            && (rules.ranged.contains(&d.kind) || unhurt)
                        {
                            self.ignored_foes.retain(|(_, until)| tick < *until);
                            self.ignored_foes.push((d.foe, tick + FAILURE_MEMORY_TICKS));
                        }
                        if rules.never_fight.contains(&d.kind) {
                            self.dangers.retain(|(_, until, _)| tick < *until);
                            self.dangers.push((
                                path::feet_cell(d.last_seen),
                                tick + FAILURE_MEMORY_TICKS,
                                rules.flee_clear,
                            ));
                        }
                        // #178: a standoff ended the retreat: the foe held while it stays out.
                        if let Some(left) = d.standoff_left {
                            self.standoff_holds.retain(|(_, until, _, _)| tick < *until);
                            self.standoff_holds.push((
                                d.foe,
                                tick + FAILURE_MEMORY_TICKS,
                                left,
                                d.standoff_at,
                            ));
                            self.standoffs += 1;
                            said.push(format!(
                                "standoff hold: {:?} {} not fled from while past {:.1}{} for {} \
                                 ticks; {} in the run",
                                d.kind,
                                d.foe,
                                defend::standoff_line(rules, left),
                                if d.standoff_at.is_some() {
                                    " and put"
                                } else {
                                    ""
                                },
                                FAILURE_MEMORY_TICKS,
                                self.standoffs
                            ));
                        }
                        Some(Ok(format!(
                            "defended: {} swings, {} landed, {:?}, {} steps held back; {:?} health {:?} to {:?}, foe up to {:.1} over the eye, charging {} ticks, kept off {} ticks, sweeps held {} ticks, dodged {} fireballs ({} with a velocity), {} swings falling, {} in passing, {} steps held from fire, {} steps to rods on the deck, {} steps off fire on the deck, {} ticks sneaked at a lava edge; footwork: {} blows of its kind taken in reach, backed out {} times ({} ticks), circled {} ({} ticks), guarded {} ({} ticks), stood {} ({} ticks), {} ticks dug in",
                            d.swings,
                            d.landed,
                            d.stance,
                            d.held_back,
                            d.kind,
                            d.health_start,
                            w.player.health,
                            d.max_dy,
                            d.charged_ticks,
                            d.kept_off,
                            d.sweeps_held,
                            d.dodges,
                            d.dodges_known,
                            d.falling_swings,
                            d.passing_swings,
                            d.fire_held,
                            d.rod_steps,
                            d.fire_steps,
                            d.edge_sneak_ticks,
                            d.foot_counts.taken,
                            d.foot_counts.backs,
                            d.foot_counts.back_ticks,
                            d.foot_counts.circles,
                            d.foot_counts.circle_ticks,
                            d.foot_counts.guards,
                            d.foot_counts.guard_ticks,
                            d.foot_counts.stands,
                            d.foot_counts.stand_ticks,
                            d.dug_in_ticks
                        )
                        // 75e: the stays in a blaze's touch while it is spent.
                        + &format!(
                            ", stayed in a blaze's touch {} ({} ticks)",
                            d.touch_stays, d.touch_stay_ticks
                        )
                        // >>> 76
                        + &format!(
                            ", {} creeper ranks{}; volley {} shots, {} hits, {} misses, {} kills",
                            d.creeper_ranks,
                            if d.by_bow { ", by the bow" } else { "" },
                            self.volley.shots,
                            self.volley.hits,
                            self.volley.misses,
                            self.volley.kills
                        )))
                        // <<< 76
                    }
                };
                (c, act, ended)
            }
            Task::Eat(e) => {
                let (act, status) = e.step(w, tick);
                // >>> 85 (wall 19): a stray window closed for the meal, counted.
                if act == Some(world::Act::CloseWindow) {
                    let item = e.item;
                    self.note(
                        tick,
                        "eat: a window left open closed".to_owned(),
                        format!("{item:?} could not reach the hand with it open"),
                    );
                }
                // <<< 85
                let ended = match status {
                    eat::EatStatus::Running => None,
                    eat::EatStatus::Done => Some(Ok("ate".to_owned())),
                    eat::EatStatus::Failed(f) => Some(Err(format!("eat failed: {f:?}"))),
                };
                (Controls::default(), act, ended)
            }
            Task::Hunt(h) => {
                let (c, act, status) = h.step(w, rules, tick);
                let ended = match status {
                    hunt::HuntStatus::Running => None,
                    hunt::HuntStatus::Done => Some(Ok(format!("hunt done: {} swings", h.swings))),
                    hunt::HuntStatus::Failed(f) => {
                        self.refused_prey.push(h.prey);
                        Some(Err(format!("hunt failed: {f:?}")))
                    }
                };
                (c, act, ended)
            }
            Task::Idle
            | Task::ToLog(_)
            | Task::Explore(_)
            | Task::Dig(_)
            | Task::Craft(_)
            | Task::Place(_)
            | Task::Stairs(_)
            | Task::Smelt(_)
            // >>> stash (issue 77)
            | Task::Stash(_)
            | Task::Brew(_)
            | Task::Fetch(_)
            // <<< stash
            | Task::Redig(_)
            | Task::Scoop(_)
            | Task::Cast(_)
            | Task::Enter(_)
            // >>> eyes
            | Task::Throw(_)
            // <<< eyes
            // >>> E5
            | Task::Dragon(_)
            // <<< E5
            | Task::Give(_) // barter (82)
            | Task::Boat(_)
            | Task::Swim(..) => return None,
        };
        self.acts.extend(act);
        for what in said {
            self.note(tick, what, "defend".to_owned());
        }
        if let Some(end) = ended {
            match (&self.task, &end) {
                (Task::Eat(_), Ok(_)) => self.meals += 1,
                (Task::Hunt(_), Ok(_)) => self.kills += 1,
                _ => {}
            }
            match end {
                Ok(what) => self.note(tick, what, "back to the goal".to_owned()),
                Err(what) => {
                    *self.failures.entry(what.clone()).or_default() += 1;
                    self.always_retry_at = tick + RETRY_TICKS;
                    self.note(tick, what, "not again for a while".to_owned());
                }
            }
            self.task = Task::Idle;
            self.retry_at = tick;
        }
        Some(c)
    }

    /// Starving hunts farther (clojurecraft's `starving-radius`). With the portal gate on and
    /// not ended, the food row's `reach` when it is the larger: animals passed on every
    /// overworld step are taken, so the gate has little left to find (director Dec 21 2:10 PM).
    fn hunt_radius(&self, w: &World, rules: &make::SurvivalRules) -> f64 {
        let base = if w.player.food.is_some_and(|f| f <= rules.starving_below) {
            rules.starving_radius
        } else {
            rules.hunt_radius
        };
        // Not while the gate's hunt is held (`portal_gate::hunt_hold`: hurt, the opening, the
        // dark): the hunt is then the survival table's own, near the feet.
        if self.portal_gate && !self.gate.ended && self.gate_hunt_hold(w, rules).is_none() {
            let gate = portal_gate::GateRules::compiled();
            return base.max(f64::from(gate.reach(portal_gate::RowId::Food)));
        }
        base
    }

    /// The hold on the gate's stocking hunt now (`portal_gate::hunt_hold`): the health, the
    /// stage reached, and night or dusk within `DUSK_MARGIN` by the server's day clock.
    fn gate_hunt_hold(
        &self,
        w: &World,
        rules: &make::SurvivalRules,
    ) -> Option<portal_gate::HuntHold> {
        let dark = w
            .day_time()
            .is_some_and(|t| world::time::ticks_to_dusk(t) < DUSK_MARGIN);
        portal_gate::hunt_hold(
            &portal_gate::GateRules::compiled(),
            w.player.health,
            rules.danger_health,
            w.stage_reached,
            dark,
        )
    }

    /// Food animals the gate's hunt would take and its hold passes (the opening, the dark),
    /// each noted once: seen within the food row's reach, beyond the radius the hunt has now,
    /// while the bot is short of the row's count.
    fn gate_passed(&mut self, w: &World, rules: &make::SurvivalRules, tick: u64) {
        if !tick.is_multiple_of(GAME_SIGHT_TICKS) || !self.portal_gate || self.gate.ended {
            return;
        }
        let Some(hold) = self.gate_hunt_hold(w, rules) else {
            return;
        };
        if hold == portal_gate::HuntHold::Hurt
            || !matches!(self.aim, Aim::Nether | Aim::Race)
            || w.dimension
                .as_ref()
                .is_none_or(|d| d.name != "minecraft:overworld")
        {
            return;
        }
        let gate = portal_gate::GateRules::compiled();
        let want = i32::try_from(gate.want(portal_gate::RowId::Food)).unwrap_or(0);
        let held = eat::meat_pieces(&held(w), rules);
        if held >= want {
            return;
        }
        let reach = f64::from(gate.reach(portal_gate::RowId::Food));
        let radius = self.hunt_radius(w, rules);
        for (id, kind, d) in hunt::game_beyond(w, rules, radius, &self.gate_passed_seen)
            .into_iter()
            .filter(|(_, _, d)| *d <= reach)
            .take(hunt::CANDIDATES)
        {
            if self.gate_passed_seen.len() >= GAME_SEEN_KEPT {
                self.gate_passed_seen.remove(0);
            }
            self.gate_passed_seen.push(id);
            self.note(
                tick,
                format!("portal gate: food animal passed: {kind:?} {id} at {d:.0}"),
                format!(
                    "{}: the food row's hunt (reach {reach:.0}) waits; {held} of {want} pieces of meat held",
                    hold.name()
                ),
            );
        }
    }

    /// Food animals seen and not hunted, counted (director Dec 21 2:10 PM): once a second in
    /// the overworld while short of the meat stock, each animal in view beyond the hunt's
    /// radius is noted once, with its kind and distance. A count only: nothing is chosen here.
    fn game_sighted(&mut self, w: &World, rules: &make::SurvivalRules, tick: u64) {
        if !tick.is_multiple_of(GAME_SIGHT_TICKS) || !self.provisioning(w, rules) {
            return;
        }
        let radius = self.hunt_radius(w, rules);
        for (id, kind, d) in hunt::game_beyond(w, rules, radius, &self.game_seen)
            .into_iter()
            .take(hunt::CANDIDATES)
        {
            if self.game_seen.len() >= GAME_SEEN_KEPT {
                self.game_seen.remove(0);
            }
            self.game_seen.push(id);
            self.note(
                tick,
                format!("food animal seen, not hunted: {kind:?} {id} at {d:.0}"),
                format!(
                    "beyond the hunt's {radius:.0} blocks; {} pieces of meat held",
                    eat::meat_pieces(&held(w), rules)
                ),
            );
        }
    }

    /// The nearest animal a route reaches, of the first `CANDIDATES` (the churn invariant: a
    /// hunt with no way is never started); the others tried are refused for a while.
    fn choose_prey(
        &mut self,
        w: &World,
        rules: &make::SurvivalRules,
        tick: u64,
    ) -> Option<hunt::Hunt> {
        let radius = self.hunt_radius(w, rules);
        // >>> sight (issue 76): game in range the hunt may not choose, noted.
        self.note_unseen(w, tick, radius, "prey", &|e| hunt::game(e.kind, rules));
        // <<< sight
        for (id, kind) in hunt::prey(w, rules, radius, &self.refused_prey)
            .into_iter()
            .take(hunt::CANDIDATES)
        {
            let mut h = hunt::Hunt::new(w, id, kind, tick);
            // >>> 76 (wall 8): a chicken's feathers are picked up with its meat (the arrows'
            // feathers; 27 of 168 bots of the Dec 2 races held one, all from chance walks).
            if kind == data::EntityKind::Chicken {
                h.extra = vec![data::ItemKind::Feather];
            }
            // <<< 76
            // >>> beds (79): a sheep's wool picked up with its meat while a bed is wanted.
            let wool = self.bed_food_wool(w, id);
            h.extra.extend(wool);
            // <<< beds
            if h.reachable(w, tick) {
                if let Some(k) = wool {
                    self.bed_food_wool_noted(id, k, tick);
                }
                return Some(h);
            }
            self.refused_prey.push(id);
        }
        None
    }

    fn finish_walk(&mut self) {
        if let Some(w) = self.task.walk() {
            self.longest_stall = self.longest_stall.max(w.longest_stall);
            self.expanded += w.expanded;
        }
    }

    fn refuse(&mut self, c: Cell, tick: u64) {
        let e = self.refused.entry(c).or_insert((0, 0));
        e.1 += 1;
        e.0 = if e.1 >= BLOCKED_AFTER {
            u64::MAX
        } else {
            tick + FAILURE_MEMORY_TICKS
        };
    }

    /// A walk into the area around `c` stopped getting closer: every target within
    /// `AREA_RADIUS` refused a while, and for good (until a relocation clears it) once walks
    /// there have stalled `BLOCKED_AFTER` times, as a cell is. True when refused for good.
    fn stalled_area(&mut self, c: Cell, tick: u64) -> bool {
        let near = |a: Cell| {
            let (dx, dy, dz) = (
                f64::from(a.0 - c.0),
                f64::from(a.1 - c.1),
                f64::from(a.2 - c.2),
            );
            (dx * dx + dy * dy + dz * dz).sqrt() <= AREA_RADIUS
        };
        self.stalled.push(c);
        let n = self.stalled.iter().filter(|a| near(**a)).count();
        let until = if n >= BLOCKED_AFTER as usize {
            u64::MAX
        } else {
            tick + FAILURE_MEMORY_TICKS
        };
        self.refused_areas.push((c, until));
        until == u64::MAX
    }

    /// fx-idle (#179): the ledger line of a walk area refused for good, so its firings count.
    fn note_area_for_good(&mut self, for_good: bool, c: Cell, f: walk::Failure, tick: u64) {
        if !for_good {
            return;
        }
        self.note(
            tick,
            format!("log area refused for good: {c:?}"),
            format!(
                "{BLOCKED_AFTER} walks within {AREA_RADIUS} of it failed ({f:?} the last); until a relocation"
            ),
        );
    }

    /// Whether a target cell is refused at `tick` (cells, areas, dangers, fallen-from trunks).
    pub fn refused_now(&self, c: Cell, tick: u64) -> bool {
        let near = |(a, b): (Cell, Cell)| {
            let (dx, dy, dz) = (
                f64::from(a.0 - b.0),
                f64::from(a.1 - b.1),
                f64::from(a.2 - b.2),
            );
            (dx * dx + dy * dy + dz * dz).sqrt() <= AREA_RADIUS
        };
        self.refused.get(&c).is_some_and(|(until, _)| tick < *until)
            || crate::shot::crowd_refuses(&self.crowd_cells, c, tick)
            || self.dangers.iter().any(|(centre, until, r)| {
                tick < *until && {
                    let (dx, dy, dz) = (
                        f64::from(centre.0 - c.0),
                        f64::from(centre.1 - c.1),
                        f64::from(centre.2 - c.2),
                    );
                    (dx * dx + dy * dy + dz * dz).sqrt() <= *r
                }
            })
            || self
                .refused_areas
                .iter()
                .any(|(centre, until)| tick < *until && near((*centre, c)))
            // fx-stall (#196): a trunk a climb fell from, at any height (`Plan::climb_fall`).
            || self.iron.fall_columns.iter().any(|(x, z)| {
                let (dx, dz) = (f64::from(x - c.0), f64::from(z - c.2));
                (dx * dx + dz * dz).sqrt() <= AREA_RADIUS
            })
    }

    /// Short of the food reserve in the overworld on the way to the Nether (issue 16a): animals in
    /// view are hunted then, not only when hungry.
    fn provisioning(&self, w: &World, rules: &make::SurvivalRules) -> bool {
        // Walled in for the cook (wall 11): no animal is gone after from the hut.
        let walled = self.hut_done && self.hut_blocks > 0 && !self.readied;
        !walled
            && matches!(self.aim, Aim::Nether | Aim::Race)
            && w.dimension
                .as_ref()
                .is_some_and(|d| d.name == "minecraft:overworld")
            && if rules.meat_stock > 0 {
                // With the portal gate on and not ended, its food row's count is the stock when
                // it is the larger (config/portal_gate.toml).
                // Not while the gate's hunt is held (`portal_gate::hunt_hold`: hurt, the
                // opening, the dark): the stock is then the survival table's own.
                let gate = if self.portal_gate
                    && !self.gate.ended
                    && self.gate_hunt_hold(w, rules).is_none()
                {
                    let gate = portal_gate::GateRules::compiled();
                    i32::try_from(gate.want(portal_gate::RowId::Food)).unwrap_or(0)
                } else {
                    0
                };
                eat::meat_pieces(&held(w), rules) < rules.meat_stock.max(gate)
            } else {
                eat::food_points(w, rules) < rules.food_reserve
            }
    }

    /// Armour held but not worn goes on (issue 16): a quick move (shift-click) of the piece from the
    /// inventory takes it to its armour slot. One a second, while window 0 is the open one.
    fn equip(&mut self, w: &World, tick: u64) {
        if tick < self.equip_at || w.window.is_some() {
            return;
        }
        // A nearly full inventory drops a stack of junk first, by the same quick-move clock.
        // >>> overland and stronghold
        // >>> keep (issue 77, brain/ruststeve/design/keep-rule.md): what may go is config/keep.toml's
        // rows for the contexts that hold, the old gates unchanged (`keep::Context`).
        let ctx = self.keep_contexts(w);
        let reached = w.stage_reached;
        let table = match self.keep.table.clone() {
            Ok(k) => Some(k),
            Err(e) => {
                if !self.keep_noted {
                    self.keep_noted = true;
                    self.note(
                        tick,
                        format!("keep table unreadable: {e}"),
                        "the drop rule falls back to the goals.toml junk lists".to_owned(),
                    );
                }
                None
            }
        };
        let junk = match &table {
            Some(k) => k.junk(reached, &ctx),
            None => self.junk_lists(&ctx),
        };
        // >>> beds (79): wool is no junk while a bed is wanted and none is held.
        let junk = self.bed_keep_wool(w, junk, tick);
        // <<< beds (79)
        // The least needed stack goes first; the fallback keeps the old slot order.
        let rank = |kind: data::ItemKind, held: i32| {
            table
                .as_ref()
                .map_or(keep::Rank::Surplus, |k| k.rank(kind, held, reached, &ctx))
        };
        // <<< keep
        // A kind that came back after its drop is held back (`junk_watch`, `junk_now`).
        self.junk_watch(w, tick);
        let walking = matches!(self.task, Task::Explore(_));
        // fx-late: the junk with no hold, for a kept item on the cursor (below).
        let junk_all = junk.clone();
        let junk = stronghold::junk_now(&junk, &self.stronghold.junk_held, tick, walking);
        // In a hut nothing is dropped: a drop lands inside and comes back (Q7's race
        // 45741154601); its blocks are the hut's walls instead (`overland_hut_step`).
        let (junk, junk_all) = if self.overland.hut.is_some() {
            (Vec::new(), Vec::new())
        } else {
            (junk, junk_all)
        };
        // <<< overland and stronghold
        // Wall 28 (potions.md): the full pack's wait in `nether_task` asks this, the drop the
        // rule would make, not the goals.toml list (which holds the bed's wool as junk).
        self.drop_due = junk_slot_by(&w.inventory.slots, &junk, &rank).is_some();
        // A click no reply came to, with the pack full of junk: window 0 asked for again, so the
        // drop below can go (overworld-leg wall 10: a craft's take into a full pack drew no
        // reply, the click stayed pending, and no junk was dropped for 1,600 ticks until the
        // planner was stuck).
        if let Some(c) = w.click
            && tick.saturating_sub(c.at_tick) > craft::CLICK_PATIENCE_TICKS
            && w.inventory.carried.is_none()
            && junk_slot(&w.inventory.slots, &junk).is_some()
        {
            self.equip_at = tick + EQUIP_TICKS;
            self.acts.push(world::Act::Resync);
            self.note(
                tick,
                "resync a stale click".to_owned(),
                format!(
                    "a click unanswered {} ticks and fewer than {JUNK_FREE_SLOTS} main slots free: the junk drop goes next",
                    tick.saturating_sub(c.at_tick)
                ),
            );
            return;
        }
        // A stack on the cursor and no slot for it: out it goes if it is junk, else onto a junk
        // stack's slot, which comes back on the cursor for the next look (blaze.md wall 21).
        // fx-late: the cursor step reads the junk with no hold. The hold is for a slot's stack
        // dropped and picked up again; a stack on the cursor must go somewhere. Race 47789545520
        // lane 0: a stone pickaxe crafted into a full pack of held-back junk stayed on the cursor
        // 19,000 ticks, and no dig of the climb finished; race 47807579593 lane 2: held-back red
        // mushrooms stayed on it through two nights, and the eye throw stalled.
        let cursor_junk = &junk_all;
        if w.click.is_none()
            && let Some(slot) =
                cursor_step_by(&w.inventory.slots, w.inventory.carried, cursor_junk, &rank)
        {
            if let Some((k, _)) = w.inventory.slots.get(&slot).copied()
                && !junk.iter().any(|(j, _)| *j == k)
                && let Some((c, _)) = w.inventory.carried
            {
                self.note(
                    tick,
                    format!("cursor: a held-back {k:?}'s slot taken for {c:?}"),
                    format!("slot {slot}; a kept item on the cursor outranks the junk's hold"),
                );
            }
            self.equip_at = tick + EQUIP_TICKS;
            self.acts.push(world::Act::Click {
                slot,
                button: 0,
                mode: 0,
            });
            // >>> keep (issue 77): a drop off the cursor names its kind, as a slot's drop does.
            let what = match w.inventory.carried {
                Some((kind, _)) if slot == OUTSIDE => format!("drop {kind:?} from the cursor"),
                Some(_) | None => format!("cursor stack to slot {slot}"),
            };
            // <<< keep
            self.note(
                tick,
                what,
                "a stack on the cursor and no main slot free".to_owned(),
            );
            return;
        }
        if w.click.is_none()
            && w.inventory.carried.is_none()
            && let Some((slot, kind, r)) = junk_slot_by(&w.inventory.slots, &junk, &rank)
        {
            self.equip_at = tick + EQUIP_TICKS;
            // Kept to count a pick-up of it again (wall 12).
            let stack = w.inventory.slots.get(&slot).map_or(0, |(_, n)| *n);
            self.dropped = Some((kind, -(craft::count(w, kind) - stack).max(0) - 1, tick));
            // >>> overland and stronghold (Q4): the drop kept per kind for `junk_watch`.
            self.junk_dropped(kind, (craft::count(w, kind) - stack).max(0), tick);
            // <<< overland and stronghold
            // Mode 4 button 1: drop the whole stack (the client's ctrl+Q over the slot).
            self.acts.push(world::Act::Click {
                slot,
                button: 1,
                mode: 4,
            });
            // >>> keep (issue 77): the rank of what the drop leaves, the stage and the contexts.
            let why = match &table {
                Some(_) => format!(
                    "fewer than {JUNK_FREE_SLOTS} main slots free; {}; stage {}; {}",
                    r.text(),
                    reached.map_or("none", world::stage::Stage::name),
                    ctx.iter().map(|c| c.name()).collect::<Vec<_>>().join("+")
                ),
                None => format!("fewer than {JUNK_FREE_SLOTS} main slots free; the old junk lists"),
            };
            // <<< keep
            self.note(tick, format!("drop {kind:?} from slot {slot}"), why);
            return;
        }
        // >>> pumpkin (issue 80): the head's clicks first; the helmet kept off while it is wanted.
        if self.pumpkin_head(w, tick) {
            return;
        }
        let helmet_off = self.helmet_off(w);
        // <<< pumpkin
        let worn = |slot: i16| w.inventory.slots.contains_key(&slot);
        let piece = w.inventory.slots.iter().find_map(|(slot, (k, _))| {
            let to = match k {
                data::ItemKind::IronHelmet if !helmet_off => 5, // pumpkin (issue 80)
                data::ItemKind::IronChestplate => 6,
                data::ItemKind::IronLeggings => 7,
                data::ItemKind::IronBoots => 8,
                _ => return None,
            };
            (*slot >= 9 && !worn(to)).then_some(*slot)
        });
        if let Some(slot) = piece {
            self.equip_at = tick + EQUIP_TICKS;
            self.acts.push(world::Act::Click {
                slot,
                button: 0,
                mode: 1,
            });
            self.note(
                tick,
                format!("put on the armour in slot {slot}"),
                "armour held, not worn".to_owned(),
            );
        }
    }

    /// Issue 15c's aim: met in the Nether. A portal seen (or the one this bot lit) is walked into
    /// and stood in until the dimension changes; with none, the portal row casts one.
    fn nether_task(&mut self, w: &World, origin: [f64; 3], tick: u64) -> Task {
        // fx-late (#277): hurt among the blazes with the rods held, walled in before the junk.
        if let Some(t) = self.heal_pocket_early(w, tick) {
            return t;
        }
        self.equip(w, tick);
        // No main slot free and junk to drop: nothing begun until a stack is out (wall 10: a
        // craft into a full pack failed twelve times running and the run ended stuck), for
        // `FULL_WAIT_TICKS` at most: a stack thrown at the feet is picked up again 40 ticks later,
        // and a bot that waited on it idled 14,700 ticks (race 45354021804 lane 1).
        let full = (9i16..=44).all(|s| w.inventory.slots.contains_key(&s));
        let since = if full {
            *self.full_since.get_or_insert(tick)
        } else {
            self.full_since = None;
            tick
        };
        // Wall 28 (potions.md): the wait is for a drop the keep rule will make (`drop_due`, set by
        // `equip`), not for the goals.toml list's junk: that list counts the bed's wool, which the
        // rule keeps, and race 47511076420's 16 bots stood 120 to 200 ticks with a full pack beside
        // the deltas' spawner, no task and nothing dropped, burning under three blazes.
        let old_junk = self
            .table
            .as_ref()
            .is_some_and(|t| junk_slot(&w.inventory.slots, &t.survival.junk).is_some());
        if full && self.full_noted != Some((since, self.drop_due)) && (old_junk || self.drop_due) {
            self.full_noted = Some((since, self.drop_due));
            let (what, why) = if self.drop_due {
                (
                    "full pack: tasks wait for the junk drop",
                    format!("the keep rule drops a stack; {FULL_WAIT_TICKS} ticks at most"),
                )
            } else {
                (
                    "full pack: no wait, nothing the keep rule drops",
                    "the goals.toml list has junk the keep rule keeps (the bed's wool, a stack under its need)"
                        .to_owned(),
                )
            };
            self.note(tick, what.to_owned(), why);
        }
        if full
            && tick.saturating_sub(since) < FULL_WAIT_TICKS
            && w.window.is_none()
            && w.inventory.carried.is_none()
            && self.drop_due
        {
            return Task::Idle;
        }
        // >>> E2 (issue 20c/20d, docs/problems/end-portal.md): from the portal room, the End's kit,
        // the frames and the step in; `None` before the room or outside the overworld.
        if let Some(t) = self.end_portal_task(w, tick) {
            return t;
        }
        // <<< E2
        // >>> home (Q2, issue 19d, docs/problems/eyes-home.md): the way home, in either dimension;
        // `None` when not on it or once it is over.
        if let Some(t) = self.home_race_task(w, tick) {
            return t;
        }
        // <<< home
        // >>> overland and stronghold (Q4, issue 19e/f)
        if let Some(t) = self.eyes_stronghold_task(w, tick) {
            return t;
        }
        // <<< overland and stronghold
        // >>> potions (issue 85): the bottle detour before the Nether, the brewing after the rods.
        if let Some(t) = self.potions_task(w, tick) {
            return t;
        }
        // <<< potions
        if w.dimension
            .as_ref()
            .is_some_and(|d| d.name == "minecraft:the_nether")
        {
            // The race goes on to the fortress, then its spawner and the rods (issue 16).
            if self.aim == Aim::Race {
                // Issue 17: the leave walk is over; on to an enderman.
                if self.ender.left {
                    return self.endermen_task(w, tick);
                }
                // >>> shield (docs/problems/shield.md): a shield first, from what is held.
                if let Some(t) = self.nether_shield(w, origin, tick) {
                    return t;
                }
                // <<< shield
                // Seven rods held is past the fortress whatever the stage clock has read yet
                // (issue 17: the leave walk, then the endermen).
                if w.stage_reached
                    .is_some_and(|s| s >= world::stage::Stage::Fortress)
                    || craft::count(w, data::ItemKind::BlazeRod) >= self.rods_wanted(w)
                {
                    return self.spawner_task(w, tick);
                }
                return self.fortress_task(w, tick);
            }
            self.met = true;
            self.note(tick, "nether met".to_owned(), "through a portal".to_owned());
            return Task::Idle;
        }
        // >>> 76 (bow_kit): string lying from a spider killed, picked up while safe before the
        // Nether (bow-mobs.md wall 4).
        if let Some(t) = self.bow_kit_string_step(w, tick) {
            return t;
        }
        // <<< 76
        let seen = world::stage::kind_near(w, data::BlockKind::NetherPortal, PORTAL_CHUNKS);
        let cells: Vec<Cell> = self
            .portal
            .into_iter()
            .chain(seen)
            .filter(|c| !self.refused_now(*c, tick))
            .take(CANDIDATES_PER_TICK)
            .collect();
        // Food first, then the Nether (Bridger, 2026-11-20): with a portal to enter and the reserve
        // short, look for animals (the hunt row takes those in view) before stepping in.
        // Proportionate (overworld-leg wall 3): the bot goes in with `portal_food` or more; under
        // it, animals are looked for only under the open sky and for `provision_ticks` at most.
        // Two bots with lit portals explored for animals at y -53 for 24,000 ticks, at 24 and 21
        // of 32.
        let short = self
            .table
            .clone()
            .filter(|t| !cells.is_empty() && self.provisioning(w, &t.survival))
            .map(|t| {
                (
                    eat::food_points(w, &t.survival),
                    portal_food(&t.survival),
                    t.survival.provision_ticks,
                )
            })
            .filter(|(have, want, _)| have < want);
        if let Some((have, want, clock)) = short {
            let since = *self.portal_food_since.get_or_insert(tick);
            let spent = tick.saturating_sub(since);
            if portal_food_look(self.readied, spent, clock, world::stage::open_sky(w)) {
                self.note(
                    tick,
                    format!("provisions {have} of {want}"),
                    "short of the portal's food under the open sky".to_owned(),
                );
                if let Some(t) = self.explore_walk(w, tick, "look for animals before the Nether") {
                    return t;
                }
            } else if !self.portal_food_noted {
                self.portal_food_noted = true;
                self.note(
                    tick,
                    "into the Nether short of food".to_owned(),
                    format!(
                        "provisions {have} of {want}; {}",
                        if spent >= clock {
                            format!("{spent} ticks looked")
                        } else {
                            "no animal lives under rock".to_owned()
                        }
                    ),
                );
            }
        }
        // Tools next (blaze.md wall 18): the Nether has no wood, so the spare pickaxes and a table
        // are made on this side, once, before the first step in.
        if self.aim == Aim::Race && !cells.is_empty() && !self.kit_done {
            self.kit_row = true;
            let t = self.decide(w, origin, tick);
            self.kit_row = false;
            // A bound on the kit (wall 21: its crafts failed until the planner was stuck), counted
            // once a tick (potions.md wall 10: the portal task is asked many times a tick, and
            // race 47237006650's three Nether entrants spent all 16 in the tick the kit began).
            // #258: only a task begun counts. An idle bot is asked every tick: at dusk (no log walk
            // after dark) the kit's choice was Idle, and 16 idle ticks gave the kit up (race
            // 48571004143: 8 of 8, at "8 counted" 20 ticks earlier), leaving the bot idle to the cap.
            if self.kit_tick != Some(tick)
                && kit_count(matches!(t, Task::Idle), false, None, None) != KitCount::Idle
            {
                self.kit_tick = Some(tick);
                // #258 (race 48513671662: 8 of 8 bots gave the kit up 16 stairs tasks into a
                // 34-block climb for wood, then idled to the cap): a task that began higher than
                // any before it is progress, not a failure, and is not counted.
                let y = w.body.map(|b| path::feet_cell(b.pos).1);
                let kind = kit_count(false, matches!(t, Task::Stairs(_)), y, self.kit_top);
                if let (KitCount::Rise, Some(y)) = (kind, y) {
                    self.kit_top = Some(y);
                    self.kit_rises += 1;
                    self.note(
                        tick,
                        "nether kit: a rise, not counted".to_owned(),
                        format!(
                            "feet at y {y}, higher than any kit task before; {} counted, {} rises",
                            self.kit_tasks, self.kit_rises
                        ),
                    );
                } else if kind == KitCount::Stairs {
                    // The kit's wood is a climb, and a climb has its own end (the stairs reach
                    // the log or are refused): race 48554212587's bots, still 10 to 16 blocks
                    // below the log at night, gave the kit up on tasks that did not rise
                    // (shelter, a bed walk) and idled with no pickaxe to the cap.
                    self.kit_stairs += 1;
                    self.note(
                        tick,
                        "nether kit: a stairs task, not counted".to_owned(),
                        format!(
                            "{} counted, {} stairs tasks",
                            self.kit_tasks, self.kit_stairs
                        ),
                    );
                } else if shield_arrival::press_free(
                    &shield_arrival::KitRules::compiled(),
                    self.press_task,
                ) {
                    self.note(
                        tick,
                        "nether kit: a stone press, not counted".to_owned(),
                        format!("{} counted", self.kit_tasks),
                    );
                } else {
                    self.kit_tasks += 1;
                }
            }
            if self.kit_tasks > KIT_TASKS && !self.kit_done {
                self.kit_done = true;
                self.note(
                    tick,
                    "nether kit given up".to_owned(),
                    format!("{KIT_TASKS} tasks begun for it"),
                );
            }
            if !self.kit_done {
                return t;
            }
        }
        // Issue 85e: a crafting table is entry stock (potions.md wall 10).
        if self.aim == Aim::Race
            && !cells.is_empty()
            && let Some(t) = self.entry_table(w, tick)
        {
            return t;
        }
        for c in cells {
            let mut walk = Walk::new(c, Goal::Block { pos: c }, Arrive::Goal, tick);
            if walk.route_now(w, tick) && walk.route == Some(path::Status::Found) {
                self.walks += 1;
                self.note(
                    tick,
                    format!("enter the portal at {c:?}"),
                    "a lit portal seen".to_owned(),
                );
                return Task::Enter(Box::new(Enter {
                    walk,
                    cell: c,
                    inside_since: None,
                    from: w.dimension.as_ref().map(|d| d.name.clone()),
                }));
            }
            self.refuse(c, tick);
        }
        self.decide(w, origin, tick)
    }

    // >>> overland and stronghold (Q4, issue 19e/f, docs/problems/eyes-stronghold.md)
    /// In the overworld with eyes held (or a portal room known): into the room if its frames are
    /// seen, else overland toward the fix (`OverlandState::fix`, set from the eyes' fix), else
    /// `None` (the eyes' throws come first; the orchestrator orders the calls).
    fn eyes_stronghold_task(&mut self, w: &World, tick: u64) -> Option<Task> {
        if self.aim != Aim::Race {
            return None;
        }
        // The eyes made from the pearls and rods held, before anything else (a safety net: Q2's
        // Home phase crafts them in the forest, so this normally finds nothing to do).
        let overworld = w
            .dimension
            .as_ref()
            .is_some_and(|d| d.name == stronghold::OVERWORLD);
        if overworld && let Some(t) = self.eyes_craft_task(w, tick) {
            return Some(t);
        }
        let eyes = craft::count(w, data::ItemKind::EnderEye) > 0;
        if !eyes && self.stronghold.room.is_none() {
            return None;
        }
        // A full pack with only held-back junk: a block of it put down, never dropped.
        if let Some(t) = self.junk_place(w, tick) {
            return Some(t);
        }
        // Fresh stone pickaxes first, between legs and stairs (not in the room: the nook's).
        let in_room = self.stronghold.entered_noted;
        if !in_room && let Some(t) = self.stronghold_pickaxes(w, tick) {
            return Some(t);
        }
        // The eyes' fix is the overland's target from the moment it is crossed.
        if let Some(f) = self.fix {
            let fix = (f.point, f.err_along.max(f.err_across));
            if self.overland.fix != Some(fix) || self.overland.way {
                self.overland.retarget(fix, false);
            }
        }
        // Into the room when its frames are seen, or the search from the fix's arrival.
        if let Some(t) = self.stronghold_task(w, tick) {
            return Some(t);
        }
        // A throw due here, or the eye of the last one followed and picked up (Q3).
        if let Some(t) = self.eyes_task(w, tick) {
            return Some(t);
        }
        // No fix yet: the walk to the spot the next throw is due at (the baseline for throw 2),
        // measured from the spot's own point when a nudge moved the walk off it.
        if self.fix.is_none()
            && let Some(p) = self.eyes_way(w)
        {
            let base = self.overland.way_base.or(self.overland.fix.map(|(q, _)| q));
            if !self.overland.way
                || base.is_none_or(|q| (q[0] - p[0]).hypot(q[1] - p[1]) > WAY_MOVED)
            {
                self.overland.retarget((p, 0.0), true);
                self.overland.way_base = None;
                self.overland.nudges = 0;
            }
            // At the spot with the throw waiting (a canopy or a cliff on the bearing, race
            // 45719263137 lane 1 idled 2,000 ticks): the spot moved `WAY_NUDGE` round the compass,
            // `WAY_NUDGES` times at most.
            if self.overland.way && self.overland.arrived {
                let since = *self.overland.wait_from.get_or_insert(tick);
                if tick.saturating_sub(since) > WAY_WAIT && self.overland.nudges < WAY_NUDGES {
                    let base = self.overland.way_base.unwrap_or(p);
                    let (dx, dz) = [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)]
                        [self.overland.nudges as usize % 4];
                    let ring = f64::from(self.overland.nudges / 4 + 1) * WAY_NUDGE;
                    let to = [base[0] + dx * ring, base[1] + dz * ring];
                    let nudges = self.overland.nudges + 1;
                    self.overland.retarget((to, 0.0), true);
                    self.overland.way_base = Some(base);
                    self.overland.nudges = nudges;
                    self.note(
                        tick,
                        format!("overland throw spot moved ({nudges} of {WAY_NUDGES})"),
                        format!(
                            "the throw waited {} ticks at ({:.0}, {:.0}); to ({:.0}, {:.0})",
                            tick.saturating_sub(since),
                            base[0],
                            base[1],
                            to[0],
                            to[1]
                        ),
                    );
                } else if tick.saturating_sub(since) > WAY_WAIT
                    && self.overland.nudges >= WAY_NUDGES
                    && !self.eyes.force_throw
                {
                    // The moves spent and the throw still waiting: it goes anyway, through the
                    // column (`EyeState::force_throw`); a lost eye costs less than a stalled run.
                    self.eyes.force_throw = true;
                    self.note(
                        tick,
                        "overland throw forced".to_owned(),
                        format!(
                            "{WAY_NUDGES} spot moves spent and the throw waited {} ticks",
                            tick.saturating_sub(since)
                        ),
                    );
                }
            } else {
                self.overland.wait_from = None;
            }
        }
        if let Some(t) = self.overland_task(w, tick) {
            return Some(t);
        }
        // Eyes held in the overworld and nothing to do now (a throw that waits on the night or
        // a hostile): a look again, never on to the Nether task's portal below.
        if w.dimension
            .as_ref()
            .is_some_and(|d| d.name == stronghold::OVERWORLD)
        {
            self.retry_at = tick + RETRY_TICKS;
            return Some(Task::Idle);
        }
        None
    }
    // <<< overland and stronghold

    /// Under the engage health in the Nether: rest where no shooter in range sees the body and
    /// nothing burns; seen or burning, the nearest cell out of sight on a found route; with none,
    /// a held block into each cell a line of sight comes in through, until none does
    /// (`cover::shelter_block`, spawner wall 3). `None` when not hurt, or when none of it can be
    /// done.
    fn take_cover(&mut self, w: &World, tick: u64) -> Option<Task> {
        let rules = self.table.as_ref().map(|t| t.survival.clone())?;
        let body = w.body?;
        if w.player.health.is_none_or(|h| h >= rules.engage_health) {
            return None;
        }
        let burning = escape::touching_fire(w, body.pos);
        // A shelter block just placed: its block update is a tick or two away, and the lines of
        // sight are read again only once it is in.
        if !burning && tick < self.shelter_at {
            self.retry_at = self.shelter_at;
            return Some(Task::Idle);
        }
        // A rest that cannot heal is no rest: with no safe food held and the food bar under 18
        // nothing comes back, and two real bots sat out their last 7,400 and 7,900 ticks at 15.8
        // and 16.8 health, 27 blocks from the spawner, their meat eaten (race 45346418004). Over
        // the danger line the bot goes on with what it has; at or under it, it stays hidden.
        if !can_heal(w.player.food, eat::best_food(w, &rules).is_some())
            && w.player.health.is_some_and(|h| h > rules.danger_health)
        {
            if tick >= self.unhealed_at {
                self.unhealed_at = tick + FAILURE_MEMORY_TICKS;
                self.note(
                    tick,
                    "no rest: nothing to heal with".to_owned(),
                    format!(
                        "health {:?} under {}, food {:?} under {} and no safe food held; on with it",
                        w.player.health,
                        rules.engage_health,
                        w.player.food,
                        eat::HEALS_FROM
                    ),
                );
            }
            return None;
        }
        let eyes = cover::shooters(w);
        // A spawner within 16 blocks of a player is awake: resting there, the shooters multiply.
        let awake = cover::spawners_awake(w, body.pos);
        if !burning && awake.is_empty() && !cover::seen_body(w, &eyes, body.pos) {
            // >>> fortress-search wall 26 (#218): a rest that cannot heal is walled in first.
            if !can_heal(w.player.food, eat::best_food(w, &rules).is_some())
                && let Some(t) = self.sealed_rest_step(w, tick)
            {
                return Some(t);
            }
            // <<< wall 26
            self.retry_at = tick + RETRY_TICKS;
            self.note(
                tick,
                "rest".to_owned(),
                format!(
                    "health {:?} under {}; out of sight of {} shooters within {}",
                    w.player.health,
                    rules.engage_health,
                    eyes.len(),
                    cover::COVER_RANGE
                ),
            );
            return Some(Task::Idle);
        }
        // Not the cell it stands in: seen there by where the body really is, a walk to it is over
        // at once and the shelter never starts.
        let feet = path::feet_cell(body.pos);
        // The search for a cover cell (every cell within 8, two lines from each shooter, and up to
        // two routes) found nothing a moment ago: not again for a second. Between shelter clicks
        // the task runs every tick, and it ran this search each time (review of bba8161: the
        // likely cause of a 128 ms planner step, race 45350933958 lane 1).
        let searched = tick < self.cover_none_until;
        let candidates = if searched {
            Vec::new()
        } else {
            cover::cover_cells(w, &eyes)
        };
        for c in candidates
            .into_iter()
            .filter(|c| *c != feet && !self.refused_now(*c, tick))
            .take(CANDIDATES_PER_TICK)
        {
            let mut walk = Walk::new(c, Goal::Block { pos: c }, Arrive::Goal, tick);
            if walk.route_now(w, tick) && walk.route == Some(path::Status::Found) {
                self.walks += 1;
                // Walked to and still seen there, it is not offered again for a while.
                self.refuse(c, tick);
                self.note(
                    tick,
                    format!("take cover at {c:?}"),
                    format!(
                        "health {:?}; {} shooters in range, burning {burning}",
                        w.player.health,
                        eyes.len()
                    ),
                );
                return Some(Task::Explore(walk));
            }
        }
        if !searched {
            self.cover_none_until = tick + COVER_SEARCH_TICKS;
        }
        // Inside a spawner's range with no cover cell beyond it: away from the spawner first, on
        // a found route, and the rest or the shelter is made out there.
        // The walk's goal is measured as routes are (octile plus height), which runs longer than
        // the straight line `awake_at` uses: from (128, 61, 176) a goal of 20 was already met
        // while the spawner was 17.2 off, and "leave the spawner" ended at once 300 times in 380
        // ticks, the bot standing in sight of three blazes until it died (race 45350452261 lane
        // 0). So the goal is always 2 past where the feet are, and a goal met at the feet is no
        // walk. Searched with the cover cells, at most once a second.
        if !searched && let Some(sp) = awake.first().copied() {
            let range = (cover::SPAWNER_QUIET + 2.0).max(path::flat_distance(feet, sp) + 2.0);
            let goal = Goal::Away { pos: sp, range };
            let mut walk = Walk::new(sp, goal, Arrive::Goal, tick);
            if !goal.done(feet)
                && walk.route_now(w, tick)
                && walk.route == Some(path::Status::Found)
            {
                self.walks += 1;
                self.note(
                    tick,
                    format!("leave the spawner at {sp:?} to heal"),
                    format!(
                        "health {:?}; a spawner within {} is awake and no cover cell beyond it; to {range:.1} by the route",
                        w.player.health,
                        cover::SPAWNER_QUIET
                    ),
                );
                return Some(Task::Explore(walk));
            }
        }
        // No cell out of sight to walk to (an open bridge): make one where the bot stands.
        if burning || !body.on_ground {
            return None;
        }
        let item = SHELTER_BLOCKS
            .iter()
            .copied()
            .find(|k| craft::count(w, *k) > 0)?;
        let (cell, click, face) = cover::shelter_block(w, &eyes, body.pos)?;
        if self.shelter_blocks >= SHELTER_MAX {
            return None;
        }
        // One click a look; a window open or a click not yet answered waits.
        self.retry_at = tick + 1;
        if w.window.is_some() || w.click.is_some() || !self.acts.is_empty() {
            return Some(Task::Idle);
        }
        match hold::toward(w, item) {
            hold::Hold::Held => {
                self.shelter_at = tick + SHELTER_EVERY_TICKS;
                self.shelter_blocks += 1;
                self.acts.push(world::Act::UseOn {
                    pos: world::BlockPos::new(click.0, click.1, click.2),
                    face,
                });
                self.note(
                    tick,
                    format!("shelter block {} at {cell:?}", self.shelter_blocks),
                    format!(
                        "health {:?}; seen by a shooter, no cover cell with a route; on {click:?} face {face}",
                        w.player.health
                    ),
                );
                Some(Task::Idle)
            }
            hold::Hold::Act(a) => {
                self.acts.push(a);
                Some(Task::Idle)
            }
            hold::Hold::Wait => Some(Task::Idle),
            hold::Hold::Missing => None,
        }
    }

    /// The cook's hut (overworld-leg wall 11): before the first smelt on the surface, the bot
    /// walls itself in with held blocks where it stands, beside its table and furnace, and roofs
    /// it over, a block a look; the cook then runs to dusk and after with no mob able to reach it.
    /// `None` once the hut is closed or cannot be built (noted once).
    fn hut_step(&mut self, w: &World, tick: u64) -> Option<Task> {
        if self.hut_done {
            return None;
        }
        let body = w.body?;
        let item = SHELTER_BLOCKS
            .iter()
            .copied()
            .find(|k| craft::count(w, *k) > 0);
        let next = cover::hut_block(w, body.pos);
        let end = match (item, next) {
            _ if self.hut_blocks == 0 && !world::stage::open_sky(w) => {
                Some("not under the open sky: no hut")
            }
            (_, None) => Some("hut closed"),
            (None, Some(_)) => Some("no block held for a hut"),
            _ if self.hut_blocks >= HUT_MAX => Some("hut given up"),
            _ => None,
        };
        if let Some(why) = end {
            self.hut_done = true;
            self.note(
                tick,
                format!("{why} ({} blocks placed)", self.hut_blocks),
                "the cook walled in before its first smelt".to_owned(),
            );
            return None;
        }
        let (item, (cell, click, face)) = item.zip(next)?;
        self.retry_at = tick + 1;
        // A window open under the hut (a furnace or table clicked by mistake): closed first.
        if w.window.is_some() && w.click.is_none() && self.acts.is_empty() {
            self.acts.push(world::Act::CloseWindow);
            return Some(Task::Idle);
        }
        if w.window.is_some()
            || w.click.is_some()
            || !self.acts.is_empty()
            || tick < self.shelter_at
        {
            return Some(Task::Idle);
        }
        match hold::toward(w, item) {
            hold::Hold::Held => {
                self.shelter_at = tick + SHELTER_EVERY_TICKS;
                self.hut_blocks += 1;
                self.acts.push(world::Act::UseOn {
                    pos: world::BlockPos::new(click.0, click.1, click.2),
                    face,
                });
                self.note(
                    tick,
                    format!("hut block {} at {cell:?}", self.hut_blocks),
                    format!("the cook walled in; on {click:?} face {face}"),
                );
                Some(Task::Idle)
            }
            hold::Hold::Act(a) => {
                self.acts.push(a);
                Some(Task::Idle)
            }
            hold::Hold::Wait => Some(Task::Idle),
            hold::Hold::Missing => {
                self.hut_done = true;
                None
            }
        }
    }

    /// Fortress-search wall 26 (#218): the sealed rest. At or under the danger line with no rest
    /// that heals (food under 18, no safe food held) and no way home for food, the bot rests where
    /// it stands for good; race 48264784559 (#218's prewall case, main, 8 lanes of 1 bot) rested so
    /// in the open at 4.6 health, and 7 of 8 were killed there by what walked up: a small magma
    /// cube four times, a wither skeleton, two arrows. So before the rest the bot walls itself in
    /// with held blocks, the walls on the nearest hostile's side first and the roof last
    /// (`cover::pocket_block`), a block a look, `SEALED_MAX` at most. `None` once closed, given
    /// up or with nothing to place (noted once): the rest goes on as before.
    fn sealed_rest_step(&mut self, w: &World, tick: u64) -> Option<Task> {
        let body = w.body?;
        let dist2 = |a: [f64; 3], b: [f64; 3]| {
            (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
        };
        let item = SHELTER_BLOCKS
            .iter()
            .copied()
            .find(|k| craft::count(w, *k) > 0);
        let threat = w
            .entities
            .values()
            .filter(|e| !e.dead && crate::defend::hostile(e.kind))
            .map(|e| e.pos)
            .min_by(|a, b| dist2(*a, body.pos).total_cmp(&dist2(*b, body.pos)));
        let next = cover::pocket_block(w, body.pos, threat);
        let end = match (item, next) {
            (_, None) => Some("sealed rest: walled in"),
            (None, Some(_)) => Some("sealed rest: no block held"),
            _ if self.sealed_blocks >= SEALED_MAX => Some("sealed rest: given up"),
            _ if !body.on_ground => return None,
            _ => None,
        };
        if let Some(what) = end {
            if !self.sealed_noted {
                self.sealed_noted = true;
                self.note(
                    tick,
                    what.to_owned(),
                    format!(
                        "{} blocks placed; health {:?}, food {:?}, no safe food held: no rest heals",
                        self.sealed_blocks, w.player.health, w.player.food
                    ),
                );
            }
            return None;
        }
        // Moved out of a closed pocket (a defend's retreat): it is walled in again, noted again.
        self.sealed_noted = false;
        let (item, (cell, click, face)) = item.zip(next)?;
        self.retry_at = tick + 1;
        if w.window.is_some()
            || w.click.is_some()
            || !self.acts.is_empty()
            || tick < self.shelter_at
        {
            return Some(Task::Idle);
        }
        match hold::toward(w, item) {
            hold::Hold::Held => {
                self.shelter_at = tick + SHELTER_EVERY_TICKS;
                self.sealed_blocks += 1;
                self.acts.push(world::Act::UseOn {
                    pos: world::BlockPos::new(click.0, click.1, click.2),
                    face,
                });
                self.note(
                    tick,
                    format!("sealed rest: block {} at {cell:?}", self.sealed_blocks),
                    format!(
                        "health {:?}, food {:?}, no rest heals; on {click:?} face {face}",
                        w.player.health, w.player.food
                    ),
                );
                Some(Task::Idle)
            }
            hold::Hold::Act(a) => {
                self.acts.push(a);
                Some(Task::Idle)
            }
            hold::Hold::Wait => Some(Task::Idle),
            hold::Hold::Missing => None,
        }
    }

    /// Issue 16: from the fortress to its blaze spawner, and there until 7 rods are held. A spawner
    /// seen exposed is walked to on a found route, else tunnelled toward; with none seen, the nearest
    /// nether brick not yet stood near is (clojurecraft's `unvisited-fortress-bricks`), else explore.
    /// At the spawner the bot holds its ground: the `defend` row fights the blazes that come.
    pub fn spawner_task(&mut self, w: &World, tick: u64) -> Task {
        // potions (issue 85): two more rods while the brewing is wanted.
        if craft::count(w, data::ItemKind::BlazeRod) >= self.rods_wanted(w) {
            // Held: out of the blazes' reach before the aim is met, not stood among them (in the
            // whole-stage model two seeds held 7 rods at ticks 2,537 and 2,099 and died at 3,440
            // and 10,540, still at the spawner; the defend row leaves blazes alone from now).
            // The goal is by the route's measure, met at the feet is no walk (spawner wall 8).
            // Past a blaze's sight (48), and walked again when a meal or an escape cuts the walk:
            // with one walk and the aim met after it, the bots of the seed loop stood on the
            // bridge 14 to 30 blocks off, in sight, and burned there (probe 45355765767).
            if let Some(body) = w.body
                && let Some(sp) =
                    world::stage::kind_near(w, data::BlockKind::Spawner, FORTRESS_CHUNKS)
                        .first()
                        .copied()
                && self.leave_tries < LEAVE_TRIES
            {
                // fx-late (#277): hurt and in a shooter's sight, walled in to eat first.
                if let Some(t) = self.heal_pocket_step(w, tick, sp) {
                    return t;
                }
                let feet = path::feet_cell(body.pos);
                let range = LEAVE_RANGE;
                let goal = Goal::Away { pos: sp, range };
                let mut walk = Walk::new(sp, goal, Arrive::Goal, tick);
                if !goal.done(feet)
                    && walk.route_now(w, tick)
                    && walk.route == Some(path::Status::Found)
                {
                    self.leave_tries += 1;
                    self.walks += 1;
                    self.note(
                        tick,
                        format!("rods held: away from the spawner at {sp:?}"),
                        format!("{RODS_WANTED} blaze rods held; to {range:.0} by the route"),
                    );
                    return Task::Explore(walk);
                }
            }
            // Issue 17: the race no longer ends at the rods; the endermen task takes over.
            self.ender.left = true;
            self.note(
                tick,
                "rods held: on to the endermen".to_owned(),
                format!(
                    "{RODS_WANTED} blaze rods held; the leave walk is over after {} walks",
                    self.leave_tries
                ),
            );
            return self.endermen_task(w, tick);
        }
        // Wall 17: past the race's 7, short of the brewing's two more, the blazes are fought on
        // (`always` sets the defend's count to `rods_wanted`); noted once a rod.
        let rods = craft::count(w, data::ItemKind::BlazeRod);
        if rods >= RODS_WANTED && rods != self.brew_rods_noted {
            self.brew_rods_noted = rods;
            self.note(
                tick,
                format!(
                    "rods for the brewing: blazes fought on to {}",
                    self.rods_wanted(w)
                ),
                format!("{rods} blaze rods held"),
            );
        }
        // Hurt: out of every blaze's sight, and rest there until the health is back; the eat row
        // feeds the heal (clojurecraft's heal and rest; blaze wall 3: resumed bots at 6 health
        // walked back to the spawner and died to its fireballs, 7 of 7).
        if let Some(t) = self.take_cover(w, tick) {
            return t;
        }
        // A rod lying near is picked up first (a kill drops one half the time).
        if let Some(body) = w.body {
            let rod = w
                .entities
                .values()
                .filter(|e| e.item().is_some_and(|(k, _)| k == data::ItemKind::BlazeRod))
                .map(|e| path::feet_cell(e.pos))
                .filter(|c| {
                    let d = [
                        f64::from(c.0) + 0.5 - body.pos[0],
                        f64::from(c.1) - body.pos[1],
                        f64::from(c.2) + 0.5 - body.pos[2],
                    ];
                    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() <= ROD_REACH
                })
                .find(|c| !self.refused_now(*c, tick));
            if let Some(c) = rod {
                let mut walk = Walk::new(c, Goal::Near { pos: c, range: 1.0 }, Arrive::Goal, tick);
                self.refuse(c, tick);
                if walk.route_now(w, tick) && walk.route == Some(path::Status::Found) {
                    self.walks += 1;
                    self.note(
                        tick,
                        format!("pick up a rod at {c:?}"),
                        "a blaze rod lying near".to_owned(),
                    );
                    return Task::Explore(walk);
                }
            }
        }
        // --- the fight post (docs/problems/blaze-fight.md wall 10; defend.rs owns the rule) ---
        // Healthy at the spawner with no fight on, the bot stands on the spawner's deck, where
        // every blaze spawns within a strike, not on the bridge under it.
        // Hurt with a way to heal, the post waits even when the cover found no cell, no way out
        // of the spawner's range and no shelter: at 12.7 health, the leave walk with no route, the
        // bot walked back onto the deck and was at 2.9 160 ticks later (the whole-stage model,
        // probe 45350488562, ticks 4,440 to 4,620). The eat row heals it where it stands.
        let hurt = self.table.as_ref().is_some_and(|t| {
            w.player.health.is_some_and(|h| {
                h < t.survival.engage_health
                    && can_heal(w.player.food, eat::best_food(w, &t.survival).is_some())
            })
        });
        if hurt && defend::spawner_near(w).is_some() {
            if tick >= self.unposted_at {
                self.unposted_at = tick + FAILURE_MEMORY_TICKS;
                self.note(
                    tick,
                    "no fight post: hurt, no cover found".to_owned(),
                    format!(
                        "health {:?}; it can heal, so it waits off the deck",
                        w.player.health
                    ),
                );
            }
            self.retry_at = tick + RETRY_TICKS;
            return Task::Idle;
        }
        if let Some(body) = w.body
            && let Some(sp) = defend::spawner_near(w)
            && !defend::on_post(path::feet_cell(body.pos), sp)
        {
            for c in defend::post_cells(w, sp, body.pos)
                .into_iter()
                .take(CANDIDATES_PER_TICK)
            {
                if self.refused_now(c, tick) {
                    continue;
                }
                let mut walk = Walk::new(c, Goal::Block { pos: c }, Arrive::Goal, tick);
                self.refuse(c, tick);
                if walk.route_now(w, tick) && walk.route == Some(path::Status::Found) {
                    self.walks += 1;
                    self.note(
                        tick,
                        format!("fight post at {c:?}"),
                        format!("the deck of the spawner at {sp:?}; no fight on"),
                    );
                    return Task::Explore(walk);
                }
            }
            // gen-g4 (docs/problems/fortress-search.md wall 15): no walk to any cell of the deck,
            // so a dig to it, stairs down or up to the spawner's own height. Race 47246527650
            // l00-b00 stood at full health two to six blocks over the blazes, gave each up "no
            // way to Blaze" 92 times and idled 5,600 ticks with no note.
            // Only a cell of the deck itself (no fall beside it), and never one whose straight dig
            // runs through the spawner: on a pillar deck with no such cell, the sides of the
            // spawner were dug at, and six-block stairs cut the spawner away and the fortress
            // breach after went down into the lava sea (nether_walls'
            // the_spawner_is_reached_from_the_foot_of_the_pillar, CI 47304428163).
            let feet = path::feet_cell(body.pos);
            let deck = defend::post_cells(w, sp, body.pos)
                .into_iter()
                .filter(|c| defend::dig_line_clear(feet, *c, sp))
                .filter(|c| !self.refused_now(*c, tick))
                .min_by_key(|c| ((c.0 - feet.0).pow(2) + (c.2 - feet.2).pow(2), *c));
            if let Some(c) = deck
                && let Some(t) = self.dig_toward(
                    w,
                    c,
                    true,
                    ("the spawner's deck", "no walk to the fight post"),
                    tick,
                )
            {
                self.travel.deck_digs += 1;
                self.note(
                    tick,
                    "fight post: dig to the deck".to_owned(),
                    format!(
                        "the spawner at {sp:?}, the deck cell {c:?}; {} in the run",
                        self.travel.deck_digs
                    ),
                );
                return t;
            }
        }
        // --- end of the fight post ---
        if world::stage::at_spawner(w) {
            // Held on the post is the plan (blazes spawn within a strike); off it, the walk and
            // the dig were both refused. Each said apart, once a while.
            let posted = w
                .body
                .zip(defend::spawner_near(w))
                .is_some_and(|(b, sp)| defend::on_post(path::feet_cell(b.pos), sp));
            if !posted && tick >= self.unposted_at {
                self.unposted_at = tick + FAILURE_MEMORY_TICKS;
                self.note(
                    tick,
                    "at the spawner: no post".to_owned(),
                    "off the deck, no walk and no dig to it; waiting".to_owned(),
                );
            }
            self.retry_at = tick + RETRY_TICKS;
            return Task::Idle;
        }
        let known = world::stage::kind_near(w, data::BlockKind::Spawner, FORTRESS_CHUNKS);
        if let Some(sp) = known.iter().copied().find(|c| !self.refused_now(*c, tick)) {
            let mut walk = Walk::new(
                sp,
                Goal::Near {
                    pos: sp,
                    range: world::stage::SPAWNER_NEAR - 2.0,
                },
                Arrive::Goal,
                tick,
            );
            if walk.route_now(w, tick) && walk.route == Some(path::Status::Found) {
                self.walks += 1;
                self.note(
                    tick,
                    format!("walk to the spawner at {sp:?}"),
                    "a blaze spawner seen exposed".to_owned(),
                );
                return Task::Explore(walk);
            }
            // Pushed back (a retreat from a skeleton took the bot 14 blocks down its own
            // tunnel): the dig's stall count is against the nearest it ever came, so three legs
            // back up the tunnel were three stalls and the spawner was refused (spawner wall 2,
            // 3 of 6 lanes). From well behind that mark the count starts again from here.
            if let Some((c, best, _)) = self.toward
                && c == sp
                && let Some(body) = w.body
                && pushed_back(body.pos, sp, best)
            {
                self.toward = None;
                self.note(
                    tick,
                    format!("pushed back from the spawner at {sp:?}"),
                    format!("the nearest was {best:.0} blocks; the dig's stalls count from here"),
                );
            }
            if let Some(t) = self.dig_toward(
                w,
                sp,
                true,
                ("the spawner", "a spawner seen, no walk to it"),
                tick,
            ) {
                return t;
            }
            // No plain route and no dig (no rock: a real bot stood at the foot of a brick pillar
            // over the lava sea, 68 blocks from this spawner, race 45337580375): one far search
            // (`Walk::far`, the Nether walk's: weighed, 40,000 expansions, bridging on the level
            // with held blocks). It comes after the tunnel: ahead of it, it left a tunnel with a
            // route of 150 steps for 47 cells of bridge in the open, laid two and stalled, in
            // three lanes of three (race 45343411709).
            if tick >= self.far_search_at {
                self.far_search_at = tick + walk::FAR_RETRY_TICKS;
                let mut far = Walk::far(sp, world::stage::SPAWNER_NEAR - 2.0, tick);
                let found = far.route_now(w, tick) && far.route == Some(path::Status::Found);
                let steps = far.waypoints.as_ref().map_or(0, Vec::len);
                if found {
                    self.far_search_at = tick + walk::FAR_AGAIN_TICKS;
                    self.walks += 1;
                    self.note(
                        tick,
                        format!("far walk toward the spawner at {sp:?}"),
                        format!(
                            "no plain route; {steps} cells, {} to bridge, found in {} expansions",
                            far.bridges_ahead(),
                            far.expanded
                        ),
                    );
                    return Task::Explore(far);
                }
                self.expanded += far.expanded;
                self.note(
                    tick,
                    format!("no far route to the spawner at {sp:?}"),
                    format!(
                        "{:?} after {} expansions; none again for {} ticks",
                        far.route,
                        far.expanded,
                        walk::FAR_RETRY_TICKS
                    ),
                );
            }
        }
        // A spawner known and no way on from here (spawner wall 2: a bot pushed back down its own
        // tunnel refused the spawner after three stalls, explored 60 blocks the other way and dug
        // two pickaxes away from there): back along the trail to the mark nearest the spawner,
        // and there wait out the refusal. Never an explore away from a spawner on record.
        if let Some((sp, body)) = known.first().copied().zip(w.body) {
            for m in trail_toward(&self.trail, body.pos, sp)
                .into_iter()
                .take(CANDIDATES_PER_TICK)
            {
                let target = path::feet_cell(m);
                let mut walk = Walk::new(
                    target,
                    Goal::Near {
                        pos: target,
                        range: 1.5,
                    },
                    Arrive::Goal,
                    tick,
                );
                if walk.route_now(w, tick) && walk.route == Some(path::Status::Found) {
                    self.walks += 1;
                    self.note(
                        tick,
                        format!("back toward the spawner at {sp:?} by the trail mark {target:?}"),
                        "a spawner on record, no walk or dig to it from here".to_owned(),
                    );
                    return Task::Explore(walk);
                }
            }
            let for_good = self
                .refused
                .get(&sp)
                .is_some_and(|(until, _)| *until == u64::MAX);
            if !for_good {
                self.retry_at = tick + SPAWNER_WAIT_TICKS;
                self.note(
                    tick,
                    format!("wait for the spawner at {sp:?}"),
                    "refused a while, no trail mark nearer; not exploring away from it".to_owned(),
                );
                return Task::Idle;
            }
        }
        // fx-nether (fortress-search.md wall 23): a progress invariant on the search's length.
        // Nearest first, the far-stronghold bots stood on the deck at y 72 by tick 9,000 and
        // went back down to the pillars' bricks under it (y 33 to 64, always nearer): 40,000
        // ticks within 30 blocks, the spawners 100 blocks west along the deck (probe
        // 47837217172). Floors first early, a fresh-seed fortress's bots left the nearest brick
        // (toward the spawner) for floors the other way (race 47890598322: 0 of 3 against 4 of
        // 6). So nearest first for the walks a nearest-first search that finds its spawner
        // takes; past `CORRIDOR_FLOOR_WALKS`, floors first for the rest of the run (a stable
        // sort: nearest within each).
        if !self.travel.floors_first && self.travel.corridor_walks >= CORRIDOR_FLOOR_WALKS {
            self.travel.floors_first = true;
            self.note(
                tick,
                "fortress search: the floors first".to_owned(),
                format!(
                    "{} corridor walks and digs, no spawner seen",
                    self.travel.corridor_walks
                ),
            );
        }
        // No spawner seen: the fortress's corridors, the nearest brick not yet stood near first.
        // gen-g4 (fortress-search.md wall 7): the feet and the walks' ends count as stood near
        // too; trail marks come every 200 ticks, so corridor walks of 0 to 40 ticks left none
        // and the walk crept a brick at a time (race 47065124190 b03: -49 to -53 at 13,700).
        let feet = w.body.map(|b| b.pos);
        let ends = self
            .explored
            .iter()
            .map(|e| [f64::from(e.0) + 0.5, f64::from(e.1), f64::from(e.2) + 0.5]);
        let stood: Vec<[f64; 3]> = feet.into_iter().chain(ends).collect();
        let visited = |c: Cell| {
            self.trail.iter().chain(stood.iter()).any(|t| {
                let d = [
                    f64::from(c.0) + 0.5 - t[0],
                    f64::from(c.1) + 0.5 - t[1],
                    f64::from(c.2) + 0.5 - t[2],
                ];
                (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() <= VISITED_NEAR
            })
        };
        // gen-g4 (fortress-search.md wall 6): a try goes on the corridor's own list; `refuse`
        // here left the dig below and the breach with every brick refused.
        self.travel
            .corridor_tried
            .retain(|(_, until)| tick < *until);
        let tried = |c: Cell, l: &[(Cell, u64)]| l.iter().any(|(t, _)| *t == c);
        let mut bricks: Vec<Cell> = world::stage::bricks_near(w, CORRIDOR_CHUNKS)
            .into_iter()
            .filter(|c| {
                !visited(*c)
                    && !self.refused_now(*c, tick)
                    && !tried(*c, &self.travel.corridor_tried)
            })
            .collect();
        if self.travel.floors_first {
            bricks.sort_by_key(|c| !fortress_floor(w, *c));
        }
        bricks.truncate(CANDIDATES_PER_TICK);
        for c in &bricks {
            let mut walk = Walk::new(
                *c,
                Goal::Near {
                    pos: *c,
                    range: 2.0,
                },
                Arrive::Goal,
                tick,
            );
            self.travel
                .corridor_tried
                .push((*c, tick + FAILURE_MEMORY_TICKS));
            if walk.route_now(w, tick) && walk.route == Some(path::Status::Found) {
                self.walks += 1;
                self.travel.corridor_walks += 1;
                let why = if self.travel.floors_first && fortress_floor(w, *c) {
                    "no spawner seen; a floor brick not yet stood near"
                } else {
                    "no spawner seen; a brick not yet stood near"
                };
                self.note(tick, format!("walk the fortress to {c:?}"), why.to_owned());
                return Task::Explore(walk);
            }
        }
        if let Some(c) = bricks.first().copied()
            && let Some(t) = self.dig_toward(
                w,
                c,
                true,
                ("the fortress", "no spawner seen, no walk to its bricks"),
                tick,
            )
        {
            self.travel.corridor_walks += 1;
            return t;
        }
        // >>> gen-g4: the bricks seen breached, highest first (fortress-search.md wall 5).
        if let Some(t) = self.fortress_breach(w, tick) {
            return t;
        }
        if let Some(t) = self.unstick_explore(w, tick, "no spawner and no unvisited bricks in view")
        {
            return t;
        }
        // <<< gen-g4
        if let Some(t) = self.explore_walk(w, tick, "no spawner and no unvisited bricks in view") {
            return t;
        }
        self.failed_in_row += 1;
        self.retry_at = tick + RETRY_TICKS;
        self.check_stuck(tick);
        Task::Idle
    }

    /// Issue 15's aim: met once nether bricks have been seen with an exposed face; until then,
    /// explore (15a's baseline; the held-heading search is 15b).
    fn fortress_task(&mut self, w: &World, tick: u64) -> Task {
        // The race goes on from the fortress: a brick seen between the tick that sets the stage
        // and this choice must not end the run there (met ends a run with no hold).
        if self.aim == Aim::Race && world::stage::at_fortress(w) {
            return self.spawner_task(w, tick);
        }
        if world::stage::at_fortress(w) {
            self.met = true;
            self.note(
                tick,
                "fortress met".to_owned(),
                format!(
                    "within {} of nether bricks seen exposed",
                    world::stage::FORTRESS_NEAR
                ),
            );
            return Task::Idle;
        }
        // Bricks seen: walk toward the nearest a route gets nearer to, refusing each once tried.
        let bricks: Vec<Cell> = world::stage::bricks_near(w, FORTRESS_CHUNKS)
            .into_iter()
            .filter(|c| !self.refused_now(*c, tick))
            .take(CANDIDATES_PER_TICK)
            .collect();
        for c in bricks {
            let mut walk = Walk::new(
                c,
                Goal::Near {
                    pos: c,
                    range: world::stage::FORTRESS_NEAR - 1.0,
                },
                Arrive::Goal,
                tick,
            );
            // A found route only: partial ones ended in the open over lava, among ghasts and
            // piglins, and 113 of 224 bots died (docs/problems/fortress.md wall 3).
            if walk.route_now(w, tick) && walk.route == Some(path::Status::Found) {
                self.refuse(c, tick);
                self.walks += 1;
                self.note(
                    tick,
                    format!("walk toward the fortress at {c:?}"),
                    "nether bricks seen exposed".to_owned(),
                );
                return Task::Explore(walk);
            }
        }
        // --- A2: with no rock under the feet to tunnel into (a causeway over the sea, a ledge
        // with lava at its door) the far walk comes before the tunnel; on rock, after it.
        let rock = w
            .body
            .is_some_and(|b| walk::rock_to_tunnel(w, path::feet_cell(b.pos)));
        if !rock && let Some(t) = self.far_fortress_walk(w, tick) {
            return t;
        }
        // --- the end of A2's lines.
        // No walk: the travel tunnel to the brick held, else to the nearest: up out of the lava
        // sea's level, through rock, and down at the far end (docs/problems/nether-tunnel.md; the
        // stairs down this used to cut ended beside lava, blaze.md walls 22 and 23).
        let held = self
            .travel
            .target
            .filter(|c| !self.travel.exploring && !self.refused_now(*c, tick));
        if let Some(c) = held.or_else(|| {
            world::stage::bricks_near(w, FORTRESS_CHUNKS)
                .into_iter()
                .find(|c| !self.refused_now(*c, tick))
        }) {
            self.travel.exploring = false;
            if let Some(t) = self.travel_tunnel(
                w,
                c,
                ("the fortress", "nether bricks seen, no walk to them"),
                tick,
            ) {
                return t;
            }
        }
        // --- A2: on rock the tunnel did not take, the far walk.
        if rock && let Some(t) = self.far_fortress_walk(w, tick) {
            return t;
        }
        // --- the end of A2's lines.
        // No bricks to go to: in the Nether a search tunnel on a held heading first (bricks with
        // an open face are seen as their columns load, through rock; explore walks turn a quarter
        // a try and cross open ground among lava, ghasts and piglins), then a walk.
        if world::stage::in_nether(w)
            && let Some(t) = self.explore_tunnel(w, tick, "no fortress in view")
        {
            return t;
        }
        if let Some(t) = self.explore_walk(w, tick, "no fortress in view") {
            return t;
        }
        self.failed_in_row += 1;
        self.retry_at = tick + RETRY_TICKS;
        self.note(
            tick,
            "no explore walk".to_owned(),
            "no fortress in view and no walk out".to_owned(),
        );
        self.check_stuck(tick);
        Task::Idle
    }

    /// A2's far walk (docs/problems/nether-walk.md): one weighed search toward the fortress,
    /// bridging where it must; found, its route is held by the walk and followed. Not found, no
    /// far search again for a while. The way over open lava, where there is no rock to tunnel.
    fn far_fortress_walk(&mut self, w: &World, tick: u64) -> Option<Task> {
        // The target: bricks of a fortress's body before a nearer lone pillar (the first far walks
        // met `fortress` at a pillar's foot in the lava sea, the fortress proper 70 blocks on).
        let far_target = (tick >= self.far_search_at)
            .then(|| world::stage::bricks_near(w, FORTRESS_CHUNKS))
            .and_then(|bricks| {
                walk::brick_in_the_body(&bricks).or_else(|| bricks.first().copied())
            });
        if let Some(c) = far_target {
            self.far_search_at = tick + walk::FAR_RETRY_TICKS;
            let mut walk = Walk::far(c, world::stage::FORTRESS_NEAR - 1.0, tick);
            let found = walk.route_now(w, tick) && walk.route == Some(path::Status::Found);
            let steps = walk.waypoints.as_ref().map_or(0, Vec::len);
            if found {
                // Cut (a meal, a foe) or failed, the next one may be searched soon.
                self.far_search_at = tick + walk::FAR_AGAIN_TICKS;
                self.walks += 1;
                self.note(
                    tick,
                    format!("far walk toward the fortress at {c:?}"),
                    format!(
                        "a route of {steps} cells, {} to bridge with {} blocks held, found in {} \
                         expansions",
                        walk.bridges_ahead(),
                        path::bridge_blocks(w),
                        walk.expanded
                    ),
                );
                return Some(Task::Explore(walk));
            }
            self.expanded += walk.expanded;
            self.note(
                tick,
                format!("no far route to the fortress at {c:?}"),
                format!(
                    "{:?} after {} expansions, {steps} cells; none again for {} ticks",
                    walk.route,
                    walk.expanded,
                    walk::FAR_RETRY_TICKS
                ),
            );
        }
        None
    }

    /// The next task: the nearest log in view far enough from the origin, else explore.
    /// The next task: the nearest log in view far enough from the origin, else explore. Each
    /// candidate is routed before it is chosen, so a chosen walk always has a way (the churn
    /// invariant: the chosen task is not over after one tick); at most `CANDIDATES_PER_TICK`
    /// are tried, and with none the planner waits and counts a failed choice.
    fn choose(&mut self, w: &World, origin: [f64; 3], tick: u64) -> Task {
        let min_distance = match self.aim {
            Aim::ReachLog { min_distance } => min_distance,
            Aim::Table
            | Aim::Pickaxe
            | Aim::Cobblestone
            | Aim::StonePickaxe
            | Aim::StoneTools
            | Aim::Furnace
            | Aim::Ingots
            | Aim::IronPickaxe
            | Aim::Bucket
            | Aim::FlintAndSteel
            | Aim::IronKit
            | Aim::WaterBucket
            | Aim::PortalKit
            | Aim::Portal
            | Aim::Fortress
            | Aim::Nether
            | Aim::Race
            | Aim::Base
            // >>> stash (issue 77)
            | Aim::ChestTrip
            // <<< stash
            | Aim::Hold => 0.0,
        };
        let Some(body) = w.body else {
            return Task::Idle;
        };
        // >>> food (78): wall 6, no walk to a log after dusk; a shelter instead (food::night).
        if let Some(t) = self.night_wood(w, tick) {
            return t;
        }
        // <<< food (78)
        // >>> beds (79): by day, wool from a sheep seen and the bed crafted.
        if let Some(t) = self.bed_day(w, tick) {
            return t;
        }
        // <<< beds (79)
        // fx-stall (#179's crown): over a crown's trunk, down onto it before any walk to a log.
        if let Some(t) = self.canopy_over_trunk(w, tick) {
            return t;
        }
        for _ in 0..CANDIDATES_PER_TICK {
            let Some(log) = self.nearest_log(w, origin, min_distance, tick) else {
                break;
            };
            let mut walk = match self.aim {
                Aim::ReachLog { .. } => Walk::to_block(log, tick),
                // To dig it: beside it, where its drop falls in the pickup box.
                Aim::Table
                | Aim::Pickaxe
                | Aim::Cobblestone
                | Aim::StonePickaxe
                | Aim::StoneTools
                | Aim::Furnace
                | Aim::Ingots
                | Aim::IronPickaxe
                | Aim::Bucket
                | Aim::FlintAndSteel
                | Aim::IronKit
                | Aim::WaterBucket
                | Aim::PortalKit
                | Aim::Portal
                | Aim::Fortress
                | Aim::Nether
                | Aim::Race
                | Aim::Base
                // >>> stash (issue 77)
                | Aim::ChestTrip
                // <<< stash
                | Aim::Hold => Walk::to_dig(log, tick),
            };
            let routed = walk.route_now(w, tick);
            // fx-stall (#192): a dig walk's route that ran out of ground short of reach is no
            // way (the mine and iron choices already refuse it). Race 47695350599's rs-l03-b01,
            // b02 and b04 stood on a jungle crown over bamboo, every route ending on the crown
            // (`Status::None`, 13 nodes: replan probe 47774992803); each walk was begun and
            // failed NoPath 0 to 20 ticks in, 240 times, until no-progress.
            if routed && walk.enclosed_short() {
                self.note(
                    tick,
                    format!("log walk refused: enclosed short of {log:?}"),
                    "the route ran out of ground with the log out of reach".to_owned(),
                );
            }
            // fx-stall (#196): no climb to a log at danger health: a fall from a vine is the death
            // (race 47809865200's rs-l00-b01 climbed again at 3.2 and fell to its death).
            let danger = self
                .table
                .as_ref()
                .map_or(8.0, |t| t.survival.danger_health);
            let hurt = w.player.health.is_some_and(|h| h <= danger);
            let climbs = walk.more.kinds.contains(&path::MoveKind::Climb);
            if routed && !walk.enclosed_short() && hurt && climbs {
                self.note(
                    tick,
                    format!("log climb refused: danger health, {log:?}"),
                    format!(
                        "health {:?} at or under {danger}; the route climbs",
                        w.player.health
                    ),
                );
            }
            if routed && !walk.enclosed_short() && !(hurt && climbs) {
                self.walks += 1;
                self.note(
                    tick,
                    format!("walk to log {log:?}"),
                    format!("the nearest log in view at least {min_distance} blocks from the start, with a route"),
                );
                return Task::ToLog(walk);
            }
            self.expanded += walk.expanded;
            if let Some(t) = self.stairs_to_log(w, log, tick) {
                return t;
            }
            self.refuse(log, tick);
            // >>> sprint (issue 56): a log the reach walk cannot route to only because it is too
            // high over every cell in range (`Goal::Reach`'s rise rule) is refused alone: the
            // logs beside it, lower in the same tree, may be reached. A refused area round it hid
            // the ground-level log at (191, 72, 25) four blocks off in the planner test (CI
            // 46128712142; main reached it at tick 1293).
            if self.too_high_only(w, log, tick) {
                self.note(
                    tick,
                    format!("log too high to reach: {log:?}"),
                    "a route to within range of it exists, none ends with it at most PICKUP_RISE over the feet; the log alone is refused".to_owned(),
                );
                continue;
            }
            // <<< sprint
            self.refused_areas.push((log, tick + FAILURE_MEMORY_TICKS));
        }
        // >>> canopy (G3): on a tree's crown with no way down, down through the leaves.
        if let Some(t) = self.canopy_down(w, tick) {
            return t;
        }
        // <<< canopy
        // fx-idle (#174): wood legs that stop reaching farther (`WOOD_FLAT_LEGS` in a row) give
        // way to a climb held till the feet are out under the sky. Race 47680673808 (badlands)
        // rs-l00-b06 in a canyon at (-5, 58, 0) began 306 legs that failed NoPath 0 to 20 ticks
        // in, so the choice never came to the climb below; race 47686128070's rs-l00-b03, in the
        // cave under it, climbed 6 stairs once and its next legs walked it back down.
        if !world::stage::in_nether(w)
            && let Some(t) = self.wood_climb_flat(w, tick)
        {
            return t;
        }
        // No log in view with a way (none seen, or each down a cave, up a cliff, across water):
        // explore, which finds others, before counting a failed choice. A leg along the held
        // quarter, never back over explored ground (G2: `explore::wood_explore`).
        if let Some(t) = self.wood_explore(w, body.pos, min_distance, tick) {
            return t;
        }
        // >>> fx-stall (#174): under rock with no log and no explore leg with a way, up to the open
        // sky by stairs (by hand if need be), never a wait: five badlands bots of race 47626280828
        // spawned in a closed cave at (-19, 37, 22) with nothing held and waited (424 waits, 33
        // relocations) until no-progress ended them at about 24,000 ticks.
        if let Some(t) = self.wood_climb(w, tick) {
            return t;
        }
        // <<< fx-stall (#174)
        // Nothing with a way this tick: wait, and count it toward giving up.
        self.retry_at = tick + RETRY_TICKS;
        self.failed_in_row += 1;
        *self.failures.entry("NoWay".to_owned()).or_default() += 1;
        if self.failed_in_row >= MAX_UNWALKABLE {
            self.give_up(
                tick,
                format!("{MAX_UNWALKABLE} choices in a row had no way"),
            );
        } else {
            self.note(
                tick,
                "wait".to_owned(),
                "no candidate had a way; look again shortly".to_owned(),
            );
        }
        Task::Idle
    }

    /// The race's clean flow (issue 16, Bridger 2026-11-22: fix the flow from further back, then a
    /// clean snapshot). Twice the race stocks up above ground: before its first descent (logs,
    /// then food while animals are found), and once its kit is made (the gear, both buckets, flint
    /// and steel), when it first climbs back under the open sky. Each phase has a clock, so a
    /// treeless or empty place costs minutes, never the run. `Stage::Ready` reads the result.
    fn clean_flow(&mut self, w: &World, rules: &make::SurvivalRules, tick: u64) -> Flow {
        if rules.stock_logs <= 0 || self.readied {
            return Flow::On;
        }
        let logs = logs_held(w);
        let food = eat::food_points(w, rules);
        let counts = held(w);
        let pieces = eat::meat_pieces(&counts, rules);
        let raw: i32 = eat::raw_held(&counts, rules).iter().map(|r| r.1).sum();
        // Something left for the cook phase: raw meat, or the kit's ingots still to smelt.
        let to_cook =
            cook_goal_with(&counts, rules, fresh_iron_pickaxes(w, rules.spare_uses)).is_some();
        let kit = kit_made(w);
        let first = !self.stocked && !geared(w);
        if !first && !kit {
            return Flow::On;
        }
        if !first {
            // fx-ready (#167, docs/problems/lean-gate.md walls 2 and 3): cast first. The kit is
            // whole, so the descent and the cast begin from where the bot stands: no climb to the
            // open sky, no meat or bow. The always-rows (defend, eat, escape)
            // stay. Wall 2's race (49029754961, 0 of 8 in the Nether against 5) went down with no
            // logs: its descents ran dry and three lit portals were left for the nether kit's
            // wood. So the stocking's logs are kept: the stock row until `READY_LOGS` are held,
            // and with dusk near the wood gather shelters until dawn first (7 of 8 of race
            // 49079393471 did, in its 5 of 8).
            if self.cast_first && w.lean_route() {
                let want = world::stage::READY_LOGS as i32;
                if logs < want {
                    if !self.cast_logs_noted {
                        self.cast_logs_noted = true;
                        self.note(
                            tick,
                            "cast first: logs before the descent".to_owned(),
                            format!(
                                "{logs} of {want} logs held at {:?}: the stock row's wood first, no meat or bow",
                                w.body.map(|b| path::feet_cell(b.pos))
                            ),
                        );
                    }
                    return Flow::Stock;
                }
                // The portal step's gate (plan::portal_gate): food before the descent.
                if let Some(f) = self.food_gate(w, rules, tick, food, raw) {
                    return f;
                }
                self.readied = true;
                self.note(
                    tick,
                    "cast first: no second stocking".to_owned(),
                    format!(
                        "the cast's kit is whole at {:?} ({logs} logs, {food} food points, {pieces} pieces of meat held, under the open sky {}): straight to the descent and the cast",
                        w.body.map(|b| path::feet_cell(b.pos)),
                        world::stage::open_sky(w)
                    ),
                );
                // >>> 76 (bow_kit): every end of the kit writes its reason (bow-mobs.md wall 4b).
                self.bow_kit_close(w, tick, "cast first: no second stocking");
                // <<< 76
                return Flow::On;
            }
            // The stage's own bar and the whole reserve (overworld-leg wall 4): a bot resumed
            // from a `ready` snapshot with less than the reserve hunts on the surface again, on
            // the clock below, before it goes down.
            // >>> 76 (bow_kit): the bow and arrows made under the open sky before the bot counts
            // as ready (bow-mobs.md wall 1: no fortress snapshot held a bow). Wall 18: an ended kit
            // with string held is begun again once.
            self.bow_kit_reopen(w, tick);
            if let Some(t) = self.bow_kit_task(w, tick) {
                return Flow::Task(Box::new(t));
            }
            // <<< 76
            if world::stage::Stage::Ready.holds(w)
                // >>> stash (issue 77): not ready while the home chest's logs are wanted.
                && self.chest_logs(w) == 0
                // <<< stash
                && if rules.meat_stock > 0 {
                    self.cook_over || (pieces >= rules.meat_stock && !to_cook)
                } else {
                    food >= rules.food_reserve
                }
            {
                self.readied = true;
                self.note(
                    tick,
                    "ready".to_owned(),
                    format!("the kit, {logs} logs and {food} food points held under the open sky"),
                );
                // >>> 76 (bow_kit): every end of the kit writes its reason (bow-mobs.md wall 4b).
                self.bow_kit_close(w, tick, "ready before the kit ended");
                // <<< 76
                return Flow::On;
            }
            // Under its own hut's roof the bot is at the surface: no stairs up through it (wall
            // 11: a bot roofed itself in and cut stairs up onto its hut, race 45357148484).
            // fx-ready (#167, docs/problems/ready-night.md wall 1): nor out of the night's own
            // shelter at the top (its hut has a roof; its shaft is a few blocks down), which the
            // night keeps till dawn.
            let sheltered = self.night_shelter_held(w, tick);
            if !world::stage::open_sky(w) && self.hut_blocks == 0 && !sheltered {
                if let Some(t) =
                    self.carry_table_out(w, "up under the open sky before the cast", tick)
                {
                    return Flow::Task(Box::new(t));
                }
                if let Some(t) = self.stairs_to_surface(w, tick) {
                    return Flow::Task(Box::new(t));
                }
                // gen-g4 (docs/problems/fortress-search.md wall 11): every way up refused from one
                // place is that place, not the climb. 8 of 42 bots of races 47181872643,
                // 47181877973 and 47181885053 spent all 8 tries in a few hundred ticks from one
                // cell ("after 0 stairs", or boxed in water) and went to the cast with no food.
                // A walk elsewhere first, and the tries again from there.
                if self.travel.surface_moves < SURFACE_MOVES
                    && let Some(t) = self.explore_walk(w, tick, "no way up from here")
                {
                    self.travel.surface_moves += 1;
                    self.surface_tries = 0;
                    self.surface_target = None;
                    self.note(
                        tick,
                        "surface: up from elsewhere".to_owned(),
                        format!(
                            "{SURFACE_TRIES} ways up refused from {:?}; place {} of {SURFACE_MOVES}",
                            w.body.map(|b| path::feet_cell(b.pos)),
                            self.travel.surface_moves
                        ),
                    );
                    return Flow::Task(Box::new(t));
                }
                self.readied = true;
                self.note(
                    tick,
                    "not ready".to_owned(),
                    "no way up to the surface: on to the cast as it is".to_owned(),
                );
                // >>> 76 (bow_kit): every end of the kit writes its reason (bow-mobs.md wall 4b).
                self.bow_kit_close(w, tick, "no way up to the surface");
                // <<< 76
                return Flow::On;
            }
        }
        let since = *self.provision_since.get_or_insert(tick);
        let spent = tick.saturating_sub(since);
        let want = if first {
            // The kept log reserve is gathered on top (lean-gate wall 8): 0 with it off.
            rules.stock_logs + rules.spare_log_reserve
        } else {
            world::stage::READY_LOGS as i32
        }
        // >>> stash (issue 77): the home chest's logs, on the stocking's own gather.
        + self.chest_logs(w);
        // <<< stash
        // The second stocking, with a meat stock set (overworld-leg wall 4): animals first, for
        // one `provision_ticks` (it begins with a dozen pieces held, and a bot resumed at noon
        // that looked for three would still be hunting after dark); then all the raw meat cooked;
        // then the logs the cook burned.
        if !first && rules.meat_stock > 0 {
            if !self.hunt_over && self.failed_in_row >= HUNT_WALK_FAILS {
                self.hunt_over = true;
                self.note(
                    tick,
                    "the look for animals is over".to_owned(),
                    format!(
                        "{} walks failed running; {pieces} of {} pieces held after {spent} ticks",
                        self.failed_in_row, rules.meat_stock
                    ),
                );
            }
            // Dusk near: no more walks out for animals or trees (wall 16: lane 0 of race
            // 45349387912 walked to trees after dark and a creeper killed it).
            let dusk = self.dusk_near(w, tick);
            // >>> fortress-search wall 27 (#215): short of meat at dusk, the second stocking waits
            // out that night and looks again by day, its clock begun again. Race 47924750683's
            // rs-l04-b08 came out of the sea onto a beach at day time 20,900 with nothing to eat,
            // noted "stocked again (0 logs, 0 pieces of meat and 0 food points held after 0 ticks)",
            // went down to the lava and into the Nether with "provisions 0 of 36", and rested at the
            // fortress to the cap.
            let day = w.day_time().unwrap_or(0) / 24_000;
            if stock_waits_night(
                dusk,
                pieces,
                rules.meat_stock,
                to_cook,
                self.stock_night,
                day,
            ) {
                if self.stock_night.is_none() {
                    self.stock_night = Some(day);
                    self.note(
                        tick,
                        "stocking: the night waited, short of food".to_owned(),
                        format!(
                            "{pieces} of {} pieces at day time {:?}; the look again by day",
                            rules.meat_stock,
                            w.day_time()
                        ),
                    );
                }
                self.provision_since = None;
                self.retry_at = tick + RETRY_TICKS;
                return Flow::Task(Box::new(Task::Idle));
            }
            // <<< wall 27
            if pieces < rules.meat_stock
                && spent < rules.provision_ticks
                && !self.hunt_over
                && !dusk
            {
                let why = format!(
                    "provisions {pieces} of {} pieces: look for animals",
                    rules.meat_stock
                );
                if let Some(t) = self.animal_look(w, tick, &why, food) {
                    return Flow::Task(Box::new(t));
                }
            }
            if to_cook && !self.cook_over {
                return Flow::Cook;
            }
            if !self.cook_over {
                self.cook_over = true;
                self.note(
                    tick,
                    "cooked".to_owned(),
                    format!(
                        "{pieces} pieces and {food} food points held, {raw} raw, {} iron ingots, {} shields, after {} cook tasks",
                        craft::count(w, data::ItemKind::IronIngot),
                        craft::count(w, data::ItemKind::Shield),
                        self.cook_tasks
                    ),
                );
                // The spare pickaxes first, at the cook's table (wall 15: a bot took its table
                // along, lost it in a dig, had no wood for another after the shields, and dug
                // 10,000 ticks by hand with both pickaxes broken, race 45357148484): the spares'
                // row takes the table along after.
                let spares = fresh_pickaxes(w, rules.spare_uses) >= rules.spare_pickaxes;
                if spares && let Some(t) = self.carry_table(w, tick) {
                    return Flow::Task(Box::new(t));
                }
            }
            // The logs were for the shields' planks: with the shields made at the cook site, none
            // are gathered (wall 10: a bot cooked until dusk, walked to far trees after dark for
            // its four logs, and a creeper killed it there).
            let shields_made = rules.kit_shields > 0
                && craft::count(w, data::ItemKind::Shield) >= rules.kit_shields;
            if logs < want && spent < rules.provision_ticks * 4 && !shields_made && !dusk {
                return Flow::Stock;
            }
            self.provision_since = None;
            self.readied = true;
            self.note(
                tick,
                "stocked again".to_owned(),
                format!(
                    "{logs} logs, {pieces} pieces of meat and {food} food points held after {spent} ticks"
                ),
            );
            return Flow::On;
        }
        if logs < want && spent < rules.provision_ticks * 2 {
            return Flow::Stock;
        }
        // >>> food (78): the first stocking asks the food plan for the opening leg (G1,
        // docs/problems/food.md wall 1: it looked for `food_reserve` 48 in the pack, the
        // Nether's number, on an 18,000-tick clock alone, and 111 of 112 bots of relay
        // 46175459562 ran the clock out). The second stocking looks for one `provision_ticks`
        // only: it begins with most of the reserve held, and a bot resumed at noon that looked
        // for three would still be on the surface after dark.
        if first {
            if let Some(t) = self.opening_food(w, rules, tick, spent) {
                return Flow::Task(Box::new(t));
            }
        } else if food < rules.food_reserve && spent < rules.provision_ticks {
            let why = format!(
                "provisions {food} of {}: look for animals",
                rules.food_reserve
            );
            if let Some(t) = self.animal_look(w, tick, &why, food) {
                return Flow::Task(Box::new(t));
            }
        }
        // <<< food (78)
        self.provision_since = None;
        if first {
            self.stocked = true;
        } else {
            self.readied = true;
        }
        self.note(
            tick,
            if first { "stocked" } else { "stocked again" }.to_owned(),
            format!("{logs} logs and {food} food points held after {spent} ticks"),
        );
        Flow::On
    }

    /// The clean flow's second stocking holds the bot under the open sky (`clean_flow`): the
    /// race's kit is made and the bot is not yet readied, so any way under rock is climbed back
    /// out of at the next choice.
    pub(crate) fn kit_stocking(&self, w: &World) -> bool {
        self.aim == Aim::Race
            && !self.readied
            && !self.kit_row
            && self
                .table
                .as_ref()
                .is_some_and(|t| t.survival.stock_logs > 0)
            && kit_made(w)
    }

    /// Whether dusk is within `DUSK_MARGIN` ticks (or night has fallen), by the server's day
    /// clock; noted once a day when it first stops the surface walks.
    fn dusk_near(&mut self, w: &World, tick: u64) -> bool {
        let Some(t) = w.day_time() else {
            return false;
        };
        let left = world::time::ticks_to_dusk(t);
        let near = left < DUSK_MARGIN;
        if near && !self.dusk_noted {
            self.dusk_noted = true;
            self.note(
                tick,
                "dusk near: no walk out".to_owned(),
                format!("day time {t}, {left} ticks to dusk: the surface walks for animals and trees stop"),
            );
        }
        near
    }

    /// Stairs up toward the open sky, 24 blocks at a time along one heading; a heading refused
    /// (three stalls, or its stairs cut into water) gives way to the next, and eight refusals
    /// end the climb.
    fn stairs_to_surface(&mut self, w: &World, tick: u64) -> Option<Task> {
        self.stairs_to_surface_for(
            w,
            "the kit is made: up under the open sky before the cast",
            tick,
        )
    }

    /// The wood choice with nothing to walk to (fx-stall, #174): under rock, stairs up toward the
    /// open sky (`stairs_to_surface_for`, whose targets are given up after three cuts that come no
    /// nearer); under the sky, or with every heading given up, `None` and the choice waits as
    /// before.
    pub fn wood_climb(&mut self, w: &World, tick: u64) -> Option<Task> {
        if !world::stage::open_sky(w) {
            return self.stairs_to_surface_for(w, WOOD_CLIMB_WHY, tick);
        }
        // fx-idle (#174): under the open sky at the floor of a pit (a badlands canyon), once a
        // relocation has been tried and still nothing has a way, stairs up out of it. Race
        // 47626280828's rs-l03-b00 spawned at (-6, 58, 9) in a terracotta canyon, walls four and
        // more over the feet on every side, and waited 24,000 ticks with 0 walks.
        if self.relocations == 0 {
            return None;
        }
        self.stairs_to_surface_for(w, WOOD_PIT_WHY, tick)
    }

    /// The wood climb with the explore's reach flat (fx-idle, #174): after `WOOD_FLAT_LEGS` legs
    /// with no farther reach, stairs up, task after task, until the feet stand under the open
    /// sky `WOOD_CLIMB_RISE` over where the climb began; then the legs again, counted afresh.
    /// `None` when not climbing, or when the stairs have no way (`SURFACE_TRIES` spent).
    pub fn wood_climb_flat(&mut self, w: &World, tick: u64) -> Option<Task> {
        let fy = path::feet_cell(w.body?.pos).1;
        if self.wood_climb_from.is_none() {
            if self.wood_flat.0 < WOOD_FLAT_LEGS {
                return None;
            }
            self.wood_climb_from = Some(fy);
            self.note(
                tick,
                "wood explore reach flat: climb out".to_owned(),
                format!(
                    "{} legs begun with the farthest reach {:.0} no farther; from y {fy}",
                    self.wood_flat.0, self.wood_flat.1
                ),
            );
        }
        let from = self.wood_climb_from?;
        if world::stage::open_sky(w) && fy >= from + WOOD_CLIMB_RISE {
            self.wood_climb_from = None;
            self.wood_flat = (0, self.explore_reach);
            self.note(
                tick,
                "wood climb out: done".to_owned(),
                format!("under the sky at y {fy}, {} over the start", fy - from),
            );
            return None;
        }
        let t = self.stairs_to_surface_for(w, WOOD_STUCK_WHY, tick);
        if t.is_none() {
            self.wood_climb_from = None;
            self.wood_flat = (0, self.explore_reach);
        }
        t
    }

    /// `stairs_to_surface` for a reason of the caller's own (the scoop's, fix-scoop).
    fn stairs_to_surface_for(&mut self, w: &World, why: &str, tick: u64) -> Option<Task> {
        let (fx, fy, fz) = path::feet_cell(w.body?.pos);
        // The tries are per place (#193): spent here, none; spent elsewhere, a fresh round.
        if self.surface_tries >= SURFACE_TRIES {
            match self.surface_spent_at {
                None => {
                    self.surface_spent_at = Some((fx, fy, fz));
                    return None;
                }
                Some(at) if !surface_place_new(at, (fx, fy, fz)) => return None,
                Some(at) => {
                    self.note(
                        tick,
                        "surface: tries again from a new place".to_owned(),
                        format!(
                            "{SURFACE_TRIES} ways up refused at {at:?}, now at {:?}",
                            (fx, fy, fz)
                        ),
                    );
                    self.surface_tries = 0;
                    self.surface_target = None;
                    self.surface_spent_at = None;
                }
            }
        }
        for _ in 0..2 {
            let live = self
                .surface_target
                .filter(|t| !self.refused_now(*t, tick) && fy < t.1 - 1);
            let target = match live {
                Some(t) => t,
                None => {
                    if self
                        .surface_target
                        .is_some_and(|t| self.refused_now(t, tick))
                    {
                        self.surface_tries += 1;
                    }
                    if self.surface_tries >= SURFACE_TRIES {
                        self.surface_spent_at = Some((fx, fy, fz));
                        return None;
                    }
                    let (dx, dz) =
                        [(1, 0), (0, 1), (-1, 0), (0, -1)][usize::from(self.surface_tries % 4)];
                    let t = (
                        fx + dx * SURFACE_RISE,
                        fy + SURFACE_RISE,
                        fz + dz * SURFACE_RISE,
                    );
                    self.surface_target = Some(t);
                    t
                }
            };
            if let Some(t) = self.dig_toward(w, target, true, ("the surface", why), tick) {
                return Some(t);
            }
            self.refuse(target, tick);
        }
        None
    }

    /// A goal aim's next task, from the needs planner over what is held (re-derived each time
    /// the planner is idle; nothing stored): met, a craft, or a gather (a walk to the nearest
    /// log in view with a way, or an explore).
    fn decide(&mut self, w: &World, origin: [f64; 3], tick: u64) -> Task {
        let Some(table) = self.table.clone() else {
            self.stuck = true;
            self.note(tick, "stuck".to_owned(), "no goal table".to_owned());
            return Task::Idle;
        };
        // >>> food (78): wall 2 (docs/problems/food.md): hungry under rock with nothing safe held
        // and no animal in view, up for food. A choice reaches here only with no always-row in
        // force (an escape, defend, eat, hunt), and `food_leg` also stands down with a foe in
        // range or health at the danger line.
        // >>> #201: a warden called near, up and out before any other choice.
        if let Some(t) = self.warden_leave(w, tick) {
            return t;
        }
        // >>> #168: an active trial spawner near, up and out of its chamber.
        if let Some(t) = self.trial_leave(w, tick) {
            return t;
        }
        // <<< #168
        // <<< #201
        // Under-fire wall 9: behind a wall placed against a shooter, eat, then leave away from it.
        if let Some(t) = self.wall_leave(w, &table.survival, tick) {
            return t;
        }
        if let Some(t) = self.food_leg(w, &table.survival, origin, tick) {
            return t;
        }
        // <<< food (78)
        // >>> beds (79): the bed wherever the dark finds the bot.
        if let Some(t) = self.bed_anywhere(w, tick) {
            return t;
        }
        // By day, at every choice: wool from a sheep seen, the bed crafted once its makings are
        // held (at dusk too).
        if let Some(t) = self.bed_by_day(w, tick) {
            return t;
        }
        // <<< beds (79)
        // gen-g4 (fortress-search.md wall 10): the cook on the way, once no window is open.
        if self.travel.cook_due && w.window.is_none() {
            self.travel.cook_due = false;
            if let Some(t) = self.cook_held(w, tick) {
                return t;
            }
        }
        // The clean flow first (issue 16): stock up above ground before the first descent, and
        // come back up, stocked, before the cast.
        let mut stock_row = false;
        let mut cook_row = false;
        if self.home_cook {
            cook_row = true;
        } else if self.aim == Aim::Race && !self.kit_row {
            match self.clean_flow(w, &table.survival, tick) {
                Flow::Task(t) => return *t,
                Flow::Stock => stock_row = true,
                Flow::Cook => cook_row = true,
                Flow::On => {}
            }
        // >>> kit stock (G3): the iron-kit aim holds logs before its first descent.
        } else if self.aim == Aim::IronKit && !self.kit_row {
            stock_row = self.kit_stock(w, tick);
        }
        // <<< kit stock
        // Spare pickaxes ahead of need (overworld-leg wall 2).
        let spare_row = !stock_row && !cook_row && self.spares_wanted(w, &table.survival, tick);
        // 72b: ladders ahead of need, at a table at hand, from the pack.
        let ladder_row = !stock_row && !cook_row && !spare_row && self.ladders_wanted(w, tick);
        // #171: a stone sword ahead of the iron leg, from the pack at a table at hand.
        let sword_row =
            !stock_row && !cook_row && !spare_row && !ladder_row && self.sword_wanted(w, tick);
        // Armour after the kit (config/route.toml armour_after_kit, plan::armour).
        let armour_row = !stock_row && !cook_row && self.armour_wanted(w, tick);
        if w.lean_route() && self.aim == Aim::Race && !self.lean_noted && !geared(w) {
            self.lean_noted = true;
            self.note(
                tick,
                "lean route: gear-lean row".to_owned(),
                "the gate is an iron pickaxe, no armour (config/route.toml)".to_owned(),
            );
        }
        // fx-ready (#167, docs/problems/lean-gate.md): the gate's iron pickaxe is gone and the
        // gate stays passed; the portal row goes on with the pickaxes held.
        if w.lean_route()
            && self.aim == Aim::Race
            && !self.lean_kept_noted
            && geared(w)
            && craft::count(w, data::ItemKind::IronPickaxe) == 0
        {
            self.lean_kept_noted = true;
            self.note(
                tick,
                "lean route: gate kept, the iron pickaxe gone".to_owned(),
                format!(
                    "gear was reached ({:?}): no second iron search; pickaxe held {}",
                    w.stage_reached.map(world::stage::Stage::name),
                    holds_pickaxe(w)
                ),
            );
        }
        // The nether aim casts with the portal row until a portal is seen (issue 15c).
        let row = match self.aim {
            // A portal stands and the bot is about to go in: the tools for the Nether first.
            _ if self.shield_only => shield::kit_row(&held(w)).unwrap_or("shield").to_owned(),
            _ if self.kit_row => "nether-kit".to_owned(),
            _ if ladder_row => "ladders".to_owned(),
            _ if sword_row => "stone-sword".to_owned(),
            Aim::Race | Aim::IronKit if stock_row => "stock".to_owned(),
            // The race gears up first (issue 16), then casts.
            Aim::Race if !geared(w) => if w.lean_route() { "gear-lean" } else { "gear" }.to_owned(),
            Aim::Race if armour_row => self.armour_row_id().to_owned(),
            Aim::Race if spare_row => "nether-kit".to_owned(),
            // No pickaxe, but the makings of one held: craft it before casting or digging to a
            // site, never a trip for wood (clojurecraft's `pickaxe-at-hand?`; blaze wall 8).
            Aim::Portal | Aim::Nether | Aim::Race
                if !holds_pickaxe(w) && self.pickaxe_at_hand(w, tick) =>
            {
                "stone-pickaxe".to_owned()
            }
            Aim::Nether | Aim::Race => "portal".to_owned(),
            _ => self.aim.name(),
        };
        let cook_goal = if cook_row {
            cook_goal_with(
                &held(w),
                &table.survival,
                fresh_iron_pickaxes(w, table.survival.spare_uses),
            )
        } else {
            None
        };
        let Some(goal) = cook_goal.as_ref().or_else(|| table.until(&row)) else {
            self.stuck = true;
            self.note(
                tick,
                "stuck".to_owned(),
                format!("no goal row for {}", self.aim.name()),
            );
            return Task::Idle;
        };
        // fx-late (#197): boxed on every heading: one cell dug straight down, as a last resort.
        if self.boxed_row >= BOXED_DIG_DOWN_AFTER
            && let Some(t) = self.boxed_dig_down(w, tick)
        {
            return t;
        }
        // A relocation first: walk off on the turned heading, then plan from there (issue 13b).
        if std::mem::take(&mut self.relocate)
            && let Some(t) = self.explore_walk(w, tick, "relocate: plan again from elsewhere")
        {
            return t;
        }
        // A batch left cooking is collected before anything else (issue 13b).
        // >>> strafe (70): unless its furnace is held (wall L1, `retreat_loop`).
        let gate = self.batch.map(|(f, _, _)| self.collect_gate(w, f, tick));
        if let Some(retreat_loop::Gate::Out(t)) = gate {
            return *t;
        }
        let furnace_held = matches!(gate, Some(retreat_loop::Gate::Held));
        // <<< strafe (70)
        if !furnace_held && let Some((furnace, result, count)) = self.batch {
            self.note(
                tick,
                format!("collect {count} {result:?} at {furnace:?}"),
                "a batch was left cooking".to_owned(),
            );
            return Task::Smelt(Box::new(smelt::Smelt::collect(
                w, furnace, result, count, tick,
            )));
        }
        // Stone over the junk keep, with a table at hand: eight pressed into a furnace, a slot
        // for 512, instead of a stack thrown down and picked up again 40 ticks later (wall 12:
        // a bot idled 14,700 ticks on one pile, race 45354021804 lane 1).
        let press_resting = tick < self.press_rest_until;
        if self.aim == Aim::Race
            && !press_resting
            && let Some(t) = self.at_hand(w, data::BlockKind::CraftingTable, tick)
            && let Some(r) = press_recipe(w, &table.survival)
        {
            self.pressed += 1;
            self.press_task = true;
            // fx-gear (#207): a press past the first stack of furnaces, noted apart to be counted.
            let furnaces = craft::count(w, data::ItemKind::Furnace);
            let what = if furnaces >= 64 {
                format!("press stone past a stack of furnaces at the table {t:?}")
            } else {
                format!("press stone into a furnace at the table {t:?}")
            };
            self.note(
                tick,
                what,
                format!(
                    "{} stone held over the junk keep, {} pressed so far, {furnaces} furnaces held",
                    stone_over_keep(w, &table.survival),
                    self.pressed
                ),
            );
            return Task::Craft(Craft::at_table(r, t, tick));
        }
        // A stack of stone over the keep and the table in the pack: it is put down to press at,
        // and taken along again once the stone is pressed (wall 12).
        if self.aim == Aim::Race && !cook_row {
            let over = stone_over_keep(w, &table.survival);
            let carried = craft::count(w, data::ItemKind::CraftingTable) > 0;
            if over >= PRESS_AT
                && !press_resting
                && carried
                && press_recipe(w, &table.survival).is_some()
                && let Some(p) = Place::new(data::BlockKind::CraftingTable, tick)
            {
                self.press_table = true;
                self.note(
                    tick,
                    "place CraftingTable to press stone".to_owned(),
                    format!("{over} stone held over the junk keep"),
                );
                return Task::Place(p);
            }
            if self.press_table && (press_resting || press_recipe(w, &table.survival).is_none()) {
                self.press_table = false;
                if let Some(t) = self.carry_table(w, tick) {
                    return t;
                }
            }
        }
        // Taken up front: the block needs are a crafting table and a furnace. The spares and the
        // Nether kit are made where the bot stands: a table remembered 44 blocks off, down the
        // old stairs in a cave, walked a bot to it for 600 ticks and it died there (race
        // 45337088346 lane 0).
        let table_cell = if spare_row || ladder_row || self.kit_row || cook_row {
            self.at_hand(w, data::BlockKind::CraftingTable, tick)
        } else {
            self.near_block(w, data::BlockKind::CraftingTable, tick)
        };
        let table_near = table_cell.is_some();
        // The cook's furnace too is one where the bot stands: the one remembered is down a mine.
        let furnace_cell = if cook_row {
            self.at_hand(w, data::BlockKind::Furnace, tick)
        } else {
            let far = self.near_block(w, data::BlockKind::Furnace, tick);
            // #324: a furnace in the pack is placed where the bot stands, not walked to across
            // the map (a remembered one 45 blocks off, over water, was walked at and cut by the
            // water escape 62 times in a row).
            match far {
                Some(f)
                    if furnace_left_behind(
                        cell_distance(w, f),
                        craft::count(w, data::ItemKind::Furnace),
                        w.body.is_some_and(|b| in_water_now(w, &b) || !roomy(w, &b)),
                    ) =>
                {
                    self.note(
                        tick,
                        "furnace left behind".to_owned(),
                        format!("the one at {f:?} is far and a furnace is held: placed here"),
                    );
                    None
                }
                other => other,
            }
        };
        let furnace_near = furnace_cell.is_some();
        let near = move |b: data::BlockKind| match b {
            data::BlockKind::CraftingTable => table_near,
            data::BlockKind::Furnace => furnace_near,
            _ => false,
        };
        // A spare is made by a gather only when a log can be started now.
        // A spare is made by a gather only when a log can be started now: one remembered near
        // the feet's height. A bot down a mine cannot walk to the trees it saw on the surface (it
        // has no stairs up), and walks to them failed until the planner stopped
        // (docs/problems/iron-kit.md wall 3).
        let gather_now = self
            .nearest_log(w, origin, 0.0, tick)
            .zip(w.body)
            .is_some_and(|((_, y, _), b)| (f64::from(y) - b.pos[1]).abs() <= GATHER_NOW_RISE);
        // A lava bucket is the cast's bucket: one held after a cast was cut is no bucket short
        // (a bot tunnelled for coal to smelt iron for one: docs/problems/portal.md wall 6).
        let mut counts = held(w);
        if matches!(self.aim, Aim::Portal | Aim::Nether | Aim::Race)
            && let Some(n) = counts.get(&data::ItemKind::LavaBucket).copied()
        {
            *counts.entry(data::ItemKind::Bucket).or_default() += n;
        }
        let mut wear = self.wear(w, &table.survival, table_near);
        // >>> log reserve (docs/problems/lean-gate.md wall 8): until the race is readied no
        // spare crafts the last logs away, so the cast's log check is met where the bot stands.
        if matches!(self.aim, Aim::Race) && !self.readied {
            wear.log_reserve = table.survival.spare_log_reserve;
        }
        // <<< log reserve
        if wear.low_on_digs && !self.low_digs_noted {
            self.low_digs_noted = true;
            self.note(
                tick,
                "low on digs".to_owned(),
                format!(
                    "{} digs held, under the travel reserve {}: a spare's gather is worth it from anywhere",
                    dig_budget(w, table_near),
                    table.survival.travel_reserve_digs
                ),
            );
        }
        let (choice, short) = make::make_traced(&table, &counts, &near, gather_now, &wear, goal);
        // >>> log reserve: noted once, the first time it changes the choice (asked every 20th
        // tick with the reserve's logs held, so the second plan costs little).
        if wear.log_reserve > 0
            && !self.log_reserve_noted
            && tick.is_multiple_of(20)
            && (1..=wear.log_reserve).contains(&logs_held(w))
        {
            let free = make::Wear {
                log_reserve: 0,
                ..wear.clone()
            };
            let id = |c: &make::Choice<'_>| match c {
                make::Choice::Act(r) => r.id.clone(),
                make::Choice::Stuck => "stuck".to_owned(),
                make::Choice::Done => "done".to_owned(),
            };
            let other = make::make_traced(&table, &counts, &near, gather_now, &free, goal).0;
            if id(&other) != id(&choice) {
                self.log_reserve_noted = true;
                self.note(
                    tick,
                    "log reserve: logs kept from the spares".to_owned(),
                    format!(
                        "{} logs held, the reserve {}: {} not run for a spare, {} instead",
                        logs_held(w),
                        wear.log_reserve,
                        id(&other),
                        id(&choice)
                    ),
                );
            }
        }
        // <<< log reserve
        self.goal_wants(&goal.id, &short, tick); // keep (issue 77): the want lines
        // fx-ready (#167, docs/problems/lean-gate.md wall 5): on the descent no new table is
        // made while one placed stands at hand: it is taken up (or walked to and taken up).
        // The kit's held table waits for the shields (config/shield.toml [kit] table_stays): the
        // shield row put the table down and this step took it up again, until the kit's tasks
        // were spent with the shield one craft away (sprint 50533496081).
        let new_table = matches!(
            &choice,
            make::Choice::Act(r)
                if matches!(r.act, Some(make::Act::Craft(rec)) if rec.id == "crafting_table")
        );
        let choice = if new_table
            && shield_arrival::table_stays(
                &shield_arrival::KitRules::compiled(),
                self.kit_row,
                shield::kit_row(&counts).is_some(),
                new_table,
                self.at_hand(w, data::BlockKind::CraftingTable, tick)
                    .is_some(),
            ) {
            self.note(
                tick,
                "nether kit: the table stays for the shield".to_owned(),
                "a shield row is still to make at the table at hand; the table is taken along after".to_owned(),
            );
            make::Choice::Done
        } else {
            choice
        };
        if let Some(t) = self.table_remake_refused(w, &choice, tick) {
            return t;
        }
        // >>> shield (docs/problems/shield.md): the kit's tools held, the shields the held iron
        // and wood make are made next; an act that would be a trip (a gather, a mine) skips them.
        let (goal, choice) = match shield::kit_row(&counts).and_then(|r| table.until(r)) {
            Some(row) if self.kit_row && (self.shield_only || choice == make::Choice::Done) => {
                match make::make_with_wear(&table, &counts, &near, gather_now, &wear, row) {
                    make::Choice::Act(r) if shield::kit_act(r) => (row, make::Choice::Act(r)),
                    other => {
                        let why = match other {
                            make::Choice::Act(r) => format!("{} would be a trip", r.id),
                            make::Choice::Done => "held".to_owned(),
                            make::Choice::Stuck => "not makeable where the bot stands".to_owned(),
                        };
                        self.note(tick, format!("shields skipped: {why}"), row.id.clone());
                        if self.shield_only {
                            self.shield_done = true;
                            return Task::Idle;
                        }
                        (goal, choice)
                    }
                }
            }
            _ if self.shield_only => {
                self.shield_done = true;
                return Task::Idle;
            }
            _ => (goal, choice),
        };
        // <<< shield
        if matches!(choice, make::Choice::Act(_))
            && let Some(t) = self.opportunity(w, &table, goal, &near, gather_now, tick)
        {
            return t;
        }
        // The cook phase takes only what can be done where the bot stands: a craft, a placing,
        // a smelt, or a log gathered for fuel; never a mine. It is bounded by its tasks.
        if cook_row {
            // The first smelt waits for the hut (wall 11): table and furnace placed, the fuel
            // made, the bot walls itself in before the long cook.
            if let make::Choice::Act(r) = &choice
                && matches!(r.act, Some(make::Act::Smelt(_)))
                && let Some(t) = self.hut_step(w, tick)
            {
                return t;
            }
            let ok = matches!(
                &choice,
                make::Choice::Act(r)
                    if matches!(
                        r.act,
                        Some(
                            make::Act::Craft(_)
                                | make::Act::Place(_)
                                | make::Act::Smelt(_)
                                | make::Act::Gather
                        )
                    )
            );
            self.cook_tasks += 1;
            if !ok || self.cook_tasks > COOK_TASKS {
                self.cook_over = true;
                self.note(
                    tick,
                    "cooking given up".to_owned(),
                    format!(
                        "{} tasks begun; the next step toward {} was {}",
                        self.cook_tasks,
                        goal.id,
                        match &choice {
                            make::Choice::Act(r) => r.id.clone(),
                            make::Choice::Done => "done".to_owned(),
                            make::Choice::Stuck => "stuck".to_owned(),
                        }
                    ),
                );
                return Task::Idle;
            }
            if let make::Choice::Act(r) = &choice
                && let Some(make::Act::Smelt(s)) = r.act
            {
                self.note(
                    tick,
                    format!("cook {}", s.id),
                    format!(
                        "{} raw pieces held, {} food points; a batch of all of this kind",
                        eat::raw_held(&counts, &table.survival)
                            .iter()
                            .map(|r| r.1)
                            .sum::<i32>(),
                        eat::food_points(w, &table.survival)
                    ),
                );
            }
            // The shields at the cook's table (wall 8): each step says so.
            if goal.id == "cook-shield"
                && let make::Choice::Act(r) = &choice
            {
                self.note(
                    tick,
                    format!("shields at the cook site: {}", r.id),
                    format!(
                        "{} of {} shields held, {} iron ingots",
                        craft::count(w, data::ItemKind::Shield),
                        table.survival.kit_shields,
                        craft::count(w, data::ItemKind::IronIngot)
                    ),
                );
            }
            // The iron pickaxe at the cook's table (lava-portal wall 2): each step says so, the
            // ingots smelted for it too.
            let fresh_iron = fresh_iron_pickaxes(w, table.survival.spare_uses);
            let picks_due = iron_pickaxes_due(&counts, &table.survival, fresh_iron);
            let picks_made = iron_pickaxes_fuelled(&counts, &table.survival, fresh_iron);
            // Short of fuel for it: the cook runs as without it, said once (race 46148925674).
            if picks_made < picks_due && !self.pick_fuel_noted {
                self.pick_fuel_noted = true;
                let base = cook_fuel_need(&counts, &table.survival, picks_made);
                let with = cook_fuel_need(&counts, &table.survival, picks_due)
                    + IRON_PICKAXE_STICK_FUEL * picks_due;
                self.note(
                    tick,
                    "iron pickaxe at the cook site: skipped, fuel".to_owned(),
                    format!(
                        "{} fuel ticks held or made here; the cook needs {base}, with {picks_due} iron pickaxes {with}; no gather for it",
                        home::fuel_ticks_held(&counts)
                    ),
                );
            }
            if (goal.id == "cook-pickaxe" || (goal.id == "cook-iron" && picks_made > 0))
                && let make::Choice::Act(r) = &choice
            {
                self.note(
                    tick,
                    format!("iron pickaxe at the cook site: {}", r.id),
                    format!(
                        "{} iron pickaxes held, {fresh_iron} with uses to spare, {picks_made} of {picks_due} due made; {} iron ingots, {} raw iron, {} sticks",
                        craft::count(w, data::ItemKind::IronPickaxe),
                        craft::count(w, data::ItemKind::IronIngot),
                        craft::count(w, data::ItemKind::RawIron),
                        craft::count(w, data::ItemKind::Stick)
                    ),
                );
            }
        }
        // The spare pickaxes end here: the row's pickaxes held, or its next step no craft (a trip
        // for wood is never made for a spare). The table comes along.
        if spare_row {
            let fresh = fresh_pickaxes(w, table.survival.spare_uses);
            let pick: make::Counts = [(data::ItemKind::StonePickaxe, 1)].into_iter().collect();
            let row_want = goal
                .provides
                .iter()
                .find(|(n, _)| n.have(&pick) > 0)
                .map_or(0, |(_, n)| *n);
            // fx-ready (#167, wall 5): on the descent the row stops at one with uses to spare;
            // the rest of the nether kit is made at the lit portal (`kit_row`).
            let due = self.spares_need(w, &table.survival);
            let want = if self.descent_spares(w) {
                row_want.min(due)
            } else {
                row_want
            };
            let crafts = matches!(
                &choice,
                make::Choice::Act(r)
                    if matches!(r.act, Some(make::Act::Craft(_) | make::Act::Place(_)))
            );
            if fresh >= want || !crafts {
                self.sparing = false;
                if fresh < due {
                    self.spares_retry_at = tick + SPARES_RETRY_TICKS;
                }
                if fresh >= want && want < row_want {
                    self.note(
                        tick,
                        "remake refused: stone pickaxe, one with spare uses held".to_owned(),
                        format!(
                            "{fresh} of the nether kit's {row_want} stone pickaxes with uses to spare: the rest at the lit portal"
                        ),
                    );
                }
                self.note(
                    tick,
                    if fresh >= want {
                        "spare pickaxes held".to_owned()
                    } else {
                        "spare pickaxes not makeable".to_owned()
                    },
                    format!("{fresh} of {want} stone pickaxes with uses to spare"),
                );
                return self.carry_table(w, tick).unwrap_or(Task::Idle);
            }
        }
        // 72b: the ladders end as the spares do: held, or the next step no craft.
        if ladder_row {
            let held = craft::count(w, data::ItemKind::Ladder);
            let crafts = matches!(
                &choice,
                make::Choice::Act(r)
                    if matches!(r.act, Some(make::Act::Craft(_) | make::Act::Place(_)))
            );
            // fx-stall: every craft of the row, not only its first, leaves the pickaxes' sticks.
            let kept = !ladders::craft_fits(w);
            if choice == make::Choice::Done || !crafts || kept {
                self.laddering = false;
                if held < path::LADDER_MIN {
                    self.ladders_retry_at = tick + ladders::RETRY_TICKS;
                }
                self.note(
                    tick,
                    if choice == make::Choice::Done || (held >= path::LADDER_MIN && !kept) {
                        "ladders held".to_owned()
                    } else if kept {
                        "ladders: the pickaxe reserve kept".to_owned()
                    } else {
                        "ladders not makeable".to_owned()
                    },
                    format!(
                        "{held} ladders held; {} sticks makeable from the pack, {} kept for \
                         pickaxes",
                        ladders::sticks_makeable(w),
                        ladders::STICKS_KEPT
                    ),
                );
                return self.carry_table(w, tick).unwrap_or(Task::Idle);
            }
        }
        // #171: the stone sword ends as the ladders do: held, or the next step no craft (never
        // a trip for wood or stone).
        if sword_row {
            let crafts = matches!(
                &choice,
                make::Choice::Act(r)
                    if matches!(r.act, Some(make::Act::Craft(_) | make::Act::Place(_)))
            );
            if choice == make::Choice::Done || !crafts {
                self.swording = false;
                let made = holds_sword(w);
                if !made {
                    self.sword_retry_at = tick + ladders::RETRY_TICKS;
                }
                self.note(
                    tick,
                    if made {
                        "stone sword held".to_owned()
                    } else {
                        "stone sword not makeable".to_owned()
                    },
                    format!(
                        "{} sticks makeable from the pack, {} stone",
                        wood_sticks(w),
                        stone_held(w)
                    ),
                );
                return self.carry_table(w, tick).unwrap_or(Task::Idle);
            }
        }
        // The portal (issue 14c): its kit held, the cast; met once a portal is lit.
        // The Nether kit ends here: made, or not makeable (no wood), the bot goes in either way.
        if self.kit_row && !matches!(choice, make::Choice::Act(_)) {
            self.kit_done = true;
            self.note(
                tick,
                if choice == make::Choice::Done {
                    "nether kit held".to_owned()
                } else {
                    "nether kit not makeable".to_owned()
                },
                format!(
                    "{} pickaxes and {} tables held before the portal",
                    craft::count(w, data::ItemKind::StonePickaxe),
                    craft::count(w, data::ItemKind::CraftingTable)
                ),
            );
            return Task::Idle;
        }
        if matches!(self.aim, Aim::Portal | Aim::Nether | Aim::Race)
            && !self.kit_row
            && !spare_row
            && !ladder_row
            && !cook_row
        {
            if let Some(site) = self.site.filter(|s| cast::lit(w, s)) {
                self.portal = Some(site.frame.at((1, 1, 0)));
            }
            // Lit: the nether aim walks into it next (`nether_task`).
            if self.portal.is_some() && matches!(self.aim, Aim::Nether | Aim::Race) {
                return Task::Idle;
            }
            if self.portal.is_some() {
                self.met = true;
                self.note(tick, "portal met".to_owned(), "a portal is lit".to_owned());
                return Task::Idle;
            }
            if choice == make::Choice::Done {
                if let Some(t) = self.carry_table_out(w, "the kit made: to the cast", tick) {
                    return t;
                }
                return self.cast_task(w, tick);
            }
        }
        match choice {
            make::Choice::Done => {
                self.met = true;
                self.note(
                    tick,
                    format!("{} met", goal.id),
                    "its provides are held".to_owned(),
                );
                Task::Idle
            }
            make::Choice::Stuck => {
                self.stuck = true;
                self.note(
                    tick,
                    "stuck".to_owned(),
                    format!("no producer for {} can be done", goal.id),
                );
                Task::Idle
            }
            make::Choice::Act(row) => match row.act {
                Some(make::Act::Craft(r)) if !make::fits_grid(r) => {
                    let Some(t) = table_cell else {
                        self.retry_at = tick + RETRY_TICKS;
                        self.note(
                            tick,
                            "wait".to_owned(),
                            format!("craft {} wants a table near and none is remembered", r.id),
                        );
                        return Task::Idle;
                    };
                    self.note(
                        tick,
                        format!("craft {} at the table {t:?}", r.id),
                        format!("the needs planner's next step toward {}", goal.id),
                    );
                    Task::Craft(Craft::at_table(r, t, tick))
                }
                Some(make::Act::Place(b)) => match Place::new(b, tick) {
                    Some(p) => {
                        self.note(
                            tick,
                            format!("place {b:?}"),
                            format!("{} needs one near", goal.id),
                        );
                        Task::Place(p)
                    }
                    None => {
                        self.stuck = true;
                        self.note(
                            tick,
                            "stuck".to_owned(),
                            format!("{b:?} has no item to place"),
                        );
                        Task::Idle
                    }
                },
                Some(make::Act::Mine { blocks, depth }) => {
                    if let Some(t) = self.carry_table(w, tick) {
                        return t;
                    }
                    self.mine(w, blocks, depth, tick)
                }
                Some(make::Act::Smelt(r)) => {
                    let Some(f) = furnace_cell else {
                        self.retry_at = tick + RETRY_TICKS;
                        self.note(
                            tick,
                            "wait".to_owned(),
                            format!("smelt {} wants a furnace near and none is remembered", r.id),
                        );
                        return Task::Idle;
                    };
                    // The whole batch of the input held: one trip to the furnace for all the ore.
                    let count = r
                        .input
                        .iter()
                        .map(|i| craft::count(w, *i))
                        .sum::<i32>()
                        .min(64);
                    // A cook's batch is what the first fuel held burns for: the furnace takes one
                    // kind of fuel, and a batch needing two kinds of planks loaded the one, took
                    // it out again for the other, and failed `TooManyClicks` 24 times in race
                    // 45343519424 (overworld-leg wall 4).
                    let count = if cook_row {
                        let first = smelt::fuels_held(w).first().copied();
                        let held = first.map_or(0, |(k, _)| craft::count(w, k));
                        // No more than the goal is short of (three ingots, not all the ore).
                        let short = goal
                            .provides
                            .first()
                            .map_or(count, |(_, n)| n - craft::count(w, r.result));
                        fuel_batch(
                            first.map(|(_, t)| t),
                            held,
                            r.ticks,
                            count.min(short.max(1)),
                        )
                    } else {
                        count
                    };
                    // >>> shield: a shield's smelt cooks the ingots it is short of and no more;
                    // the whole batch would burn the planks the shield is made of.
                    let count =
                        shield::smelt_count(&goal.id, &counts).map_or(count, |n| count.min(n));
                    // <<< shield
                    // fx-gear: the batch over the furnaces at hand (`fan`).
                    if !cook_row && let Some(t) = self.fan_smelt(w, f, r, count, &goal.id, tick) {
                        return t;
                    }
                    match smelt::Smelt::new(w, f, r, count, tick) {
                        Some(sm) => {
                            self.note(
                                tick,
                                format!("smelt {count} for {} at {f:?}", r.id),
                                format!("the needs planner's next step toward {}", goal.id),
                            );
                            Task::Smelt(Box::new(sm))
                        }
                        None => {
                            self.retry_at = tick + RETRY_TICKS;
                            Task::Idle
                        }
                    }
                }
                Some(make::Act::Scoop) => {
                    if let Some(t) = self.carry_table_out(w, "out for water", tick) {
                        return t;
                    }
                    self.scoop(w, goal.id.clone(), tick)
                }
                Some(make::Act::Redig(b)) => match redig::Redig::new(w, b, tick) {
                    Some(r) => {
                        self.note(
                            tick,
                            format!("redig {b:?}"),
                            format!("its chance drop for {}", goal.id),
                        );
                        Task::Redig(Box::new(r))
                    }
                    None => {
                        self.stuck = true;
                        Task::Idle
                    }
                },
                Some(make::Act::Gather) | None if self.carry_table(w, tick).is_some() => {
                    self.carry_table(w, tick).unwrap_or(Task::Idle)
                }
                Some(make::Act::Craft(r)) => {
                    self.note(
                        tick,
                        format!("craft {}", r.id),
                        format!("the needs planner's next step toward {}", goal.id),
                    );
                    Task::Craft(Craft::new(r, tick))
                }
                Some(make::Act::Gather) | None => self.choose(w, origin, tick),
            },
        }
    }

    fn after_dig(&mut self, c: Controls, status: DigStatus, tick: u64) -> Controls {
        match status {
            DigStatus::Running => c,
            DigStatus::Done => {
                self.digs += 1;
                self.failed_in_row = 0;
                if let Task::Dig(d) = std::mem::replace(&mut self.task, Task::Idle) {
                    self.note(
                        tick,
                        format!("dug {:?}", d.target),
                        "the block broke and its drop is held".to_owned(),
                    );
                    // Issue 72: the collect's follow past the drop range, counted.
                    if d.followed {
                        self.note(
                            tick,
                            "dig: drop followed out of range".to_owned(),
                            format!("collected at {:?}", d.drop_seen),
                        );
                    }
                }
                Controls::default()
            }
            DigStatus::Failed(f) => {
                *self.failures.entry(format!("{f:?}")).or_default() += 1;
                self.retry_at = tick + RETRY_TICKS;
                self.failed_in_row += 1;
                if let Task::Dig(d) = std::mem::replace(&mut self.task, Task::Idle) {
                    self.refuse(d.target, tick);
                    self.note(
                        tick,
                        format!("dig {:?} failed: {f:?}", d.target),
                        format!(
                            "drop last seen at {:?}, feet at {:?}; refused for a while; choose again",
                            d.drop_seen, d.feet
                        ),
                    );
                    if d.followed {
                        self.note(
                            tick,
                            "dig: drop followed out of range".to_owned(),
                            format!("not collected: {f:?}"),
                        );
                    }
                }
                if self.failed_in_row >= MAX_UNWALKABLE {
                    self.give_up(
                        tick,
                        format!("{MAX_UNWALKABLE} tasks failed in a row with none done"),
                    );
                }
                Controls::default()
            }
        }
    }

    /// `carry_table` before a leave that never took it (fx-stall): the scoop's walk or stairs to
    /// water, the climb before the cast and the cast's own stairs left the table placed for the
    /// kit's crafts. Race 47626280828: rs-l06-b06 left its table at (-140, 21, 221) for "stairs up
    /// toward the bank", held 25 sticks and no table or planks when its last pickaxe broke, and
    /// dug by hand for the last 22,980 ticks; four more of the race's long spans with no pickaxe
    /// began the same way. The leave is noted with its `why`, so the path's firings are counted.
    pub fn carry_table_out(&mut self, w: &World, why: &str, tick: u64) -> Option<Task> {
        let t = self.carry_table(w, tick)?;
        self.note(
            tick,
            "table carried before a leave".to_owned(),
            why.to_owned(),
        );
        Some(t)
    }

    /// clojurecraft's `take-table`: before going out for something, a remembered table in reach
    /// with none held is dug and taken along (a table left behind costs a log).
    fn carry_table(&mut self, w: &World, tick: u64) -> Option<Task> {
        // >>> beds (79): the table placed for the bed stays until the bed is made.
        if self.bed_keeps_table(w, tick) {
            return None;
        }
        // <<< beds (79)
        if held(w)
            .get(&data::ItemKind::CraftingTable)
            .copied()
            .unwrap_or(0)
            > 0
        {
            return None;
        }
        let t = self.near_block(w, data::BlockKind::CraftingTable, tick)?;
        let body = w.body?;
        let eye = [body.pos[0], body.pos[1] + physics::EYE_HEIGHT, body.pos[2]];
        let c = [
            f64::from(t.0) + 0.5,
            f64::from(t.1) + 0.5,
            f64::from(t.2) + 0.5,
        ];
        let d = (0..3).map(|i| (eye[i] - c[i]).powi(2)).sum::<f64>().sqrt();
        if d > walk::REACH {
            return None;
        }
        self.bed_table_let_go(w, tick);
        self.note(
            tick,
            format!("dig the table {t:?}"),
            "going out for something: take the table along".to_owned(),
        );
        Some(Task::Dig(Dig::new(w, t, tick)))
    }

    /// The mine act: the nearest exposed block of the kinds the bot can stand beside, routed
    /// first (at most `CANDIDATES_PER_TICK` + 1 tried); with none, stairs down on the held heading.
    fn mine(
        &mut self,
        w: &World,
        blocks: &[data::BlockKind],
        depth: Option<i32>,
        tick: u64,
    ) -> Task {
        // >>> shot hold (G3): hurt with a shooter near, no walk out to work.
        if let Some(t) = self.shot_hold(w, tick) {
            return t;
        }
        // <<< shot hold
        // >>> seen (gen): ore no source sees is refused, said once a cell; the ore seen is
        // counted by its source, once a cell.
        let (admitted, unseen) = exposed_near_admitted(w, blocks);
        for c in unseen {
            if !self.unseen_faces.contains(&c) {
                self.unseen_faces.push(c);
                self.unseen_refused += 1;
                if self.unseen_faces.len() > UNSEEN_KEPT {
                    self.unseen_faces.remove(0);
                }
                self.note(
                    tick,
                    format!(
                        "{:?} at {c:?} refused",
                        w.block_at(world::BlockPos::new(c.0, c.1, c.2))
                    ),
                    "its open face is unseen air (no ray reaches it, not joined to the eye, \
                     not on the trail)"
                        .to_owned(),
                );
            }
        }
        for (c, by) in &admitted {
            if !self.seen_ore_cells.contains(c) {
                self.seen_ore_cells.push(*c);
                self.seen_ore.add(*by);
                if self.seen_ore_cells.len() > UNSEEN_KEPT {
                    self.seen_ore_cells.remove(0);
                }
            }
        }
        // >>> iron search (gen): an iron row looks round (ore, caves, sculk); ore within the
        // deep dark's margin of sculk seen is refused; the rest is the search's progress.
        if iron::is_iron_row(blocks) {
            self.iron_look(w, blocks, tick);
            let lit = self.iron_dark(&admitted, tick);
            self.iron_saw(&lit, tick);
        }
        // <<< iron search (gen)
        let near: Vec<Cell> = admitted.into_iter().map(|(c, _)| c).collect();
        // <<< seen (gen)
        let candidates: Vec<Cell> = near
            .into_iter()
            .filter(|c| !self.refused_now(*c, tick))
            .take(3)
            .collect();
        for c in candidates {
            let mut walk = Walk::to_dig(c, tick);
            let routed = walk.route_now(w, tick);
            // >>> walk short (G3): a route whose ground ran out out of reach is no way to dig.
            if routed && walk.enclosed_short() {
                self.note(
                    tick,
                    format!("walk to {c:?} refused: ends short"),
                    "the ground the bot can stand on runs out out of reach of it".to_owned(),
                );
            } else if routed {
                // <<< walk short
                self.walks += 1;
                self.note(
                    tick,
                    format!("walk to {:?} at {c:?}", blocks.first()),
                    "the nearest exposed block to mine, with a route".to_owned(),
                );
                return Task::ToLog(walk);
            }
            self.expanded += walk.expanded;
            self.refuse(c, tick);
        }
        // An exposed block seen with no walk to it (in a cave behind rock: 1,108 walks failed
        // NoPath in one race) is dug toward: stairs if it is below the feet, else a level
        // tunnel, six steps, then the planner looks again from nearer
        // (docs/problems/iron-kit.md wall 11).
        let aim = exposed_near(w, blocks)
            .into_iter()
            .find(|c| !self.refused_now(*c, tick));
        if let (Some(aim), Some(body)) = (aim, w.body) {
            let (fx, fy, fz) = path::feet_cell(body.pos);
            // Three cuts toward it without coming nearer: refuse it (a bot cut toward one coal
            // seam every 51 ticks for the last stretch of its run: wall 12).
            let d =
                f64::from((aim.0 - fx).pow(2) + (aim.1 - fy).pow(2) + (aim.2 - fz).pow(2)).sqrt();
            let (best, stalls) = match self.toward {
                Some((c, b, n)) if c == aim => {
                    if d < b - 0.5 {
                        (d, 0)
                    } else {
                        (b, n + 1)
                    }
                }
                Some(_) | None => (d, 0),
            };
            if stalls >= 3 {
                self.toward = None;
                self.refuse(aim, tick);
                self.refused_areas.push((aim, tick + FAILURE_MEMORY_TICKS));
                return self.mine(w, blocks, depth, tick);
            }
            self.toward = Some((aim, best, stalls));
            let (dx, dz) = (aim.0 - fx, aim.2 - fz);
            let dir = if dx.abs() >= dz.abs() {
                (dx.signum(), 0)
            } else {
                (0, dz.signum())
            };
            if dir != (0, 0) {
                let below = aim.1 < fy;
                self.note(
                    tick,
                    format!("dig toward {:?} at {aim:?}", blocks.first()),
                    "seen exposed, with no walk to it".to_owned(),
                );
                return Task::Stairs(Box::new(if below {
                    Stairs::new(dir, tick)
                } else {
                    Stairs::level(dir, tick)
                }));
            }
        }
        // The nearest cardinal to the heading: only exact quarters counted before, so the lava
        // hunt's bearing (172 degrees, say) cut stairs south whatever it aimed at
        // (docs/problems/portal.md wall 8).
        let dir = match ((self.heading / 90.0).round() as i32).rem_euclid(4) {
            1 => (-1, 0),
            2 => (0, -1),
            3 => (1, 0),
            _ => (0, 1),
        };
        // At the row's depth, the lowest feet height its stairs go to (clojurecraft's
        // `:goal/depth`), tunnel along instead (issue 13b; docs/problems/iron-kit.md wall 1).
        let deep = depth.is_some_and(|d| w.body.is_some_and(|b| b.pos[1] <= f64::from(d)));
        // >>> iron search (gen): an iron row searches before the old tunnel, which walked its own
        // tunnel again, and before the stairs down: ore and caves in sight on the way down, a
        // strip at its depth (docs/problems/iron-search.md).
        if iron::is_iron_row(blocks)
            && let Some(t) = self.iron_search(w, blocks, dir, depth, deep, tick)
        {
            return t;
        }
        // <<< iron search (gen)
        if deep {
            // >>> fresh tunnel (G3): the other rows' tunnels go into fresh rock, not their own.
            let dir = if blocks.is_empty() || iron::is_iron_row(blocks) {
                dir
            } else {
                self.fresh_tunnel(w, blocks, dir, tick)
            };
            // <<< fresh tunnel
            self.note(
                tick,
                "tunnel".to_owned(),
                format!("no exposed {:?} in sight, at its depth", blocks.first()),
            );
            return Task::Stairs(Box::new(Stairs::level(dir, tick)));
        }
        // fx-ready (#167, ready-wood.md wall 6): the last stairs down boxed here over a drop (no
        // floor under any heading down, a cave deeper than a safe fall): no stairs down leave the
        // pocket, so stairs up along the heading, once a cell; the stairs down from their top
        // begin over other ground.
        if let (Some(at), Some(body)) = (self.drop_boxed.take(), w.body) {
            let feet = path::feet_cell(body.pos);
            let near = |c: &Cell| {
                c.1 == feet.1
                    && (c.0 - feet.0).abs() <= OWN_LEDGE_REACH
                    && (c.2 - feet.2).abs() <= OWN_LEDGE_REACH
            };
            if near(&at) && !self.drop_climbed.iter().any(near) {
                self.drop_climbed.push(feet);
                if self.drop_climbed.len() > UNSEEN_KEPT {
                    self.drop_climbed.remove(0);
                }
                self.drop_away = Some((feet, dir, DROP_BACK_HOPS));
                self.note(
                    tick,
                    format!("stairs down boxed over a drop: stairs up from {feet:?}"),
                    format!(
                        "the last stairs down were boxed at {at:?}, no floor under any heading down: up along {dir:?}, then down from there"
                    ),
                );
                return Task::Stairs(Box::new(Stairs::up(dir, tick)));
            }
        }
        self.note(
            tick,
            "stairs down".to_owned(),
            format!("no exposed {:?} in sight with a route", blocks.first()),
        );
        Task::Stairs(Box::new(Stairs::new(dir, tick)))
    }

    /// A smelt cut with its batch loaded leaves it to be collected (issue 13b).
    fn keep_batch(&mut self) {
        // fx-gear: a fan's loaded parts each, the first now, the rest after it (`fan`).
        if let Task::Smelt(sm) = &self.task {
            let mut left = sm.left_batches();
            if !left.is_empty() {
                self.batch = Some(left.remove(0));
                self.fan.left = left;
            }
        }
    }

    fn after_smelt(
        &mut self,
        w: &World,
        c: Controls,
        status: smelt::SmeltStatus,
        tick: u64,
    ) -> Controls {
        // fx-gear: a fan's end, what came of each furnace (`fan`).
        if !matches!(status, smelt::SmeltStatus::Running)
            && let Task::Smelt(sm) = &self.task
            && !sm.fan.is_empty()
        {
            let got = craft::count(w, sm.result) - sm.fan_before;
            let what = format!(
                "fan: {got} {:?} taken from {} furnaces",
                sm.result,
                sm.fan.len()
            );
            let why = format!(
                "{status:?} after {} ticks; parts {:?}",
                tick.saturating_sub(sm.started),
                sm.fan
                    .iter()
                    .map(|p| (p.count, p.loaded_at.is_some()))
                    .collect::<Vec<_>>()
            );
            self.note(tick, what, why);
        }
        match status {
            smelt::SmeltStatus::Running => return c,
            smelt::SmeltStatus::Done => {
                self.smelts += 1;
                self.failed_in_row = 0;
                self.batch = self.fan.left.pop(); // fx-gear: a cut fan's next furnace
                let done = std::mem::replace(&mut self.task, Task::Idle);
                self.note(
                    tick,
                    "smelted".to_owned(),
                    "the batch's results are held".to_owned(),
                );
                // gen-g4 (docs/problems/fortress-search.md wall 10): raw meat held is cooked at
                // the furnace just used, before it is eaten raw. Race 46226837408 lane 1 b11
                // smelted iron four times at (-110, 13, 123) holding 2 raw mutton and ate both
                // raw (2 food points each, cooked 6), then went into the Nether with none.
                // With the portal gate on (config/route.toml portal_gate) and its food not yet
                // held, a cook's own end goes on to the next raw meat too (a second kind, or
                // what the fuel then held did not reach): a done cook leaves less raw meat held
                // each time, so the chain ends.
                let gate_chain = self.portal_gate && !self.gate.ended;
                if let Task::Smelt(sm) = done
                    && (shield::cook_after(sm.result, &held(w)).is_some()
                        || (gate_chain && shield::cook_choice(&held(w)).is_some()))
                {
                    self.travel.side_cooks += 1;
                    // Begun at the next choice, once the batch's window is shut: begun in the
                    // same tick, 6 of 15 failed "Occupied" on the window still open (race
                    // 47181872643).
                    self.travel.cook_due = true;
                    self.note(
                        tick,
                        "cook on the way".to_owned(),
                        format!(
                            "raw meat held at the furnace {:?} after {:?}; cook {} in the run",
                            sm.furnace, sm.result, self.travel.side_cooks
                        ),
                    );
                }
            }
            smelt::SmeltStatus::Failed(f) => {
                self.smelt_want(w, f, tick); // keep (issue 77): the want line
                *self.failures.entry(format!("{f:?}")).or_default() += 1;
                self.retry_at = tick + RETRY_TICKS;
                self.failed_in_row += 1;
                self.batch = self.fan.left.pop(); // fx-gear: a cut fan's next furnace
                if let Task::Smelt(sm) = std::mem::replace(&mut self.task, Task::Idle) {
                    self.furnace_failed(f, sm.furnace, tick);
                }
                self.note(
                    tick,
                    format!("smelt failed: {f:?}"),
                    "choose again".to_owned(),
                );
                self.check_stuck(tick);
            }
        }
        Controls::default()
    }

    /// A smelt failed at `furnace`: one that would not open is refused, and so (gen-g4,
    /// docs/problems/fortress-search.md wall 13) is one whose batch missed its cook time, a
    /// furnace someone else works (its results taken, its input swapped). The next smelt uses
    /// another or places its own. 36 races: furnaces worked by 6 or more bots failed `Slow` 811
    /// of 1,311 smelts, a bot's own 5 of 202; race 47219188134 ended 9 of 14 bots no-progress at
    /// one furnace.
    pub fn furnace_failed(&mut self, f: smelt::SmeltFailure, furnace: Cell, tick: u64) {
        match f {
            smelt::SmeltFailure::Unopened => self.refuse(furnace, tick),
            smelt::SmeltFailure::Slow => {
                self.refuse(furnace, tick);
                self.travel.slow_furnaces += 1;
                self.note(
                    tick,
                    "furnace refused: slow".to_owned(),
                    format!(
                        "the batch at {furnace:?} missed its cook time; another furnace or our own ({} in the run)",
                        self.travel.slow_furnaces
                    ),
                );
            }
            smelt::SmeltFailure::Missing
            | smelt::SmeltFailure::Occupied
            | smelt::SmeltFailure::StaleWindow
            | smelt::SmeltFailure::TooManyClicks => {}
        }
    }

    /// Stairs down, or a level tunnel, toward the bank over a source seen with no walk to it
    /// (clojurecraft's `to-bank`): the water-bucket race 44263024772 left 28 of 112 bots 6 to 12
    /// blocks over a pool they could see, a lake roofed with stone at sea level with no way down
    /// (docs/problems/portal.md wall 40). Three stairs without coming nearer refuse the bank.
    pub fn stairs_to_bank(&mut self, w: &World, source: Cell, tick: u64) -> Option<Task> {
        let mut bank = (source.0, source.1 + 1, source.2);
        // fx-gear (docs/problems/ready-leg.md wall 1): one pool's sources are one bank. The stall
        // count is kept by the cell aimed at, and the nearest source swapped between two cells
        // of one lake as the bot cut back and forth under it, so the count began again at every
        // task: scoreboard race 47778094173's rs-l07-b08 cut 487 stair tasks at (-106, 63, 382)
        // and (-103, 63, 382) by turns, 34 blocks under them, for 24,240 ticks. A bank within
        // `BANK_SAME` of the one held is that one; when it is given up, so is the pool round it.
        if let Some((held, _, _)) = self.toward
            && self.bank_aim == Some(held)
            && held != bank
            && held.1 == bank.1
            && (held.0 - bank.0).abs().max((held.2 - bank.2).abs()) <= BANK_SAME
        {
            bank = held;
        }
        let was_held = self.toward.is_some_and(|(c, _, _)| c == bank);
        // Water above the feet takes stairs up (blaze.md wall 5: 11 of 13 geared bots held a
        // bucket under a pool 20 blocks up and walked at it for three hours, refused here).
        self.bank_aim = Some(bank);
        let task = self.dig_toward(
            w,
            bank,
            true,
            ("the bank", "water seen with no walk to a bank"),
            tick,
        );
        if task.is_none() && was_held && self.toward.is_none() {
            let for_good = self.stalled_area(bank, tick);
            self.note(
                tick,
                format!("bank given up: {bank:?}"),
                format!(
                    "three cuts came no nearer; every bank within {AREA_RADIUS} refused{}",
                    if for_good { " for good" } else { " a while" }
                ),
            );
        }
        task
    }

    /// Stairs up toward a log seen well over the feet with no walk to it, from under a rock
    /// roof: a bot in a cave with the trees 40 blocks up explored level for three hours
    /// (blaze.md wall 6). Under the open sky (a tall tree up a hill) the old way stands.
    fn stairs_to_log(&mut self, w: &World, log: Cell, tick: u64) -> Option<Task> {
        if !roofed_below(w, log.1) {
            return None;
        }
        self.dig_toward(
            w,
            log,
            true,
            ("the log", "a log over the feet with no walk to it"),
            tick,
        )
    }

    /// Stairs down toward `target` when it is below the feet, else a level tunnel (only when
    /// `above_ok`, for a target over the feet); three digs without coming nearer refuse it. The
    /// note says `what` and `why`: "stairs down toward the bank at …".
    fn dig_toward(
        &mut self,
        w: &World,
        bank: Cell,
        above_ok: bool,
        (what, why): (&str, &str),
        tick: u64,
    ) -> Option<Task> {
        let body = w.body?;
        let (fx, fy, fz) = path::feet_cell(body.pos);
        if (bank.1 > fy && !above_ok) || self.refused_now(bank, tick) {
            return None;
        }
        // In the Nether a far target gets the travel tunnel: a searched way through rock, over
        // the lava sea's level, that comes to the target's own height at its end, where the cut
        // below goes six down for a target one lower and six up for one two higher (lane 14 of
        // race 45164371770 sawed between y 22 and y 28 under the lava sea:
        // docs/problems/nether-tunnel.md).
        let flat = (bank.0 - fx).abs() + (bank.2 - fz).abs();
        if above_ok && world::stage::in_nether(w) && flat > TUNNEL_FROM {
            return self.tunnel_toward(w, bank, (what, why), tick);
        }
        let d =
            f64::from((bank.0 - fx).pow(2) + (bank.1 - fy).pow(2) + (bank.2 - fz).pow(2)).sqrt();
        let (best, stalls) = match self.toward {
            Some((c, b, n)) if c == bank => {
                if d < b - 0.5 {
                    (d, 0)
                } else {
                    (b, n + 1)
                }
            }
            Some(_) | None => (d, 0),
        };
        if stalls >= 3 {
            self.toward = None;
            self.refuse(bank, tick);
            return None;
        }
        self.toward = Some((bank, best, stalls));
        let (dx, dz) = (bank.0 - fx, bank.2 - fz);
        let down = bank.1 < fy;
        // More than a block over the feet: stairs up (issue 16b, blaze wall 1).
        let up = above_ok && bank.1 > fy + 1;
        let dir = match (dx.abs() >= dz.abs(), dx, dz) {
            // Right over or under it: stairs need a heading; any one comes round to it.
            (_, 0, 0) if down || up => (1, 0),
            (_, 0, 0) => return None,
            (true, _, _) => (dx.signum(), 0),
            (false, _, _) => (0, dz.signum()),
        };
        self.note(
            tick,
            format!(
                "{} toward {what} at {bank:?}",
                if down {
                    "stairs down"
                } else if up {
                    "stairs up"
                } else {
                    "tunnel"
                }
            ),
            why.to_owned(),
        );
        let mut st = if down {
            Stairs::new(dir, tick)
        } else if up {
            Stairs::up(dir, tick)
        } else {
            Stairs::level(dir, tick)
        };
        // Issue 259 (race 48474552074, 8 of 8 at the cap): stairs toward a log cut into the
        // aquifer's water beside the shaft, flooded it, and the next log's stairs began in the
        // same cell. After a water cut within `WATER_CUT_NEAR` of the feet, a staircase keeps
        // dry: a cut cell beside water turns the heading (`Stairs::dry`).
        if self.water_cuts.iter().any(|c| near_cut(*c, (fx, fz))) {
            // The water box (arms A and C, runs 51057100390 rs-l03-b00 and 51029833364
            // rs-l00-b00): under a lake every stair up has water beside its cut, the dig down's
            // shaft was climbed out of into the same box, and the bots idled to the no-progress
            // stop. After a boxed dig down the next stairs are level tunnels, a cell lower, where
            // rock is over the cut.
            if self.boxed_tunnels_left > 0 && !down {
                self.boxed_tunnels_left -= 1;
                st = Stairs::level(dir, tick);
                self.note(
                    tick,
                    "boxed under water: a level tunnel first".to_owned(),
                    format!(
                        "the stairs toward {bank:?} were boxed and the shaft dug from {:?}: a dry tunnel on the heading {dir:?}, {} more owed",
                        (fx, fy, fz),
                        self.boxed_tunnels_left
                    ),
                );
            }
            st.dry = true;
            self.note(
                tick,
                format!("stairs kept dry toward {bank:?}"),
                format!(
                    "stairs toward a target within {WATER_CUT_NEAR} of the feet were cut into water; {} cuts so far",
                    self.water_cuts.len()
                ),
            );
        }
        Some(Task::Stairs(Box::new(st)))
    }

    /// The nearest remembered surface source a walk reaches (issue 14b); none: explore for one.
    fn scoop(&mut self, w: &World, goal: String, tick: u64) -> Task {
        let candidates: Vec<Cell> = scoop::sources(w)
            .into_iter()
            .filter(|c| !self.refused_now(*c, tick))
            .take(CANDIDATES_PER_TICK)
            .collect();
        // Sources within reach of a search but no scoop routed to any: said, with the first, so
        // a race tells "beside water and no way to scoop it" from "no water" (wall 39: 20 of 56
        // kit bots walked from pool cell to pool cell a block apart and never scooped).
        let near = candidates.first().copied();
        let tried = candidates.len();
        for c in candidates {
            let mut s = scoop::Scoop::new(c, tick);
            if s.route_now(w, tick) {
                self.note(
                    tick,
                    format!("scoop water at {c:?}"),
                    format!(
                        "a surface source within {} blocks, for {goal}",
                        scoop::SEARCH_RADIUS
                    ),
                );
                return Task::Scoop(Box::new(s));
            }
            self.refuse(c, tick);
        }
        if let Some(c) = near {
            self.note(
                tick,
                format!("no scoop routes: {tried} sources within 24, first {c:?}"),
                "the stands round them unreachable or blind".to_owned(),
            );
            if let Some(t) = self.stairs_to_bank(w, c, tick) {
                return t;
            }
        }
        // A remembered pool further off is walked toward first (clojurecraft's `pool-radius`):
        // bots on a plateau explored it whole and never went down to the water they had seen
        // (docs/problems/portal.md wall 11).
        let pools: Vec<Cell> = scoop::far_sources(w)
            .into_iter()
            .filter(|c| !self.refused_now(*c, tick))
            .take(CANDIDATES_PER_TICK)
            .collect();
        for c in pools {
            // From under rock, a pool well over the feet is cut to by stairs up to its bank
            // before any walk: four of seven geared cave bots (race 45046883124) walked at the
            // same three pools 20 to 57 blocks up 96 to 174 times each, every walk failing
            // NoPath, and never dug (blaze.md wall 9). Three stalls refuse the bank as before.
            if roofed_below(w, c.1 + 1)
                && let Some(t) = self.stairs_to_bank(w, c, tick)
            {
                return t;
            }
            let mut walk = Walk::new(
                c,
                Goal::Near {
                    pos: c,
                    range: scoop::SEARCH_RADIUS / 2.0,
                },
                Arrive::Goal,
                tick,
            );
            self.refuse(c, tick);
            if walk.route_now(w, tick) {
                self.walks += 1;
                self.note(
                    tick,
                    format!("walk toward water at {c:?}"),
                    format!(
                        "a pool within {}, none within {}",
                        scoop::POOL_RADIUS,
                        scoop::SEARCH_RADIUS
                    ),
                );
                return Task::Explore(walk);
            }
        }
        // >>> scoop climb (fix-scoop, docs/problems/no-water-to-scoop.md): under rock with no
        // surface source on record, stairs up to the open sky. The scoop takes surface water
        // only, and a walk at the feet's depth never brings any in view: a bot resumed in its own
        // tunnel at y 13 found no explore walk and relocated in the rock 48 times (race
        // 46891835281). Each round climbs or refuses a heading (`dig_toward`'s stalls; eight
        // headings end it), so the loop below is reached only with every way up refused.
        if !world::stage::open_sky(w)
            && !world::stage::in_nether(w)
            && self.hut_blocks == 0
            && let Some(mut t) = self.stairs_to_surface_for(w, SCOOP_CLIMB_WHY, tick)
        {
            // Dry: a stair beside cave water turns its heading (the aquifer the scoop refuses).
            if let Task::Stairs(s) = &mut t {
                s.dry = true;
            }
            return t;
        }
        // <<< scoop climb
        if let Some(t) = self.explore_walk(w, tick, "no surface water in view with a way") {
            return t;
        }
        // No source and no walk out: a failed choice, counted, so a dead end relocates (one bot
        // idled 13,000 ticks without a note: docs/problems/portal.md wall 2).
        self.failed_in_row += 1;
        self.retry_at = tick + RETRY_TICKS;
        self.note(
            tick,
            "no water to scoop".to_owned(),
            "no surface source with a way and no explore walk".to_owned(),
        );
        self.check_stuck(tick);
        Task::Idle
    }

    /// A scoop of lava for the site in hand from the nearest source within `LAVA_RADIUS` a route
    /// reaches (wall 44), never a cell of the frame or beside one: lava poured into a hole is the
    /// cast's own.
    fn lava_fetch(&mut self, w: &World, site: cast::Site, tick: u64) -> Option<Task> {
        let frame: Vec<Cell> = build::FRAME_CELLS
            .iter()
            .map(|c| site.frame.at((c.0, c.1, 0)))
            .collect();
        let ours = |c: Cell| {
            frame
                .iter()
                .any(|f| (f.0 - c.0).abs() + (f.1 - c.1).abs() + (f.2 - c.2).abs() <= 1)
        };
        let candidates: Vec<Cell> = cast::lava_within(w, cast::LAVA_RADIUS)
            .into_iter()
            .filter(|c| !ours(*c) && !self.refused_now(*c, tick))
            .take(LAVA_FETCH_TRIES)
            .collect();
        // A source the eye is already within a bucket's reach of is no walk's target: the walk
        // ends at once and the fetch, due again, finds it refused and gives the site up in the
        // same tick (cast.md wall 2: "walk toward lava to fetch" then "no lava to fetch" at
        // tick 29,920, 286 sources seen).
        let eye = w
            .body
            .map(|b| [b.pos[0], b.pos[1] + physics::EYE_HEIGHT, b.pos[2]]);
        let near = |c: &Cell| {
            eye.is_some_and(|e| {
                let p = [
                    f64::from(c.0) + 0.5,
                    f64::from(c.1) + 0.5,
                    f64::from(c.2) + 0.5,
                ];
                (0..3).map(|i| (e[i] - p[i]).powi(2)).sum::<f64>().sqrt() <= FETCH_NEAR
            })
        };
        // Taken before the scoops refuse what they try: a source no scoop routes to now may be
        // walked toward, where more of its pool shows.
        let (close, far): (Vec<Cell>, Vec<Cell>) = cast::lava_within(w, cast::FAR_RADIUS)
            .into_iter()
            .filter(|c| !ours(*c) && !self.refused_now(*c, tick))
            .partition(near);
        let skipped = close.len();
        let far: Vec<Cell> = far.into_iter().take(LAVA_FETCH_TRIES).collect();
        for c in candidates {
            let mut s = scoop::Scoop::of(c, memory::Fluid::Lava, tick);
            if s.route_now(w, tick) {
                self.note(
                    tick,
                    format!("fetch lava at {c:?}"),
                    format!("for the site at {:?}", site.frame.origin),
                );
                return Some(Task::Scoop(Box::new(s)));
            }
            self.refuse(c, tick);
        }
        // No scoop routes: walk toward the nearest source a walk gets nearer to, the site kept and
        // the fetch due again on arrival (wall 47: casts 71 to 86 ops in gave their site up with
        // "no lava to fetch", 47 a pair).
        if self.fetch_walks >= LAVA_FETCH_WALKS {
            return None;
        }
        for c in far {
            let mut walk = Walk::new(
                c,
                Goal::Near {
                    pos: c,
                    range: scoop::REACH,
                },
                Arrive::Goal,
                tick,
            );
            self.refuse(c, tick);
            if walk.route_now(w, tick) {
                self.fetch_walks += 1;
                self.fetch_lava = true;
                self.walks += 1;
                self.note(
                    tick,
                    format!("walk toward lava to fetch at {c:?}"),
                    format!(
                        "no scoop routes; walk {} of {LAVA_FETCH_WALKS}; {skipped} sources within reach skipped",
                        self.fetch_walks
                    ),
                );
                return Some(Task::Explore(walk));
            }
        }
        None
    }

    /// A block of `kind` (a crafting table, a furnace) remembered within `TABLE_AT_HAND` of the
    /// eye: one to work at with no walk to speak of.
    fn at_hand(&self, w: &World, kind: data::BlockKind, tick: u64) -> Option<Cell> {
        let t = self.near_block(w, kind, tick)?;
        let b = w.body?;
        let eye = [b.pos[0], b.pos[1] + physics::EYE_HEIGHT, b.pos[2]];
        let c = [
            f64::from(t.0) + 0.5,
            f64::from(t.1) + 0.5,
            f64::from(t.2) + 0.5,
        ];
        let d = (0..3).map(|i| (eye[i] - c[i]).powi(2)).sum::<f64>().sqrt();
        (d <= TABLE_AT_HAND).then_some(t)
    }

    /// Whether the race makes spare pickaxes now (overworld-leg wall 2): from `ready` on, in the
    /// overworld, before a portal is lit, with fewer than `spare_pickaxes` stone pickaxes with
    /// uses to spare and the makings of one in the pack. Once begun it holds until the row's
    /// pickaxes are held. Nine bots of races 45194253932 and 45204423376 spent 1,940 to 58,960
    /// ticks with no pickaxe, 21 to 25 sticks and a table in the pack.
    /// 72b: whether the `ladders` row is worked now (`ladders::due`): the iron-kit or race
    /// aim in the overworld, a stone or iron pickaxe held (the funnel's first stages first), a
    /// table at hand. Said once each time it starts.
    fn ladders_wanted(&mut self, w: &World, tick: u64) -> bool {
        let overworld = w
            .dimension
            .as_ref()
            .is_some_and(|d| d.name == "minecraft:overworld");
        let picked = craft::count(w, data::ItemKind::StonePickaxe)
            + craft::count(w, data::ItemKind::IronPickaxe)
            > 0;
        if !matches!(self.aim, Aim::IronKit | Aim::Race)
            || self.kit_row
            || self.portal.is_some()
            || !overworld
            || !picked
            || tick < self.ladders_retry_at
        {
            self.laddering = false;
            return false;
        }
        if self.laddering {
            return true;
        }
        let table_near = self
            .at_hand(w, data::BlockKind::CraftingTable, tick)
            .is_some();
        if !ladders::due(w, table_near) {
            return false;
        }
        self.laddering = true;
        self.note(
            tick,
            "ladders: made ahead".to_owned(),
            format!(
                "{} held, under {}; {} sticks makeable from the pack",
                craft::count(w, data::ItemKind::Ladder),
                path::LADDER_MIN,
                ladders::sticks_makeable(w)
            ),
        );
        true
    }

    /// #171 (docs/problems/defend-switch.md wall 2): a race bot with a pickaxe and no sword
    /// crafts a stone sword before the iron leg, when the pack and a table at hand make one.
    /// Race 48044024988 lane 4 and its fix arm 48125760539: the race's rows make no sword
    /// before the gear's iron one (only the end kit's cobweb row made a stone one, by chance),
    /// and every swordless bot of the two (7) died, 6 to zombies, against 1 zombie death among
    /// the 15 that made a sword. A stone sword deals 5 to a stone pickaxe's 3.
    fn sword_wanted(&mut self, w: &World, tick: u64) -> bool {
        let overworld = w
            .dimension
            .as_ref()
            .is_some_and(|d| d.name == "minecraft:overworld");
        if self.swording && holds_sword(w) {
            self.swording = false;
            self.note(
                tick,
                "stone sword held".to_owned(),
                "made ahead of the iron leg (#171)".to_owned(),
            );
            return false;
        }
        if self.aim != Aim::Race
            || self.kit_row
            || self.portal.is_some()
            || !overworld
            || geared(w)
            || holds_sword(w)
            || !holds_pickaxe(w)
            || tick < self.sword_retry_at
        {
            self.swording = false;
            return false;
        }
        if self.swording {
            return true;
        }
        let table_near = self
            .at_hand(w, data::BlockKind::CraftingTable, tick)
            .is_some();
        if !sword_makeable(w, table_near) {
            return false;
        }
        self.swording = true;
        self.note(
            tick,
            "stone sword: made ahead".to_owned(),
            format!(
                "no sword held; {} sticks makeable from the pack, {} stone, the table {}",
                wood_sticks(w),
                stone_held(w),
                if table_near { "at hand" } else { "held" }
            ),
        );
        true
    }

    /// The portal step's gate (plan::portal_gate, config/portal_gate.toml) where the cast's kit
    /// comes whole, before the descent: while the pure step says Make(Food) the bot looks for
    /// animals (the hunt row takes those in reach) and cooks the raw meat held; the row's begin
    /// and its end (met, the clock out, or nothing left to do) are noted once each. `None`: the
    /// gate does not hold the bot.
    fn food_gate(
        &mut self,
        w: &World,
        rules: &make::SurvivalRules,
        tick: u64,
        food: i32,
        raw: i32,
    ) -> Option<Flow> {
        if !self.portal_gate || self.gate.ended {
            return None;
        }
        let gate = portal_gate::GateRules::compiled();
        let want = i32::try_from(gate.want(portal_gate::RowId::Food)).unwrap_or(i32::MAX);
        let cooked: i32 = shield::COOKED.iter().map(|k| craft::count(w, *k)).sum();
        // A night waited is off the row's clock: by day the wait's ticks are taken off for good.
        let dusk = self.dusk_near(w, tick);
        if !dusk && self.gate.paused_at.is_some() {
            self.gate.resume(tick);
            self.note(
                tick,
                "portal gate: food by day again".to_owned(),
                format!("{cooked} cooked and {raw} raw of {want} pieces after the night"),
            );
        }
        let v = portal_gate::GateView {
            on: self.portal_gate,
            overworld: w
                .dimension
                .as_ref()
                .is_some_and(|d| d.name == "minecraft:overworld"),
            at_portal: true,
            food: portal_gate::RowState {
                held: u32::try_from(cooked).unwrap_or(0),
                since: self.gate.food_since_at(tick),
            },
            // The armour row runs on its own step from the lean gate on (`Plan::gate_armour`,
            // where the kit's iron is mined); here, at the food row's place, it reads as met.
            armour: portal_gate::RowState {
                held: u32::MAX,
                since: self.gate.armour_since,
            },
        };
        let spent = v.food.since.map_or(0, |since| tick.saturating_sub(since));
        match portal_gate::step(&v, tick, &gate) {
            portal_gate::GateStep::Make(portal_gate::RowId::Food) => {
                if self.gate.food_since.is_none() {
                    self.gate.food_since = Some(tick);
                    let near =
                        hunt::prey(w, rules, self.hunt_radius(w, rules), &self.refused_prey).len();
                    self.note(
                        tick,
                        "portal gate: food begun".to_owned(),
                        format!(
                            "the cast's kit is whole at {:?} with {cooked} cooked and {raw} raw of {want} pieces, under the open sky {}, {near} animals in reach: food before the descent",
                            w.body.map(|b| path::feet_cell(b.pos)),
                            world::stage::open_sky(w)
                        ),
                    );
                }
                // No walk out for food at or under the danger line (config/goals.toml
                // danger_health, the line no fight is taken under): probe 50890782682's
                // rs-l00-b00 began the row at health 6 and was shot 1,480 ticks into its walk.
                let hurt = w.player.health.is_some_and(|h| h <= rules.danger_health);
                if cooked + raw < want && !dusk && !hurt {
                    // Toward what is seen first, at any distance (the opening stocking's look,
                    // `food::gate_food_cover`): probe 50890782682's six bots walked blind legs
                    // and hunted nothing. The gap sizes a crops cover only.
                    let gap = f64::from(want - cooked - raw);
                    if let Some(t) = self.gate_food_cover(w, rules, gap, tick) {
                        return Some(Flow::Task(Box::new(t)));
                    }
                    let why = format!(
                        "portal gate: food {} of {want}: look for animals",
                        cooked + raw
                    );
                    if let Some(t) = self.animal_look(w, tick, &why, food) {
                        return Some(Flow::Task(Box::new(t)));
                    }
                }
                if raw > 0 {
                    return Some(Flow::Cook);
                }
                // Dusk with nothing to cook: one night is waited out with the clock stopped (as
                // the second stocking's `stock_waits_night`), and the look goes on by day.
                // Probe 50890782682: five bots' rows ended at one dusk, one after 1,136 ticks.
                // A night is waited out only under the open sky: race 50928099230's rs-l00-b00 began
                // its row under rock at y 34, waited the night there and ended on the clock with
                // the 14 pieces it began the wait with, 23,300 ticks after the row began.
                // Cover at the surface counts as the sky (config/portal_gate.toml night_min_y):
                // pair race 50958237018's rs-l02-b00 stood at y 58 under cover at dusk and its row
                // ended at 0 ticks with 5 of 32 pieces.
                let feet_y = w.body.map_or(i32::MIN, |b| path::feet_cell(b.pos).1);
                let sky = portal_gate::waits_night(
                    &gate,
                    portal_gate::RowId::Food,
                    world::stage::open_sky(w),
                    feet_y,
                );
                if !hurt
                    && dusk
                    && (self.gate.paused_at.is_some() || (!self.gate.night_waited && sky))
                {
                    if self.gate.paused_at.is_none() {
                        self.gate.pause(tick);
                        self.note(
                            tick,
                            "portal gate: food waits the night".to_owned(),
                            format!(
                                "{cooked} of {want} cooked pieces after {spent} ticks at day time {:?}, feet at y {feet_y}, under the open sky {}; the look again by day, the clock stopped",
                                w.day_time(),
                                world::stage::open_sky(w)
                            ),
                        );
                    }
                    self.retry_at = tick + RETRY_TICKS;
                    return Some(Flow::Task(Box::new(Task::Idle)));
                }
                self.gate.ended = true;
                self.note(
                    tick,
                    "portal gate: food over".to_owned(),
                    format!(
                        "{cooked} of {want} cooked pieces after {spent} ticks; {}: down without the rest",
                        if hurt {
                            "health at or under the danger line, no walk out"
                        } else if dusk && portal_gate::night_wait_off(&gate, portal_gate::RowId::Food) {
                            "dusk, and the row waits no night"
                        } else if dusk && !self.gate.night_waited {
                            "dusk under rock, no night waited there"
                        } else if dusk {
                            "a second dusk"
                        } else {
                            "no walk to look for animals from here"
                        }
                    ),
                );
                None
            }
            // The armour row is in the table and not read: nothing here makes it yet.
            portal_gate::GateStep::Make(portal_gate::RowId::Armour) => None,
            portal_gate::GateStep::Over(row) => {
                // The clock out with raw meat held: it is cooked before the row lets go, for
                // the row's cook allowance (probe 50898735777's rs-l00-b05 left with 24 cooked
                // and 8 raw).
                if gate.cooks_past_clock(row, u32::try_from(raw).unwrap_or(0), spent) {
                    if !self.gate.cook_noted {
                        self.gate.cook_noted = true;
                        self.note(
                            tick,
                            format!("portal gate: {} cooks past the clock", row.name()),
                            format!(
                                "{cooked} of {want} cooked pieces and {raw} raw after {spent} ticks: the raw meat cooked before the descent"
                            ),
                        );
                    }
                    return Some(Flow::Cook);
                }
                self.gate.ended = true;
                self.note(
                    tick,
                    format!("portal gate: {} over", row.name()),
                    format!(
                        "{cooked} of {want} cooked pieces and {raw} raw after {spent} ticks; the clock ran out: down without the rest"
                    ),
                );
                None
            }
            portal_gate::GateStep::Off => {
                self.gate.ended = true;
                if self.gate.food_since.is_some() {
                    self.note(
                        tick,
                        "portal gate: food met".to_owned(),
                        format!("{cooked} cooked pieces held (of {want}) after {spent} ticks"),
                    );
                } else if v.overworld {
                    self.note(
                        tick,
                        "portal gate: food held".to_owned(),
                        format!("{cooked} cooked pieces (of {want}) as the kit came whole"),
                    );
                }
                None
            }
        }
    }

    /// The goal row the armour is made by: the gate's own (four pieces) when the gate is on and
    /// its table reads the armour row, else armour-after-kit's.
    fn armour_row_id(&self) -> &'static str {
        if self.portal_gate
            && portal_gate::GateRules::compiled().want(portal_gate::RowId::Armour) > 0
        {
            portal_gate::ARMOUR_ROW
        } else {
            armour::ROW
        }
    }

    /// The portal gate's armour row (config/portal_gate.toml `armour`, plan::portal_gate): from
    /// the lean gate on (the iron pickaxe made, the bot where the kit's iron is and its furnace
    /// burning) the `gate-armour` goal row runs until four iron pieces are worn or held, the
    /// row's clock runs out, or the portal step begins. `None` with the gate off or the row not
    /// read (armour-after-kit's switch then decides); else whether the row runs. Each begin and
    /// each end is noted once, with the ticks it took.
    fn gate_armour(&mut self, w: &World, tick: u64) -> Option<bool> {
        let rules = portal_gate::GateRules::compiled();
        let want = rules.want(portal_gate::RowId::Armour);
        if !self.portal_gate || want == 0 {
            return None;
        }
        if self.gate.armour_ended {
            return Some(false);
        }
        let overworld = w
            .dimension
            .as_ref()
            .is_some_and(|d| d.name == "minecraft:overworld");
        let at_portal = self.portal.is_some() || self.kit_row || self.shield_only;
        let on = self.aim == Aim::Race && w.lean_route() && overworld && geared(w) && !at_portal;
        let held = portal_gate::armour_held(w);
        let since = self.gate.armour_since;
        let spent = since.map_or(0, |s| tick.saturating_sub(s));
        let state = portal_gate::RowState { held, since };
        match portal_gate::row_step(on, portal_gate::RowId::Armour, state, tick, &rules) {
            portal_gate::GateStep::Make(_) => {
                if since.is_none() {
                    self.gate.armour_since = Some(tick);
                    self.note(
                        tick,
                        "portal gate: armour begun".to_owned(),
                        format!(
                            "the iron pickaxe is made at {:?}, {held} of {want} iron pieces worn or held, {} raw iron and {} ingots held: the armour where the kit's iron is",
                            w.body.map(|b| path::feet_cell(b.pos)),
                            craft::count(w, data::ItemKind::RawIron),
                            craft::count(w, data::ItemKind::IronIngot)
                        ),
                    );
                }
                Some(true)
            }
            portal_gate::GateStep::Over(_) => {
                self.gate.armour_ended = true;
                self.note(
                    tick,
                    "portal gate: armour over".to_owned(),
                    format!(
                        "{held} of {want} iron pieces after {spent} ticks; the clock ran out: on without the rest"
                    ),
                );
                Some(false)
            }
            portal_gate::GateStep::Off => {
                if since.is_some() && held >= want {
                    self.gate.armour_ended = true;
                    self.note(
                        tick,
                        "portal gate: armour met".to_owned(),
                        format!("{held} iron pieces worn or held (of {want}) after {spent} ticks"),
                    );
                } else if since.is_some() && at_portal {
                    self.gate.armour_ended = true;
                    self.note(
                        tick,
                        "portal gate: armour over".to_owned(),
                        format!(
                            "{held} of {want} iron pieces after {spent} ticks; the portal step began: on without the rest"
                        ),
                    );
                }
                Some(false)
            }
        }
    }

    /// Armour after the kit (plan::armour): the row runs while the pure step says Make; the
    /// first choice starts its clock, and the end (made, or the clock out) is noted once.
    fn armour_wanted(&mut self, w: &World, tick: u64) -> bool {
        // The portal gate's armour row, when the table reads it, is the armour's one owner.
        if let Some(run) = self.gate_armour(w, tick) {
            return run;
        }
        if self.armour_over {
            return false;
        }
        let overworld = w
            .dimension
            .as_ref()
            .is_some_and(|d| d.name == "minecraft:overworld");
        let missing = armour::missing(w);
        let v = armour::ArmourView {
            on: self.armour_after_kit,
            lean_race: self.aim == Aim::Race && w.lean_route(),
            overworld,
            kit: kit_made(w),
            at_portal: self.portal.is_some() || self.kit_row || self.shield_only,
            missing,
        };
        let rules = armour::ArmourRules::compiled();
        match armour::step(&v, self.armour_since, tick, &rules) {
            armour::ArmourStep::Make => {
                if self.armour_since.is_none() {
                    self.armour_since = Some(tick);
                    self.note(
                        tick,
                        "armour after kit: begun".to_owned(),
                        format!(
                            "the cast's kit is whole at {:?}, {missing} of 4 pieces (shield, helmet, chestplate, leggings) missing, {} raw iron and {} ingots held: the row before the cast, {} ticks at most",
                            w.body.map(|b| path::feet_cell(b.pos)),
                            craft::count(w, data::ItemKind::RawIron),
                            craft::count(w, data::ItemKind::IronIngot),
                            rules.clock_ticks
                        ),
                    );
                }
                true
            }
            armour::ArmourStep::Over => {
                self.armour_over = true;
                self.note(
                    tick,
                    "armour after kit: over".to_owned(),
                    format!(
                        "the clock ran out ({} ticks since {:?}) with {missing} of 4 pieces missing: the cast without them",
                        rules.clock_ticks, self.armour_since
                    ),
                );
                false
            }
            armour::ArmourStep::Off => {
                if let Some(since) = self.armour_since
                    && missing == 0
                {
                    self.armour_over = true;
                    self.note(
                        tick,
                        "armour after kit: made".to_owned(),
                        format!(
                            "shield, helmet, chestplate and leggings held or worn, {} ticks after the row began",
                            tick.saturating_sub(since)
                        ),
                    );
                }
                false
            }
        }
    }

    fn spares_wanted(&mut self, w: &World, rules: &make::SurvivalRules, tick: u64) -> bool {
        let overworld = w
            .dimension
            .as_ref()
            .is_some_and(|d| d.name == "minecraft:overworld");
        if self.aim != Aim::Race
            || !self.readied
            || self.kit_row
            || self.portal.is_some()
            || !overworld
            || tick < self.spares_retry_at
        {
            self.sparing = false;
            return false;
        }
        if self.sparing {
            return true;
        }
        let table_near = self
            .at_hand(w, data::BlockKind::CraftingTable, tick)
            .is_some();
        let need = self.spares_need(w, rules);
        if !spares_due_under(w, rules, table_near, need) {
            // fx-ready (#167, wall 5): the old count would have begun the row here; said once
            // a bout (reset when the row begins), so the refusals are counted.
            if need < rules.spare_pickaxes
                && !self.spare_remake_noted
                && spares_due(w, rules, table_near)
            {
                self.spare_remake_noted = true;
                self.note(
                    tick,
                    "remake refused: stone pickaxe, one with spare uses held".to_owned(),
                    format!(
                        "{} stone pickaxes with {} uses or more held, {need} on the descent (not {}): the rest at the lit portal",
                        fresh_pickaxes(w, rules.spare_uses),
                        rules.spare_uses,
                        rules.spare_pickaxes
                    ),
                );
            }
            return false;
        }
        self.sparing = true;
        self.spare_remake_noted = false;
        self.note(
            tick,
            "spare pickaxes".to_owned(),
            format!(
                "{} stone pickaxes with {} uses or more held, under {need}: made now, from the pack",
                fresh_pickaxes(w, rules.spare_uses),
                rules.spare_uses,
            ),
        );
        true
    }

    /// fx-ready (#167, docs/problems/lean-gate.md wall 5): the race is on cast first's descent
    /// (the kit whole, `readied`, cast first on the lean route, no portal lit yet).
    fn descent_spares(&self, w: &World) -> bool {
        self.aim == Aim::Race
            && self.readied
            && self.cast_first
            && w.lean_route()
            && self.portal.is_none()
            && !self.kit_row
    }

    /// The fresh stone pickaxes under which the spare row begins: `spare_pickaxes`, or on cast
    /// first's descent `DESCENT_SPARES` (no new one while one with spare uses is held).
    fn spares_need(&self, w: &World, rules: &make::SurvivalRules) -> i32 {
        if self.descent_spares(w) {
            DESCENT_SPARES.min(rules.spare_pickaxes)
        } else {
            rules.spare_pickaxes
        }
    }

    /// fx-ready (#167, docs/problems/lean-gate.md wall 5): the needs planner's next step is a new
    /// crafting table while one placed stands at hand (`TABLE_AT_HAND`), on cast first's descent
    /// or at its lit portal: that one is dug and carried instead (walked to first when beyond a
    /// dig's reach). Race 49118135773 (wall 5's BEFORE): 10 tables crafted in 6 bots between
    /// "no second stocking" and a lit portal, a log each; lane 0 at 28,660 and 34,340 made the
    /// nether-kit row's "held" table beside the one its pickaxes were just made at, and left
    /// that one (`carry_table` does not dig while a table is held).
    pub fn table_remake_refused(
        &mut self,
        w: &World,
        choice: &make::Choice<'_>,
        tick: u64,
    ) -> Option<Task> {
        let make::Choice::Act(r) = choice else {
            return None;
        };
        let new_table = matches!(r.act, Some(make::Act::Craft(rec)) if rec.id == "crafting_table");
        if !new_table
            || self.aim != Aim::Race
            || !self.readied
            || !self.cast_first
            || !w.lean_route()
            || craft::count(w, data::ItemKind::CraftingTable) > 0
        {
            return None;
        }
        let t = self.at_hand(w, data::BlockKind::CraftingTable, tick)?;
        if self.bed_keeps_table(w, tick) {
            return None;
        }
        if let Some(task) = self.carry_table(w, tick) {
            self.note(
                tick,
                "remake refused: crafting table, one at hand".to_owned(),
                format!("the table at {t:?} is taken up, not a new one crafted"),
            );
            return Some(task);
        }
        let mut walk = Walk::new(
            t,
            Goal::Near {
                pos: t,
                range: walk::REACH - 0.5,
            },
            Arrive::Goal,
            tick,
        );
        if !walk.route_now(w, tick) {
            return None;
        }
        self.walks += 1;
        self.note(
            tick,
            "remake refused: crafting table, one at hand".to_owned(),
            format!("walk back to the table at {t:?} to take it up, not a new one crafted"),
        );
        Some(Task::Explore(walk))
    }

    /// The lava hunt's own stairs (overworld-leg wall 1): six steps down in rock, toward `pool`
    /// when one is known and not yet under the feet, else the next heading of a spiral; never
    /// below `SEA_FEET`. No terrain is read to choose the heading (strict no X-ray): each stair's
    /// own refusal turns it. Seven of sixteen bots died in the caves the hunt's walks led through
    /// before any cast.
    fn own_stairs(&mut self, feet: Cell, pool: Option<Cell>, tick: u64) -> Task {
        let mut dir = own_heading(feet, pool, self.descent_legs);
        // Walked back from a ledge (wall 9): the heading that led there is not taken again.
        let back = self.own_back.filter(|(c, _)| *c == feet);
        if let Some((_, bad)) = back
            && dir == bad
        {
            dir = (-bad.1, bad.0);
            self.note(
                tick,
                format!("own stairs turned from {bad:?} to {dir:?}"),
                format!("walked back to {feet:?} from a ledge that heading led to"),
            );
        }
        self.own_leg = Some((feet, dir));
        self.descent_legs += 1;
        let steps = u32::try_from(feet.1 - SEA_FEET)
            .unwrap_or(0)
            .min(stairs::STAIR_DEPTH);
        self.note(
            tick,
            format!(
                "own stairs down, leg {} heading {dir:?}, {steps} steps",
                self.descent_legs
            ),
            format!(
                "no site, the feet at y {} over {}: stairs in rock, no walk through caves",
                feet.1,
                pool.map_or_else(
                    || format!("the lava sea (feet y {SEA_FEET})"),
                    |p| format!("a pool of ten at {p:?}")
                )
            ),
        );
        let mut st = Stairs::new(dir, tick);
        // The last leg stops at the sea's level: the count starts short of a full leg.
        st.stairs = stairs::STAIR_DEPTH - steps;
        // Never a stair cut beside water (wall 7: a leg at y 55 let an aquifer in and the bot
        // was held in it to the cap).
        st.dry = true;
        Task::Stairs(Box::new(st))
    }

    /// A cast at the site in hand, or one chosen now; with none, go down for lava (clojurecraft's
    /// `lava-hunt`: stairs toward the lava sea, the lava they expose kept in memory).
    fn cast_task(&mut self, w: &World, tick: u64) -> Task {
        // fx-ready (#167): no pickaxe and none makeable, wood before any dig (`hunt_dry`).
        if let Some(t) = self.hunt_dry(w, tick) {
            return t;
        }
        if self.fetch_lava
            && let Some(site) = self.site
        {
            self.fetch_lava = false;
            if let Some(t) = self.lava_fetch(w, site, tick) {
                return t;
            }
            self.lava_trips = 0;
            self.fetch_walks = 0;
            self.given_up_sites.push(site.frame.origin);
            self.site = None;
            self.note(
                tick,
                "no lava to fetch".to_owned(),
                format!(
                    "no scoop routes to a source within {}; site given up",
                    cast::LAVA_RADIUS
                ),
            );
        }
        let (choice, report) = if self.site.is_some() {
            (None, cast::SiteReport::default())
        } else {
            cast::site_choice_report(w, &self.given_up_sites)
        };
        // Lava within `LAVA_RADIUS` and no site beside it: said whenever the report changes.
        // Unsaid, a bot tunnelled on past lava it had refused and walked back to it 3,000 ticks
        // later to cast there (sprint 49163899699 rs-l00-b05, the hunt's note at 53040).
        if choice.is_none() && report.sources > 0 {
            let what = format!("cast-site none near: {}", report.text());
            if !self.events.iter().rev().take(64).any(|e| e.what == what) {
                self.note(
                    tick,
                    what,
                    format!(
                        "lava seen within {} of the feet, every landing beside it passed over",
                        cast::LAVA_RADIUS
                    ),
                );
            }
        }
        // A site whose landing no walk reaches yet: dig toward the landing (stairs when it is
        // below, a level tunnel else), three cuts without coming nearer refusing it, as the mine
        // task digs toward ore (docs/problems/portal.md wall 9).
        if let (Some(c), Some(body)) = (choice.as_ref().filter(|c| !c.routed), w.body)
            && !self.refused_now(c.landing, tick)
        {
            let aim = c.landing;
            let (fx, fy, fz) = path::feet_cell(body.pos);
            let d =
                f64::from((aim.0 - fx).pow(2) + (aim.1 - fy).pow(2) + (aim.2 - fz).pow(2)).sqrt();
            let (best, stalls) = landing_stalls(&mut self.landings, aim, d);
            if stalls >= 3 {
                self.toward = None;
                self.refuse(aim, tick);
                self.given_up_sites.push(c.site.frame.origin);
            } else {
                self.toward = Some((aim, best, stalls));
                let (dx, dz) = (aim.0 - fx, aim.2 - fz);
                let dir = if dx.abs() >= dz.abs() {
                    (dx.signum(), 0)
                } else {
                    (0, dz.signum())
                };
                if dir != (0, 0) {
                    self.note(
                        tick,
                        format!("dig toward the landing {aim:?}"),
                        format!(
                            "site at {:?} facing {}, no walk to it",
                            c.site.frame.origin,
                            c.site.frame.facing.name()
                        ),
                    );
                    // More than a block over the feet: stairs up, as `dig_toward` has them. A
                    // level tunnel never rose to a landing four over the feet (wall 19).
                    return Task::Stairs(Box::new(if aim.1 < fy {
                        Stairs::new(dir, tick)
                    } else if aim.1 > fy + 1 {
                        Stairs::up(dir, tick)
                    } else {
                        Stairs::level(dir, tick)
                    }));
                }
            }
        }
        // A site kept from an earlier cast (a fetch, a pause) resumes as before; a newly chosen
        // one fills its lava bucket before its room is cut (issue 83 wall 1).
        let fresh = self.site.is_none();
        let site = self
            .site
            .or_else(|| choice.filter(|c| c.routed).map(|c| c.site));
        if let Some(site) = site {
            self.site = Some(site);
            self.note(
                tick,
                format!(
                    "cast at {:?} facing {} (lava {:?})",
                    site.frame.origin,
                    site.frame.facing.name(),
                    site.lava
                ),
                "a site beside lava seen exposed".to_owned(),
            );
            let cast = if fresh {
                cast::Cast::fresh(site, tick)
            } else {
                cast::Cast::new(site, tick)
            };
            // Defend's own ranges, for the hold on a feet-level station sight dig (wall 4).
            let cast = match self.table.as_ref() {
                Some(t) => cast.with_sight_hold(cast::SightHold::of(&t.survival)),
                None => cast,
            };
            return Task::Cast(Box::new(cast));
        }
        // No site, and over the lava sea's level: down by its own stairs (overworld-leg wall 1),
        // unless a pool of ten sources is known near the feet's height, which is walked to as
        // before. A far pool of fewer is one the site choice refuses on arrival (`spent`).
        // A far lava target the hunt comes no nearer to is given up (wall 13, a progress
        // invariant: lane 0 of race 45354021804 circled a pool of ten at (-30, 46, -254) for 8,000
        // ticks, its walks failing and its stairs re-walking cut steps).
        // The target is held until reached, refused or given up by its stalls, and its stalls
        // are counted on the target the hunt heads for (lava-portal wall 5: race 46144128199
        // lane 0 flipped between two targets 308 times while the stalls counted far pools it
        // never headed for, about 50 of them given up unvisited).
        // fx-ready (#167): no site, so the hunt goes on down; first the wood for its pickaxes.
        if let Some(t) = self.hunt_wood(w, tick) {
            return t;
        }
        // The cast site as a priced choice (config/cast_site.toml, switch off by default): a seen
        // pool held as the hunt's target when cheaper than the blind descent.
        let site_choice = self.cast_site_choice(w, tick);
        let mut hunted = self.hunt_target(w, tick);
        if let Some(body) = w.body
            && let Some(aim) = hunted
        {
            let (fx, fy, fz) = path::feet_cell(body.pos);
            let d =
                f64::from((aim.0 - fx).pow(2) + (aim.1 - fy).pow(2) + (aim.2 - fz).pow(2)).sqrt();
            let (best, stalls) = landing_stalls(&mut self.lava_aims, aim, d);
            if stalls >= LAVA_AIM_STALLS {
                self.give_up_hunt(
                    aim,
                    format!("{stalls} looks came no nearer than {best:.1}: another target"),
                    tick,
                );
                hunted = self.hunt_target(w, tick);
            }
        }
        if let Some(body) = w.body {
            let feet = path::feet_cell(body.pos);
            let pool = cast::far_pool(w, &self.given_up_sites);
            let overworld = w
                .dimension
                .as_ref()
                .is_some_and(|d| d.name == "minecraft:overworld");
            // fx-ready (#342 lane 7, ready-wood.md wall 6): climbed out of a pocket boxed over a
            // drop. The own stairs spiral down in place, so the next leg from the climb's top led
            // straight back into the pocket (case 342-stairs-lane7, probe 48952092736: up from
            // (215, 42, -31) to (216, 48, -32), leg 37 back down in 80 ticks, boxed for good), and
            // a level tunnel from the top has no floor either (probe 48954089953: the climb's own
            // laid blocks stand in the cave's air). The pocket is a place: up to the open sky,
            // a walk elsewhere there, and the descent begins again from where that ends.
            if let Some((from, dir, hops)) = self.drop_away.take()
                && overworld
            {
                // Probe 48954987332: the walk back up the own stairs had no route (their drops of
                // up to three blocks are one way: (210, 56, -24) to the top at (210, 68, -24),
                // NoPath), and the walk elsewhere from under the rock had none either. So the way
                // out is cut: stairs up toward the open sky, as the climb out for wood cuts them.
                if hops > 0
                    && !world::stage::open_sky(w)
                    && let Some(t) = self.stairs_to_surface_for(
                        w,
                        "boxed over a drop: up to the open sky, the descent begins elsewhere",
                        tick,
                    )
                {
                    self.drop_away = Some((from, dir, hops - 1));
                    self.own_from = None;
                    self.note(
                        tick,
                        format!("boxed over a drop: stairs up to the sky from {feet:?}"),
                        format!(
                            "boxed at {from:?}: no way down from this pocket and none back up its stairs ({hops} of {DROP_BACK_HOPS} climbs left)"
                        ),
                    );
                    return t;
                }
                if let Some(t) =
                    self.explore_walk(w, tick, "relocate: the descent ended over a cave")
                {
                    self.own_from = None;
                    self.reserve.own_top = None;
                    self.note(
                        tick,
                        format!("boxed over a drop: the descent begins elsewhere, not at {from:?}"),
                        format!(
                            "the feet at {feet:?}, under the open sky {}: a walk off, then the own stairs from there",
                            world::stage::open_sky(w)
                        ),
                    );
                    return t;
                }
            }
            // Legs begun from this same cell: two that left the feet where they were (every
            // heading refused: a ledge over a cave, its floors air) and the old hunt takes over
            // from here, a walk where one goes.
            // The count is kept on the first cell of the ledge, the feet anywhere on it.
            let (anchor, legs_here) = match self.own_from {
                Some((c, n))
                    if c.1 == feet.1
                        && (c.0 - feet.0).abs().max((c.2 - feet.2).abs()) <= OWN_LEDGE_REACH =>
                {
                    (c, n + 1)
                }
                Some(_) | None => (feet, 0),
            };
            let descend = match site_choice {
                Some(c) => c.site == cast_site::CastSite::Descend,
                None => pool.is_none_or(|p| feet.1 - p.1 > DESCENT_WALK),
            };
            if overworld && feet.1 > SEA_FEET && descend {
                self.own_from = Some((anchor, legs_here));
                if legs_here == OWN_LEGS_STUCK && anchor != feet {
                    self.note(
                        tick,
                        "own stairs: legs drift on one ledge".to_owned(),
                        format!(
                            "{legs_here} legs begun at y {} within {OWN_LEDGE_REACH} of {anchor:?}, the feet now {feet:?}: counted as one cell",
                            feet.1
                        ),
                    );
                }
                if legs_here == 0 {
                    // A new cell: the leg that led here, kept for a walk back from it.
                    // Not at a cell walked back to: the leg into it is the ledge's.
                    self.own_into = self
                        .own_leg
                        .filter(|(c, _)| *c != feet)
                        .filter(|_| self.own_back.is_none_or(|(b, _)| b != feet));
                }
                if legs_here < OWN_LEGS_STUCK {
                    // fx-ready (#167): where the descent began under the sky, the dry hunt's
                    // walk back (`hunt_dry`).
                    if world::stage::open_sky(w) || self.reserve.own_top.is_none() {
                        self.reserve.own_top = Some(feet);
                    }
                    return self.own_stairs(feet, pool, tick);
                }
                // Boxed on a ledge (wall 9: every heading's floor air over a cave, the old hunt's
                // stairs boxed too, relocations spent on walks with no path): back up the leg's
                // own stairs to where it began, once, and from there another heading.
                let into = self.own_into.take();
                if let Some((start, _)) = into
                    && self.own_backed.contains(&start)
                    && legs_here == OWN_LEGS_STUCK
                {
                    self.note(
                        tick,
                        format!("own stairs: back to {start:?} spent"),
                        format!("{legs_here} legs begun from {feet:?} left the feet there, and the walk back to {start:?} was taken before: the old hunt from here"),
                    );
                }
                if let Some((start, dir)) = into.filter(|(c, _)| !self.own_backed.contains(c))
                    && !self.refused_now(start, tick)
                {
                    let mut walk = Walk::new(start, Goal::Block { pos: start }, Arrive::Goal, tick);
                    if walk.route_now(w, tick) && walk.route == Some(path::Status::Found) {
                        self.own_back = Some((start, dir));
                        self.own_backed.push(start);
                        self.own_from = None;
                        self.walks += 1;
                        self.note(
                            tick,
                            format!("own stairs back to {start:?}"),
                            format!(
                                "{legs_here} legs begun from {feet:?} left the feet there: back up the leg that came {dir:?}, another heading from there"
                            ),
                        );
                        return Task::Explore(walk);
                    }
                    self.refuse(start, tick);
                }
                if legs_here == OWN_LEGS_STUCK {
                    self.note(
                        tick,
                        "own stairs make no way here".to_owned(),
                        format!("{legs_here} legs begun from {feet:?} left the feet there: the old hunt from here"),
                    );
                }
            }
        }
        // No site: head for the held target (a far pool of ten, else the nearest lava seen within
        // `FAR_RADIUS`), down to its height (clojurecraft's lava hunt goes toward far sources);
        // with none seen, down toward the lava sea. Stairs down blind boxed in 25,652 times in
        // one race (docs/problems/portal.md wall 5).
        // A target higher than `HUNT_RISE` over the feet is reached only by a walk: with none it
        // is given up and the next one taken, at most `HUNT_PICKS` in a look.
        for _ in 0..HUNT_PICKS {
            let (Some(far), Some(body)) = (hunted, w.body) else {
                break;
            };
            let feet = path::feet_cell(body.pos);
            let to = [f64::from(far.0) + 0.5, body.pos[1], f64::from(far.2) + 0.5];
            self.heading = walk::yaw_to(body.pos, to).rem_euclid(360.0);
            // A walk toward it first, where a route gets nearer (clojurecraft's hunt walks before
            // it digs); stairs only where none does. A bot tunnelled in place 55,000 ticks toward
            // lava 58 blocks off, its stairs turned by a diagonal heading (wall 7).
            if !self.refused_now(far, tick) {
                let mut walk = Walk::new(
                    far,
                    Goal::Near {
                        pos: far,
                        range: f64::from(cast::LANDING_FAR),
                    },
                    Arrive::Goal,
                    tick,
                );
                if walk.route_now(w, tick) {
                    self.refuse(far, tick);
                    self.walks += 1;
                    self.note(
                        tick,
                        format!("walk toward lava at {far:?}"),
                        format!(
                            "seen from {feet:?}, no site within {}: {}",
                            cast::LAVA_RADIUS,
                            report.text()
                        ),
                    );
                    return Task::Explore(walk);
                }
            }
            if far.1 > feet.1 + cast::HUNT_RISE {
                self.give_up_hunt(
                    far,
                    format!(
                        "{} over the feet at {feet:?} and no walk to it: the hunt's stairs never rise",
                        far.1 - feet.1
                    ),
                    tick,
                );
                hunted = self.hunt_target(w, tick);
                continue;
            }
            self.note(
                tick,
                format!("hunt lava at {far:?}"),
                format!(
                    "seen from {feet:?}, no site within {}: {}",
                    cast::LAVA_RADIUS,
                    report.text()
                ),
            );
            return self.mine(w, &[], Some(far.1 + 2), tick);
        }
        self.mine(w, &[], Some(LAVA_DEPTH), tick)
    }

    /// The cast site chosen from what memory has seen (`cast_site::choose_cast_site`), when the
    /// switch is on and the bot is in the overworld over the lava sea; else None, and the old
    /// gate stands. A seen pool chosen is held as the hunt's target when none is held. Each
    /// choice is a `cast-site` note.
    fn cast_site_choice(&mut self, w: &World, tick: u64) -> Option<cast_site::CastChoice> {
        let rules = cast_site::CastSiteRules::compiled().ok()?;
        let overworld = w
            .dimension
            .as_ref()
            .is_some_and(|d| d.name == "minecraft:overworld");
        if !rules.enabled || !overworld {
            return None;
        }
        let view = cast_site::view(w, &self.given_up_sites)?;
        if view.feet.1 <= rules.sea_feet {
            return None;
        }
        let choice = cast_site::choose_cast_site(&view, &rules);
        if let cast_site::CastSite::Seen { at, .. } = choice.site
            && self.lava_hold.is_none()
        {
            self.lava_hold = Some(cast::HuntHold {
                target: at,
                passed: None,
            });
        }
        self.note(
            tick,
            choice.text(),
            format!(
                "from {:?}: {} lava sources seen past {}, {} in pools of {} or more",
                view.feet,
                view.lava.len(),
                cast::LAVA_RADIUS,
                view.lava
                    .iter()
                    .filter(|l| l.pool >= rules.frame_sources)
                    .count(),
                rules.frame_sources
            ),
        );
        Some(choice)
    }

    // >>> lava hunt (issue 83)
    /// The hunt's target for this look (`cast::hunt_look`), held in `lava_hold`, with a note when
    /// one is chosen, let go, or held over a nearer one (lava-portal wall 5).
    fn hunt_target(&mut self, w: &World, tick: u64) -> Option<Cell> {
        let look = cast::hunt_look(w, &self.given_up_sites, self.lava_hold.map(|h| h.target));
        if let Some((t, end)) = look.ended {
            self.lava_hold = None;
            match end {
                cast::HuntEnd::Reached => self.give_up_hunt(
                    t,
                    "reached: among the sources the site choice looks at, and no site taken"
                        .to_owned(),
                    tick,
                ),
                cast::HuntEnd::Refused | cast::HuntEnd::Gone => self.note(
                    tick,
                    format!("lava target let go: {t:?}"),
                    end.name().to_owned(),
                ),
            }
        }
        let Some(t) = look.target else {
            self.lava_hold = None;
            return None;
        };
        let feet = w.body.map(|b| path::feet_cell(b.pos));
        let far = |c: Cell| {
            feet.map_or(0.0, |f| {
                f64::from((c.0 - f.0).pow(2) + (c.1 - f.1).pow(2) + (c.2 - f.2).pow(2)).sqrt()
            })
        };
        if look.fresh {
            self.lava_hold = Some(cast::HuntHold {
                target: t,
                passed: None,
            });
            self.note(
                tick,
                format!("lava target {t:?}"),
                format!(
                    "{:.1} from the feet {feet:?}: held until reached, refused or given up by its stalls",
                    far(t)
                ),
            );
        } else if let Some(p) = look.passed
            && let Some(hold) = self.lava_hold.as_mut()
            && hold.passed != Some(p)
        {
            hold.passed = Some(p);
            self.note(
                tick,
                format!("lava target held: {t:?}"),
                format!(
                    "{:.1} from the feet {feet:?}, over {p:?} at {:.1}",
                    far(t),
                    far(p)
                ),
            );
        }
        Some(t)
    }

    /// A hunt target given up: never chosen again, no site within `GIVE_UP_RADIUS` of it.
    fn give_up_hunt(&mut self, t: Cell, why: String, tick: u64) {
        self.lava_aims.retain(|(c, _, _)| *c != t);
        self.given_up_sites.push(t);
        if self.lava_hold.is_some_and(|h| h.target == t) {
            self.lava_hold = None;
        }
        self.note(tick, format!("lava at {t:?} given up"), why);
    }
    // <<< lava hunt

    fn after_cast(
        &mut self,
        c: Controls,
        status: cast::CastStatus,
        site: cast::Site,
        account: CastAccount,
        tick: u64,
    ) -> Controls {
        let CastAccount {
            ops,
            at,
            uses,
            water,
            lava,
        } = account;
        match status {
            cast::CastStatus::Running => return c,
            cast::CastStatus::Done => {
                self.water_trips = 0;
                self.lava_trips = 0;
                self.fetch_walks = 0;
                self.portal = Some(site.frame.at((1, 1, 0)));
                self.failed_in_row = 0;
                self.task = Task::Idle;
                self.note(
                    tick,
                    "portal lit".to_owned(),
                    format!("{ops} ops done; {uses}"),
                );
            }
            // Out of water: the site is kept and the water search (the scoop ladder, 109 of 112
            // from `kit`) fills a bucket; the cast resumes at the first op not done. The cast's
            // own refill tries only sources near the site, and gave up casts 108 ops in
            // (wall 43: 27 casts a pair ended NoRefill at :pour :water, holding no water).
            cast::CastStatus::Failed(cast::CastFailure::NoRefill)
                if water == 0 && self.water_trips < WATER_TRIPS =>
            {
                self.water_trips += 1;
                self.retry_at = tick + RETRY_TICKS;
                self.task = Task::Idle;
                self.note(
                    tick,
                    format!("cast out of water after {ops} ops, at {at}"),
                    format!(
                        "site kept; fetch water ({} of {WATER_TRIPS})",
                        self.water_trips
                    ),
                );
            }
            // Out of lava with water in hand: the site is kept and lava fetched from any source
            // within `LAVA_RADIUS` a scoop routes to; the cast's own refill tries four sources
            // within `POOL_RADIUS` of its pool, and stations with one source in reach ran dry
            // (wall 44: 34 casts a pair ended NoRefill at :pour :lava, "no route … tunnels").
            cast::CastStatus::Failed(cast::CastFailure::NoRefill)
                if water > 0 && lava == 0 && self.lava_trips < LAVA_TRIPS =>
            {
                self.lava_trips += 1;
                self.fetch_lava = true;
                self.retry_at = tick + RETRY_TICKS;
                self.task = Task::Idle;
                self.note(
                    tick,
                    format!("cast out of lava after {ops} ops, at {at}"),
                    format!(
                        "site kept; fetch lava ({} of {LAVA_TRIPS})",
                        self.lava_trips
                    ),
                );
            }
            cast::CastStatus::Failed(f) => {
                *self.failures.entry(format!("Cast{f:?}")).or_default() += 1;
                self.water_trips = 0;
                self.lava_trips = 0;
                self.fetch_walks = 0;
                self.fetch_lava = false;
                self.given_up_sites.push(site.frame.origin);
                self.site = None;
                self.retry_at = tick + RETRY_TICKS;
                self.failed_in_row += 1;
                self.task = Task::Idle;
                self.note(
                    tick,
                    format!("cast failed: {f:?} after {ops} ops, at {at}"),
                    format!("site given up; none within {} of it", cast::GIVE_UP_RADIUS),
                );
                self.check_stuck(tick);
            }
        }
        Controls::default()
    }

    fn after_enter(&mut self, c: Controls, status: TaskStatus, cell: Cell, tick: u64) -> Controls {
        match status {
            TaskStatus::Running => return c,
            TaskStatus::Done => {
                self.failed_in_row = 0;
                self.task = Task::Idle;
                self.note(
                    tick,
                    "through the portal".to_owned(),
                    "the dimension changed".to_owned(),
                );
            }
            TaskStatus::Failed(f) => {
                *self.failures.entry(format!("Enter{f:?}")).or_default() += 1;
                self.refuse(cell, tick);
                self.retry_at = tick + RETRY_TICKS;
                self.failed_in_row += 1;
                self.task = Task::Idle;
                self.note(
                    tick,
                    format!("enter failed: {f:?}"),
                    "the portal cell refused a while; choose again".to_owned(),
                );
                self.check_stuck(tick);
            }
        }
        Controls::default()
    }

    fn after_scoop(
        &mut self,
        c: Controls,
        status: scoop::ScoopStatus,
        target: Cell,
        tick: u64,
    ) -> Controls {
        match status {
            scoop::ScoopStatus::Running => return c,
            scoop::ScoopStatus::Done => {
                self.failed_in_row = 0;
                self.task = Task::Idle;
                self.note(tick, "scooped".to_owned(), "a bucket filled".to_owned());
            }
            scoop::ScoopStatus::Failed(f) => {
                *self.failures.entry(format!("Scoop{f:?}")).or_default() += 1;
                self.refuse(target, tick);
                self.retry_at = tick + RETRY_TICKS;
                self.failed_in_row += 1;
                self.task = Task::Idle;
                self.note(
                    tick,
                    format!("scoop failed: {f:?}"),
                    "the source refused a while; choose again".to_owned(),
                );
                self.check_stuck(tick);
            }
        }
        Controls::default()
    }

    fn after_redig(&mut self, c: Controls, status: redig::RedigStatus, tick: u64) -> Controls {
        match status {
            redig::RedigStatus::Running => return c,
            redig::RedigStatus::Done => {
                self.digs += 1;
                self.failed_in_row = 0;
                self.task = Task::Idle;
                self.note(
                    tick,
                    "redug".to_owned(),
                    "the needs planner looks again".to_owned(),
                );
            }
            redig::RedigStatus::Failed(f) => {
                *self.failures.entry(format!("Redig{f:?}")).or_default() += 1;
                self.retry_at = tick + RETRY_TICKS;
                self.failed_in_row += 1;
                self.task = Task::Idle;
                self.note(
                    tick,
                    format!("redig failed: {f:?}"),
                    "choose again".to_owned(),
                );
                self.check_stuck(tick);
            }
        }
        Controls::default()
    }

    fn after_place(&mut self, status: PlaceStatus, tick: u64) -> Controls {
        match status {
            PlaceStatus::Running => {}
            PlaceStatus::Done(c) => {
                self.failed_in_row = 0;
                self.crafts_failed_in_row = 0;
                // fx-stall (#197): a room dug under falling blocks, counted.
                if let Task::Place(p) = &self.task
                    && p.falling_digs > 0
                {
                    let n = p.falling_digs;
                    self.note(
                        tick,
                        format!("place: room dug under falling blocks ({n} digs)"),
                        "a wall with sand or gravel over it, dug until the column stayed open"
                            .to_owned(),
                    );
                }
                self.task = Task::Idle;
                self.note(
                    tick,
                    format!("placed at {c:?}"),
                    "the block update shows it".to_owned(),
                );
            }
            PlaceStatus::Failed(f) => {
                *self.failures.entry(format!("{f:?}")).or_default() += 1;
                self.retry_at = tick + RETRY_TICKS;
                self.failed_in_row += 1;
                self.crafts_failed_in_row += 1;
                self.task = Task::Idle;
                self.note(
                    tick,
                    format!("place failed: {f:?}"),
                    "choose again".to_owned(),
                );
                self.check_stuck(tick);
            }
        }
        Controls::default()
    }

    fn after_stairs(&mut self, c: Controls, status: StairsStatus, tick: u64) -> Controls {
        match status {
            StairsStatus::Running => c,
            StairsStatus::Done => {
                self.failed_in_row = 0;
                self.boxed_row = 0;
                self.boxed_shaft = 0;
                if let Task::Stairs(st) = std::mem::replace(&mut self.task, Task::Idle) {
                    // A travel tunnel's laid blocks and straight-steered steps, counted here.
                    let extra = if st.laid + st.steered > 0 {
                        format!(
                            " ({} blocks laid, {} steps steered straight)",
                            st.laid, st.steered
                        )
                    } else {
                        String::new()
                    };
                    self.note(
                        tick,
                        format!("cut {} stairs{extra}{}", st.stairs, water_turns(&st)),
                        "look again for what to mine".to_owned(),
                    );
                }
                Controls::default()
            }
            StairsStatus::Failed(f) => {
                *self.failures.entry(format!("{f:?}")).or_default() += 1;
                self.retry_at = tick + RETRY_TICKS;
                self.failed_in_row += 1;
                if matches!(f, StairsFailure::Boxed) {
                    self.boxed_row += 1;
                }
                self.heading = self.turned(); // >>> lane seed (gen): the seed's side
                if let Task::Stairs(st) = std::mem::replace(&mut self.task, Task::Idle) {
                    self.drop_boxed = st.over_drop;
                    let last = st.refusals.last().cloned().unwrap_or_default();
                    self.note(
                        tick,
                        format!(
                            "stairs failed: {f:?} after {} stairs{}",
                            st.stairs,
                            water_turns(&st)
                        ),
                        format!("last refusal: {last}; turn the heading"),
                    );
                }
                self.check_stuck(tick);
                Controls::default()
            }
        }
    }

    /// fx-late (#197): the cell under the feet dug when the stairs have failed Boxed
    /// `BOXED_DIG_DOWN_AFTER` times with no stair cut between: through plain rock only (stone,
    /// granite, andesite, diorite, tuff, deepslate), over rock, air or a drop short enough to
    /// land, never over a falling block or a fluid in the cell below (the head is not buried), at
    /// most `BOXED_SHAFT_MAX` cells. The shaft is one block wide: the bot drops in and the
    /// stairs are tried again from the cell it lands in.
    fn boxed_dig_down(&mut self, w: &World, tick: u64) -> Option<Task> {
        let body = w.body?;
        let (x, y, z) = path::feet_cell(body.pos);
        let at = |dy: i32| w.block_at(world::BlockPos::new(x, y + dy, z));
        let tunnels = self.table.as_ref().map_or(0, |t| t.survival.boxed_tunnels);
        if !shaft_cell_ok_laid(at(-1), at(-2), self.boxed_shaft, tunnels > 0) {
            return None;
        }
        self.boxed_shaft += 1;
        // Under water (a water cut near): the stair from the shaft's foot would climb back under
        // it, so level tunnels come first (`dig_toward`).
        if self.water_cuts.iter().any(|c| near_cut(*c, (x, z))) {
            self.boxed_tunnels_left = tunnels;
        }
        // One more Boxed stair re-arms it; a stair cut resets the stretch.
        self.boxed_row = BOXED_DIG_DOWN_AFTER - 1;
        let under = (x, y - 1, z);
        self.note(
            tick,
            "boxed: dig down".to_owned(),
            format!(
                "stairs boxed {BOXED_DIG_DOWN_AFTER} times on every heading from {:?}: the {:?} under the feet dug, shaft cell {} of {BOXED_SHAFT_MAX}",
                (x, y, z),
                at(-1),
                self.boxed_shaft
            ),
        );
        Some(Task::Dig(dig::Dig::new(w, under, tick)))
    }

    fn check_stuck(&mut self, tick: u64) {
        if self.failed_in_row >= MAX_UNWALKABLE {
            self.give_up(
                tick,
                format!("{MAX_UNWALKABLE} tasks failed in a row with none done"),
            );
        }
    }

    /// Too many failures in a row: a goal aim moves elsewhere (refusals forgotten, the heading
    /// turned, the next choice an explore walk) up to `MAX_RELOCATIONS` times; then, or for issue
    /// 09's log aim, the planner stops.
    fn give_up(&mut self, tick: u64, why: String) {
        if self.aim.is_goal() && self.relocations < MAX_RELOCATIONS {
            self.relocations += 1;
            self.relocate = true;
            self.failed_in_row = 0;
            self.refused.clear();
            self.refused_areas.clear();
            self.stalled.clear();
            self.heading = self.turned(); // >>> lane seed (gen): the seed's side
            self.note(
                tick,
                format!("relocate ({} of {MAX_RELOCATIONS})", self.relocations),
                why,
            );
            return;
        }
        // A goal aim never stops for good: it rests, then starts relocating again (27 of 112 bots
        // stopped at tick 4,000 to 8,000 and idled out the rest: docs/problems/iron-kit.md wall
        // 19).
        if self.aim.is_goal() {
            self.relocations = 0;
            self.failed_in_row = 0;
            self.retry_at = tick + REST_TICKS;
            self.note(tick, format!("rest {REST_TICKS} ticks"), why);
            return;
        }
        self.stuck = true;
        self.note(tick, "stuck".to_owned(), why);
    }

    /// An explore walk on the heading (issue 09's, also a relocation's).
    /// A block one of the goal's provides will need dug, exposed within `OPPORTUNITY_RADIUS`
    /// with a route: dug now rather than walked back for (issue 13b: bots passed gravel on the
    /// way down for a pickaxe, then tunnelled for gravel at their depth). Each provide is planned
    /// on its own; one whose next act is a mine row with such a block near wins.
    fn opportunity(
        &mut self,
        w: &World,
        table: &make::Table,
        goal: &make::Row,
        near: &dyn Fn(data::BlockKind) -> bool,
        gather_now: bool,
        tick: u64,
    ) -> Option<Task> {
        let body = w.body?;
        let counts = held(w);
        // The goal's provides, then what it wants up to their counts (less what is held).
        let wanted = goal.provides.iter().cloned().chain(
            goal.wants
                .iter()
                .filter(|(k, n)| k.have(&counts) < *n)
                .cloned(),
        );
        for p in wanted.collect::<Vec<_>>().iter() {
            let one = make::Row {
                id: goal.id.clone(),
                needs: Vec::new(),
                provides: vec![p.clone()],
                holds: Vec::new(),
                spares: Vec::new(),
                wants: Vec::new(),
                act: None,
            };
            let make::Choice::Act(r) = make::make_with(table, &counts, near, gather_now, &one)
            else {
                continue;
            };
            let Some(make::Act::Mine { blocks, .. }) = r.act else {
                continue;
            };
            let close = exposed_near(w, blocks).into_iter().find(|c| {
                let d = [
                    f64::from(c.0) + 0.5 - body.pos[0],
                    f64::from(c.1) + 0.5 - body.pos[1],
                    f64::from(c.2) + 0.5 - body.pos[2],
                ];
                (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() <= OPPORTUNITY_RADIUS
                    && !self.refused_now(*c, tick)
            });
            let Some(c) = close else { continue };
            let mut walk = Walk::to_dig(c, tick);
            let routed = walk.route_now(w, tick);
            // >>> walk short (G3)
            if routed && walk.enclosed_short() {
                self.note(
                    tick,
                    format!("walk to {c:?} refused: ends short"),
                    format!(
                        "{} wants it: the ground the bot can stand on runs out out of reach of it",
                        r.id
                    ),
                );
            } else if routed {
                // <<< walk short
                self.walks += 1;
                self.note(
                    tick,
                    format!("walk to {:?} at {c:?}", blocks.first()),
                    format!("{} will need it, and it is exposed near", r.id),
                );
                return Some(Task::ToLog(walk));
            }
            self.refuse(c, tick);
        }
        None
    }

    /// Did a reach walk to `log` find no route only for its rise rule: does a walk to within the
    /// same range, height counted loosely (`Goal::Near`), find one?
    fn too_high_only(&mut self, w: &World, log: Cell, tick: u64) -> bool {
        let mut near = Walk::new(
            log,
            Goal::Near {
                pos: log,
                range: walk::GOAL_RANGE,
            },
            Arrive::Goal,
            tick,
        );
        let found = near.route_now(w, tick) && near.route == Some(path::Status::Found);
        self.expanded += near.expanded;
        found
    }

    /// The stocking's look for animals (#218, wall 34): `explore_walk`, but after
    /// `ANIMAL_EMPTY_LEGS` legs that gained no food a relocation: `ANIMAL_HOPS` hops of
    /// `ANIMAL_HOP` blocks on one turned heading (about 240 blocks: a route only reaches what the
    /// server's view holds, so one 200-block walk has no route), the look's clock begun again at
    /// each, at most `ANIMAL_MOVES` a run. Food found ends the hops. The case bot (race
    /// 48481289227 rs-l05-b01) walked 26 legs of 48 blocks over 15,000 ticks round one spot with
    /// 0 animals and went down with no food.
    /// One leg of the look with `food` points held: food gained begins the count of empty legs
    /// again and ends the hops. True when a relocation is due now (no hops going, the empty legs
    /// at `ANIMAL_EMPTY_LEGS`, relocations under `ANIMAL_MOVES`).
    pub fn animal_leg(&mut self, food: i32) -> bool {
        if food > self.animal_food {
            self.animal_empty = 0;
            self.animal_hops = 0;
        } else {
            self.animal_empty += 1;
        }
        self.animal_food = food;
        self.animal_hops == 0
            && self.animal_empty >= ANIMAL_EMPTY_LEGS
            && self.animal_moves < ANIMAL_MOVES
    }

    pub fn animal_look(&mut self, w: &World, tick: u64, why: &str, food: i32) -> Option<Task> {
        let starting = self.animal_leg(food);
        if (starting || self.animal_hops > 0)
            && let Some(body) = w.body
        {
            if starting {
                self.animal_heading = self.turned();
                self.animal_moves += 1;
                self.animal_hops = ANIMAL_HOPS;
            }
            for d in ANIMAL_HOP {
                let (s, c) = self.animal_heading.to_radians().sin_cos();
                let p = [body.pos[0] - s * d, body.pos[1], body.pos[2] + c * d];
                let target = path::feet_cell(p);
                let mut walk = Walk::new(
                    target,
                    Goal::Afar {
                        pos: path::feet_cell(body.pos),
                        range: d - 4.0,
                    },
                    Arrive::Goal,
                    tick,
                );
                if walk.route_now(w, tick) {
                    self.walks += 1;
                    let hop = ANIMAL_HOPS - self.animal_hops + 1;
                    self.animal_hops -= 1;
                    let legs = std::mem::take(&mut self.animal_empty);
                    self.provision_since = Some(tick);
                    self.note(
                        tick,
                        format!(
                            "animals: relocate hop {hop} of {ANIMAL_HOPS}, {d:.0} blocks toward {target:?}"
                        ),
                        format!(
                            "{legs} legs gained no food (food {food}); heading {:.0}; relocation {} of {ANIMAL_MOVES}; the look's clock begins again",
                            self.animal_heading, self.animal_moves
                        ),
                    );
                    return Some(Task::Explore(walk));
                }
                self.expanded += walk.expanded;
            }
            // No hop has a route: the relocation is over.
            self.animal_hops = 0;
        }
        self.explore_walk(w, tick, why)
    }

    /// A relocation's swim to a far shore, unless the last `SWIM_NOWHERE_MAX` ended where they
    /// began: the bot stands in a pocket of air over a lake (a pillar, rock round it) and the
    /// swim never leaves it, "swum across" in place and the same boxed stairs planned again (race
    /// 48700650329 lane 0, #173: 170 cycles, 22,000 ticks). Then the relocation goes on to its
    /// stairs up. Noted when it gives the swim up.
    fn begin_swim(&mut self, w: &World, tick: u64, why: &str) -> Option<Task> {
        let body = w.body?;
        let feet = path::feet_cell(body.pos);
        let near = |a: path::Cell, b: path::Cell| {
            (a.0 - b.0).abs().max((a.2 - b.2).abs()) <= SWIM_NOWHERE && (a.1 - b.1).abs() <= 2
        };
        if self.swim_from.is_some_and(|f| !near(f, feet)) {
            self.swim_nowhere = 0;
        }
        if self.swim_nowhere >= SWIM_NOWHERE_MAX {
            self.note(
                tick,
                "swim given up: it went nowhere".to_owned(),
                format!(
                    "{} swims in a row ended within {SWIM_NOWHERE} blocks of {feet:?}",
                    self.swim_nowhere
                ),
            );
            return None;
        }
        let e = escape::Escape::swim(w, tick)?;
        self.swim_from = Some(feet);
        self.note(tick, format!("swim to {:?}", e.target), why.to_owned());
        Some(Task::Swim(Box::new(e), tick))
    }

    fn explore_walk(&mut self, w: &World, tick: u64, why: &str) -> Option<Task> {
        let body = w.body?;
        // Marooned (every walk failed, water beside the feet): swim to a far shore
        // (docs/problems/iron-kit.md wall 24).
        if std::mem::take(&mut self.maroon)
            && let Some(t) = self.begin_swim(w, tick, why)
        {
            return Some(t);
        }
        // gen-g4 (docs/problems/fortress-search.md wall 9): a leg along the heading's quarter
        // first, as the wood explore's (`explore::wood_explore`, G2). The `Afar` leg below ends
        // anywhere far enough from the feet, and its cheapest end was where the last leg began:
        // race 46226837408 lane 1 (far-fortress, from spawn) had 14 of 14 bots fail 36 to 71 of
        // their 46 to 81 "look for animals" legs `NoProgress` on a target the route did not go
        // to, pacing between two points about 35 blocks apart for up to 9,000 ticks with 4 of
        // the portal's 48 food points found. `Afar` stays the fallback when no quarter has a way.
        if let Some(t) = self.explore_ahead(w, tick, why) {
            return Some(t);
        }
        // The full distance first, then shorter: a bot on a shore or a ledge may have only a
        // short way off it (docs/problems/iron-kit.md wall 7).
        for d in [f64::from(EXPLORE_DISTANCE), 16.0, 8.0]
            .into_iter()
            .flat_map(|d| std::iter::repeat_n(d, 4))
        {
            let (s, c) = self.heading.to_radians().sin_cos();
            let p = [body.pos[0] - s * d, body.pos[1], body.pos[2] + c * d];
            let target = path::feet_cell(p);
            if self.explored.iter().any(|e| {
                f64::from((e.0 - target.0).pow(2) + (e.2 - target.2).pow(2)).sqrt() < EXPLORED_NEAR
            }) {
                self.heading = self.turned(); // >>> lane seed (gen): the seed's side
                continue;
            }
            let mut walk = Walk::new(
                target,
                Goal::Afar {
                    pos: path::feet_cell(body.pos),
                    range: d - 4.0,
                },
                Arrive::Goal,
                tick,
            );
            if walk.route_now(w, tick) {
                self.walks += 1;
                self.travel.any_legs += 1; // gen-g4
                self.note(
                    tick,
                    format!("explore toward {target:?}"),
                    format!("{why}; any way (no leg ahead on a quarter)"),
                );
                return Some(Task::Explore(walk));
            }
            self.expanded += walk.expanded;
            self.heading = self.turned(); // >>> lane seed (gen): the seed's side
        }
        // No way out ahead: back along the trail, the newest mark far enough away that a route
        // reaches (bots dug into dead ends by drops and water, every way ahead refused:
        // docs/problems/iron-kit.md wall 18).
        let marks: Vec<[f64; 3]> = self.trail.iter().rev().copied().collect();
        for m in marks {
            let d = (0..3)
                .map(|i| (m[i] - body.pos[i]).powi(2))
                .sum::<f64>()
                .sqrt();
            if d < TRAIL_BACK {
                continue;
            }
            let target = path::feet_cell(m);
            let mut walk = Walk::new(
                target,
                Goal::Near {
                    pos: target,
                    range: 1.5,
                },
                Arrive::Goal,
                tick,
            );
            if walk.route_now(w, tick) {
                self.walks += 1;
                self.note(tick, format!("back to {target:?}"), why.to_owned());
                return Some(Task::Explore(walk));
            }
            self.expanded += walk.expanded;
        }
        // No walk off at all with water beside the feet: swim (a relocation after boxed stairs
        // on a lake shore never armed `maroon`, which walk failures set: wall 26).
        if wet(w, &body)
            && let Some(t) = self.begin_swim(w, tick, why)
        {
            return Some(t);
        }
        // Issue 173: a relocation shut in rock, no walk off, no swim, no sky over the feet: stairs
        // up along the turned heading. Race 48259709703 lane 1 stood in a pocket of air in the
        // roof of a flooded cave at (125, 45, 403), the water under it shut by stone, and cut
        // "stairs down" into the water 893 times, refused each time, for 24,000 ticks: every
        // relocation found no walk and planned the same stairs again.
        let feet = path::feet_cell(body.pos);
        if why.starts_with("relocate") && !arrival::sky_over(w, feet) {
            let dir = heading_dir(self.heading);
            self.note(
                tick,
                format!("relocate: stairs up from {feet:?}, no walk off"),
                format!("no walk, no swim, no sky over the feet; heading {dir:?}"),
            );
            return Some(Task::Stairs(Box::new(Stairs::up(dir, tick))));
        }
        None
    }

    fn after_craft(&mut self, w: &World, status: CraftStatus, tick: u64) -> Controls {
        match status {
            CraftStatus::Running => {}
            CraftStatus::Done => {
                self.crafts += 1;
                self.failed_in_row = 0;
                self.crafts_failed_in_row = 0;
                if let Task::Craft(c) = std::mem::replace(&mut self.task, Task::Idle) {
                    if std::mem::take(&mut self.press_task) && c.recipe == "furnace" {
                        self.press_fails = 0;
                    }
                    self.note(
                        tick,
                        format!("crafted {}", c.recipe),
                        format!("in {} clicks{}", c.clicks, content_waited(&c)),
                    );
                }
            }
            CraftStatus::Failed(f) => {
                self.craft_want(w, f, tick); // keep (issue 77): the want line
                *self.failures.entry(format!("{f:?}")).or_default() += 1;
                self.retry_at = tick + RETRY_TICKS;
                self.failed_in_row += 1;
                self.crafts_failed_in_row += 1;
                if let Task::Craft(c) = std::mem::replace(&mut self.task, Task::Idle) {
                    // The same press failing again and again stops the row for a while instead
                    // of running the bot to "stuck" (wall 12).
                    if std::mem::take(&mut self.press_task) && c.recipe == "furnace" {
                        self.press_fails += 1;
                        if self.press_fails >= PRESS_FAILS {
                            self.press_fails = 0;
                            self.press_rest_until = tick + PRESS_REST;
                            self.note(
                                tick,
                                "press stopped".to_owned(),
                                format!(
                                    "{PRESS_FAILS} presses failed in a row (last {f:?}): none for {PRESS_REST} ticks"
                                ),
                            );
                        }
                    }
                    // A table that will not open (no way to it, another bot's up a cliff) is refused
                    // like any failed target, so the next choice places one instead (issue 11b).
                    if let (craft::CraftFailure::Unopened, Some(t)) = (f, c.table) {
                        self.refuse(t, tick);
                    }
                    self.note(
                        tick,
                        format!("craft {} failed: {f:?}", c.recipe),
                        format!("settle the window and choose again{}", content_waited(&c)),
                    );
                }
                if self.failed_in_row >= MAX_UNWALKABLE {
                    self.stuck = true;
                    self.note(
                        tick,
                        "stuck".to_owned(),
                        format!("{MAX_UNWALKABLE} tasks failed in a row with none done"),
                    );
                }
            }
        }
        Controls::default()
    }

    /// A remembered block of a kind within `TABLE_SEARCH` of the eye (clojurecraft's `make/near`),
    /// nearest first; one refused (a walk to it failed) does not count, so an unreachable table is
    /// replaced instead of walked at.
    pub fn near_block(&self, w: &World, kind: data::BlockKind, tick: u64) -> Option<Cell> {
        self.near_block_within(w, kind, TABLE_SEARCH, tick)
    }

    /// `near_block` within `reach` (76, bow-mobs wall 13: the bow's walk to a table further off).
    pub fn near_block_within(
        &self,
        w: &World,
        kind: data::BlockKind,
        reach: f64,
        tick: u64,
    ) -> Option<Cell> {
        let body = w.body?;
        let dim = w.dimension.as_ref()?.name.clone();
        let eye = [body.pos[0], body.pos[1] + physics::EYE_HEIGHT, body.pos[2]];
        let (cx, cz) = (
            (body.pos[0].floor() as i32) >> 4,
            (body.pos[2].floor() as i32) >> 4,
        );
        let r = (reach as i32 >> 4) + 1;
        let mut best: Option<(f64, Cell)> = None;
        for dx in -r..=r {
            for dz in -r..=r {
                for s in w.memory.in_column(&dim, cx + dx, cz + dz) {
                    // Only the block's own failures count: an area refused around an unreachable
                    // log must not hide the table the bot just placed (issue 11b).
                    let refused = self
                        .refused
                        .get(&s.pos)
                        .is_some_and(|(until, _)| tick < *until);
                    if data::block_of_state(s.state) != Some(kind) || refused {
                        continue;
                    }
                    let (x, y, z) = s.pos;
                    let c = [f64::from(x) + 0.5, f64::from(y) + 0.5, f64::from(z) + 0.5];
                    let d = (0..3).map(|i| (eye[i] - c[i]).powi(2)).sum::<f64>().sqrt();
                    if d <= reach && best.is_none_or(|(bd, bc)| d < bd || (d == bd && s.pos < bc)) {
                        best = Some((d, s.pos));
                    }
                }
            }
        }
        best.map(|(_, c)| c)
    }

    /// A ring query on memory's column index around the bot, nearest first: no scan of the
    /// world, no X-ray (only sightings, made from an exposed face, count).
    fn nearest_log(&self, w: &World, origin: [f64; 3], min: f64, tick: u64) -> Option<Cell> {
        let body = w.body?;
        let dim = w.dimension.as_ref()?.name.clone();
        let logs = block_tag("logs")?;
        let (cx, cz) = (
            (body.pos[0].floor() as i32) >> 4,
            (body.pos[2].floor() as i32) >> 4,
        );
        let flat = |a: [f64; 3], (x, _, z): Cell| {
            ((a[0] - (f64::from(x) + 0.5)).powi(2) + (a[2] - (f64::from(z) + 0.5)).powi(2)).sqrt()
        };
        let mut best: Option<(f64, Cell)> = None;
        for r in 0..=SEARCH_COLUMNS {
            // Every column of ring r; once a log is held nearer than the ring's inner edge, stop.
            if let Some((d, _)) = best
                && d < f64::from((r - 1).max(0) * 16)
            {
                break;
            }
            for dx in -r..=r {
                for dz in -r..=r {
                    if dx.abs().max(dz.abs()) != r {
                        continue;
                    }
                    for s in w.memory.in_column(&dim, cx + dx, cz + dz) {
                        let is_log =
                            data::block_of_state(s.state).is_some_and(|k| logs.contains(&k));
                        if !is_log
                            || self.refused_now(s.pos, tick)
                            || flat(origin, s.pos) < min
                            || crowded(w, s.pos)
                        {
                            continue;
                        }
                        let d = flat(body.pos, s.pos);
                        if best.is_none_or(|(bd, bc)| d < bd || (d == bd && s.pos < bc)) {
                            best = Some((d, s.pos));
                        }
                    }
                }
            }
        }
        best.map(|(_, c)| c)
    }
}

/// Another player stands within this of a log's column (horizontally, and within 4 blocks of
/// height): a trunk someone is working. Its drops go to whoever touches them first.
pub const CROWD_RADIUS: f64 = 2.0;

/// Whether another player is at a log (docs/problems/wood.md): fourteen bots joining at one
/// spawn chose the same trunk and lost their drops to each other.
pub fn crowded(w: &World, (x, y, z): Cell) -> bool {
    let c = [f64::from(x) + 0.5, f64::from(z) + 0.5];
    w.entities.values().any(|e| {
        e.kind == data::EntityKind::Player
            && ((e.pos[0] - c[0]).powi(2) + (e.pos[2] - c[1]).powi(2)).sqrt() <= CROWD_RADIUS
            && (e.pos[1] - f64::from(y)).abs() <= 4.0
    })
}

/// How far around the feet exposed blocks are looked for (clojurecraft's `search-radius` and
/// `search-height`).
pub const SEARCH_RADIUS: i32 = 24;
/// A remembered log counts as one a gather can start on now only this near the feet's height.
pub const GATHER_NOW_RISE: f64 = 6.0;
/// A block a provide of the goal will need is dug now when exposed this near (blocks).
pub const OPPORTUNITY_RADIUS: f64 = 6.0;
pub const SEARCH_HEIGHT: i32 = 12;
/// Exposed blocks found before the search stops (clojurecraft routes the nearest 3).
pub const EXPOSED_WANTED: usize = 8;
// >>> seen (gen)
/// Blocks refused for an unseen face the planner remembers having said, so each is noted once.
pub const UNSEEN_KEPT: usize = 256;
// <<< seen (gen)

/// Whether a log at height `log_y` with no walk to it is worth stairs up from feet at `feet_y`:
/// more than 3 over the feet (nearer is a ledge or a bank, explored round), with `roof`, the
/// first block over the head, rock rather than open sky or a tree (blaze.md wall 6).
/// The bot stands under rock with `top_y` more than 3 over its feet: the first block over the
/// head that is not air (its underside faces the bot's air, so it is seen: no X-ray) is not a
/// tree. Then a log or a pool up there is cut to by stairs, not walked at (blaze walls 6 and 9).
fn roofed_below(w: &World, top_y: i32) -> bool {
    let Some(body) = w.body else {
        return false;
    };
    let (fx, fy, fz) = path::feet_cell(body.pos);
    let roof = ((fy + 2)..top_y)
        .map(|y| w.block_at(world::BlockPos::new(fx, y, fz)))
        .find(|k| !matches!(k, Some(data::BlockKind::Air | data::BlockKind::CaveAir)))
        .flatten();
    climb_to_log(fy, top_y, roof)
}

/// Whether a nether-brick cell on record is a floor of the fortress (fortress-search.md wall 23):
/// open on top (`open_brick`), and so are at least two of its four neighbours on the level, as on
/// a bridge's deck or a corridor's floor (three wide). A pillar's brick has a brick over it. A
/// roof's rail (bricks between fences, one wide) is no floor: a bot sent to one at
/// (-175, 68, -240) climbed onto it and stood there 38,000 ticks, its every step off refused
/// (race 47858444506 b03).
pub fn fortress_floor(w: &World, (x, y, z): Cell) -> bool {
    open_brick(w, (x, y, z), false)
        && [(1, 0), (-1, 0), (0, 1), (0, -1)]
            .iter()
            .filter(|(dx, dz)| open_brick(w, (x + dx, y, z + dz), true))
            .count()
            >= 2
}

/// The two cells over `c` pass sight (air, no lava); with `brick`, `c` is itself a nether brick.
fn open_brick(w: &World, (x, y, z): Cell, brick: bool) -> bool {
    let at = |y| w.state_at(world::BlockPos::new(x, y, z));
    (!brick || at(y).and_then(data::block_of_state) == Some(data::BlockKind::NetherBricks))
        && (1..=2).all(|d| memory::sight::passes(at(y + d)))
}

fn climb_to_log(feet_y: i32, log_y: i32, roof: Option<data::BlockKind>) -> bool {
    let tree = |k: data::BlockKind| {
        ["leaves", "logs"]
            .iter()
            .filter_map(|t| block_tag(t))
            .any(|ks| ks.contains(&k))
    };
    log_y > feet_y + 3 && roof.is_some_and(|k| !tree(k))
}

/// Blocks of the kinds within `SEARCH_RADIUS` (and `SEARCH_HEIGHT` up or down) that show a face
/// to the air, nearest first: read from the loaded terrain (stone is most of the world; only what
/// is exposed now is worth a route), never a block with no open face (no X-ray).
pub fn exposed_near(w: &World, kinds: &[data::BlockKind]) -> Vec<Cell> {
    exposed_near_seen(w, kinds).0
}

// >>> seen (gen): "exposed" means seen (brain/ruststeve/decisions/strict-no-xray.md).
/// `exposed_near`, and the blocks of the kinds with an air face that no source sees (a pocket
/// sealed in rock, out of every ray, not joined to the eye, not on the trail: `seen::source`),
/// refused. At most `seen::SEARCHES` blocks are judged a call; past that the rest are passed over
/// unjudged (not chosen).
pub fn exposed_near_seen(w: &World, kinds: &[data::BlockKind]) -> (Vec<Cell>, Vec<Cell>) {
    let (near, refused) = exposed_near_admitted(w, kinds);
    (near.into_iter().map(|(c, _)| c).collect(), refused)
}

/// `exposed_near_seen`, each block with the source that saw it.
pub fn exposed_near_admitted(
    w: &World,
    kinds: &[data::BlockKind],
) -> (Vec<(Cell, memory::sight::Source)>, Vec<Cell>) {
    let mut refused: Vec<Cell> = Vec::new();
    let mut searches = 0usize;
    let Some(body) = w.body else {
        return (Vec::new(), refused);
    };
    let (fx, fy, fz) = path::feet_cell(body.pos);
    let at = |x: i32, y: i32, z: i32| w.block_at(world::BlockPos::new(x, y, z));
    let air = |k: Option<data::BlockKind>| {
        matches!(k, Some(data::BlockKind::Air | data::BlockKind::CaveAir))
    };
    let mut found: Vec<(i32, Cell, memory::sight::Source)> = Vec::new();
    // Ring by ring outward (Chebyshev on the plane), stopping once the nearest few are in hand:
    // a whole-radius scan cost 0.4 s in one tick (issue 11b's sim measure).
    for r in 0..=SEARCH_RADIUS {
        for dx in -r..=r {
            for dz in -r..=r {
                if dx.abs().max(dz.abs()) != r {
                    continue;
                }
                for dy in -SEARCH_HEIGHT..=SEARCH_HEIGHT {
                    let (x, y, z) = (fx + dx, fy + dy, fz + dz);
                    if !at(x, y, z).is_some_and(|k| kinds.contains(&k)) {
                        continue;
                    }
                    let faces: Vec<Cell> = [
                        (1, 0, 0),
                        (-1, 0, 0),
                        (0, 1, 0),
                        (0, -1, 0),
                        (0, 0, 1),
                        (0, 0, -1),
                    ]
                    .iter()
                    .map(|(ox, oy, oz)| (x + ox, y + oy, z + oz))
                    .filter(|(a, b, c)| air(at(*a, *b, *c)))
                    .collect();
                    if faces.is_empty() {
                        continue;
                    }
                    searches += 1;
                    if searches > seen::SEARCHES {
                        continue;
                    }
                    match seen::source(w, (x, y, z)) {
                        Some(by) => found.push((dx * dx + dy * dy + dz * dz, (x, y, z), by)),
                        None => refused.push((x, y, z)),
                    }
                }
            }
        }
        if found.len() >= EXPOSED_WANTED {
            break;
        }
    }
    found.sort();
    (
        found.into_iter().map(|(_, c, by)| (c, by)).collect(),
        refused,
    )
}
// <<< seen (gen)

/// The feet height the lava hunt's own stairs stop at: vanilla fills every cave below y -54 with
/// lava, so y -54 is the lowest air and a tunnel there opens onto the lakes at their own level,
/// with no sea lava beside or over it (the sites the bots of races 45194253932 and 45204423376
/// cast at had their lava at y -55 and landings at y -52 to -55).
pub const SEA_FEET: i32 = -54;
/// A known pool of ten within this many blocks under the feet is walked to; deeper, the bot
/// goes down by its own stairs first (a stair's leg and two: the cave walks that killed seven
/// bots each went down 20 to 90 blocks).
pub const DESCENT_WALK: i32 = 8;
/// The spiral's headings, a quarter turn a leg: east, south, west, north.
pub const SPIRAL: [(i32, i32); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];
/// Blocks from the eye a table counts as at hand for the spares and the Nether kit: a placed
/// table lands within two or three of the feet, and a walk of a few blocks stays in the bot's
/// own cut.
const TABLE_AT_HAND: f64 = 6.0;
/// How a task the Nether kit's choice began counts against `KIT_TASKS` (#258).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KitCount {
    /// No task began (the choice was Idle, asked again every tick): not counted.
    Idle,
    /// A task that began higher than any kit task before: a climb getting somewhere, not counted.
    Rise,
    /// A stairs task (the kit's wood is a climb, with its own end): not counted.
    Stairs,
    /// Any other task begun: counted.
    Counted,
}

/// The rule: `idle` the choice was Idle, `stairs` it is a stairs task, `feet_y` the feet cell's
/// y and `top` the highest y at a counted kit task so far.
pub fn kit_count(idle: bool, stairs: bool, feet_y: Option<i32>, top: Option<i32>) -> KitCount {
    if idle {
        KitCount::Idle
    } else if feet_y.is_some_and(|y| top.is_none_or(|t| y > t)) {
        KitCount::Rise
    } else if stairs {
        KitCount::Stairs
    } else {
        KitCount::Counted
    }
}

/// Ticks between an idle bot's "why" notes (#258): a minute of game time, 1,200.
pub const IDLE_NOTE_TICKS: u64 = 1_200;
/// Blocks from the eye past which a remembered furnace is left behind for a held one (#324:
/// the stall's furnace was 45 off; 24 is the table search's walk of a stair and a half, and a
/// furnace placed beats a walk that long).
pub const FURNACE_FAR: f64 = 24.0;

/// Whether a remembered furnace `dist` blocks off is left behind: far, with a furnace in the pack,
/// and the bot dry. Wet, it is not: race 48445616354's bots placed the furnace in a flooded
/// stair tunnel, sealed their own way out and drowned (7 of 8); they walk out first.
pub fn furnace_left_behind(dist: f64, held: i32, wet: bool) -> bool {
    held > 0 && dist > FURNACE_FAR && !wet
}

/// Whether the bot's feet or head cell is water (a bank with water beside it is dry: race
/// 48452386329's bots looped on one, 5 of 8).
fn in_water_now(w: &World, body: &physics::Body) -> bool {
    let (x, y, z) = path::feet_cell(body.pos);
    [y, y + 1].iter().any(|y| {
        matches!(
            w.block_at(world::BlockPos::new(x, *y, z)),
            Some(data::BlockKind::Water)
        )
    })
}

/// Open cells among the 8 round the feet and the 8 round the head (3 x 3 each, the bot's own
/// column left out) that count the spot as room for a furnace: a 1-wide stair tunnel has about 4
/// (race 48459586132's 4 drownings: the furnace placed in the tunnel shut the way out), a cave
/// floor 8 or more.
pub const FURNACE_ROOM: usize = 8;

/// Whether the bot stands with room round it (`FURNACE_ROOM`), not in a tunnel.
fn roomy(w: &World, body: &physics::Body) -> bool {
    let (x, y, z) = path::feet_cell(body.pos);
    let open = [y, y + 1]
        .iter()
        .flat_map(|y| {
            [-1, 0, 1]
                .into_iter()
                .flat_map(move |dx| [-1, 0, 1].into_iter().map(move |dz| (dx, *y, dz)))
        })
        .filter(|(dx, _, dz)| (*dx, *dz) != (0, 0))
        .filter(|(dx, y, dz)| w.solid(x + dx, *y, z + dz).is_none())
        .count();
    open >= FURNACE_ROOM
}

/// Blocks from the bot's eye to a cell's centre; zero with no body.
fn cell_distance(w: &World, c: Cell) -> f64 {
    let Some(b) = w.body else { return 0.0 };
    let eye = [b.pos[0], b.pos[1] + physics::EYE_HEIGHT, b.pos[2]];
    let t = [
        f64::from(c.0) + 0.5,
        f64::from(c.1) + 0.5,
        f64::from(c.2) + 0.5,
    ];
    (0..3).map(|i| (eye[i] - t[i]).powi(2)).sum::<f64>().sqrt()
}
/// Failed walks running that end the second stocking's look for animals: half the twelve that
/// cost a relocation.
const HUNT_WALK_FAILS: u32 = 6;
/// Legs of own stairs begun from one cell before the old hunt takes over there: a leg turns
/// through all four headings itself, so the second failure is no accident.
const OWN_LEGS_STUCK: u32 = 2;
/// fx-ready (#167, ready-wood.md wall 4): legs begun at the same height this near the first count
/// as begun from one cell. A boxed leg takes up to `MAX_LEVEL_STEPS` level steps before it fails,
/// so its feet drift along the ledge: race 47959658911's rs-l01-b03 began 150 legs from three
/// cells side by side at y 15, each a new cell to the count, for 6,600 ticks.
const OWN_LEDGE_REACH: i32 = stairs::MAX_LEVEL_STEPS as i32;
/// fx-ready (#342 lane 7, ready-wood.md wall 6): stairs tasks up toward the open sky after a climb
/// out of a pocket boxed over a drop, before the walk elsewhere. Case 342-stairs-lane7 was boxed
/// at y 42 under a surface at y 68: 26 blocks are five tasks of `STAIR_DEPTH` stairs; twelve leave
/// room for turned headings, and `stairs_to_surface_for` has its own tries besides.
const DROP_BACK_HOPS: u8 = 12;
/// Ticks before spare pickaxes are asked for again once they could not be made.
const SPARES_RETRY_TICKS: u64 = 2400;

/// The heading of the lava hunt's next leg of own stairs: toward `pool` along the longer axis
/// while it is more than a leg away on the plane, else the spiral's heading for leg `legs`. It
/// reads no terrain.
pub fn own_heading(feet: Cell, pool: Option<Cell>, legs: u32) -> (i32, i32) {
    let spiral = SPIRAL[legs as usize % 4];
    let Some(p) = pool else {
        return spiral;
    };
    let (dx, dz) = (p.0 - feet.0, p.2 - feet.2);
    if dx.abs().max(dz.abs()) <= stairs::STAIR_DEPTH as i32 {
        spiral
    } else if dx.abs() >= dz.abs() {
        (dx.signum(), 0)
    } else {
        (0, dz.signum())
    }
}

/// A dry staircase's turns from water, for its ending note (overworld-leg wall 7); empty for
/// any other staircase or none.
fn water_turns(st: &Stairs) -> String {
    let water = match st.water_refusals() {
        0 => String::new(),
        n => format!(" ({n} turned from water beside)"),
    };
    let cave = match st.cave_refusals() {
        0 => water,
        n => format!("{water} ({n} turned from a cave ahead)"),
    };
    // fx-gear: the stages run on in their tick (`Stairs::step`), counted.
    let chained = match st.chained {
        0 => cave,
        n => format!("{cave} ({n} chained)"),
    };
    // fx-ready (ready-climb.md wall 1): stairs up whose open floor was laid first.
    let floors = match st.floors {
        0 => chained,
        n => format!("{chained} ({n} floors laid under stairs up)"),
    };
    // fx-late (#342): laid round a block under the feet that opens its menu when clicked.
    let floors = match st.round_opens {
        0 => floors,
        n => format!("{floors} ({n} laid round a block that opens)"),
    };
    let turned = match st.floor_turns {
        0 => floors,
        n => format!("{floors} ({n} turned from no floor)"),
    };
    // Case 173-surface-explore: fallen blocks dug out of the feet's own cell.
    let turned = match st.feet_dug {
        0 => turned,
        n => format!("{turned} ({n} fallen blocks dug at the feet)"),
    };
    // fx-ready (#167, ready-wood.md wall 9): floor blocks swapped from the pack to the hotbar.
    match st.hotbar_swaps {
        0 => turned,
        n => format!("{turned} ({n} floor blocks swapped to the hotbar)"),
    }
}

/// Junk stone (cobblestone and cobbled deepslate, what a furnace is made of) held over the
/// cobblestone keep of the junk list.
pub fn stone_over_keep(w: &World, rules: &make::SurvivalRules) -> i32 {
    let keep = rules
        .junk
        .iter()
        .find(|(k, _)| *k == data::ItemKind::Cobblestone)
        .map_or(64, |(_, n)| *n);
    craft::count(w, data::ItemKind::Cobblestone) + craft::count(w, data::ItemKind::CobbledDeepslate)
        - keep
}

/// The ledger's count of a table craft's steps spent waiting for its window's content
/// (`Craft::content_waits`), empty when it waited none.
fn content_waited(c: &Craft) -> String {
    if c.content_waits == 0 {
        return String::new();
    }
    format!(
        ", waited {} steps for the window's content",
        c.content_waits
    )
}

/// Stacks of furnaces the press fills at most. One was the old bound: race 47819125662 had three
/// bots at the gear stage with 64 furnaces and ~400 stone loose in seven slots, a full pack
/// whose drops came back, every craft failing to "stuck" (docs/problems/full-pack.md wall 2).
/// A stack of furnaces holds 512 stone; four keep the pack's slots for the kit.
const PRESS_STACKS: i32 = 4;

/// The furnace recipe, when eight stone over the keep are held: junk pressed eight to one
/// (overworld-leg wall 12). Into a stack of furnaces begun at any count; a new stack (a slot)
/// only for `PRESS_AT` stone over the keep, which it empties a slot of; `PRESS_STACKS` at most.
fn press_recipe(w: &World, rules: &make::SurvivalRules) -> Option<&'static data::types::Recipe> {
    let over = stone_over_keep(w, rules);
    let furnaces = craft::count(w, data::ItemKind::Furnace);
    let room = furnaces < 64 || furnaces % 64 != 0 || over >= PRESS_AT;
    if over < 8 || furnaces >= PRESS_STACKS * 64 || !room {
        return None;
    }
    data::generated::recipes::RECIPES
        .iter()
        .find(|r| r.id == "furnace")
}

/// Stone pickaxes held with at least `spare_uses` uses left (one on the cursor counts).
pub fn fresh_pickaxes(w: &World, spare_uses: i32) -> i32 {
    let slots = w
        .inventory
        .slots
        .iter()
        .filter(|(slot, (k, _))| {
            **slot >= 1
                && *k == data::ItemKind::StonePickaxe
                && w.inventory
                    .uses_left(**slot)
                    .is_none_or(|u| u >= spare_uses)
        })
        .count();
    let carried = w
        .inventory
        .carried
        .is_some_and(|(k, _)| k == data::ItemKind::StonePickaxe);
    i32::try_from(slots).unwrap_or(i32::MAX) + i32::from(carried)
}

/// Whether spare pickaxes are due: fewer than `spare_pickaxes` fresh ones held and the makings
/// of one in the pack (overworld-leg wall 2).
pub fn spares_due(w: &World, rules: &make::SurvivalRules, table_near: bool) -> bool {
    spares_due_under(w, rules, table_near, rules.spare_pickaxes)
}

/// `spares_due` with `need` in place of `spare_pickaxes` (cast first's descent: `DESCENT_SPARES`).
pub fn spares_due_under(
    w: &World,
    rules: &make::SurvivalRules,
    table_near: bool,
    need: i32,
) -> bool {
    need > 0 && fresh_pickaxes(w, rules.spare_uses) < need && pickaxe_makeable(w, table_near)
}

/// fx-ready (#167, docs/problems/lean-gate.md wall 5): the stone pickaxes with spare uses the
/// spare row keeps on cast first's descent: one, made when none is held. Race 49118135773
/// (wall 5's BEFORE): 24 stone pickaxes crafted toward the nether kit between "no second
/// stocking" and a lit portal in 6 bots, 16 of them in rows begun with one with spare uses
/// held (`spare_pickaxes` 2, the row then making up to its 4), two sticks each; the 3 that lit
/// held 0 or 1 log there. The nether-kit row makes its four at the lit portal.
const DESCENT_SPARES: i32 = 1;

/// Tasks the cook phase may begin: planks from five logs, a table and a furnace made and placed,
/// a batch a kind of meat and a log or two gathered are under twenty; the shields' wood and
/// crafts add up to twenty more (race 45354021804 lane 1 gave up at task 41 on its first shield
/// craft, wall 8); sixty leaves each a retry.
const COOK_TASKS: u32 = 60;

/// The goal the cook phase hands the needs planner (overworld-leg wall 4), from what is held:
/// while the coal and planks held burn for less than all the raw meat's cook time, the planks
/// that cover it (crafted from logs; with no log, a gather); then, for the first raw kind, all
/// of it cooked. `None` with nothing raw to cook. This is the cook with the kit's iron pickaxe
/// taken as held (`kit_iron_pickaxe` with uses to spare: none due), as overworld-leg walls 4
/// and 8 test it; the planner calls `cook_goal_with` with the count really held.
pub fn cook_goal(counts: &make::Counts, rules: &make::SurvivalRules) -> Option<make::Row> {
    cook_goal_with(counts, rules, rules.kit_iron_pickaxe)
}

/// Ingots an iron pickaxe takes: its shaped recipe's three, with two sticks (`iron_pickaxe` in
/// the generated recipes; `crates/plan/tests/iron_pickaxe.rs` reads it there).
pub const IRON_PICKAXE_INGOTS: i32 = 3;

/// Iron pickaxes the cook site makes (lava-portal wall 2): under `kit_iron_pickaxe` held with
/// uses to spare (`fresh`), as many as the iron held beyond the kit's ingots (`kit_ingots`, less
/// the shields made) makes, three ingots or raw iron each. Never more than is held: no trip for
/// iron.
pub fn iron_pickaxes_due(counts: &make::Counts, rules: &make::SurvivalRules, fresh: i32) -> i32 {
    let n = |k: data::ItemKind| counts.get(&k).copied().unwrap_or(0).max(0);
    let reserve = (rules.kit_ingots - n(data::ItemKind::Shield)).max(0);
    let beyond = (n(data::ItemKind::IronIngot) + n(data::ItemKind::RawIron) - reserve).max(0);
    (rules.kit_iron_pickaxe - fresh.max(0))
        .max(0)
        .min(beyond / IRON_PICKAXE_INGOTS)
}

/// Fuel ticks an iron pickaxe's sticks are charged: a plank's 300 (two sticks are a plank's
/// craft, or two of the sticks over the reserve the cook counts as fuel; generated fuel table).
const IRON_PICKAXE_STICK_FUEL: i32 = 300;

/// Raw iron the cook smelts with `picks` iron pickaxes made: the kit's ingots (a shield made
/// counts as its ingot) and three for each pickaxe, from what is held.
fn cook_iron(counts: &make::Counts, rules: &make::SurvivalRules, picks: i32) -> i32 {
    let n = |k: data::ItemKind| counts.get(&k).copied().unwrap_or(0);
    (rules.kit_ingots + IRON_PICKAXE_INGOTS * picks
        - n(data::ItemKind::IronIngot)
        - n(data::ItemKind::Shield))
    .clamp(0, n(data::ItemKind::RawIron).max(0))
}

/// The fuel ticks the cook still burns with `picks` iron pickaxes made: every raw piece's cook
/// time, 200 a raw iron smelted, and the shields' planks (six a shield at a plank's 300 ticks, so
/// the wood is held before the hut is closed: wall 11).
fn cook_fuel_need(counts: &make::Counts, rules: &make::SurvivalRules, picks: i32) -> i32 {
    let n = |k: data::ItemKind| counts.get(&k).copied().unwrap_or(0);
    let iron = cook_iron(counts, rules, picks);
    let shields = n(data::ItemKind::Shield);
    eat::raw_held(counts, rules)
        .iter()
        .map(|(_, n, r)| n * i32::try_from(r.ticks).unwrap_or(200))
        .sum::<i32>()
        + iron * 200
        + 6 * 300 * (rules.kit_shields - shields).clamp(0, n(data::ItemKind::IronIngot) + iron)
}

/// The iron pickaxes the cook makes (lava-portal wall 2): those due by the iron held
/// (`iron_pickaxes_due`) that the fuel held or made where the bot stands
/// (`home::fuel_ticks_held`: planks, coal, logs as their planks, sticks over the reserve) burns
/// for beyond the cook without them: the pickaxe's smelts and its sticks. A pickaxe never adds a
/// fuel gather (race 46148925674: four logs covered the meat and the shields exactly, the
/// pickaxe's 600 ticks asked for a fifth, and the cook gave up on a gather with no way).
pub fn iron_pickaxes_fuelled(
    counts: &make::Counts,
    rules: &make::SurvivalRules,
    fresh: i32,
) -> i32 {
    let held = home::fuel_ticks_held(counts);
    (1..=iron_pickaxes_due(counts, rules, fresh))
        .rev()
        .find(|p| cook_fuel_need(counts, rules, *p) + IRON_PICKAXE_STICK_FUEL * p <= held)
        .unwrap_or(0)
}

/// `cook_goal` with `fresh` iron pickaxes held with `spare_uses` left: after the meat, the
/// kit's ingots and an iron pickaxe's (`iron_pickaxes_fuelled`) smelted from raw iron; then the
/// shields; then the pickaxe (lava-portal wall 2).
pub fn cook_goal_with(
    counts: &make::Counts,
    rules: &make::SurvivalRules,
    fresh: i32,
) -> Option<make::Row> {
    let raw = eat::raw_held(counts, rules);
    // The kit's ingots (the shields'), from held raw iron, once the meat is done; a shield made
    // counts as the ingot it took. An iron pickaxe due and fuelled adds its three.
    let ingots = counts.get(&data::ItemKind::IronIngot).copied().unwrap_or(0);
    let shields = counts.get(&data::ItemKind::Shield).copied().unwrap_or(0);
    let pick_more = iron_pickaxes_fuelled(counts, rules, fresh);
    let iron = cook_iron(counts, rules, pick_more);
    // Then the shields themselves, at the cook's table, from the ingots held (overworld-leg
    // wall 8): crafted under the open sky, not at a portal down a mine.
    let shield_more = (rules.kit_shields - shields).clamp(0, ingots.max(0));
    if raw.is_empty() && iron == 0 {
        if shield_more > 0 {
            return Some(make::Row {
                id: "cook-shield".to_owned(),
                needs: Vec::new(),
                provides: vec![(make::Need::parse("item:shield")?, shields + shield_more)],
                holds: Vec::new(),
                spares: Vec::new(),
                wants: Vec::new(),
                act: None,
            });
        }
        if pick_more == 0 {
            return None;
        }
        // The iron pickaxe at the cook's table (lava-portal wall 2): every dig after takes it
        // over a stone one (`data::dig::best_tool`, iron 6 against stone 4).
        let held = counts
            .get(&data::ItemKind::IronPickaxe)
            .copied()
            .unwrap_or(0);
        return Some(make::Row {
            id: "cook-pickaxe".to_owned(),
            needs: Vec::new(),
            provides: vec![(make::Need::parse("item:iron_pickaxe")?, held + pick_more)],
            holds: Vec::new(),
            spares: Vec::new(),
            wants: Vec::new(),
            act: None,
        });
    }
    let need = cook_fuel_need(counts, rules, pick_more);
    let planks = data::generated::tags::item_tag("planks").unwrap_or(&[]);
    let coals = data::generated::tags::item_tag("coals").unwrap_or(&[]);
    let burns = |k: &data::ItemKind| {
        data::generated::fuel::fuel_ticks(*k)
            .and_then(|t| i32::try_from(t).ok())
            .unwrap_or(0)
    };
    // Sticks over the reserve burn too (100 ticks, whatever planks made them: a stick is not in
    // `#non_flammable_wood`), the smelt's own last fuel (`smelt::fuels_held`).
    let sticks_over =
        (counts.get(&data::ItemKind::Stick).copied().unwrap_or(0) - make::STICK_RESERVE).max(0);
    let have: i32 = counts
        .iter()
        .filter(|(k, _)| planks.contains(k) || coals.contains(k))
        .map(|(k, n)| n * burns(k))
        .sum::<i32>()
        + sticks_over * burns(&data::ItemKind::Stick);
    let row = |id: &str, need: make::Need, count: i32| make::Row {
        id: id.to_owned(),
        needs: Vec::new(),
        provides: vec![(need, count)],
        holds: Vec::new(),
        spares: Vec::new(),
        wants: Vec::new(),
        act: None,
    };
    if have < need {
        let plank = burns(&data::ItemKind::OakPlanks).max(1);
        // Warped and crimson wood does not burn (the way home carries its stems): with any held,
        // the fuel row names the planks of a log that burns, so no stem is crafted for fuel.
        let logs = data::generated::tags::item_tag("logs").unwrap_or(&[]);
        let nether_wood = counts
            .iter()
            .any(|(k, n)| *n > 0 && (planks.contains(k) || logs.contains(k)) && burns(k) == 0);
        let burning_log = counts
            .iter()
            .filter(|(k, n)| **n > 0 && logs.contains(k) && burns(k) > 0)
            .filter_map(|(k, _)| {
                k.name()?
                    .strip_suffix("_log")
                    .map(|b| format!("{b}_planks"))
            })
            .find(|p| data::ItemKind::from_name(p).is_some());
        let stick = burns(&data::ItemKind::Stick).max(1);
        let (need_name, held) = match burning_log {
            Some(p) if nether_wood => {
                let held = data::ItemKind::from_name(&p)
                    .and_then(|k| counts.get(&k).copied())
                    .unwrap_or(0);
                (format!("item:{p}"), held)
            }
            // Only nether wood: sticks, crafted from its planks (a warped stem is 8 sticks).
            None if nether_wood => {
                let held = counts.get(&data::ItemKind::Stick).copied().unwrap_or(0);
                let more = (need - have + stick - 1) / stick;
                return Some(row(
                    "cook-fuel",
                    make::Need::parse("item:stick")?,
                    held + more,
                ));
            }
            _ => (
                "tag:planks".to_owned(),
                counts
                    .iter()
                    .filter(|(k, _)| planks.contains(k) && burns(k) > 0)
                    .map(|(_, n)| *n)
                    .sum(),
            ),
        };
        let more = (need - have + plank - 1) / plank;
        return Some(row(
            "cook-fuel",
            make::Need::parse(&need_name)?,
            held + more,
        ));
    }
    let Some((_, n, recipe)) = raw.first().copied() else {
        return Some(row(
            "cook-iron",
            make::Need::parse("item:iron_ingot")?,
            ingots + iron,
        ));
    };
    let cooked = counts.get(&recipe.result).copied().unwrap_or(0);
    let name = recipe.result.name()?;
    Some(row(
        "cook",
        make::Need::parse(&format!("item:{name}"))?,
        cooked + n,
    ))
}

/// Iron pickaxes held (the cursor too) with `spare_uses` or more left, or of unknown wear: those
/// with uses to spare, for `cook_goal_with`.
pub fn fresh_iron_pickaxes(w: &World, spare_uses: i32) -> i32 {
    let kind = data::ItemKind::IronPickaxe;
    let slots = w
        .inventory
        .slots
        .iter()
        .filter(|(slot, (k, _))| {
            **slot >= 1
                && *k == kind
                && w.inventory
                    .uses_left(**slot)
                    .is_none_or(|u| u >= spare_uses)
        })
        .count();
    let carried = w.inventory.carried.is_some_and(|(k, _)| k == kind);
    i32::try_from(slots).unwrap_or(i32::MAX) + i32::from(carried)
}

/// The most of a batch of `count` that `held` items of a fuel burning `fuel_ticks` each cook, at
/// `cook_ticks` an item; the whole batch when no fuel is known (the smelt then says what is
/// missing), and never under one.
pub fn fuel_batch(fuel_ticks: Option<u32>, held: i32, cook_ticks: u32, count: i32) -> i32 {
    let Some(t) = fuel_ticks else {
        return count;
    };
    let burns = i64::from(t) * i64::from(held.max(0));
    let fits = i32::try_from(burns / i64::from(cook_ticks.max(1))).unwrap_or(i32::MAX);
    count.min(fits).max(1)
}

/// Whether a hunt may cut the task running: never a cast, a scoop or a portal's entry, each with
/// a bucket or a frame half done.
pub fn hunt_may_cut(task: &Task) -> bool {
    !matches!(task, Task::Cast(_) | Task::Scoop(_) | Task::Enter(_))
}

/// Whether the portal's food check looks for animals: never once the surface stocking is over
/// (`readied`: it hunted there on its own clock), else under the open sky for `clock` ticks
/// from the first look (overworld-leg wall 3; the review of 2026-11-24: with no clock a bot
/// walked 48-block legs away from its lit portal for the whole run).
pub fn portal_food_look(readied: bool, spent: u64, clock: u64, open_sky: bool) -> bool {
    !readied && open_sky && spent < clock
}

/// The hunger points a portal is entered with: `portal_food`, or the whole reserve when unset.
pub fn portal_food(rules: &make::SurvivalRules) -> i32 {
    if rules.portal_food > 0 {
        rules.portal_food.min(rules.food_reserve)
    } else {
        rules.food_reserve
    }
}

/// The distance and stalls kept for a cast landing: a look that comes no nearer than its best is
/// a stall, counted for that landing whatever was looked at between (the last `LANDINGS_KEPT`).
pub fn landing_stalls(kept: &mut Vec<(Cell, f64, u32)>, aim: Cell, d: f64) -> (f64, u32) {
    let was = kept
        .iter()
        .position(|(c, _, _)| *c == aim)
        .map(|i| kept.remove(i));
    let now = match was {
        Some((_, best, n)) if d >= best - 0.5 => (best, n + 1),
        Some(_) | None => (d, 0),
    };
    kept.push((aim, now.0, now.1));
    if kept.len() > LANDINGS_KEPT {
        kept.remove(0);
    }
    now
}

/// Landings whose stalls are kept: a lava lake offers a handful of sites at once.
const LANDINGS_KEPT: usize = 8;

/// Whether sticks, planks and logs make a crafting table (four planks' worth) and two sticks
/// beyond it: a log is four planks, two planks four sticks (a plank alone none: wall 8).
pub fn wood_makes(sticks: i32, planks: i32, logs: i32) -> bool {
    let planks = planks + 4 * logs;
    planks >= 4 && sticks + 4 * ((planks - 4) / 2) >= 2
}

/// Whether held wood (two sticks' worth) and stone (three) make a stone pickaxe, with a table
/// held or near (blaze wall 8), or the wood for a table held too (wall 19: bots that had left
/// their table dug by hand with four logs in the pack).
pub fn pickaxe_makeable(w: &World, table_near: bool) -> bool {
    let c = held(w);
    let tag = |t: &str| data::generated::tags::item_tag(t).unwrap_or(&[]);
    let sum = |kinds: &[data::ItemKind]| -> i32 {
        c.iter()
            .filter(|(k, _)| kinds.contains(k))
            .map(|(_, n)| *n)
            .sum()
    };
    let table = table_near
        || c.get(&data::ItemKind::CraftingTable).copied().unwrap_or(0) > 0
        || wood_makes(
            sum(&[data::ItemKind::Stick]),
            sum(tag("planks")),
            sum(tag("logs")),
        );
    let stone_kinds = data::generated::tags::item_tag("stone_tool_materials").unwrap_or(&[]);
    let stone: i32 = c
        .iter()
        .filter(|(k, _)| stone_kinds.contains(k))
        .map(|(_, n)| *n)
        .sum();
    table && wood_sticks(w) >= 2 && stone >= 3
}

/// The stone tool materials held (cobblestone and its kin).
fn stone_held(w: &World) -> i32 {
    let kinds = data::generated::tags::item_tag("stone_tool_materials").unwrap_or(&[]);
    held(w)
        .iter()
        .filter(|(k, _)| kinds.contains(k))
        .map(|(_, n)| *n)
        .sum()
}

/// #171: a stone sword makes from the pack: a table at hand or held, a stick (with two more
/// left for a pickaxe) and two stone.
pub fn sword_makeable(w: &World, table_near: bool) -> bool {
    let table = table_near || craft::count(w, data::ItemKind::CraftingTable) > 0;
    table && wood_sticks(w) >= 3 && stone_held(w) >= 2
}

/// Whether a sword with uses left is held (#171).
pub fn holds_sword(w: &World) -> bool {
    let swords = data::generated::tags::item_tag("swords").unwrap_or(&[]);
    w.inventory
        .carried
        .is_some_and(|(k, _)| swords.contains(&k))
        || w.inventory.slots.iter().any(|(slot, (k, _))| {
            *slot >= 1 && swords.contains(k) && w.inventory.uses_left(*slot).is_none_or(|u| u > 0)
        })
}

/// Whether a pickaxe with uses left is held (blaze wall 8).
pub fn holds_pickaxe(w: &World) -> bool {
    let picks = data::generated::tags::item_tag("pickaxes").unwrap_or(&[]);
    // One on the cursor counts, as `held` counts it: a hold brings it back to the hand (blaze.md
    // wall 17: the two disagreed, and the cast paused for a pickaxe the planner saw as made).
    w.inventory.carried.is_some_and(|(k, _)| picks.contains(&k))
        || w.inventory.slots.iter().any(|(slot, (k, _))| {
            *slot >= 1 && picks.contains(k) && w.inventory.uses_left(*slot).is_none_or(|u| u > 0)
        })
}

/// A stone pickaxe's uses: what each pickaxe the held wood and stone make adds to the budget.
const STONE_PICKAXE_USES: i32 = 131;

/// Sticks the held wood makes: a stick each, two a plank, eight a log or stem (clojurecraft's
/// `pupkeep/wood-sticks`).
fn wood_sticks(w: &World) -> i32 {
    let tag = |t: &str| data::generated::tags::item_tag(t).unwrap_or(&[]);
    let (planks, logs) = (tag("planks"), tag("logs"));
    let count = |kinds: &[data::ItemKind]| -> i32 {
        held(w)
            .iter()
            .filter(|(k, _)| kinds.contains(k))
            .map(|(_, n)| *n)
            .sum()
    };
    // fx-ready (ready-wood.md wall 8): planks four sticks a pair, a lone plank none.
    let planks = count(planks) + 4 * count(logs);
    count(&[data::ItemKind::Stick]) + 4 * (planks / 2)
}

/// The digs held: every pickaxe's uses left, and a stone pickaxe's for each one the held wood
/// (two sticks) and stone (three) make, when a table is held or near (clojurecraft's
/// `picks/dig-budget`; blaze wall 7).
pub fn dig_budget(w: &World, table_near: bool) -> i32 {
    let picks = data::generated::tags::item_tag("pickaxes").unwrap_or(&[]);
    let held_uses: i32 = w
        .inventory
        .slots
        .iter()
        .filter(|(slot, (k, _))| **slot >= 1 && picks.contains(k))
        .filter_map(|(slot, _)| w.inventory.uses_left(*slot))
        .sum();
    let c = held(w);
    let table = table_near || c.get(&data::ItemKind::CraftingTable).copied().unwrap_or(0) > 0;
    let stone_kinds = data::generated::tags::item_tag("stone_tool_materials").unwrap_or(&[]);
    let stone: i32 = c
        .iter()
        .filter(|(k, _)| stone_kinds.contains(k))
        .map(|(_, n)| *n)
        .sum();
    let makeable = if table {
        (wood_sticks(w) / 2).min(stone / 3)
    } else {
        0
    };
    held_uses + makeable * STONE_PICKAXE_USES
}

/// What the player holds, by item: window 0's slots from 1 (the grid, armour, inventory,
/// hotbar, offhand) and the cursor; the result slot is not held until taken.
pub fn held(w: &World) -> make::Counts {
    let mut c = make::Counts::new();
    for (slot, (k, n)) in &w.inventory.slots {
        if *slot >= 1 {
            *c.entry(*k).or_default() += *n;
        }
    }
    if let Some((k, n)) = w.inventory.carried {
        *c.entry(k).or_default() += n;
    }
    c
}

/// Is a log in view (a sighting, so seen with an exposed face) at least `min` blocks from
/// `origin` on the plane, reachable or not: whether a landing qualifies for the "reach a log"
/// measure, decided from what the bot could see, never from the world's hidden blocks.
pub fn log_in_view(w: &World, origin: [f64; 3], min: f64) -> bool {
    let (Some(dim), Some(logs)) = (w.dimension.as_ref(), block_tag("logs")) else {
        return false;
    };
    w.memory.log().iter().any(|s| {
        s.dimension == dim.name
            && w.memory
                .latest(&dim.name, s.pos)
                .is_some_and(|l| data::block_of_state(l.state).is_some_and(|k| logs.contains(&k)))
            && ((origin[0] - (f64::from(s.pos.0) + 0.5)).powi(2)
                + (origin[2] - (f64::from(s.pos.2) + 0.5)).powi(2))
            .sqrt()
                >= min
    })
}

/// Water beside the feet or under a cell beside them: a shore, or an island.
/// The nearest cardinal step to a heading in degrees (0 south, 90 west, 180 north, 270 east).
fn heading_dir(heading: f64) -> (i32, i32) {
    #[allow(clippy::cast_possible_truncation)]
    match ((heading / 90.0).round() as i32).rem_euclid(4) {
        1 => (-1, 0),
        2 => (0, -1),
        3 => (1, 0),
        _ => (0, 1),
    }
}

fn wet(w: &World, body: &physics::Body) -> bool {
    let (x, y, z) = path::feet_cell(body.pos);
    [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(dx, dz)| {
        [y, y - 1].iter().any(|y| {
            matches!(
                w.block_at(world::BlockPos::new(x + dx, *y, z + dz)),
                Some(data::BlockKind::Water)
            )
        })
    })
}

/// What the clean flow asks of this tick's choice.
enum Flow {
    /// A task of its own: a climb, or a walk looking for animals.
    Task(Box<Task>),
    /// Work the `stock` row (logs).
    Stock,
    /// Cook the raw meat held (`cook_goal`).
    Cook,
    /// Nothing: the race goes on.
    On,
}

/// Wall 27 of fortress-search (#215): whether the second stocking waits the night out. At dusk
/// or after, short of half the meat stock and nothing to cook (the cook works by night), for the
/// night of `day` only (one night a run: a `waited` day that is not this one is over).
pub fn stock_waits_night(
    dusk: bool,
    pieces: i32,
    stock: i32,
    to_cook: bool,
    waited: Option<i64>,
    day: i64,
) -> bool {
    dusk && pieces < stock / 2 && !to_cook && waited.is_none_or(|d| d == day)
}

/// Blocks a climb to the surface rises per target, and headings refused before it is given up.
const SURFACE_RISE: i32 = 24;
const SURFACE_TRIES: u8 = 8;
/// Blocks (largest axis) from where every heading up was refused before the tries begin again
/// (#193): one chunk's width, so the first steps of the new fan are cut in other rock. Race
/// 47695350599's rs-l00-b01 spent its 8 at (96, 36, 162), then explored at y 10, 40 to 90
/// blocks off, for 25,000 ticks with no climb tried again.
pub const SURFACE_PLACE_SPAN: i32 = 16;
/// Ticks a refused rung's cell is no walk's to lay a ladder in (#193): five minutes, many
/// times the 80 ticks of a walk refused there, short enough that a mob or an item that
/// stood in the way has gone. Race 47777181512's rs-l00-b00 was refused (50, 52, 273) on 40
/// walks in a row.
pub const UNLADDERED_TICKS: u64 = 6000;

/// A place the climb's tries begin again from (#193): `SURFACE_PLACE_SPAN` or more off where
/// they were spent, on the largest axis.
pub fn surface_place_new(spent: Cell, now: Cell) -> bool {
    (now.0 - spent.0)
        .abs()
        .max((now.1 - spent.1).abs())
        .max((now.2 - spent.2).abs())
        >= SURFACE_PLACE_SPAN
}
/// Places the climb to the surface before the cast is tried from, each after a walk away, before
/// the bot goes to the cast as it is (fortress-search.md wall 11): three, a walk of up to 48
/// blocks each, so a pocket, a pool or one bad rock face does not decide the Nether's food.
pub const SURFACE_MOVES: u32 = 3;
/// The scoop's climb's reason, on each of its stairs' notes (fix-scoop): counted in the ledger.
pub const SCOOP_CLIMB_WHY: &str = "no surface water on record under rock: up to the open sky";
/// The wood choice's climb's reason (fx-stall, #174): no log and no explore leg with a way under
/// rock. Counted in the ledger.
pub const WOOD_CLIMB_WHY: &str = "no log and no explore with a way under rock: up to the open sky";
/// The same climb under the open sky (fx-idle, #174): a relocation tried and still no log and no
/// explore leg with a way, so the feet are at the floor of a pit. Counted in the ledger.
pub const WOOD_PIT_WHY: &str =
    "no log and no explore with a way after a relocation, under the sky: stairs up out of the pit";
/// The same climb when the wood explore's reach stays flat (fx-idle, #174). Counted.
pub const WOOD_STUCK_WHY: &str = "the wood explore's legs reach no farther: stairs up and out";
/// Wood legs begun in a row with no farther reach before the climb out: two full turns of the
/// four quarters (race 47686128070's rs-l00-b03 began 90 legs at a reach of 25).
pub const WOOD_FLAT_LEGS: u32 = 8;
/// Blocks over the climb's start the feet stand, under the open sky, before the climb ends: a
/// badlands canyon's walls stood four to six over its floor (why at tick 400, probe
/// 47679719450).
pub const WOOD_CLIMB_RISE: i32 = 6;

/// Logs held, of every kind.
pub fn logs_held(w: &World) -> i32 {
    data::generated::tags::item_tag("logs")
        .map_or(0, |ks| ks.iter().map(|k| craft::count(w, *k)).sum())
}

/// Main slots (9 to 44) kept free: under this a stack of junk is dropped (blaze wall 13: every
/// slot full, digs failed `Uncollected` and the bucket could not be held).
/// Tasks the Nether kit may begin before it is given up: four pickaxes, planks, a table and its
/// placing are seven, so sixteen leaves each a retry.
const KIT_TASKS: u32 = 16;
/// Tasks begun for a shield made in the Nether: a table and a furnace put down, the furnace and
/// the planks crafted, a smelt, the shield and the table dug again are 8; half as many again for
/// a task that fails once.
const SHIELD_TASKS: u32 = 12;
/// Cook rounds after the shield: one a kind of raw meat, the two kinds a real bot carries
/// (the Nether snapshot of race 45194253932: 6 raw beef and 5 raw porkchop).
const SHIELD_COOKS: u32 = 2;
/// Digs begun to take the table along again after the shield; a third failure leaves it.
const SHIELD_CARRIES: u32 = 3;

/// Six since blaze wall 21: the Nether kit's four pickaxes and table had no slot to land in with
/// two, and a dig's drops take the rest.
pub const JUNK_FREE_SLOTS: usize = 6;

/// The window slot that drops what the cursor holds (a click outside the window).
pub const OUTSIDE: i16 = -999;

/// What to click with a stack on the cursor and no main slot free: outside the window when the
/// stack is junk, else the first junk stack's slot (a swap: the junk comes onto the cursor and
/// goes out on the next look). None with an empty cursor, a free slot, or no junk held.
pub fn cursor_step(
    slots: &std::collections::BTreeMap<i16, (data::ItemKind, i32)>,
    carried: Option<(data::ItemKind, i32)>,
    junk: &[(data::ItemKind, i32)],
) -> Option<i16> {
    cursor_step_by(slots, carried, junk, &|_, _| keep::Rank::Surplus)
}

/// `cursor_step` with the swap onto the least needed junk stack by `rank` (issue 77).
pub fn cursor_step_by(
    slots: &std::collections::BTreeMap<i16, (data::ItemKind, i32)>,
    carried: Option<(data::ItemKind, i32)>,
    junk: &[(data::ItemKind, i32)],
    rank: &dyn Fn(data::ItemKind, i32) -> keep::Rank,
) -> Option<i16> {
    let (kind, _) = carried?;
    if (9i16..=44).any(|s| !slots.contains_key(&s)) {
        return None;
    }
    if junk.iter().any(|(j, _)| *j == kind) {
        return Some(OUTSIDE);
    }
    keep::least_needed(slots, junk, rank).map(|(s, _, _)| s)
}

/// The first main or hotbar slot holding an iron armour piece whose own armour slot (5 to 8 of
/// window 0) is empty: the piece a quick move puts on.
pub fn unworn_armour(
    slots: &std::collections::BTreeMap<i16, (data::ItemKind, i32)>,
) -> Option<i16> {
    slots.iter().find_map(|(slot, (k, _))| {
        let to = match k {
            data::ItemKind::IronHelmet => 5,
            data::ItemKind::IronChestplate => 6,
            data::ItemKind::IronLeggings => 7,
            data::ItemKind::IronBoots => 8,
            _ => return None,
        };
        (*slot >= 9 && !slots.contains_key(&to)).then_some(*slot)
    })
}

// >>> pumpkin (issue 80)
/// `unworn_armour`, with the iron helmet left off when `helmet_off` (the carved pumpkin wanted
/// on the head, `Plan::helmet_off`).
pub fn unworn_armour_kept(
    slots: &std::collections::BTreeMap<i16, (data::ItemKind, i32)>,
    helmet_off: bool,
) -> Option<i16> {
    slots.iter().find_map(|(slot, (k, _))| {
        let to = match k {
            data::ItemKind::IronHelmet if !helmet_off => 5,
            data::ItemKind::IronChestplate => 6,
            data::ItemKind::IronLeggings => 7,
            data::ItemKind::IronBoots => 8,
            _ => return None,
        };
        (*slot >= 9 && !slots.contains_key(&to)).then_some(*slot)
    })
}
// <<< pumpkin

/// The main slot to drop, with its kind, when fewer than `JUNK_FREE_SLOTS` are free: the first
/// stack of a junk kind whose drop still leaves that kind's `keep` held. None with room to spare.
pub fn junk_slot(
    slots: &std::collections::BTreeMap<i16, (data::ItemKind, i32)>,
    junk: &[(data::ItemKind, i32)],
) -> Option<(i16, data::ItemKind)> {
    junk_slot_by(slots, junk, &|_, _| keep::Rank::Surplus).map(|(s, k, _)| (s, k))
}

/// `junk_slot` choosing the least needed stack by `rank` (issue 77, `keep::least_needed`),
/// with that rank; one rank for all is the old first-slot order.
pub fn junk_slot_by(
    slots: &std::collections::BTreeMap<i16, (data::ItemKind, i32)>,
    junk: &[(data::ItemKind, i32)],
    rank: &dyn Fn(data::ItemKind, i32) -> keep::Rank,
) -> Option<(i16, data::ItemKind, keep::Rank)> {
    let free = (9i16..=44).filter(|s| !slots.contains_key(s)).count();
    if free >= JUNK_FREE_SLOTS {
        return None;
    }
    keep::least_needed(slots, junk, rank)
}

/// The plan's cast-first default: the compiled switch (config/route.toml).
pub fn cast_first_default() -> bool {
    world::stage::ROUTE_CAST_FIRST
}

/// The plan's armour-after-kit default: the compiled switch (config/route.toml).
pub fn armour_after_kit_default() -> bool {
    world::stage::ROUTE_ARMOUR_AFTER_KIT
}

/// The plan's portal-gate default: the compiled switch (config/route.toml).
pub fn portal_gate_default() -> bool {
    world::stage::ROUTE_PORTAL_GATE
}

/// The race's gear (issue 16): an iron helmet, chestplate and leggings and an iron sword, worn or
/// held.
/// The race's kit before the cast: the gear, a water bucket, an empty bucket and flint and steel.
pub fn kit_made(w: &World) -> bool {
    geared(w)
        && [
            data::ItemKind::WaterBucket,
            data::ItemKind::Bucket,
            data::ItemKind::FlintAndSteel,
        ]
        .iter()
        .all(|k| craft::count(w, *k) >= 1)
}

pub fn geared(w: &World) -> bool {
    // The lean route (config/route.toml): the gate is an iron pickaxe, held now or made before
    // (`world::stage::gear_passed`: a worn-out one is not mined for again).
    if w.lean_route() {
        return world::stage::gear_passed(w);
    }
    [
        data::ItemKind::IronHelmet,
        data::ItemKind::IronChestplate,
        data::ItemKind::IronLeggings,
        data::ItemKind::IronSword,
    ]
    .iter()
    .all(|k| craft::count(w, *k) >= 1)
}

#[cfg(test)]
mod bank_tests {
    use super::*;

    fn at(y: f64) -> World {
        let mut w = World::new();
        w.body = Some(physics::Body {
            pos: [0.5, y, 0.5],
            ..physics::Body::default()
        });
        w
    }

    /// fx-idle (#179): walks into one area that fail (NoPath now as NoProgress) refuse it a
    /// while, then for good at the third; an area apart is its own count. rs-l00-b07's walks to
    /// the logs at (13, 64..67, -111) failed NoPath again and again, each refused 600 ticks.
    #[test]
    fn a_log_area_whose_walks_fail_three_times_is_refused_for_good() {
        let mut p = Plan::new(Aim::Race);
        assert!(!p.stalled_area((13, 64, -111), 100));
        assert!(!p.stalled_area((13, 67, -111), 200));
        assert!(!p.stalled_area((40, 64, -111), 250), "another area");
        assert!(p.refused_now((13, 65, -111), 300));
        assert!(!p.refused_now((13, 65, -111), 100 + 2 * FAILURE_MEMORY_TICKS));
        assert!(p.stalled_area((13, 65, -111), 400));
        assert!(p.refused_now((14, 65, -110), u64::MAX - 1));
    }

    /// fx-stall (#173): after `SWIM_NOWHERE_MAX` swims that ended where they began, a relocation
    /// no longer starts a swim (it returns None and notes it), and one that left the cell resets
    /// the count. With no water loaded `Escape::swim` finds nothing, so the count is all that
    /// is seen here.
    #[test]
    fn swims_that_went_nowhere_are_given_up() {
        let w = at(70.0);
        let mut p = Plan::new(Aim::Race);
        p.swim_from = Some((0, 70, 0));
        p.swim_nowhere = SWIM_NOWHERE_MAX;
        assert!(p.begin_swim(&w, 100, "relocate").is_none());
        assert_eq!(
            p.swim_nowhere, SWIM_NOWHERE_MAX,
            "still counted at the same cell"
        );
        // Far from where the last swim began, the count starts again.
        p.swim_from = Some((40, 70, 0));
        let _ = p.begin_swim(&w, 200, "relocate");
        assert_eq!(p.swim_nowhere, 0);
    }

    /// Issue 259: stairs kept dry only near a target whose stairs were cut into water.
    #[test]
    fn a_water_cut_keeps_the_stairs_nearby_dry() {
        assert!(near_cut((-135, 69, 783), (-132, 783)));
        assert!(near_cut((-135, 69, 783), (-135 + WATER_CUT_NEAR, 783)));
        assert!(!near_cut((-135, 69, 783), (-135 + WATER_CUT_NEAR + 1, 783)));
        let mut p = Plan::new(Aim::Race);
        assert!(p.water_cuts.is_empty());
        p.water_cuts.push((-135, 69, 783));
        assert!(p.water_cuts.iter().any(|c| near_cut(*c, (-132, 783))));
    }

    /// Blaze wall 6: a log 40 blocks over a cave bot's feet, stone over its head, is climbed to.
    #[test]
    fn a_log_far_over_a_roofed_bot_is_climbed_to() {
        assert!(climb_to_log(26, 68, Some(data::BlockKind::Stone)));
    }

    /// Under the open sky or a tree (a tall tree up a hill), or a log near the feet: no stairs.
    #[test]
    fn open_sky_a_tree_or_a_near_log_is_not_climbed_to() {
        assert!(!climb_to_log(72, 84, None));
        assert!(!climb_to_log(72, 84, Some(data::BlockKind::OakLeaves)));
        assert!(!climb_to_log(64, 66, Some(data::BlockKind::Stone)));
    }

    /// With no terrain loaded there is no roof to see: the old way stands.
    #[test]
    fn no_terrain_no_stairs_to_a_log() {
        let mut p = Plan::new(Aim::Race);
        let t = p.stairs_to_log(&at(26.0), (5, 68, -6), 0);
        assert!(t.is_none(), "stairs toward a log with no roof seen: {t:?}");
    }

    /// Blaze wall 9: the pool's bank 22 over a cave bot at y 4, stone overhead, is climbed to;
    /// with no terrain seen there is no roof, so the far pool is walked at as before.
    #[test]
    fn a_far_pool_over_a_roofed_bot_is_climbed_to() {
        assert!(climb_to_log(4, 26, Some(data::BlockKind::Stone)));
        assert!(!climb_to_log(4, 26, None));
        assert!(!roofed_below(&at(4.0), 26));
    }

    /// Blaze-fight wall 1: a held piece whose armour slot is empty is the one put on; a worn kind
    /// and anything that is not armour are left.
    #[test]
    fn held_armour_with_its_slot_empty_is_put_on() {
        use data::ItemKind::{Cobblestone, IronChestplate, IronHelmet, IronLeggings};
        let mut slots = std::collections::BTreeMap::new();
        slots.insert(9, (Cobblestone, 64));
        assert_eq!(unworn_armour(&slots), None);
        slots.insert(17, (IronHelmet, 1));
        slots.insert(18, (IronChestplate, 1));
        assert_eq!(unworn_armour(&slots), Some(17));
        slots.insert(5, (IronHelmet, 1));
        assert_eq!(unworn_armour(&slots), Some(18), "the helmet is worn");
        slots.insert(6, (IronChestplate, 1));
        slots.insert(7, (IronLeggings, 1));
        assert_eq!(unworn_armour(&slots), None);
    }

    /// Blaze wall 13: a full inventory drops a junk stack that leaves its keep; one with room, a
    /// kind not junk, or a drop that would go under the keep is left alone.
    #[test]
    fn a_full_inventory_drops_junk_above_its_keep() {
        use data::ItemKind::{Andesite, Bucket, Cobblestone};
        let junk = [(Cobblestone, 64), (Andesite, 0)];
        let mut slots = std::collections::BTreeMap::new();
        for s in 9i16..=44 {
            slots.insert(s, (Bucket, 1));
        }
        slots.insert(10, (Cobblestone, 64));
        assert_eq!(
            junk_slot(&slots, &junk),
            None,
            "the only cobblestone is the keep"
        );
        slots.insert(11, (Cobblestone, 64));
        assert_eq!(junk_slot(&slots, &junk), Some((10, Cobblestone)));
        slots.insert(9, (Andesite, 12));
        assert_eq!(junk_slot(&slots, &junk), Some((9, Andesite)));
        slots.retain(|s, _| !(20..=24).contains(s));
        assert_eq!(junk_slot(&slots, &junk), Some((9, Andesite)), "five free");
        slots.retain(|s, _| *s != 25);
        assert_eq!(junk_slot(&slots, &junk), None, "six slots free");
    }

    /// Blaze wall 21: every slot full and a pickaxe on the cursor: it is swapped onto a junk
    /// stack's slot, and the junk then on the cursor is dropped outside the window.
    #[test]
    fn a_cursor_stack_with_no_slot_free_is_swapped_for_junk_and_dropped() {
        use data::ItemKind::{Bucket, Cobblestone, StonePickaxe};
        let junk = [(Cobblestone, 64)];
        let mut slots = std::collections::BTreeMap::new();
        for s in 9i16..=44 {
            slots.insert(s, (Bucket, 1));
        }
        slots.insert(12, (Cobblestone, 64));
        slots.insert(13, (Cobblestone, 64));
        let pick = Some((StonePickaxe, 1));
        assert_eq!(cursor_step(&slots, pick, &junk), Some(12));
        assert_eq!(
            cursor_step(&slots, Some((Cobblestone, 64)), &junk),
            Some(OUTSIDE)
        );
        assert_eq!(cursor_step(&slots, None, &junk), None);
        slots.retain(|s, _| *s != 30);
        assert_eq!(cursor_step(&slots, pick, &junk), None, "a slot is free");
    }

    /// Blaze wall 5: a source 20 blocks over the feet is reached by stairs up, not refused.
    #[test]
    fn water_above_the_feet_takes_stairs_up() {
        let mut w = World::new();
        w.body = Some(physics::Body {
            pos: [0.5, 5.0, 0.5],
            ..physics::Body::default()
        });
        let mut p = Plan::new(Aim::Race);
        let t = p.stairs_to_bank(&w, (20, 25, 0), 0);
        assert!(
            matches!(&t, Some(Task::Stairs(s)) if s.up),
            "no stairs up toward water above: {t:?}"
        );
    }
}
