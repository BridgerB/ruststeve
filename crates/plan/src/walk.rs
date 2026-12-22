//! The walk (brain/ruststeve/design/walk-and-watchdog.md): clojurecraft's walk intent, following a
//! route's waypoints and planning again as chunks arrive, with a progress invariant: a walk that
//! stops getting closer fails fast (`NoProgress`) instead of pacing.

use physics::Controls;
use world::{Act, BlockPos, World};

use crate::path::{self, Budget, Cell, Goal, MoveKind, Status};

/// Horizontal distance to a waypoint's centre that reaches it (clojurecraft's `waypoint-reach`).
pub const WAYPOINT_REACH: f64 = 0.35;
/// A waypoint above the feet is jumped for from this close (`jump-near`).
pub const JUMP_NEAR: f64 = 1.3;
/// No waypoint reached for this many ticks: plan again (`stuck-ticks`, 2 s).
pub const STUCK_TICKS: u64 = 40;
/// Plans one walk may make before it fails `NoPath` (`max-replans`).
pub const MAX_REPLANS: u32 = 6;
/// The ticks a walk may take, and more for each waypoint (`walk-timeout-ticks`,
/// `waypoint-ticks`).
pub const WALK_TIMEOUT_TICKS: u64 = 1200;
pub const WAYPOINT_TICKS: u64 = 10;
/// A route to a block ends within this of it (`goal-range`).
pub const GOAL_RANGE: f64 = 3.0;
/// Eye to block centre within which a block is reached (`reach`; the server allows about 4.5).
pub const REACH: f64 = 4.0;
/// A log is reached only from no more than this far below it (`pickup-rise`).
pub const PICKUP_RISE: i32 = 2;
/// The progress invariant: no gain toward the target for this many ticks fails the walk
/// (brain/ruststeve/design/progress-invariants.md). Ten game seconds, well under the issue's
/// "no walk 60 game seconds without progress".
pub const PATIENCE_TICKS: u64 = 200;
/// A gain smaller than this is not progress (a body jittering in place is not getting closer).
pub const PROGRESS_STEP: f64 = 0.25;

/// A far walk's search (docs/problems/nether-walk.md): the expansions it may spend and the weight
/// on its heuristic. Measured on the recorded Nether of race 45194253932 lane 5 at tick 25,140
/// (probe 45336893578): from the portal to the bricks 110 blocks off, weight 2 finds a route in
/// 147,900 expansions (1.8 s), 3 in 35,525, 4 in 12,664 (0.1 s; 222 cells, 163 bridged), 10 in
/// 8,906; with the chunks half loaded a search spends all it is given and finds none.
pub const FAR_NODES: u32 = 40_000;
pub const FAR_WEIGHT: f64 = 4.0;
/// After a far search that found no route the planner runs no other for this long: ten seconds
/// (a bot just through a portal has half its chunks, and a search then finds none).
pub const FAR_RETRY_TICKS: u64 = 200;
/// After a far route was found, the least ticks before the planner searches the next.
pub const FAR_AGAIN_TICKS: u64 = 20;
/// Where feet rest on soul sand, over its cell's floor line (its collision box's top).
pub const SOUL_SAND_TOP: f64 = 0.875;
/// Waypoints ahead a far walk watches for a mob to keep clear of.
pub const SHUN_AHEAD: usize = 12;
/// Ticks between two clicks laying one bridge block: the block update arrives in a tick or two.
pub const PLACE_EVERY_TICKS: u64 = 6;
/// Clicks for one bridge block before the walk fails.
pub const MAX_PLACE_TRIES: u32 = 8;
/// The ticks a walk may take more for each cell it bridges (hold the block, click, step).
pub const BRIDGE_TICKS: u64 = 40;
/// Laying a block, the body stays this near the centre of the block it stands on.
pub const BRIDGE_STAND: f64 = 0.45;
/// 72b: where the body stands to lay a ladder in its own cell: this far from the cell's centre,
/// away from the wall, within `LADDER_STAND_REACH`. The ladder's box is the 3/16 against the wall
/// and the server refuses a block whose box meets the body (`BlockItem.canPlace`): a body 0.3 wide
/// either side clears it with its centre no nearer the wall than the cell's centre.
pub const LADDER_STAND_OFF: f64 = 0.15;
pub const LADDER_STAND_REACH: f64 = 0.12;
/// Ticks a body on a rung may spend stepping off the wall for the rung over it before it clicks
/// anyway (#193): at a sneak's pace on a ladder 0.35 to the stand takes well under a second.
pub const LADDER_HEAD_STAND_TICKS: u64 = 40;

/// Brick columns within the nine 16-block squares round a brick that make it part of a fortress's
/// body and not a lone pillar: a corridor five wide crossing three squares is 240; the pillar in
/// the lava sea the first far walks ended at ((58 to 66, 95 to 104) of race 45337580375) is 60.
pub const BODY_COLUMNS: usize = 200;

/// The first of `bricks` (nearest first) that stands in a fortress's body: `BODY_COLUMNS` brick
/// columns in the nine 16-block squares round it. A far walk prefers it to a nearer lone pillar,
/// which is `fortress` met on a spot with lava all round (docs/problems/nether-walk.md).
pub fn brick_in_the_body(bricks: &[Cell]) -> Option<Cell> {
    use std::collections::{BTreeMap, BTreeSet};
    let mut squares: BTreeMap<(i32, i32), BTreeSet<(i32, i32)>> = BTreeMap::new();
    for (x, _, z) in bricks {
        squares
            .entry((x >> 4, z >> 4))
            .or_default()
            .insert((*x, *z));
    }
    let mut counted: BTreeMap<(i32, i32), usize> = BTreeMap::new();
    bricks.iter().copied().find(|(x, _, z)| {
        let at = (x >> 4, z >> 4);
        *counted.entry(at).or_insert_with(|| {
            (-1..=1)
                .flat_map(|dx| (-1..=1).map(move |dz| (at.0 + dx, at.1 + dz)))
                .map(|k| squares.get(&k).map_or(0, BTreeSet::len))
                .sum()
        }) >= BODY_COLUMNS
    })
}

/// Is there rock under the feet to tunnel into: a full block under them with a full block under
/// that (a causeway is one block thick over lava or air), and no lava at the door. Where there
/// is not, the fortress leg takes the far walk before the tunnel.
pub fn rock_to_tunnel(w: &World, (x, y, z): Cell) -> bool {
    let full = |c: Cell| {
        w.block_at(BlockPos::new(c.0, c.1, c.2))
            .and_then(data::generated::shapes::collision)
            == Some(data::types::Collision::Full)
    };
    // The block two under is read only when it shows a face (no X-ray): hidden, it is taken
    // for rock; a causeway's lava or air under it is open to the sea beside.
    let under = (x, y - 2, z);
    full((x, y - 1, z))
        && (full(under) || !crate::escape::exposed(w, under))
        && crate::escape::lava_door_at(w, (x, y, z)).is_none()
}

/// Why a task failed: data, for recovery and for the case file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Failure {
    /// No route, or the replans ran out.
    NoPath,
    /// The progress invariant: no gain for `PATIENCE_TICKS`.
    NoProgress,
    /// Over its deadline.
    Deadline,
    /// The body is gone (a dimension change, a death).
    TargetLost,
}

