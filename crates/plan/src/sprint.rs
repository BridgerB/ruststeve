//! The pace policy (issue 56, docs/problems/sprint.md): which moves sprint. Walks, explores,
//! retreats and escapes on land ask for it (the sprint key held in `Controls.sprint`); a retreat
//! from a `never_fight` kind always does; the gate here keeps the wish only where the policy
//! allows and writes why to the ledger.
//!
//! - **Food**: sprint costs a food point every 40 metres of flat ground (config/sprint.toml
//!   `[exhaustion]`), saturation first. A move sprints only while one point is left to spend above
//!   `hungry_below` (goals.toml `[survival]`), so a sprint alone never takes the food under that
//!   line. A retreat from a `never_fight` kind skips the budget: outrunning a creeper is worth the
//!   food (iron-kit walls 21, 28, 29); the body still refuses at food 6 or under
//!   (`physics::sprint_allowed`).
//! - **Ground**: never toward or along a lava edge, a drop, water or footing the physics cannot
//!   simulate, read along the facing for `LOOK_AHEAD` blocks. No sprint in water: there is no swim
//!   model.
//! - **Path**: a step-by-step move (a bridge laid, a sneak at an edge, stairs or a travel tunnel)
//!   keeps walking.
//!
//! A sprint hit (a knock-back blow) ends a sprint (`Player.causeExtraKnockback`): the gate asks
//! again every tick, so a retreat that swings sprints again the next tick.
//!
//! The policy is pure: the world, the task in hand and the numbers below. The numbers are
//! config/sprint.toml `[policy]`'s, mirrored as constants because the core reads no files
//! (`the_policy_is_config_sprint_toml` holds them equal).

use physics::Controls;
use world::World;

use crate::path::{self, Cell, Class};
use crate::{Plan, Task};

/// Metres of flat sprint one food point pays for (`[policy] metres_per_point`: `[exhaustion]`
/// per_point 4.0 over sprint_per_metre 0.1).
pub const METRES_PER_POINT: f64 = 40.0;
/// Blocks ahead along the facing read before a sprint (`[policy] look_ahead`: a tick's sprint
/// move, the coast after release and half the body's width make 0.92 blocks).
pub const LOOK_AHEAD: i32 = 2;
/// Ticks a refusal holds before the sprint is asked again (`[policy] hold_ticks`): a sprint
/// stopped and started each tick sends a `player_command` pair a tick (CI 46120536785), and the
/// sprint's speed takes about five ticks to build (0.546⁵ of the walk's left), so a second is
/// four builds.
pub const HOLD_TICKS: u64 = 20;
/// Blocks the body must go from where a sprint was last stopped or refused before it is asked
/// again in the same task (`[policy] clear_blocks`): past `LOOK_AHEAD`, so the cells that refused
/// it are behind (probe 46122310768: the cast's walk by the lava restarted its sprint 40 times in
/// one task, each hold running out beside the same cells).
pub const CLEAR_BLOCKS: f64 = 3.0;
/// Each stop in a task doubles the next hold, this many times at most (`[policy] max_doublings`:
/// 20, 40, 80, 160 ticks).
pub const MAX_DOUBLINGS: u32 = 3;
/// Blocks a body falls with no damage (`[policy] safe_drop`: `LivingEntity.calculateFallDamage`,
/// `ceil(fallDistance − safeFallDistance)`, the `safe_fall_distance` attribute 3). A step down of
/// this or less is no drop: a walk down a slope or a cave floor sprints on (probe 46153338301:
/// "drop" refused walk-to-log 1,289 to 4,159 ticks a race at every one-block step).
pub const SAFE_DROP: i32 = 3;
/// With nothing edible held, a sprint never takes the food under this (`[policy] regen_floor`):
/// `FoodData.tick` heals a point every 80 ticks only at food 18 or more, so food spent under it
/// with nothing to eat ends healing for the rest of the run (probe 46154734789: on cold the
/// sprint arm had 29 of 84 runs at food 13 or under against the walk's 2, and most of its arrow
/// deaths came after "sprint refused, food budget"). The walk's own `eat::HEALS_FROM`.
pub const REGEN_FLOOR: i32 = 18;

/// Every pace note's `what` begins with this ("sprint begun, walk", "sprint refused, lava",
/// "sprint restarted, 2"). The notes are counted in the ledger, but they are about a task's
/// pace, never the task: `Plan::last_task_event` and `Plan::why` skip them (race 46132613146:
/// the endings table's "doing" read "sprint refused, stairs" for almost every run).
pub const NOTE: &str = "sprint ";

/// Is this event's `what` a pace note?
pub fn is_note(what: &str) -> bool {
    what.starts_with(NOTE)
}

/// The kind of move this tick, as the task in hand makes it: a closed set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pace {
    /// Not moving forward: nothing to judge.
    Still,
    /// A walk's plain move: to a log, a block, a furnace, any task's walk.
    Walk,
    /// A walk out to see more (an explore, a far leg).
    Explore,
    /// Backing away from a foe; from a `never_fight` kind it skips the food budget.
    Retreat { never_fight: bool },
    /// Out of water, lava or fire.
    Escape,
    // >>> strafe (70)
    /// An End dodge (a fireball's, a charge's, a knock's) or the pace in sight: safety, not
    /// travel, whatever task is in hand (`DragonState::dodge_tick`). No food budget; the body's
    /// floor and every ground rule hold.
    Dodge,
    // <<< strafe
    /// A fight's close-in: a sprinting blow is never a critical (`Player.canCriticalAttack`).
    Fight,
    /// A step-by-step move, which keeps walking.
    Step(Step),
}

/// A step-by-step move.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Step {
    /// A bridge cell's floor laid before the step (`MoveKind::Bridge`).
    Bridge,
    /// Sneak held at a lava or void edge (`walk::lava_edge`).
    Sneak,
    /// Stairs cut down, or a travel tunnel (`Task::Stairs`).
    Stairs,
}

/// Why a move that asked to sprint walks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Refusal {
    /// Food at or under 6, where the body cannot sprint (`FoodData.hasEnoughFood`).
    FoodFloor,
    /// No point left to spend above `hungry_below` (or the food is not known yet).
    Budget,
    /// Lava ahead, under or beside the way (a lava edge), or the body in it.
    Lava,
    /// A floor missing ahead, or a side dropping to the void in the End.
    Drop,
    /// Water ahead or under the way.
    Water,
    /// The body in water: no swim model.
    Swim,
    /// A floor or cell ahead the physics cannot simulate (`path::Class::Awkward`).
    Footing,
    /// A cell ahead not loaded.
    Unseen,
    /// Walking into a wall (a collision that is not minor), which stops a sprint
    /// (`LocalPlayer.shouldStopRunSprinting`): not asked again until the hold is out.
    Wall,
    /// Nothing edible held and no point left over `REGEN_FLOOR`: healing would stop.
    Regen,
    /// A step-by-step move.
    Path(Step),
}

impl Refusal {
    /// The note's words: no digits or brackets, so the race summary's "notes by kind" counts
    /// each reason apart.
    pub fn words(self) -> &'static str {
        match self {
            Refusal::FoodFloor => "food floor",
            Refusal::Budget => "food budget",
            Refusal::Lava => "lava",
            Refusal::Drop => "drop",
            Refusal::Water => "water",
            Refusal::Swim => "swim",
            Refusal::Footing => "footing",
            Refusal::Unseen => "unseen",
            Refusal::Wall => "wall",
            Refusal::Regen => "regen",
            Refusal::Path(Step::Bridge) => "bridge",
            Refusal::Path(Step::Sneak) => "sneak",
            Refusal::Path(Step::Stairs) => "stairs",
        }
    }
}