/// How a task stands after a tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum TaskStatus {
    Running,
    Done,
    Failed(Failure),
}

/// What ends a walk: within reach of a block (a log), or at its route's goal (exploring).
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Arrive {
    Reach,
    Goal,
}

/// A walk in progress. The target is held until the walk ends, never re-chosen per tick.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Walk {
    pub target: Cell,
    pub goal: Goal,
    pub arrive: Arrive,
    pub waypoints: Option<Vec<Cell>>,
    pub at: usize,
    pub route: Option<Status>,
    pub replans: u32,
    pub started: u64,
    /// The last tick a waypoint was reached (or the route planned).
    pub best_tick: u64,
    /// The progress invariant's state: the nearest the walk has come, when, and the longest it
    /// went without gaining.
    pub best_distance: f64,
    pub best_distance_at: u64,
    pub longest_stall: u64,
    /// What its searches spent.
    pub expanded: u64,
    /// The route's moves and the bridge in hand (boxed: a walk sits inside other tasks' enums).
    #[serde(default)]
    pub more: Box<More>,
}

/// Whether a waypoint reached resets the progress invariant's clock: on a found route only, for
/// a far walk or one that asked for it (`More::by_route`). The invariant measures the straight
/// distance to the target, and a found route through a cave leads away from it before it comes
/// back: race 50910130417's rs-l00-b00 walked 29 blocks of its route to its own lit portal, 110
/// off, in 200 ticks, the straight distance grew, and the walk failed `NoProgress` 12 times.
pub fn waypoint_is_progress(far: bool, by_route: bool, route: Option<Status>) -> bool {
    (far || by_route) && route == Some(Status::Found)
}

/// What a walk keeps beyond clojurecraft's: its route's moves, and its bridging.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct More {
    /// The move that reaches each waypoint (`MoveKind::Bridge` lays its floor first), and the
    /// cell the route was searched from.
    pub kinds: Vec<MoveKind>,
    pub from: Option<Cell>,
    /// A far walk: its searches spend `FAR_NODES` at `FAR_WEIGHT`.
    pub far: bool,
    /// A waypoint reached on a found route is progress, as on a far walk, with the walk's own
    /// search and moves otherwise (`waypoint_is_progress`; the way back to a lit portal,
    /// config/route.toml `enter_by_route`).
    #[serde(default)]
    pub by_route: bool,
    /// Bridge blocks laid, the last click and the clicks sent for the block in hand.
    pub placed: u32,
    pub place_tick: u64,
    pub place_tries: u32,
    /// The floor cell being laid.
    pub laying: Option<Cell>,
    /// Acts to send and notes to write, taken by the planner each tick (`take_out`).
    pub acts: Vec<Act>,
    pub said: Vec<(String, String)>,
    /// A heading's leg (docs/problems/heading.md): the blocks a far walk keeps unspent before it
    /// may bridge (`None`: `path::BRIDGE_RESERVE`; `i64::MAX`: never), and the cells its
    /// searches never enter (the heading's cut cells behind the feet).
    #[serde(default)]
    pub keep: Option<i64>,
    #[serde(default)]
    pub blocked: std::collections::BTreeSet<Cell>,
    /// A plain walk that still keeps clear of the mobs a far route shuns (`path::shun_radius`):
    /// issue 18c's travel at no-heal health (race 45531575517: three bots on plain walks met
    /// piglins and a hoglin, 5.2 a blow, and died in two).
    #[serde(default)]
    pub shun: bool,
    // >>> overland (Q4, issue 19e): a far walk that may bridge over water (a river).
    #[serde(default)]
    pub water: bool,
    /// Seagrass and kelp are water to this walk's searches (`path::Cells::wet_plants`).
    #[serde(default)]
    pub wet_plants: bool,
    // <<< overland
    /// Ticks this walk held sneak at a lava edge (`lava_edge`), and whether it said so.
    #[serde(default)]
    pub sneak_ticks: u64,
    #[serde(default)]
    pub sneak_said: bool,
    /// Whether this walk noted climbable cells refused over a long drop (fortress-search wall 28).
    #[serde(default)]
    pub hang_said: bool,
    /// This tick's move was step by step (a bridge laid, a sneak at an edge): it keeps walking,
    /// and the pace gate says why (`sprint::Step`, issue 56). Cleared each tick.
    #[serde(default)]
    pub step: Option<crate::sprint::Step>,
    // >>> strafe (70): a move while looking elsewhere (`plan::moves`).
    /// A point the eyes hold while the walk moves (a dodge's dragon or fireball, a retreat's
    /// foe): the walk goes the same way with the keys `moves::hold` gives. `None`: the walk faces
    /// where it goes, as it always did.
    #[serde(default)]
    pub look: Option<[f64; 3]>,
    /// The hold this tick's move was made with, while `look` is set (the caller's ledger note).
    #[serde(default)]
    pub held: Option<crate::moves::Hold>,
    // <<< strafe
    /// This walk has held jump in water to swim (issue 71), and said so once.
    #[serde(default)]
    pub swam: bool,
    /// This walk has climbed a ladder or vine (issue 72), and said so once.
    #[serde(default)]
    pub climbed: bool,
    /// Ladders this walk laid up a wall (72b), each said in the ledger.
    #[serde(default)]
    pub ladders_laid: u32,
    /// The rung over the feet the body last stood off its wall for, and the tick it began
    /// (#193): said once a rung, given up after `LADDER_HEAD_STAND_TICKS`.
    #[serde(default)]
    pub head_stand: Option<(Cell, u64)>,
    /// Rungs refused on this or an earlier walk (#193, `Plan::unladdered`): its cells lay none
    /// there; and the rung this walk was refused, for the planner to keep.
    #[serde(default)]
    pub no_ladder: std::collections::BTreeSet<Cell>,
    #[serde(default)]
    pub refused_rung: Option<Cell>,
    /// Cells where arrows hit the bot lately (#175, `Plan::shot_cells`): the walk's routes keep
    /// `shot::SHOT_RADIUS` from each. Empty: the route is what it was.
    #[serde(default)]
    pub shot: Vec<Cell>,
}

/// How far a body's feet may be from a water waypoint's floor line and have reached it
/// (issue 71): swimming with jump held, the feet bob from under the surface cell's floor line
/// to about half a block over it.
pub const SWIM_REACH: f64 = 1.0;

/// Is the block at `c` water (issue 71)?
fn water_at(w: &World, (x, y, z): Cell) -> bool {
    w.block_at(BlockPos::new(x, y, z)) == Some(data::BlockKind::Water)
}

/// A side of `feet` drops to lava: the cell beside its floor is lava, or open with lava within
/// `LAVA_DROP` under it. Walking or bridging there, the walk sneaks: the server keeps a sneaking
/// player from moving off an edge (`physics::back_off_from_edge`), its own step or a knock-back
/// (race 45742350492 lane 3 stepped off its own bridge over the lava sea at (144, 33, 188) and
/// burned to death: in the Nether nothing puts the fire out, so a touch of lava is a death).
pub fn lava_edge(cells: &mut path::Cells, feet: Cell) -> bool {
    [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(dx, dz)| {
        let c = (feet.0 + dx, feet.1 - 1, feet.2 + dz);
        match cells.at(c) {
            path::Class::Lava => true,
            path::Class::Clear => {
                (1..=LAVA_DROP).any(|d| cells.at((c.0, c.1 - d, c.2)) == path::Class::Lava)
            }
            path::Class::Solid
            | path::Class::Water
            | path::Class::Awkward
            | path::Class::Unknown => false,
        }
    })
}

/// A side open this far down to lava is a lava edge (the rails' `home::RAIL_DROP`: a fall onto
/// ground is a block or two, not a death).
pub const LAVA_DROP: i32 = 8;

fn horizontal(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

fn centre((x, y, z): Cell) -> [f64; 3] {
    [f64::from(x) + 0.5, f64::from(y) + 0.5, f64::from(z) + 0.5]
}

/// The block at `target` is within `REACH` of the eye of a body standing in `feet`.
pub fn in_reach_from(feet: Cell, target: Cell) -> bool {
    let eye = [
        f64::from(feet.0) + 0.5,
        f64::from(feet.1) + physics::EYE_HEIGHT,
        f64::from(feet.2) + 0.5,
    ];
    let c = centre(target);
    (0..3).map(|i| (eye[i] - c[i]).powi(2)).sum::<f64>().sqrt() <= REACH
}

/// Yaw toward a point, Notchian (south 0, west +90): clojurecraft's `physics/look-at`.
pub fn yaw_to(from: [f64; 3], to: [f64; 3]) -> f64 {
    let (dx, dz) = (to[0] - from[0], to[2] - from[2]);
    (-dx).atan2(dz).to_degrees()
}

/// The look from an eye to a point (issue 14a: a bucket is used along it): the yaw, and the
/// pitch in Notchian degrees, down positive (`calculateViewVector`'s inverse).
pub fn look_at(eye: [f64; 3], to: [f64; 3]) -> (f64, f32) {
    let (dx, dy, dz) = (to[0] - eye[0], to[1] - eye[1], to[2] - eye[2]);
    let flat = (dx * dx + dz * dz).sqrt();
    #[allow(clippy::cast_possible_truncation)]
    let pitch = (-dy.atan2(flat).to_degrees()) as f32;
    (yaw_to(eye, to), pitch)
}

/// The feet under this height with no open sky over them are deep underground: plain walks there
/// shun shooters and creepers (`Walk::shuns`). Sea level is 63; caves, ore and the deepslate
/// are under 50.
pub const DEEP_Y: f64 = 50.0;

/// Whether the feet are deep underground: under `DEEP_Y` and not in the open.
pub fn deep(w: &World) -> bool {
    w.body.is_some_and(|b| b.pos[1] < DEEP_Y) && !world::stage::open_sky(w)
}

impl Walk {
    pub fn new(target: Cell, goal: Goal, arrive: Arrive, tick: u64) -> Self {
        Self {
            target,
            goal,
            arrive,
            waypoints: None,
            at: 0,
            route: None,
            replans: 0,
            started: tick,
            best_tick: tick,
            best_distance: f64::MAX,
            best_distance_at: tick,
            longest_stall: 0,
            expanded: 0,
            more: Box::default(),
        }
    }

    /// A walk to a place far off (a fortress seen 110 blocks away): to within `range` of
    /// `target`, its route searched with `FAR_NODES` at `FAR_WEIGHT`, bridging where the search
    /// may. Arrives at the goal.
    pub fn far(target: Cell, range: f64, tick: u64) -> Self {
        let mut walk = Self::new(
            target,
            Goal::Near { pos: target, range },
            Arrive::Goal,
            tick,
        );
        walk.more.far = true;
        walk
    }

    /// A far walk to any goal (an explore's `Goal::Afar`, a spawner's `Goal::Near`): as `far`,
    /// for the planner's other legs. Start it only when `route_now` answers a found route, and
    /// run it as `Task::Explore`: the planner sends its acts and writes its notes there.
    pub fn far_to(target: Cell, goal: Goal, tick: u64) -> Self {
        let mut walk = Self::new(target, goal, Arrive::Goal, tick);
        walk.more.far = true;
        walk
    }

    /// The acts and notes this tick left, for the planner to send and write.
    pub fn take_out(&mut self) -> (Vec<Act>, Vec<(String, String)>) {
        (
            std::mem::take(&mut self.more.acts),
            std::mem::take(&mut self.more.said),
        )
    }

    /// The kind of move this tick for the pace gate (`sprint`): a step-by-step move if one was
    /// made, else `plain` (a walk's or an explore's).
    pub fn pace(&self, plain: crate::sprint::Pace) -> crate::sprint::Pace {
        match self.more.step {
            Some(s) => crate::sprint::Pace::Step(s),
            None => plain,
        }
    }

    /// Blocks still to go along the route from `pos` (straight to the target once it is walked
    /// out): what the pace gate's food budget is read against.
    pub fn left(&self, pos: [f64; 3]) -> f64 {
        let ahead = self
            .waypoints
            .as_ref()
            .and_then(|w| w.get(self.at..))
            .unwrap_or_default();
        let mut from = pos;
        let mut sum = 0.0;
        for c in ahead.iter().chain(ahead.is_empty().then_some(&self.target)) {
            let to = centre(*c);
            sum += horizontal(from, to);
            from = to;
        }
        sum
    }

    /// The bridge cells the route still has ahead.
    pub fn bridges_ahead(&self) -> usize {
        self.more
            .kinds
            .iter()
            .skip(self.at)
            .filter(|k| **k == MoveKind::Bridge)
            .count()
    }

    /// A walk to beside a block to dig (issue 10): where its drop falls within the pickup box,
    /// a neighbouring column (diagonals too) with the block at the feet's height or up to
    /// `PICKUP_RISE` above (clojurecraft's `:pickup` goal). Arrives at the goal.
    pub fn to_dig(target: Cell, tick: u64) -> Self {
        Self::new(
            target,
            Goal::Pickup {
                pos: target,
                range: path::DIAGONAL_COST,
                rise: PICKUP_RISE,
            },
            Arrive::Goal,
            tick,
        )
    }

    /// A walk to within reach of a block (a log): its route ends within `GOAL_RANGE`.
    pub fn to_block(target: Cell, tick: u64) -> Self {
        Self::new(
            target,
            Goal::Reach {
                pos: target,
                range: GOAL_RANGE,
                rise: PICKUP_RISE,
            },
            Arrive::Reach,
            tick,
        )
    }

    fn arrived(&self, w: &World, pos: [f64; 3]) -> bool {
        match self.arrive {
            Arrive::Reach => {
                let eye = [pos[0], pos[1] + physics::EYE_HEIGHT, pos[2]];
                let c = centre(self.target);
                let d =
                    ((eye[0] - c[0]).powi(2) + (eye[1] - c[1]).powi(2) + (eye[2] - c[2]).powi(2))
                        .sqrt();
                d <= REACH && path::reach_rise(pos[1].floor() as i32, self.target.1, PICKUP_RISE)
            }
            Arrive::Goal => self.goal.done(path::stand_cell(w, pos)),
        }
    }

    fn deadline(&self) -> u64 {
        // Sneaking goes at 0.3 of a walk (`physics::SNEAKING_SPEED`): its ticks are added back.
        self.more.sneak_ticks
            + WALK_TIMEOUT_TICKS
            + WAYPOINT_TICKS * self.waypoints.as_ref().map_or(0, |w| w.len() as u64)
            + BRIDGE_TICKS
                * self
                    .more
                    .kinds
                    .iter()
                    .filter(|k| **k == MoveKind::Bridge)
                    .count() as u64
    }

    /// Plan the route now and say whether the target is walkable (clojurecraft's `walkable?`):
    /// the route is found, or it ends short only because the target's column is not loaded yet
    /// (the walk plans again as chunks arrive). A partial route toward a loaded target is not a
    /// way: a log seen down a cave or up a cliff is not walked at. A walk with no way is never
    /// started (the churn invariant).
    pub fn route_now(&mut self, w: &World, tick: u64) -> bool {
        let Some(body) = w.body else {
            return false;
        };
        self.route(w, body.pos, tick);
        let loaded = w.columns.contains_key(
            &world::BlockPos::new(self.target.0, self.target.1, self.target.2).chunk(),
        );
        match self.route {
            Some(Status::Found) => true,
            // An explore only needs ground to cover: any route with waypoints, the progress
            // invariant failing it if it paces.
            Some(Status::Partial | Status::None) => {
                (!loaded || self.arrive == Arrive::Goal)
                    && self.waypoints.as_ref().is_some_and(|w| !w.is_empty())
            }
            None => false,
        }
    }

    /// A route the search ran out of ground for (`Status::None`: every cell the bot can stand on
    /// from here was tried) whose end is still out of `REACH` of the target: walking it gains
    /// nothing a dig could use. Judge race 46231410438 (lane 0, rs-l00-b00 at 8240): a walk to
    /// iron 24 up ended 13 blocks short, pulled the bot back up its staircase and failed `NoPath`.
    pub fn enclosed_short(&self) -> bool {
        self.route == Some(Status::None) && !self.ends_in_reach()
    }

    /// The route's last cell (the feet there) has the target within `REACH` of the eye.
    pub fn ends_in_reach(&self) -> bool {
        let end = self
            .waypoints
            .as_ref()
            .and_then(|w| w.last().copied())
            .or(self.more.from);
        end.is_some_and(|e| in_reach_from(e, self.target))
    }

    fn route(&mut self, w: &World, pos: [f64; 3], tick: u64) {
        let (nodes, weight) = if self.more.far {
            (FAR_NODES, FAR_WEIGHT)
        } else {
            (Budget::Far.expansions(), 1.0)
        };
        // The cells it never enters are read by its searches only (a route's waypoints are
        // checked every tick, and a heading's cut set runs to thousands of cells).
        let cells = if self.more.blocked.is_empty() {
            self.cells(w)
        } else {
            self.cells(w).blocking(self.more.blocked.clone())
        };
        if !self.more.water
            && crate::craft::count(w, data::ItemKind::Ladder) > 0
            && !crate::cover::shooters(w).is_empty()
        {
            self.more.said.push((
                "walk: no ladders under a shooter".to_owned(),
                format!("{} shooters in range", crate::cover::shooters(w).len()),
            ));
        }
        let mut r = path::plan_over(cells, path::feet_cell(pos), &self.goal, nodes, weight);
        self.expanded += u64::from(r.expanded);
        // Fortress-search wall 28 (#264): a climb over a long drop is no node; said once a walk.
        if r.hang_refused > 0 && !self.more.hang_said {
            self.more.hang_said = true;
            self.more.said.push((
                "walk: no hold on a climb over a drop".to_owned(),
                format!(
                    "{} climbable cells with no floor within {} under their foot; the route goes round",
                    r.hang_refused,
                    path::HANG_DROP
                ),
            ));
        }
        // 72b: a route lays no more ladders than are held (the search does not count them):
        // one that would is searched again with none.
        let ladders = r.kinds.iter().filter(|k| **k == MoveKind::Ladder).count();
        let held = crate::craft::count(w, data::ItemKind::Ladder).max(0) as usize;
        if ladders > 0 {
            // Each rung but the route's first lays one; the first may lay two (the feet's cell).
            if ladders + 1 > held {
                let none = self.cells(w).laddering(0);
                let none = if self.more.blocked.is_empty() {
                    none
                } else {
                    none.blocking(self.more.blocked.clone())
                };
                r = path::plan_over(none, path::feet_cell(pos), &self.goal, nodes, weight);
                self.expanded += u64::from(r.expanded);
                self.more.said.push((
                    "walk: route lays too many ladders".to_owned(),
                    format!("{ladders} rungs and {held} held: planned again with none"),
                ));
            } else {
                self.more.said.push((
                    "walk: route lays ladders".to_owned(),
                    format!(
                        "{ladders} rungs of {}; {:?}; {held} held",
                        r.waypoints.len(),
                        r.status
                    ),
                ));
            }
        }
        // A reach walk's goal is its arrival's rule (`Goal::Reach`): a found route that ends
        // where the arrival cannot hold is a bug of the goal, said if it ever comes.
        if self.arrive == Arrive::Reach
            && r.status == Status::Found
            && let Some(end) = r.waypoints.last()
            && !path::reach_rise(end.1, self.target.1, PICKUP_RISE)
        {
            self.more.said.push((
                format!("walk: route end {end:?} under its block"),
                format!("{:?} more than {PICKUP_RISE} over it", self.target),
            ));
        }
        // Issue 71: a route that does not reach its goal never ends in water when it starts on
        // dry ground or passes any: it is cut back to its last dry node (a bot does not swim out
        // to wait for chunks; bot::escape's pit test went back into the pit it had left). One
        // all in water is kept: a bot in spread water still moves (wall 33).
        let mut cells = self.cells(w);
        let mut wet = |c: Cell| cells.wadeable(c) || cells.swimmable(c);
        let dry_from = r.from.is_some_and(|c| !wet(c));
        let dry_on = r.waypoints.iter().any(|c| !wet(*c));
        if r.status != Status::Found && (dry_from || dry_on) {
            let before = r.waypoints.len();
            while r.waypoints.last().is_some_and(|c| wet(*c)) {
                r.waypoints.pop();
                r.kinds.pop();
            }
            if r.waypoints.len() < before {
                self.more.said.push((
                    "walk: partial route cut back out of water".to_owned(),
                    format!("{before} cells to {}; {:?}", r.waypoints.len(), r.status),
                ));
            }
        }
        // Issue 72: a route that does not reach its goal never ends hung on a ladder or vine: it is
        // cut back to its last node with a floor (race 46927370190: jungle bots climbed vines
        // toward canopy logs on partial routes of one climb, then failed NoPath hanging there).
        let mut hung = |c: Cell| cells.hangable(c) && !cells.standable(c);
        if r.status != Status::Found && r.waypoints.last().is_some_and(|c| hung(*c)) {
            let before = r.waypoints.len();
            while r.waypoints.last().is_some_and(|c| hung(*c)) {
                r.waypoints.pop();
                r.kinds.pop();
            }
            self.more.said.push((
                "walk: partial route cut back off a climb".to_owned(),
                format!("{before} cells to {}; {:?}", r.waypoints.len(), r.status),
            ));
        }
        // Issue 72: a route up or down a ladder or vine says how many cells it climbs.
        let climbs = r.kinds.iter().filter(|k| **k == MoveKind::Climb).count();
        if climbs > 0 {
            self.more.said.push((
                "walk: route climbs".to_owned(),
                format!("{climbs} cells of {}; {:?}", r.waypoints.len(), r.status),
            ));
        }
        // Issue 71: a route through water says how much it wades and swims.
        let wade = r.waypoints.iter().filter(|c| cells.wadeable(**c)).count();
        let swim = r.waypoints.iter().filter(|c| cells.swimmable(**c)).count();
        if wade + swim > 0 {
            self.more.said.push((
                "walk: route through water".to_owned(),
                format!(
                    "{wade} cells waded, {swim} swum of {}; {:?}",
                    r.waypoints.len(),
                    r.status
                ),
            ));
        }
        self.waypoints = Some(r.waypoints);
        self.more.kinds = r.kinds;
        self.more.from = r.from;
        self.more.laying = None;
        self.more.place_tries = 0;
        // A far search is dear: each one after the first is written down with what it spent.
        if self.more.far && self.replans > 0 {
            self.more.said.push((
                "far route planned again".to_owned(),
                format!(
                    "{:?}, {} cells, {} expansions; plan {} of {MAX_REPLANS}",
                    r.status,
                    self.waypoints.as_ref().map_or(0, Vec::len),
                    r.expanded,
                    self.replans + 1
                ),
            ));
        }
        self.route = Some(r.status);
        self.at = 0;
        self.replans += 1;
        self.best_tick = tick;
    }

    /// Issue 73c: the route's longest run of swum cells, as a boat would cross it: the node
    /// before the run (where the bot stands to put a boat on), the run's first cell (the water
    /// surface), the first node after it (the far side), and the run's length. `None` with no
    /// route, no swum cell, a run that starts the route with no dry node before it, or a run
    /// that ends the route (no far side on it). Only the walker's cells are read (no X-ray).
    pub fn swim_run(&self, w: &World) -> Option<(Cell, Cell, Cell, usize)> {
        let wps = self.waypoints.as_ref()?;
        let mut cells = self.cells(w);
        let swum: Vec<bool> = wps.iter().map(|c| cells.swimmable(*c)).collect();
        let mut best: Option<(usize, usize)> = None;
        let mut i = 0;
        while i < swum.len() {
            if !swum[i] {
                i += 1;
                continue;
            }
            let j = (i..swum.len()).find(|k| !swum[*k]).unwrap_or(swum.len());
            if best.is_none_or(|(a, b)| j - i > b - a) {
                best = Some((i, j));
            }
            i = j;
        }
        let (i, j) = best?;
        let shore = match i.checked_sub(1) {
            Some(k) => *wps.get(k)?,
            None => self.more.from.filter(|c| !cells.swimmable(*c))?,
        };
        Some((shore, *wps.get(i)?, *wps.get(j)?, j - i))
    }

    /// Whether this walk keeps clear of the mobs `path::shun_radius` names: set on it, or any plain
    /// walk deep underground (#175: seven of eight bots from one prewall crossed a cave full of
    /// creepers and skeletons on a walk to a log and died in 3,000 to 4,000 ticks).
    fn shuns(&self, w: &World) -> bool {
        self.more.shun
            || deep(w)
            || !self.more.shot.is_empty()
            || !crate::shot::crowd_seen(w).is_empty()
    }

    /// The cells this walk reads: a far walk's bridge and shun, with its own keep.
    fn cells<'a>(&self, w: &'a World) -> path::Cells<'a> {
        let cells = match (self.more.far, self.more.keep) {
            (true, keep) if self.more.water => {
                path::Cells::far_over_water(w, keep.unwrap_or(path::BRIDGE_RESERVE))
            }
            (false, _) if self.shuns(w) => path::Cells::far_keeping(w, i64::MAX),
            (false, _) => path::Cells::new(w),
            (true, None) => path::Cells::far(w),
            (true, Some(keep)) => path::Cells::far_keeping(w, keep),
        };
        // Issue 71: every walk may wade and swim (docs/problems/swim.md), but an overland leg
        // that bridges a river, which lays its way over the water as it always has.
        let cells = cells.wet_plants(self.more.wet_plants);
        if self.more.water {
            cells
        } else {
            // #175: and no route enters a band where arrows landed (`shot::bands`).
            let cells = cells.shunning(
                &crate::shot::bands(w, &self.more.shot),
                crate::shot::SHOT_RADIUS,
            );
            // #171: nor within `CROWD_MOB_RADIUS` of a zombie of a crowd in view.
            let cells =
                cells.shunning_mobs(&crate::shot::crowd_seen(w), crate::shot::CROWD_MOB_RADIUS);
            // 72b: no rung is laid with a skeleton or a piglin in bow range. A bot on a ladder
            // climbs one rung a few ticks and cannot fight back: race 47071064151's
            // rs-l00-b08 laid six rungs in 500 ticks under one skeleton, every walk ending
            // NoPath, and was shot from 20 to 0.
            let held = if crate::cover::shooters(w).is_empty() {
                crate::craft::count(w, data::ItemKind::Ladder)
            } else {
                0
            };
            cells
                .wading()
                .laddering(held)
                .unladdering(self.more.no_ladder.clone())
        }
    }

    /// A far walk's own reason to plan again: a mob its route keeps clear of (`path::SHUN_KINDS`)
    /// has come within its radius of the next `SHUN_AHEAD` waypoints.
    fn foe_ahead(&self, w: &World) -> bool {
        if !self.more.far && !self.shuns(w) {
            return false;
        }
        let cells = self.cells(w);
        let from = self.more.from.unwrap_or(self.target);
        self.waypoints
            .as_ref()
            .and_then(|wps| wps.get(self.at..))
            .unwrap_or_default()
            .iter()
            .take(SHUN_AHEAD)
            .any(|c| cells.shunned(*c, from))
    }

    /// clojurecraft's `route-stale?`: a waypoint ahead can no longer be stood on, no waypoint
    /// reached for `STUCK_TICKS`, or a short route walked out.
    fn stale(&self, w: &World, tick: u64) -> bool {
        let Some(wps) = &self.waypoints else {
            return true;
        };
        let ahead = wps.get(self.at..).unwrap_or_default();
        let mut cells = self.cells(w);
        self.foe_ahead(w)
            || ahead.iter().enumerate().any(|(i, c)| {
                let kind = self
                    .more
                    .kinds
                    .get(self.at + i)
                    .copied()
                    .unwrap_or(MoveKind::Walk);
                !cells.usable(*c, kind)
            })
            || tick.saturating_sub(self.best_tick) > STUCK_TICKS
            || (ahead.is_empty() && self.route != Some(Status::Found))
    }

    // >>> strafe (70)
    /// Hold the eyes on `point` while walking (`More::look`); `None` lets go.
    pub fn look_at(&mut self, point: Option<[f64; 3]>) {
        self.more.look = point;
    }

    /// One tick: the controls to press and how the walk stands. With a look held
    /// (`More::look`) a running walk's move goes the same way with the eyes on that point
    /// (`moves::watching`); without one the controls are the walk's own.
    pub fn step(&mut self, w: &World, tick: u64) -> (Controls, TaskStatus) {
        self.more.held = None;
        let (c, status) = self.step_facing(w, tick);
        let (Some(look), Some(body), TaskStatus::Running) = (self.more.look, w.body, status) else {
            return (c, status);
        };
        let (c, held) = crate::moves::watching(c, yaw_to(body.pos, look));
        self.more.held = held;
        (c, status)
    }
    // <<< strafe

    /// One tick, facing the way the walk goes.
    fn step_facing(&mut self, w: &World, tick: u64) -> (Controls, TaskStatus) {
        let Some(body) = w.body else {
            return (Controls::default(), TaskStatus::Failed(Failure::TargetLost));
        };
        let pos = body.pos;
        self.more.step = None;
        // The progress invariant, every tick.
        let d = horizontal(pos, centre(self.target));
        if d < self.best_distance - PROGRESS_STEP {
            self.best_distance = d;
            self.best_distance_at = tick;
        }
        let stall = tick.saturating_sub(self.best_distance_at);
        self.longest_stall = self.longest_stall.max(stall);
        if self.arrived(w, pos) {
            return (Controls::default(), TaskStatus::Done);
        }
        if stall > PATIENCE_TICKS {
            return (Controls::default(), TaskStatus::Failed(Failure::NoProgress));
        }
        if tick.saturating_sub(self.started) > self.deadline() {
            return (Controls::default(), TaskStatus::Failed(Failure::Deadline));
        }
        if self.waypoints.is_none() {
            self.route(w, pos, tick);
            let none = self.route == Some(Status::None)
                && self.waypoints.as_ref().is_some_and(Vec::is_empty);
            return if none {
                (Controls::default(), TaskStatus::Failed(Failure::NoPath))
            } else {
                (Controls::default(), TaskStatus::Running)
            };
        }
        if self.stale(w, tick) {
            if self.foe_ahead(w) {
                self.more.said.push((
                    "a mob to keep clear of is near the way ahead".to_owned(),
                    format!(
                        "within {} of the next {SHUN_AHEAD} cells; plan again round it",
                        path::SHUN_RADIUS
                    ),
                ));
            }
            if self.replans >= MAX_REPLANS {
                return (Controls::default(), TaskStatus::Failed(Failure::NoPath));
            }
            self.route(w, pos, tick);
            return (Controls::default(), TaskStatus::Running);
        }
        // A waypoint reached is a tick with no key held, except while the body sprints: a release
        // ends a sprint (no forward impulse, `LocalPlayer.shouldStopRunSprinting`), and a walk
        // paused at each waypoint sent a stop and a start every few ticks (issue 56, CI
        // 46120536785). A sprinting body steers on to the next waypoint in the same tick.
        let next = loop {
            let Some(next) = self
                .waypoints
                .as_ref()
                .and_then(|w| w.get(self.at))
                .copied()
            else {
                // The route is walked out and the target still out of reach: straight at it.
                return (toward(body, centre(self.target)), TaskStatus::Running);
            };
            let (wx, wy, wz) = next;
            let wc = [f64::from(wx) + 0.5, f64::from(wy), f64::from(wz) + 0.5];
            // A water waypoint (issue 71) is reached bobbing: a swimming body's feet ride from
            // under the surface cell to half over it.
            let rise = if water_at(w, next) { SWIM_REACH } else { 0.5 };
            if horizontal(pos, wc) > WAYPOINT_REACH || (pos[1] - f64::from(wy)).abs() > rise {
                break next;
            }
            self.at += 1;
            self.best_tick = tick;
            // On a far walk's found route a waypoint reached is progress, though the route leads
            // round (a way over a lava sea goes away from its goal before it comes back). A far
            // walk only: on every walk it broke the overworld's log walk (probe 45351964250).
            if waypoint_is_progress(self.more.far, self.more.by_route, self.route) {
                self.best_distance_at = tick;
            }
            if !body.sprinting {
                return (Controls::default(), TaskStatus::Running);
            }
        };
        if self.more.kinds.get(self.at) == Some(&MoveKind::Bridge)
            && let Some((mut c, status)) = self.bridge(w, body, next, tick)
        {
            // Bridging is step by step: never a sprint (issue 56).
            c.sprint = false;
            self.more.step = Some(crate::sprint::Step::Bridge);
            return self.edge_sneak(w, body, next, (c, status));
        }
        // Feet resting in soul sand's own cell (y + 0.875): read from the block, never from the
        // fraction of y, which a body mid-jump or a hair under a whole block also shows.
        let soul = w.block_at(BlockPos::new(
            pos[0].floor() as i32,
            pos[1].floor() as i32,
            pos[2].floor() as i32,
        )) == Some(data::BlockKind::SoulSand);
        let mut c = follow(body, next, soul);
        // 72b: a ladder move lays its rungs before it climbs.
        if self.more.kinds.get(self.at) == Some(&MoveKind::Ladder)
            && let Some((mut c, status)) = self.ladder(w, body, next, tick)
        {
            c.sprint = false;
            self.more.step = Some(crate::sprint::Step::Bridge);
            return (c, status);
        }
        // Issue 72: up a ladder or vine, jump held climbs (`physics::CLIMB_SPEED`), the body kept
        // in its cell; down one it slides with no key (`follow` lets go over a lower waypoint).
        let climb_kind = matches!(
            self.more.kinds.get(self.at),
            Some(MoveKind::Climb | MoveKind::Ladder)
        );
        if climb_kind && f64::from(next.1) > pos[1] {
            c = Controls {
                jump: true,
                yaw: c.yaw,
                ..Controls::default()
            };
            if !self.more.climbed {
                self.more.climbed = true;
                self.more.said.push((
                    "walk: climb".to_owned(),
                    format!("up at {:?} toward {next:?}", path::feet_cell(pos)),
                ));
            }
        }
        // Issue 71: swimming, jump is held to swim up (vanilla's `jumpInLiquid`), so the head
        // stays over the surface: in water with the eyes under, off the ground, or over more
        // water. A wade on a floor with the eyes out walks (in thin water a held jump would hop
        // on and on); a bank's lift needs no key. Never toward a waypoint under the feet.
        let feet = path::feet_cell(pos);
        let swimming = body.in_water
            && (body.eye_in_water || !body.on_ground || water_at(w, (feet.0, feet.1 - 1, feet.2)));
        if swimming && f64::from(next.1) >= pos[1].floor() {
            c.jump = true;
            if !self.more.swam {
                self.more.swam = true;
                self.more.said.push((
                    "walk: swim up in water".to_owned(),
                    format!(
                        "feet {:?}, eyes under {}, next {next:?}; jump held",
                        path::feet_cell(pos),
                        body.eye_in_water
                    ),
                ));
            }
        }
        let out = (c, TaskStatus::Running);
        self.edge_sneak(w, body, next, out)
    }

    /// Sneak held at a lava edge (`lava_edge` at the feet or at the next waypoint), walking or
    /// bridging; never on a step down, which a sneaking body is held back from. Counted, and said
    /// once a walk.
    fn edge_sneak(
        &mut self,
        w: &World,
        body: physics::Body,
        next: Cell,
        (mut c, status): (Controls, TaskStatus),
    ) -> (Controls, TaskStatus) {
        let feet = path::stand_cell(w, body.pos);
        if next.1 < feet.1 {
            return (c, status);
        }
        let mut cells = path::Cells::new(w);
        // >>> E3 (issue 20e): in the End a side that drops to the void is an edge as lava is.
        let void = crate::end::in_end(w)
            && (crate::end::void_edge(w, feet) || crate::end::void_edge(w, next));
        // <<< E3
        if !void && !lava_edge(&mut cells, feet) && !lava_edge(&mut cells, next) {
            return (c, status);
        }
        c.sneak = true;
        // A sneak at an edge keeps walking (issue 56): the gate notes why.
        c.sprint = false;
        if self.more.step.is_none() {
            self.more.step = Some(crate::sprint::Step::Sneak);
        }
        self.more.sneak_ticks += 1;
        if !self.more.sneak_said {
            self.more.sneak_said = true;
            // >>> E3
            if void {
                self.more.said.push((
                    format!("walk: sneak at a void edge from {feet:?}"),
                    format!("toward {next:?}; a side drops to the void"),
                ));
                return (c, status);
            }
            // <<< E3
            self.more.said.push((
                format!("walk: sneak at a lava edge from {feet:?}"),
                format!("toward {next:?}; a side drops to lava within {LAVA_DROP}"),
            ));
        }
        (c, status)
    }

    /// The bridge move's executor: with no floor under `next`, stand on the block before it and
    /// lay a held block against that block's side (the server asks only that the block clicked is
    /// in reach, not that its face is in view). `None` once the floor is there: walk on. Until
    /// then the body never leaves the block it stands on.
    fn bridge(
        &mut self,
        w: &World,
        body: physics::Body,
        next: Cell,
        tick: u64,
    ) -> Option<(Controls, TaskStatus)> {
        let still = Controls::default();
        let floor = (next.0, next.1 - 1, next.2);
        let mut cells = path::Cells::new(w);
        if cells.floor(floor) {
            if self.more.laying.take() == Some(floor) {
                self.more.placed += 1;
                self.more.place_tries = 0;
                self.more.said.push((
                    format!("bridge block laid at {floor:?}"),
                    format!(
                        "the route's bridge move, {} laid on this walk, {} bridge cells ahead",
                        self.more.placed,
                        self.bridges_ahead().saturating_sub(1)
                    ),
                ));
            }
            return None;
        }
        // The block stood on: the waypoint before, or the cell the route was searched from. With
        // no such block to click the walk fails here: it never steps out over a floor not laid.
        let lost = Some((still, TaskStatus::Failed(Failure::NoPath)));
        let prev = match self.at.checked_sub(1) {
            Some(i) => self.waypoints.as_ref().and_then(|w| w.get(i)).copied(),
            None => self.more.from,
        };
        let Some(prev) = prev else {
            return lost;
        };
        let face = match (next.0 - prev.0, next.2 - prev.2) {
            (0, -1) => 2,
            (0, 1) => 3,
            (-1, 0) => 4,
            (1, 0) => 5,
            _ => return lost,
        };
        let under = (prev.0, prev.1 - 1, prev.2);
        if prev.1 != next.1 || !cells.floor(under) {
            return lost;
        }
        // Progress here is a block laid, not ground gained.
        self.best_tick = tick;
        let stand = [
            f64::from(prev.0) + 0.5,
            body.pos[1],
            f64::from(prev.2) + 0.5,
        ];
        if horizontal(body.pos, stand) > BRIDGE_STAND || !body.on_ground {
            let mut c = toward(body, stand);
            c.jump = false;
            c.forward = body.on_ground;
            return Some((c, TaskStatus::Running));
        }
        let Some(item) = path::bridge_item(w) else {
            self.more.said.push((
                format!("no bridge block for {floor:?}"),
                "none of the bridge blocks is held".to_owned(),
            ));
            return Some((still, TaskStatus::Failed(Failure::NoPath)));
        };
        match crate::hold::toward(w, item) {
            crate::hold::Hold::Act(a) => self.more.acts.push(a),
            crate::hold::Hold::Wait => {}
            crate::hold::Hold::Missing => {
                return Some((still, TaskStatus::Failed(Failure::NoPath)));
            }
            crate::hold::Hold::Held => {
                if tick.saturating_sub(self.more.place_tick) >= PLACE_EVERY_TICKS {
                    if self.more.place_tries >= MAX_PLACE_TRIES {
                        self.more.said.push((
                            format!("bridge block at {floor:?} not laid"),
                            format!("{MAX_PLACE_TRIES} clicks on {under:?} face {face}"),
                        ));
                        return Some((still, TaskStatus::Failed(Failure::NoPath)));
                    }
                    self.more.place_tries += 1;
                    self.more.place_tick = tick;
                    self.more.laying = Some(floor);
                    self.more.acts.push(Act::UseOn {
                        pos: BlockPos::new(under.0, under.1, under.2),
                        face,
                    });
                }
            }
        }
        Some((still, TaskStatus::Running))
    }
}