impl Pace {
    fn words(self) -> &'static str {
        match self {
            Pace::Still => "still",
            Pace::Walk => "walk",
            Pace::Explore => "explore",
            Pace::Retreat { never_fight: true } => "never-fight retreat",
            Pace::Retreat { never_fight: false } => "retreat",
            Pace::Escape => "escape",
            Pace::Dodge => "dodge",
            Pace::Fight => "fight",
            Pace::Step(_) => "step",
        }
    }
}

/// The policy's answer for a tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Sprint,
    Refused(Refusal),
    /// Not a move that asks: no forward, a fight, or no wish.
    NotAsked,
}

/// Food points a sprint may spend before the food would go under `hungry_below`: the points
/// over the line, plus saturation, which the exhaustion takes first (`FoodData.tick`: a point of
/// saturation per 4.0, the last fraction a whole one). Unknown food is none.
pub fn points_to_spend(food: Option<i32>, saturation: Option<f32>, hungry_below: i32) -> i32 {
    let Some(f) = food else {
        return 0;
    };
    #[allow(clippy::cast_possible_truncation)]
    let sat = saturation.map_or(0, |s| s.max(0.0).ceil() as i32);
    (f - hungry_below).max(0) + sat
}

/// The policy with something edible held (the budget down to `hungry_below`, eating restores it):
/// `judge_fed` with `edible` true.
pub fn judge(w: &World, hungry_below: i32, pace: Pace, c: &Controls) -> Verdict {
    judge_fed(w, hungry_below, true, pace, c)
}

/// The policy: does this tick's move sprint? `c` is the controls the task made, its `sprint`
/// the wish; `edible`, whether safe food is held. With none, the budget stops at `REGEN_FLOOR`.
/// Retreats from a `never_fight` kind and escapes are safety, not travel: no budget.
pub fn judge_fed(w: &World, hungry_below: i32, edible: bool, pace: Pace, c: &Controls) -> Verdict {
    let Some(body) = w.body else {
        return Verdict::NotAsked;
    };
    if !c.forward {
        return Verdict::NotAsked;
    }
    let budgeted = match pace {
        Pace::Still | Pace::Fight => return Verdict::NotAsked,
        Pace::Step(s) => return Verdict::Refused(Refusal::Path(s)),
        Pace::Walk | Pace::Explore => {
            if !c.sprint {
                return Verdict::NotAsked;
            }
            true
        }
        Pace::Escape => {
            if !c.sprint {
                return Verdict::NotAsked;
            }
            false
        }
        // >>> strafe (70): a dodge asks with its wish, never on the budget.
        Pace::Dodge => {
            if !c.sprint {
                return Verdict::NotAsked;
            }
            false
        }
        // <<< strafe
        // A retreat from a `never_fight` kind always asks.
        Pace::Retreat { never_fight } => {
            if !c.sprint && !never_fight {
                return Verdict::NotAsked;
            }
            !never_fight
        }
    };
    if c.sneak {
        return Verdict::Refused(Refusal::Path(Step::Sneak));
    }
    if body.in_water || body.eye_in_water {
        return Verdict::Refused(Refusal::Swim);
    }
    // strafe (70): the ground read along the way the keys move the body, not the look.
    if let Some(r) = ground_ahead(w, &body, crate::moves::heading(c).unwrap_or(c.yaw)) {
        return Verdict::Refused(r);
    }
    if !budgeted {
        // >>> strafe (70): a dodge is refused at the body's food floor here, so the ledger says so.
        if pace == Pace::Dodge
            && w.player
                .food
                .is_some_and(|f| f <= physics::SPRINT_FOOD_FLOOR)
        {
            return Verdict::Refused(Refusal::FoodFloor);
        }
        // <<< strafe
        return Verdict::Sprint;
    }
    if w.player
        .food
        .is_some_and(|f| f <= physics::SPRINT_FOOD_FLOOR)
    {
        return Verdict::Refused(Refusal::FoodFloor);
    }
    if points_to_spend(w.player.food, w.player.saturation, hungry_below) < 1 {
        return Verdict::Refused(Refusal::Budget);
    }
    if !edible && points_to_spend(w.player.food, w.player.saturation, REGEN_FLOOR) < 1 {
        return Verdict::Refused(Refusal::Regen);
    }
    Verdict::Sprint
}

/// What refuses a sprint on the ground round the feet and `LOOK_AHEAD` blocks along `yaw`.
/// Read only from the blocks the world holds, the walk's own classes (`path::Cells`).
pub fn ground_ahead(w: &World, body: &physics::Body, yaw: f64) -> Option<Refusal> {
    if body.in_lava {
        return Some(Refusal::Lava);
    }
    let mut cells = path::Cells::new(w);
    let feet = path::stand_cell(w, body.pos);
    let in_end = crate::end::in_end(w);
    let edge = |cells: &mut path::Cells, c: Cell| {
        if crate::walk::lava_edge(cells, c) {
            Some(Refusal::Lava)
        } else if in_end && crate::end::void_edge(w, c) {
            Some(Refusal::Drop)
        } else {
            None
        }
    };
    if let Some(r) = edge(&mut cells, feet) {
        return Some(r);
    }
    let rad = yaw.to_radians();
    let (dx, dz) = (-rad.sin(), rad.cos());
    for d in 1..=LOOK_AHEAD {
        let at = [
            body.pos[0] + dx * f64::from(d),
            body.pos[1],
            body.pos[2] + dz * f64::from(d),
        ];
        let (x, _, z) = path::feet_cell(at);
        let c = (x, feet.1, z);
        if c == feet {
            continue;
        }
        let under = (c.0, c.1 - 1, c.2);
        // A solid cell at the feet is a step up (or a wall, which stops the sprint by collision):
        // its own top is the floor.
        let floor = match cells.at(c) {
            Class::Solid => None,
            Class::Clear => Some(cells.at(under)),
            Class::Lava => return Some(Refusal::Lava),
            Class::Water => return Some(Refusal::Water),
            Class::Awkward => return Some(Refusal::Footing),
            Class::Unknown => return Some(Refusal::Unseen),
        };
        match floor {
            None | Some(Class::Solid) => {}
            // Open under the cell ahead: a step down, a drop only past `SAFE_DROP`.
            Some(Class::Clear) => {
                if let Some(r) = fall(&mut cells, under) {
                    return Some(r);
                }
            }
            Some(Class::Lava) => return Some(Refusal::Lava),
            Some(Class::Water) => return Some(Refusal::Water),
            Some(Class::Awkward) => return Some(Refusal::Footing),
            Some(Class::Unknown) => return Some(Refusal::Unseen),
        }
        if let Some(r) = edge(&mut cells, c) {
            return Some(r);
        }
    }
    None
}

/// What a fall into the open cell `top` (under the cell ahead) lands on: nothing to refuse on a
/// floor within `SAFE_DROP` blocks, else a drop; lava, water, awkward footing or an unloaded cell
/// as the landing is that refusal.
fn fall(cells: &mut path::Cells, top: Cell) -> Option<Refusal> {
    for depth in 1..=SAFE_DROP {
        match cells.at((top.0, top.1 - depth, top.2)) {
            Class::Clear => {}
            Class::Solid => return None,
            Class::Lava => return Some(Refusal::Lava),
            Class::Water => return Some(Refusal::Water),
            Class::Awkward => return Some(Refusal::Footing),
            Class::Unknown => return Some(Refusal::Unseen),
        }
    }
    Some(Refusal::Drop)
}

/// The body meeting a step it climbs: the cell ahead along `yaw` at the feet is solid with two
/// clear over it (`path`'s `JumpUp`). A collision with it is the step, not a wall: the jump
/// takes it.
pub fn step_up_ahead(w: &World, body: &physics::Body, yaw: f64) -> bool {
    let mut cells = path::Cells::new(w);
    let feet = path::stand_cell(w, body.pos);
    let rad = yaw.to_radians();
    let at = [
        body.pos[0] - rad.sin(),
        body.pos[1],
        body.pos[2] + rad.cos(),
    ];
    let (x, _, z) = path::feet_cell(at);
    let c = (x, feet.1, z);
    c != feet
        && cells.at(c) == Class::Solid
        && cells.at((c.0, c.1 + 1, c.2)) == Class::Clear
        && cells.at((c.0, c.1 + 2, c.2)) == Class::Clear
}