impl Walk {
    /// The ladder move's executor (72b): the rung cells, the one climbed from and `next`, each
    /// given a ladder on its wall (`Cells::ladder_wall`) from where the body is, the lower first.
    /// In its own cell the body first stands `LADDER_STAND_OFF` off the cell's centre away from
    /// the wall; on a rung it holds by sneaking (`handleOnClimbable`). `None` once both rungs are
    /// ladders: climb on. A ladder not held, or one not laid in `MAX_PLACE_TRIES` clicks, fails
    /// the walk `NoPath`.
    fn ladder(
        &mut self,
        w: &World,
        body: physics::Body,
        next: Cell,
        tick: u64,
    ) -> Option<(Controls, TaskStatus)> {
        let from = (next.0, next.1 - 1, next.2);
        let rung = |c: Cell| {
            matches!(
                w.block_at(BlockPos::new(c.0, c.1, c.2)),
                Some(data::BlockKind::Ladder | data::BlockKind::Vine)
            )
        };
        if let Some(c) = self.more.laying.filter(|c| rung(*c)) {
            self.more.laying = None;
            self.more.place_tries = 0;
            self.more.ladders_laid += 1;
            self.more.said.push((
                format!("walk: ladder laid at {c:?}"),
                format!(
                    "the route's ladder move, {} laid on this walk",
                    self.more.ladders_laid
                ),
            ));
        }
        let cell = [from, next].into_iter().find(|c| !rung(*c))?;
        let still = Controls::default();
        let lost = Some((still, TaskStatus::Failed(Failure::NoPath)));
        let mut cells = path::Cells::new(w);
        let Some((wall, face)) = cells.ladder_wall(cell) else {
            self.more.said.push((
                format!("walk: no wall for a ladder at {cell:?}"),
                "the wall the route planned is gone".to_owned(),
            ));
            return lost;
        };
        // Progress here is a rung laid, not ground gained.
        self.best_tick = tick;
        let feet = path::feet_cell(body.pos);
        let on_rung = rung(feet);
        // The rung over the feet holds the head (#193): its box meets the body as the feet's
        // cell's does. Race 47722087854's rs-l00-b04 stood on its first rung 0.35 from the wall,
        // inside the next rung's 3/16, and clicked the rung over it 8 times on each of 330
        // walks, 24,000 ticks, every one refused.
        let head_cell = on_rung
            && cell == (feet.0, feet.1 + 1, feet.2)
            && self.more.head_stand.is_none_or(|(c, since)| {
                c != cell || tick.saturating_sub(since) < LADDER_HEAD_STAND_TICKS
            });
        // In the cell to be laid: stand off its centre away from the wall first.
        if (cell == feet && !on_rung) || head_cell {
            let away = [
                f64::from(cell.0 - wall.0) * LADDER_STAND_OFF,
                f64::from(cell.2 - wall.2) * LADDER_STAND_OFF,
            ];
            let stand = [
                f64::from(cell.0) + 0.5 + away[0],
                body.pos[1],
                f64::from(cell.2) + 0.5 + away[1],
            ];
            let off = horizontal(body.pos, stand) > LADDER_STAND_REACH;
            if head_cell && off && self.more.head_stand.is_none_or(|(c, _)| c != cell) {
                self.more.head_stand = Some((cell, tick));
                self.more.said.push((
                    format!("walk: off the wall for the rung at {cell:?}"),
                    format!(
                        "the head is in it, {:.2} from the stand",
                        horizontal(body.pos, stand)
                    ),
                ));
            }
            // On a rung the sneak holds the height while the body steps off the wall.
            if off || (!on_rung && !body.on_ground) {
                let mut c = toward(body, stand);
                c.jump = false;
                c.sneak = true;
                c.forward = body.on_ground || on_rung;
                return Some((c, TaskStatus::Running));
            }
        }
        let hold_still = Controls {
            sneak: on_rung,
            ..Controls::default()
        };
        match crate::hold::toward(w, data::ItemKind::Ladder) {
            crate::hold::Hold::Act(a) => self.more.acts.push(a),
            crate::hold::Hold::Wait => {}
            crate::hold::Hold::Missing => {
                self.more.said.push((
                    format!("walk: no ladder for {cell:?}"),
                    "none held".to_owned(),
                ));
                return lost;
            }
            crate::hold::Hold::Held => {
                if tick.saturating_sub(self.more.place_tick) >= PLACE_EVERY_TICKS {
                    if self.more.place_tries >= MAX_PLACE_TRIES {
                        self.more.said.push((
                            format!("walk: ladder at {cell:?} not laid"),
                            format!("{MAX_PLACE_TRIES} clicks on {wall:?} face {face}"),
                        ));
                        self.more.refused_rung = Some(cell);
                        return lost;
                    }
                    self.more.place_tries += 1;
                    self.more.place_tick = tick;
                    self.more.laying = Some(cell);
                    self.more.acts.push(Act::UseOn {
                        pos: BlockPos::new(wall.0, wall.1, wall.2),
                        face,
                    });
                }
            }
        }
        Some((hold_still, TaskStatus::Running))
    }
}

/// Toward a point, jumping when blocked (clojurecraft's `toward`). The sprint key is the wish
/// of a plain move (issue 56): the pace gate (`sprint`) keeps it only where the policy allows,
/// and a bridge or a sneak clears it.
fn toward(body: physics::Body, point: [f64; 3]) -> Controls {
    Controls {
        forward: true,
        jump: body.horizontal_collision,
        sneak: false,
        yaw: yaw_to(body.pos, point),
        pitch: None,
        sprint: true,
        ..Controls::default()
    }
}

/// To a waypoint (clojurecraft's `follow`): face its centre, forward, jump only when it is above
/// and near, or when blocked; stop once wholly over a descending waypoint.
fn follow(body: physics::Body, (wx, wy, wz): Cell, on_soul_sand: bool) -> Controls {
    let [px, py, pz] = body.pos;
    let centre = [
        f64::from(wx) + 0.5,
        f64::from(wy) + 0.5,
        f64::from(wz) + 0.5,
    ];
    let flat = horizontal(body.pos, [f64::from(wx) + 0.5, 0.0, f64::from(wz) + 0.5]);
    if py > f64::from(wy) && flat <= 0.5 - physics::HALF_WIDTH {
        return Controls::default();
    }
    let near = horizontal([px, 0.0, pz], centre) < JUMP_NEAR;
    // A cell up. On soul sand, feet at y + 0.875, the next cell's floor line is an eighth up:
    // a step and no jump (`SOUL_SAND_TOP`); everywhere else as clojurecraft has it (the
    // overworld's walk is unchanged: `the_planner_reaches_a_log_thirty_blocks_out_on_real_terrain`).
    let up = f64::from(wy) > py.floor() + if on_soul_sand { 1.5 } else { 0.5 };
    // That eighth is stepped, never jumped: under a two-high roof a jump hits the lintel, comes
    // down on the soul sand still blocked by the eighth, and jumps again (the model's kit bot
    // hopped at (61, 46.88, 79.7) for 8,000 ticks: docs/problems/nether-walk.md).
    let rise = f64::from(wy) - py;
    let low_step = on_soul_sand && body.on_ground && rise > 0.0 && rise <= physics::STEP_HEIGHT;
    let mut c = toward(body, centre);
    c.jump = (c.jump && !low_step) || (up && near);
    c
}