/// The pace gate's state for the task in hand: which task it is for, what it has noted, and the
/// last verdict (held while the body is in the air: a sprint's flag holds through a jump, and
/// the ground ahead is read from the ground). Run totals for the case file.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PaceState {
    pub serial: u64,
    pub begun: bool,
    pub refused: Vec<Refusal>,
    pub last: bool,
    pub sprint_ticks: u64,
    pub refused_ticks: u64,
    /// No sprint is asked before this tick: the last refusal's hold (`HOLD_TICKS`).
    #[serde(default)]
    pub held_until: u64,
    /// Where the body was when the sprint was last stopped or refused in this task: no sprint
    /// is asked again within `CLEAR_BLOCKS` of it.
    #[serde(default)]
    pub stopped_at: Option<[f64; 3]>,
    /// Sprints stopped in this task (each doubles the hold), and sprints started again after one.
    #[serde(default)]
    pub stops: u32,
    #[serde(default)]
    pub restarts: u32,
}

impl PaceState {
    /// A stop or a refusal at `pos`: the hold, doubled for each sprint already stopped in the
    /// task when this one ends a sprint, unless `double` is false (a never-fight retreat).
    fn stop(&mut self, tick: u64, pos: Option<[f64; 3]>, double: bool) {
        if self.last {
            self.stops += 1;
        }
        // >>> strafe (70): wall L3, a never-fight retreat's hold is never doubled.
        let doublings = self.doublings(double);
        // <<< strafe (70)
        self.held_until = tick + (HOLD_TICKS << doublings);
        self.stopped_at = pos.or(self.stopped_at);
    }

    // >>> strafe (70): wall L3 (docs/problems/sprint.md). Race 46157448809 rs-l02-b04: a
    // creeper retreat's holds doubled to 40, 80 and 160 ticks while the creeper closed from 10
    // to 2 at a walk. Only the base hold and the clear rule hold a never-fight retreat.
    /// The doublings of the next hold: none when `double` is false.
    fn doublings(&self, double: bool) -> u32 {
        if double {
            self.stops.saturating_sub(1).min(MAX_DOUBLINGS)
        } else {
            0
        }
    }
    // <<< strafe (70)

    /// Is a sprint held back at `pos` on `tick`?
    fn held(&self, tick: u64, pos: Option<[f64; 3]>) -> bool {
        let near = self.stopped_at.zip(pos).is_some_and(|(a, b)| {
            ((a[0] - b[0]).powi(2) + (a[2] - b[2]).powi(2)).sqrt() < CLEAR_BLOCKS
        });
        tick < self.held_until || near
    }
}

impl Plan {
    /// The kind of move the task in hand makes this tick, and the blocks it has left to go.
    fn pace_of(&self, w: &World, c: &Controls) -> (Pace, Option<f64>) {
        let pos = w.body.map(|b| b.pos);
        let walk_left = |walk: &crate::walk::Walk| pos.map(|p| walk.left(p));
        // A task with no pace of its own moves only by a walk inside it: a plain walk when that
        // walk asked to sprint.
        let inner = if c.sprint { Pace::Walk } else { Pace::Still };
        // >>> strafe (70): this tick's move is an End dodge's, whatever the task (a dodge runs
        // ahead of every task: under `Task::Idle` it was `Still` and never sprinted).
        if self.dragon.dodge_tick == Some(w.ticks) {
            return (Pace::Dodge, None);
        }
        // <<< strafe
        match &self.task {
            Task::Idle => (Pace::Still, None),
            Task::ToLog(walk) => (walk.pace(Pace::Walk), walk_left(walk)),
            Task::Explore(walk) => (walk.pace(Pace::Explore), walk_left(walk)),
            Task::Defend(d) => match d.stance {
                crate::defend::Stance::Fight => (Pace::Fight, None),
                crate::defend::Stance::Retreat => {
                    let rules = self.table.as_ref().map(|t| &t.survival);
                    let never_fight = rules.is_some_and(|r| r.never_fight.contains(&d.kind));
                    let left = rules.zip(pos).map(|(r, p)| {
                        let (dx, dz) = (p[0] - d.last_seen[0], p[2] - d.last_seen[2]);
                        (r.flee_clear - (dx * dx + dz * dz).sqrt()).max(0.0)
                    });
                    let plain = Pace::Retreat { never_fight };
                    let pace = d.flee.as_ref().map_or(plain, |(walk, _)| walk.pace(plain));
                    (pace, left)
                }
            },
            Task::Escape(_) | Task::Swim(..) => (Pace::Escape, None),
            Task::Stairs(_) => (Pace::Step(Step::Stairs), None),
            Task::Dig(_)
            | Task::Craft(_)
            | Task::Place(_)
            | Task::Smelt(_)
            | Task::Redig(_)
            | Task::Scoop(_)
            | Task::Cast(_)
            | Task::Enter(_)
            | Task::Eat(_)
            | Task::Hunt(_)
            | Task::Throw(_)
            | Task::Dragon(_)
            | Task::Stash(_)
            | Task::Give(_) // barter (82)
            | Task::Brew(_)
            | Task::Fetch(_) => (inner, None),
        }
    }