#[cfg(test)]
mod body_tests {
    use super::*;

    /// A lone pillar near and a corridor far: the corridor's nearest brick is the body's.
    #[test]
    fn a_corridor_is_preferred_to_a_nearer_pillar() {
        let pillar: Vec<Cell> = (58..=66)
            .flat_map(|x| (95..=104).flat_map(move |z| (28..=40).map(move |y| (x, y, z))))
            .collect();
        let corridor: Vec<Cell> = (100..=160)
            .flat_map(|x| (150..=154).map(move |z| (x, 64, z)))
            .collect();
        let mut bricks = pillar.clone();
        bricks.extend(corridor);
        // The first corridor brick with 200 columns in its nine squares (x 100 to 143, five wide).
        assert_eq!(brick_in_the_body(&bricks), Some((112, 64, 150)));
        assert_eq!(brick_in_the_body(&pillar), None);
    }

    /// A waypoint is progress on a found route only, for a far walk or one that asked for it.
    #[test]
    fn a_waypoint_is_progress_on_a_found_route_for_a_far_or_by_route_walk() {
        assert!(waypoint_is_progress(true, false, Some(Status::Found)));
        assert!(waypoint_is_progress(false, true, Some(Status::Found)));
        assert!(!waypoint_is_progress(false, false, Some(Status::Found)));
        assert!(!waypoint_is_progress(false, true, Some(Status::None)));
        assert!(!waypoint_is_progress(true, true, None));
        // The walk's own default asks for nothing.
        assert!(!More::default().by_route);
    }
}