    /// The gate: `c.sprint` as the policy answers, and the ledger's notes, one when a task
    /// begins to sprint and one for each reason it is refused.
    pub(crate) fn pace_gate(&mut self, w: &World, mut c: Controls) -> Controls {
        let tick = w.ticks;
        if self.pace.serial != self.task_serial {
            self.pace = PaceState {
                serial: self.task_serial,
                sprint_ticks: self.pace.sprint_ticks,
                refused_ticks: self.pace.refused_ticks,
                ..PaceState::default()
            };
        }
        let (pace, left) = self.pace_of(w, &c);
        let hungry_below = self.table.as_ref().map_or_else(
            || crate::make::Survival::default().hungry_below,
            |t| t.survival.hungry_below,
        );
        let airborne = w.body.is_some_and(|b| !b.on_ground && !b.in_water);
        // Safe food held (the goal table's unsafe foods left out; with no table, any food).
        let edible = match self.table.as_ref() {
            Some(t) => crate::eat::best_food(w, &t.survival).is_some(),
            None => crate::held(w)
                .iter()
                .any(|(k, n)| *n > 0 && data::generated::item_props::food_of(*k).is_some()),
        };
        let verdict = match judge_fed(w, hungry_below, edible, pace, &c) {
            // The ground ahead is read from the ground; in a jump the last answer holds.
            Verdict::Refused(Refusal::Drop) if airborne && self.pace.last => Verdict::Sprint,
            // Into a wall: the body stops the sprint; asking again would start it each tick.
            // A step up the body is about to climb is not a wall (probe 46153338301: "wall"
            // refused walk-to-log 1,128 to 1,317 ticks a race at its own step-ups).
            Verdict::Sprint
                if w.body.is_some_and(|b| {
                    b.horizontal_collision
                        && !b.minor_horizontal_collision
                        && !step_up_ahead(w, &b, crate::moves::heading(&c).unwrap_or(c.yaw))
                }) =>
            {
                Verdict::Refused(Refusal::Wall)
            }
            v => v,
        };
        let pos = w.body.map(|b| b.pos);
        // >>> strafe (70): wall L3, a never-fight retreat's hold is never doubled.
        let double = pace != Pace::Retreat { never_fight: true };
        let stops_before = self.pace.stops;
        // <<< strafe (70)
        // A refusal, or a sprint ended because the task stopped asking (no forward, a fight), is
        // a stop: held for a while and until the body is clear of where it was.
        match verdict {
            Verdict::Refused(_) => self.pace.stop(tick, pos, double),
            Verdict::NotAsked if self.pace.last => self.pace.stop(tick, pos, double),
            Verdict::NotAsked | Verdict::Sprint => {}
        }
        // >>> strafe (70): each stop of a never-fight retreat that a walk's would double, noted.
        if !double && self.pace.stops > stops_before && self.pace.stops > 1 {
            self.note(
                tick,
                format!("{NOTE}hold not doubled, never-fight retreat"),
                format!(
                    "{}: stop {} in the task, held {HOLD_TICKS} ticks, not {}; at {:?}",
                    self.task.name(),
                    self.pace.stops,
                    HOLD_TICKS << self.pace.doublings(true),
                    pos.map(path::feet_cell)
                ),
            );
        }
        // <<< strafe (70)
        // >>> dodge sprint (70, L5): a knock or charge dodge's sprint is safety, not travel: a hold
        // (left by an earlier stop, or the body still near where it stopped) never walks it.
        // Races 46871105397 and 46878662213: "sprint on (asked)" then "sprint off (released)"
        // inside one dodge, the task's holds doubled by the dodges before. Its verdict's own
        // refusals (food floor, sneak, water, a drop, lava, a wall) still hold.
        let sprint_first = self.dragon.sprint_first_tick == Some(w.ticks) && pace == Pace::Dodge;
        if sprint_first && verdict == Verdict::Sprint {
            self.dragon.dodge_sprinted_ticks += 1;
            if self.pace.held(tick, pos)
                && self.dragon.hold_passed_dodge != Some(self.dragon.dodges)
            {
                self.dragon.hold_passed_dodge = Some(self.dragon.dodges);
                self.note(
                    tick,
                    format!("{NOTE}hold passed, dodge"),
                    format!(
                        "{}: dodge {}, {} stops in the task, held to tick {}; at {:?}",
                        self.task.name(),
                        self.dragon.dodges,
                        self.pace.stops,
                        self.pace.held_until,
                        pos.map(path::feet_cell)
                    ),
                );
            }
        }
        // <<< dodge sprint
        // A stop holds: no sprint asked until it is out, and nothing more noted.
        if verdict == Verdict::Sprint && !sprint_first && self.pace.held(tick, pos) {
            c.sprint = false;
            self.pace.last = false;
            self.pace.refused_ticks += 1;
            return c;
        }
        let restart = verdict == Verdict::Sprint && !self.pace.last && self.pace.begun;
        c.sprint = verdict == Verdict::Sprint;
        self.pace.last = c.sprint;
        if restart {
            self.pace.restarts += 1;
            self.pace.stopped_at = None;
            self.note(
                tick,
                format!("{NOTE}restarted, {}", self.pace.restarts),
                format!(
                    "{} ({}): {} stops in the task, the next hold {} ticks; at {:?}",
                    self.task.name(),
                    pace.words(),
                    self.pace.stops,
                    HOLD_TICKS << (self.pace.stops.min(MAX_DOUBLINGS) * u32::from(double)), // strafe (70)
                    pos.map(path::feet_cell)
                ),
            );
        }
        let points = points_to_spend(w.player.food, w.player.saturation, hungry_below);
        let budget = f64::from(points) * METRES_PER_POINT;
        let left = left.map_or_else(|| "unknown".to_owned(), |l| format!("{l:.0} m"));
        match verdict {
            Verdict::NotAsked => {}
            Verdict::Sprint => {
                self.pace.sprint_ticks += 1;
                if !self.pace.begun {
                    self.pace.begun = true;
                    self.note(
                        tick,
                        format!("{NOTE}begun, {}", pace.words()),
                        format!(
                            "{}: food {:?}, saturation {:?}, hungry_below {hungry_below}: budget {budget:.0} m, {left} left; {} sprint ticks in the run",
                            self.task.name(),
                            w.player.food,
                            w.player.saturation,
                            self.pace.sprint_ticks
                        ),
                    );
                }
            }
            Verdict::Refused(r) => {
                self.pace.refused_ticks += 1;
                if !self.pace.refused.contains(&r) {
                    self.pace.refused.push(r);
                    self.note(
                        tick,
                        format!("{NOTE}refused, {}", r.words()),
                        format!(
                            "{} ({}): food {:?}, saturation {:?}, hungry_below {hungry_below}: budget {budget:.0} m, {left} left; at {:?}",
                            self.task.name(),
                            pace.words(),
                            w.player.food,
                            w.player.saturation,
                            w.body.map(|b| path::feet_cell(b.pos))
                        ),
                    );
                }
            }
        }
        c
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use data::BlockKind;
    use world::BlockPos;

    const HUNGRY: i32 = 14;

    fn put(w: &mut World, (x, y, z): Cell, b: BlockKind) {
        let pos = BlockPos::new(x, y, z);
        let state = b.info().map_or(0, |i| i.default_state);
        w.overlay.entry(pos.chunk()).or_default().insert(pos, state);
    }

    /// A stone floor at y 63 from (-4, -4) to (60, 60), air over it to y 66, the body at
    /// (0.5, 64, 0.5) on the ground facing south (+z), fed.
    fn flat() -> World {
        let mut w = World::new();
        for x in -4..=60 {
            for z in -4..=60 {
                put(&mut w, (x, 63, z), BlockKind::Stone);
                for y in 64..=66 {
                    put(&mut w, (x, y, z), BlockKind::Air);
                }
            }
        }
        w.body = Some(physics::Body {
            pos: [0.5, 64.0, 0.5],
            on_ground: true,
            ..physics::Body::default()
        });
        w.player.food = Some(20);
        w.player.saturation = Some(5.0);
        w
    }

    fn ahead() -> Controls {
        Controls {
            forward: true,
            yaw: 0.0,
            sprint: true,
            ..Controls::default()
        }
    }

    #[test]
    fn a_walk_on_flat_ground_sprints() {
        let w = flat();
        assert_eq!(judge(&w, HUNGRY, Pace::Walk, &ahead()), Verdict::Sprint);
        assert_eq!(judge(&w, HUNGRY, Pace::Explore, &ahead()), Verdict::Sprint);
        // No wish, no forward, a fight: nothing asked.
        let wish_off = Controls {
            sprint: false,
            ..ahead()
        };
        assert_eq!(judge(&w, HUNGRY, Pace::Walk, &wish_off), Verdict::NotAsked);
        let still = Controls {
            forward: false,
            ..ahead()
        };
        assert_eq!(judge(&w, HUNGRY, Pace::Walk, &still), Verdict::NotAsked);
        assert_eq!(judge(&w, HUNGRY, Pace::Fight, &ahead()), Verdict::NotAsked);
    }

    /// Food at hungry_below + 1 and no saturation, a long walk: the FoodData model (4.0 a point,
    /// 0.1 a metre of sprint) runs under the policy, which sprints at most the one point's 40
    /// metres (and a tick) and never takes the food under the line.
    #[test]
    fn a_long_walk_at_the_line_does_not_sprint_past_the_budget() {
        let mut w = flat();
        w.player.food = Some(HUNGRY + 1);
        w.player.saturation = Some(0.0);
        let step = 0.280_617;
        let (mut exhaustion, mut sprinted, mut walked) = (0.0f64, 0.0f64, 0.0f64);
        for _ in 0..4000 {
            match judge(&w, HUNGRY, Pace::Walk, &ahead()) {
                Verdict::Sprint => {
                    sprinted += step;
                    exhaustion += 0.1 * step;
                }
                Verdict::Refused(r) => {
                    assert_eq!(r, Refusal::Budget);
                    walked += 0.215_859;
                }
                Verdict::NotAsked => unreachable!("a walk asked"),
            }
            if exhaustion > 4.0 {
                exhaustion -= 4.0;
                w.player.food = w.player.food.map(|f| f - 1);
            }
            assert!(
                w.player.food.is_some_and(|f| f >= HUNGRY),
                "{:?}",
                w.player.food
            );
        }
        assert!(sprinted <= METRES_PER_POINT + step, "sprinted {sprinted}");
        assert!(sprinted >= METRES_PER_POINT - step, "sprinted {sprinted}");
        assert!(walked > 0.0);
        assert_eq!(w.player.food, Some(HUNGRY));
        // Saturation counts first: five points of it are 200 metres more.
        assert_eq!(points_to_spend(Some(HUNGRY), Some(5.0), HUNGRY), 5);
        assert_eq!(points_to_spend(Some(HUNGRY), Some(0.4), HUNGRY), 1);
        assert_eq!(points_to_spend(None, Some(5.0), HUNGRY), 0);
    }

    /// A creeper retreat sprints with food under hungry_below; another retreat does not; the
    /// body's own floor (6) still holds the retreat's sprint back (`physics::sprint_allowed`).
    #[test]
    fn a_creeper_retreat_sprints() {
        let mut w = flat();
        w.player.food = Some(10);
        w.player.saturation = Some(0.0);
        let never = Pace::Retreat { never_fight: true };
        let other = Pace::Retreat { never_fight: false };
        assert_eq!(judge(&w, HUNGRY, never, &ahead()), Verdict::Sprint);
        // It asks even when the step made no wish.
        let no_wish = Controls {
            sprint: false,
            ..ahead()
        };
        assert_eq!(judge(&w, HUNGRY, never, &no_wish), Verdict::Sprint);
        assert_eq!(
            judge(&w, HUNGRY, other, &ahead()),
            Verdict::Refused(Refusal::Budget)
        );
        w.player.food = Some(6);
        assert_eq!(
            judge(&w, HUNGRY, other, &ahead()),
            Verdict::Refused(Refusal::FoodFloor)
        );
        let body = w.body.unwrap_or_default();
        let c = Controls {
            sprint: true,
            ..ahead()
        };
        assert!(!physics::sprint_allowed(&body, w.player.food, &c));
    }

    #[test]
    fn a_lava_edge_refuses() {
        // Lava beside the floor of the cell ahead: along a lava edge.
        let mut w = flat();
        put(&mut w, (1, 63, 1), BlockKind::Lava);
        assert_eq!(
            judge(&w, HUNGRY, Pace::Walk, &ahead()),
            Verdict::Refused(Refusal::Lava)
        );
        // And for a creeper retreat too: never a death as a plan.
        assert_eq!(
            judge(&w, HUNGRY, Pace::Retreat { never_fight: true }, &ahead()),
            Verdict::Refused(Refusal::Lava)
        );
        // Lava two blocks ahead, the floor itself.
        let mut w = flat();
        put(&mut w, (0, 63, 2), BlockKind::Lava);
        assert_eq!(
            judge(&w, HUNGRY, Pace::Walk, &ahead()),
            Verdict::Refused(Refusal::Lava)
        );
        // Facing away from it, the walk sprints.
        let back = Controls {
            yaw: 180.0,
            ..ahead()
        };
        let mut w = flat();
        put(&mut w, (0, 63, 2), BlockKind::Lava);
        w.body = w.body.map(|b| physics::Body {
            pos: [0.5, 64.0, 10.5],
            ..b
        });
        assert_eq!(judge(&w, HUNGRY, Pace::Walk, &back), Verdict::Sprint);
    }

    // >>> strafe (70)
    /// The ground is read along the way the keys move the body, not the look: facing south-east
    /// (yaw -45) with forward and left held the body goes east (+x), and lava by that line (not
    /// by the facing's) refuses the sprint; the same look walked forward sprints.
    #[test]
    fn a_strafe_reads_the_ground_along_its_way_not_its_look() {
        let mut w = flat();
        // Beside the floor of (2, 64, 0), the travel line's second cell; the facing's one cell,
        // (1, 64, 1), has no lava beside its floor.
        put(&mut w, (3, 63, 0), BlockKind::Lava);
        let strafe = Controls {
            forward: true,
            left: true,
            yaw: -45.0,
            sprint: true,
            ..Controls::default()
        };
        assert_eq!(
            judge(&w, HUNGRY, Pace::Walk, &strafe),
            Verdict::Refused(Refusal::Lava)
        );
        let facing = Controls {
            left: false,
            ..strafe
        };
        assert_eq!(judge(&w, HUNGRY, Pace::Walk, &facing), Verdict::Sprint);
    }
    // <<< strafe

    // >>> strafe (70)
    /// A dodge sprints with the food under `hungry_below`, never without the wish, never at the
    /// body's floor, never along lava; through the gate, under `Task::Idle`, it is noted as a
    /// dodge.
    #[test]
    fn a_dodge_sprints_off_the_budget_but_not_under_the_floor() {
        let mut w = flat();
        w.player.food = Some(10);
        w.player.saturation = Some(0.0);
        assert_eq!(judge(&w, HUNGRY, Pace::Dodge, &ahead()), Verdict::Sprint);
        assert_eq!(
            judge(&w, HUNGRY, Pace::Walk, &ahead()),
            Verdict::Refused(Refusal::Budget)
        );
        let no_wish = Controls {
            sprint: false,
            ..ahead()
        };
        assert_eq!(judge(&w, HUNGRY, Pace::Dodge, &no_wish), Verdict::NotAsked);
        let mut lava = flat();
        put(&mut lava, (1, 63, 1), BlockKind::Lava);
        assert_eq!(
            judge(&lava, HUNGRY, Pace::Dodge, &ahead()),
            Verdict::Refused(Refusal::Lava)
        );
        let mut plan = Plan::new(crate::Aim::Table);
        assert!(matches!(plan.task, Task::Idle));
        // Idle, no dodge: nothing asked.
        assert!(!plan.pace_gate(&w, ahead()).sprint);
        w.ticks = 1;
        plan.dragon.dodge_tick = Some(1);
        assert!(plan.pace_gate(&w, ahead()).sprint);
        assert!(plan.events.iter().any(|e| e.what == "sprint begun, dodge"));
        w.ticks = 2;
        plan.dragon.dodge_tick = Some(2);
        w.player.food = Some(6);
        assert!(!plan.pace_gate(&w, ahead()).sprint);
        assert!(
            plan.events
                .iter()
                .any(|e| e.what == "sprint refused, food floor")
        );
    }
    // <<< strafe

    // >>> dodge sprint (70, L5)
    /// A knock or charge dodge's sprint passes a hold an earlier stop left (noted once a dodge,
    /// counted each tick); a pace leg's dodge tick (no `sprint_first_tick`) is still held, and
    /// the dodge's own refusals still refuse.
    #[test]
    fn a_knock_or_charge_dodge_sprints_past_a_hold() {
        let mut w = flat();
        let mut plan = Plan::new(crate::Aim::Table);
        // The gate takes the task in hand first (its state is per task).
        assert!(!plan.pace_gate(&w, Controls::default()).sprint);
        let pos = w.body.map(|b| b.pos);
        plan.pace.stop(0, pos, true);
        plan.pace.stop(0, pos, true);
        assert!(plan.pace.held(1, pos));
        // A pace leg (a dodge tick, not a knock or charge dodge): held.
        w.ticks = 1;
        plan.dragon.dodge_tick = Some(1);
        assert!(!plan.pace_gate(&w, ahead()).sprint);
        assert_eq!(plan.dragon.dodge_sprinted_ticks, 0);
        // A charge dodge: past the hold, noted once for the dodge.
        plan.dragon.dodges = 3;
        for t in 2..5 {
            w.ticks = t;
            plan.dragon.dodge_tick = Some(t);
            plan.dragon.sprint_first_tick = Some(t);
            assert!(plan.pace_gate(&w, ahead()).sprint, "tick {t}");
        }
        assert_eq!(plan.dragon.dodge_sprinted_ticks, 3);
        let passed: Vec<_> = plan
            .events
            .iter()
            .filter(|e| e.what == "sprint hold passed, dodge")
            .collect();
        assert_eq!(passed.len(), 1, "{:?}", plan.events);
        assert!(passed[0].why.contains("dodge 3"), "{:?}", passed[0]);
        // Its own refusals hold: at the food floor it walks.
        w.ticks = 5;
        plan.dragon.dodge_tick = Some(5);
        plan.dragon.sprint_first_tick = Some(5);
        w.player.food = Some(6);
        assert!(!plan.pace_gate(&w, ahead()).sprint);
        assert_eq!(plan.dragon.dodge_sprinted_ticks, 3);
    }
    // <<< dodge sprint

    #[test]
    fn a_drop_or_water_ahead_refuses() {
        // A hole ahead open past `SAFE_DROP` is a drop.
        let mut w = flat();
        for y in 59..=63 {
            put(&mut w, (0, y, 2), BlockKind::Air);
        }
        assert_eq!(
            judge(&w, HUNGRY, Pace::Walk, &ahead()),
            Verdict::Refused(Refusal::Drop)
        );
        // One whose floor is not loaded is not known safe.
        let mut w = flat();
        put(&mut w, (0, 63, 2), BlockKind::Air);
        assert_eq!(
            judge(&w, HUNGRY, Pace::Walk, &ahead()),
            Verdict::Refused(Refusal::Unseen)
        );
        let mut w = flat();
        put(&mut w, (0, 63, 1), BlockKind::Water);
        assert_eq!(
            judge(&w, HUNGRY, Pace::Walk, &ahead()),
            Verdict::Refused(Refusal::Water)
        );
        let mut w = flat();
        w.body = w.body.map(|b| physics::Body {
            in_water: true,
            ..b
        });
        assert_eq!(
            judge(&w, HUNGRY, Pace::Escape, &ahead()),
            Verdict::Refused(Refusal::Swim)
        );
        // A step up ahead is not a drop.
        let mut w = flat();
        put(&mut w, (0, 64, 2), BlockKind::Stone);
        assert_eq!(judge(&w, HUNGRY, Pace::Walk, &ahead()), Verdict::Sprint);
    }

    #[test]
    fn a_bridge_or_sneak_path_refuses() {
        let w = flat();
        assert_eq!(
            judge(&w, HUNGRY, Pace::Step(Step::Bridge), &ahead()),
            Verdict::Refused(Refusal::Path(Step::Bridge))
        );
        assert_eq!(
            judge(&w, HUNGRY, Pace::Step(Step::Stairs), &ahead()),
            Verdict::Refused(Refusal::Path(Step::Stairs))
        );
        let sneak = Controls {
            sneak: true,
            ..ahead()
        };
        assert_eq!(
            judge(&w, HUNGRY, Pace::Walk, &sneak),
            Verdict::Refused(Refusal::Path(Step::Sneak))
        );
    }

    /// The gate on a planner: a walk that bridged this tick walks and notes why once; the same
    /// walk on plain ground sprints and notes it once.
    #[test]
    fn the_gate_notes_a_begun_sprint_and_a_refusal_once() {
        let mut w = flat();
        let mut plan = Plan::new(crate::Aim::Table);
        let mut walk = crate::walk::Walk::new(
            (0, 64, 40),
            path::Goal::Block { pos: (0, 64, 40) },
            crate::walk::Arrive::Goal,
            0,
        );
        walk.more.step = Some(Step::Bridge);
        plan.task = Task::ToLog(walk.clone());
        for _ in 0..3 {
            let c = plan.pace_gate(&w, ahead());
            assert!(!c.sprint);
        }
        walk.more.step = None;
        plan.task = Task::ToLog(walk);
        // The bridge's refusal holds `HOLD_TICKS`, and the body stands where it was refused: plain
        // ground walks until both are past.
        for t in 1..HOLD_TICKS {
            w.ticks = t;
            assert!(!plan.pace_gate(&w, ahead()).sprint, "held at {t}");
        }
        // Out, and clear of where it was refused.
        w.body = w.body.map(|b| physics::Body {
            pos: [0.5, 64.0, 0.5 + CLEAR_BLOCKS],
            ..b
        });
        for t in HOLD_TICKS..HOLD_TICKS + 3 {
            w.ticks = t;
            assert!(plan.pace_gate(&w, ahead()).sprint, "out at {t}");
        }
        let whats: Vec<&str> = plan.events.iter().map(|e| e.what.as_str()).collect();
        assert_eq!(whats, vec!["sprint refused, bridge", "sprint begun, walk"]);
        assert_eq!(plan.pace.sprint_ticks, 3);
        assert_eq!(plan.pace.refused_ticks, 3 + HOLD_TICKS - 1);
    }

    /// A straight walk of 40 blocks on flat ground, the walk, the gate and the body's physics run
    /// together: one start and at most one stop (CI 46120536785: a walk paused at each waypoint,
    /// and the body stopped and started its sprint every few ticks).
    #[test]
    fn a_straight_walk_starts_its_sprint_once() {
        let mut w = flat();
        let target = (0, 64, 40);
        let mut plan = Plan::new(crate::Aim::Table);
        let mut walk = crate::walk::Walk::new(
            target,
            path::Goal::Block { pos: target },
            crate::walk::Arrive::Goal,
            0,
        );
        assert!(walk.route_now(&w, 0));
        let (mut starts, mut stops, mut sprinted) = (0u32, 0u32, 0u64);
        let mut done = false;
        for t in 1..400u64 {
            w.ticks = t;
            let (c, status) = walk.step(&w, t);
            if status != crate::walk::TaskStatus::Running {
                done = status == crate::walk::TaskStatus::Done;
                break;
            }
            plan.task = Task::ToLog(walk.clone());
            let c = plan.pace_gate(&w, c);
            let Some(body) = w.body else { break };
            let next = {
                let solid = |x, y, z| w.solid(x, y, z);
                let fluid = |x, y, z| w.fluid(x, y, z);
                let surface = |x, y, z| w.surface(x, y, z);
                physics::step_fed(&solid, &fluid, &surface, &body, &c, w.player.food)
            };
            match (body.sprinting, next.sprinting) {
                (false, true) => starts += 1,
                (true, false) => stops += 1,
                (true, true) | (false, false) => {}
            }
            sprinted += u64::from(next.sprinting);
            w.body = Some(next);
        }
        assert!(done, "the walk arrives");
        assert_eq!(starts, 1, "{stops} stops, {sprinted} ticks sprinted");
        assert!(stops <= 1, "{stops} stops");
        assert!(sprinted > 60, "{sprinted} ticks sprinted");
    }

    /// Probe 46122310768: a walk stopped by the same cells again and again. A stop (a refusal,
    /// or the walk not asking while it sprinted) holds until the hold is out and the body is
    /// `CLEAR_BLOCKS` from where it stopped; each stop doubles the next hold; every restart is
    /// noted.
    #[test]
    fn a_stopped_sprint_waits_to_be_clear_and_each_restart_is_noted() {
        let mut w = flat();
        let mut plan = Plan::new(crate::Aim::Table);
        let walk = crate::walk::Walk::new(
            (0, 64, 40),
            path::Goal::Block { pos: (0, 64, 40) },
            crate::walk::Arrive::Goal,
            0,
        );
        plan.task = Task::ToLog(walk);
        let at = |w: &mut World, z: f64| {
            w.body = w.body.map(|b| physics::Body {
                pos: [0.5, 64.0, z],
                ..b
            });
        };
        let mut gate = |w: &mut World, t: u64, c: Controls| {
            w.ticks = t;
            plan.pace_gate(w, c).sprint
        };
        assert!(gate(&mut w, 1, ahead()));
        // The walk lets go of the key for a tick: a stop, though nothing refused.
        let off = Controls {
            forward: false,
            ..ahead()
        };
        assert!(!gate(&mut w, 2, off));
        // Long after the hold, but standing where it stopped: still held.
        assert!(!gate(&mut w, 200, ahead()));
        // Clear of it: started again, and noted.
        at(&mut w, 0.5 + CLEAR_BLOCKS);
        assert!(gate(&mut w, 201, ahead()));
        // The second stop holds twice as long, wherever the body is.
        assert!(!gate(&mut w, 202, off));
        at(&mut w, 20.5);
        assert!(!gate(&mut w, 202 + HOLD_TICKS, ahead()));
        assert!(gate(&mut w, 202 + 2 * HOLD_TICKS, ahead()));
        let whats: Vec<&str> = plan.events.iter().map(|e| e.what.as_str()).collect();
        assert_eq!(
            whats,
            vec![
                "sprint begun, walk",
                "sprint restarted, 1",
                "sprint restarted, 2"
            ]
        );
        assert_eq!(plan.pace.stops, 2);
    }

    // >>> strafe (70): wall L3.
    /// Race 46157448809 rs-l02-b04: a creeper retreat's holds doubled to 160 ticks while the
    /// creeper closed. In a never-fight retreat, three stops each hold `HOLD_TICKS`, never more;
    /// the stops a walk would double are noted.
    #[test]
    fn a_never_fight_retreat_holds_its_sprint_at_the_base() {
        let goals: crate::make::Goals =
            toml::from_str(include_str!("../../../config/goals.toml")).unwrap();
        let table = std::sync::Arc::new(crate::make::Table::new(&goals).unwrap());
        let mut w = flat();
        w.step(&world::Event::Packet(protocol::S2c::AddEntity {
            id: 145,
            uuid: [0; 16],
            kind: data::EntityKind::Creeper.id(),
            x: 0.5,
            y: 64.0,
            z: -4.5,
            velocity: [0.0; 3],
        }));
        let mut plan = Plan::with_table(crate::Aim::Table, table.clone());
        let d = crate::defend::Defend::new(&w, 145, data::EntityKind::Creeper, &table.survival, 0);
        assert_eq!(d.stance, crate::defend::Stance::Retreat);
        plan.task = Task::Defend(Box::new(d));
        let off = Controls {
            forward: false,
            ..ahead()
        };
        let mut t = 1;
        for stop in 1..=3 {
            // Clear of the last stop, its base hold out: the sprint starts again.
            w.body = w.body.map(|b| physics::Body {
                pos: [0.5, 64.0, 0.5 + 4.0 * f64::from(stop)],
                ..b
            });
            w.ticks = t;
            assert!(
                plan.pace_gate(&w, ahead()).sprint,
                "stop {stop}: {:?}",
                plan.events
            );
            w.ticks = t + 1;
            assert!(!plan.pace_gate(&w, off).sprint);
            assert_eq!(plan.pace.stops, stop);
            assert_eq!(plan.pace.held_until, t + 1 + HOLD_TICKS, "stop {stop}");
            t += 1 + HOLD_TICKS;
        }
        let held = plan
            .events
            .iter()
            .filter(|e| e.what == "sprint hold not doubled, never-fight retreat")
            .count();
        assert_eq!(held, 2, "stops 2 and 3: {:?}", plan.events);
    }
    // <<< strafe (70)

    /// After a pace note, what the bot is doing and why still name the task (race 46132613146).
    #[test]
    fn a_pace_note_never_reads_as_the_task() {
        let w = flat();
        let mut plan = Plan::new(crate::Aim::Table);
        plan.note(
            0,
            "walk to log (0, 64, 40)".to_owned(),
            "the nearest log".to_owned(),
        );
        plan.task = Task::ToLog(crate::walk::Walk::new(
            (0, 64, 40),
            path::Goal::Block { pos: (0, 64, 40) },
            crate::walk::Arrive::Goal,
            0,
        ));
        assert!(plan.pace_gate(&w, ahead()).sprint);
        assert!(plan.events.last().is_some_and(|e| is_note(&e.what)));
        assert_eq!(
            plan.last_task_event().map(|e| e.what.as_str()),
            Some("walk to log (0, 64, 40)")
        );
        assert_eq!(plan.why(), "the nearest log");
    }

    /// A world of stone under `floor(z)` (from y 55 up), air above it to y 70, x -4 to 20, z -4
    /// to 40; the body on its floor at (0.5, z0), facing south.
    fn floored(floor: impl Fn(i32) -> i32, z0: f64) -> World {
        let mut w = World::new();
        for x in -4..=20 {
            for z in -4..=40 {
                let f = floor(z);
                for y in 55..=70 {
                    put(
                        &mut w,
                        (x, y, z),
                        if y <= f {
                            BlockKind::Stone
                        } else {
                            BlockKind::Air
                        },
                    );
                }
            }
        }
        #[allow(clippy::cast_possible_truncation)]
        let y = f64::from(floor(z0.floor() as i32) + 1);
        w.body = Some(physics::Body {
            pos: [0.5, y, z0],
            on_ground: true,
            ..physics::Body::default()
        });
        w.player.food = Some(20);
        w.player.saturation = Some(5.0);
        w
    }

    /// Down a staircase of one-block steps (one every two blocks): every step sprints.
    #[test]
    fn a_walk_down_one_block_steps_sprints_all_the_way() {
        let floor = |z: i32| 66 - z.max(0) / 2;
        for i in 0..24 {
            let z0 = 0.5 + f64::from(i) * 0.5;
            let w = floored(floor, z0);
            assert_eq!(
                judge(&w, HUNGRY, Pace::Walk, &ahead()),
                Verdict::Sprint,
                "at z {z0}"
            );
        }
    }

    /// A ledge four blocks down (past `SAFE_DROP`) refuses; three down does not.
    #[test]
    fn a_four_block_ledge_refuses() {
        let w = floored(|z| if z >= 2 { 59 } else { 63 }, 0.5);
        assert_eq!(
            judge(&w, HUNGRY, Pace::Walk, &ahead()),
            Verdict::Refused(Refusal::Drop)
        );
        let w = floored(|z| if z >= 2 { 60 } else { 63 }, 0.5);
        assert_eq!(judge(&w, HUNGRY, Pace::Walk, &ahead()), Verdict::Sprint);
    }

    /// Against a one-block step up (the walk's `JumpUp`), the collision is the step: the sprint
    /// is kept, no "wall" noted. Against a wall two high it is a wall.
    #[test]
    fn a_step_up_is_not_a_wall() {
        let mut plan = Plan::new(crate::Aim::Table);
        plan.task = Task::ToLog(crate::walk::Walk::new(
            (0, 64, 40),
            path::Goal::Block { pos: (0, 64, 40) },
            crate::walk::Arrive::Goal,
            0,
        ));
        let mut w = floored(|z| if z >= 1 { 64 } else { 63 }, 0.5);
        w.body = w.body.map(|b| physics::Body {
            pos: [0.5, 64.0, 0.7],
            horizontal_collision: true,
            ..b
        });
        for t in 0..5 {
            w.ticks = t;
            assert!(plan.pace_gate(&w, ahead()).sprint, "tick {t}");
        }
        assert!(plan.events.iter().all(|e| e.what != "sprint refused, wall"));
        let mut w = floored(|z| if z >= 1 { 65 } else { 63 }, 0.5);
        w.body = w.body.map(|b| physics::Body {
            pos: [0.5, 64.0, 0.7],
            horizontal_collision: true,
            ..b
        });
        w.ticks = 10;
        assert!(!plan.pace_gate(&w, ahead()).sprint);
        assert!(plan.events.iter().any(|e| e.what == "sprint refused, wall"));
    }

    /// Probe 46154734789: with nothing edible held a walk keeps food at the regen line (18);
    /// with bread held the old budget applies; a creeper retreat and an escape sprint anyway.
    #[test]
    fn with_nothing_to_eat_a_walk_keeps_food_at_the_regen_line() {
        let mut w = flat();
        w.player.saturation = Some(0.0);
        w.player.food = Some(REGEN_FLOOR);
        assert_eq!(
            judge_fed(&w, HUNGRY, false, Pace::Walk, &ahead()),
            Verdict::Refused(Refusal::Regen)
        );
        assert_eq!(
            judge_fed(&w, HUNGRY, true, Pace::Walk, &ahead()),
            Verdict::Sprint
        );
        w.player.food = Some(17);
        assert_eq!(
            judge_fed(
                &w,
                HUNGRY,
                false,
                Pace::Retreat { never_fight: true },
                &ahead()
            ),
            Verdict::Sprint
        );
        assert_eq!(
            judge_fed(&w, HUNGRY, false, Pace::Escape, &ahead()),
            Verdict::Sprint
        );
        // From 20 with nothing to eat: the FoodData model, about 2 points' 80 metres sprinted,
        // and the food never under 18.
        w.player.food = Some(20);
        let step = 0.280_617;
        let (mut exhaustion, mut sprinted) = (0.0f64, 0.0f64);
        for _ in 0..4000 {
            if judge_fed(&w, HUNGRY, false, Pace::Walk, &ahead()) == Verdict::Sprint {
                sprinted += step;
                exhaustion += 0.1 * step;
            }
            if exhaustion > 4.0 {
                exhaustion -= 4.0;
                w.player.food = w.player.food.map(|f| f - 1);
            }
            assert!(w.player.food.is_some_and(|f| f >= REGEN_FLOOR));
        }
        let budget = f64::from(20 - REGEN_FLOOR) * METRES_PER_POINT;
        assert!((sprinted - budget).abs() <= step, "sprinted {sprinted}");
    }

    /// The gate reads what is held: no food, then bread.
    #[test]
    fn the_gate_reads_whether_food_is_held() {
        let mut plan = Plan::new(crate::Aim::Table);
        plan.task = Task::ToLog(crate::walk::Walk::new(
            (0, 64, 40),
            path::Goal::Block { pos: (0, 64, 40) },
            crate::walk::Arrive::Goal,
            0,
        ));
        let mut w = flat();
        w.player.food = Some(REGEN_FLOOR);
        w.player.saturation = Some(0.0);
        assert!(!plan.pace_gate(&w, ahead()).sprint);
        assert!(
            plan.events
                .iter()
                .any(|e| e.what == "sprint refused, regen")
        );
        let mut plan = Plan::new(crate::Aim::Table);
        plan.task = Task::ToLog(crate::walk::Walk::new(
            (0, 64, 40),
            path::Goal::Block { pos: (0, 64, 40) },
            crate::walk::Arrive::Goal,
            0,
        ));
        w.inventory.slots.insert(36, (data::ItemKind::Bread, 3));
        assert!(plan.pace_gate(&w, ahead()).sprint);
    }

    /// The gate only ever writes `sprint`: every other key, the look and the pitch are the
    /// task's own, whatever the verdict (lead-56 on the planner test's walk under the log).
    #[test]
    fn the_gate_changes_nothing_but_the_sprint_key() {
        let cases: Vec<(World, Controls)> = vec![
            (flat(), ahead()),
            (
                flat(),
                Controls {
                    jump: true,
                    yaw: 37.0,
                    pitch: Some(12.0),
                    ..ahead()
                },
            ),
            (
                flat(),
                Controls {
                    sneak: true,
                    ..ahead()
                },
            ),
            (
                flat(),
                Controls {
                    forward: false,
                    ..ahead()
                },
            ),
            {
                let mut w = flat();
                put(&mut w, (0, 63, 2), BlockKind::Lava);
                (w, ahead())
            },
            {
                let mut w = flat();
                w.player.food = Some(HUNGRY);
                w.player.saturation = Some(0.0);
                (w, ahead())
            },
        ];
        let mut plan = Plan::new(crate::Aim::Table);
        plan.task = Task::ToLog(crate::walk::Walk::new(
            (0, 64, 40),
            path::Goal::Block { pos: (0, 64, 40) },
            crate::walk::Arrive::Goal,
            0,
        ));
        for (t, (mut w, c)) in cases.into_iter().enumerate() {
            for tick in 0..3u64 {
                w.ticks = 100 * t as u64 + tick;
                let out = plan.pace_gate(&w, c);
                assert_eq!(
                    Controls {
                        sprint: c.sprint,
                        ..out
                    },
                    c,
                    "case {t} tick {tick}"
                );
            }
        }
    }

    /// A walk to within reach of a block 3 over the floor: the cell under it is in `Near`'s
    /// range (height counted) but not the arrival's (`PICKUP_RISE` 2). The reach walk's goal is
    /// the arrival's rule, so its route never ends there: it goes up the step beside it.
    #[test]
    fn a_reach_walks_route_never_ends_where_it_cannot_arrive() {
        let mut w = flat();
        put(&mut w, (1, 64, 10), BlockKind::Stone);
        for y in 65..=68 {
            for x in -1..=2 {
                for z in 8..=12 {
                    if (x, y, z) != (1, 64, 10) {
                        put(&mut w, (x, y, z), BlockKind::Air);
                    }
                }
            }
        }
        let mut walk = crate::walk::Walk::to_block((0, 67, 10), 0);
        assert!(walk.route_now(&w, 0));
        let end = walk.waypoints.as_ref().and_then(|v| v.last().copied());
        assert_eq!(end, Some((1, 65, 10)), "{:?}", walk.waypoints);
        assert!(walk.more.said.is_empty(), "{:?}", walk.more.said);
        assert!(walk.goal.done((1, 65, 10)) && !walk.goal.done((0, 64, 10)));
    }

    /// The constants are config/sprint.toml's `[policy]` (and its `[exhaustion]`, which they
    /// come from).
    #[test]
    fn the_policy_is_config_sprint_toml() {
        let t: toml::Table =
            toml::from_str(include_str!("../../../config/sprint.toml")).unwrap_or_default();
        let get = |table: &str, key: &str| {
            t.get(table)
                .and_then(|v| v.get(key))
                .and_then(|v| v.as_float().or_else(|| v.as_integer().map(|i| i as f64)))
        };
        assert_eq!(get("policy", "metres_per_point"), Some(METRES_PER_POINT));
        assert_eq!(get("policy", "look_ahead"), Some(f64::from(LOOK_AHEAD)));
        assert_eq!(get("policy", "hold_ticks"), Some(HOLD_TICKS as f64));
        assert_eq!(get("policy", "clear_blocks"), Some(CLEAR_BLOCKS));
        assert_eq!(get("policy", "safe_drop"), Some(f64::from(SAFE_DROP)));
        assert_eq!(get("policy", "regen_floor"), Some(f64::from(REGEN_FLOOR)));
        assert_eq!(REGEN_FLOOR, crate::eat::HEALS_FROM);
        assert_eq!(
            get("policy", "max_doublings"),
            Some(f64::from(MAX_DOUBLINGS))
        );
        assert_eq!(
            get("policy", "lava_drop"),
            Some(f64::from(crate::walk::LAVA_DROP))
        );
        let per_point = get("exhaustion", "per_point").unwrap_or_default();
        let per_metre = get("exhaustion", "sprint_per_metre").unwrap_or(1.0);
        assert!((per_point / per_metre - METRES_PER_POINT).abs() < 1e-9);
        assert_eq!(
            get("start", "food_above"),
            Some(f64::from(physics::SPRINT_FOOD_FLOOR))
        );
    }
}
