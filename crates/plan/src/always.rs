//! A task is always chosen (item 2b, config/always.toml): when the planner's tick has chosen
//! Idle past `idle_choices` times in a row, the first rung of a fixed ladder whose facts hold
//! is chosen instead. Pure over `AlwaysView`, which the planner fills from the world; the
//! planner turns the rung into a task.
//!
//! The ladder, from sprint 50241337631's twelve stuck cases (JOURNAL Dec 18): food first (two
//! bots starved idle at hp 1); then what boxes the feet (gravel over a step or at the feet,
//! three bots; water or lava beside a step, three); then the memory that refuses every way (the
//! explored-already ring, two wood bots and the peak with no water); the night's shelter dug
//! with the pickaxe held (one bot asked for a hand dig with an iron pickaxe in the pack); a dig
//! out of any block a pickaxe takes; and a bounded wait last, never the cap's.

use serde::Deserialize;

/// config/always.toml, compiled in.
pub const ALWAYS_TOML: &str = include_str!("../../../config/always.toml");

/// config/always.toml: each number with its source there.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct AlwaysRules {
    pub enabled: bool,
    pub idle_choices: u32,
    pub hungry_below: i32,
    pub rung_rest_ticks: u64,
    pub failed_tasks: u32,
    pub rung_tries: u32,
    /// Dimensions the ladder is asked in, by name; empty is everywhere.
    #[serde(default)]
    pub dimensions: Vec<String>,
    /// Aims the ladder is asked under, by `Aim::parse` name; empty is every aim.
    #[serde(default)]
    pub aims: Vec<String>,
    /// A rung's own firings before it rests, by its kind name, in place of `rung_tries`.
    #[serde(default)]
    pub tries: std::collections::BTreeMap<String, u32>,
    /// Ticks after a rung of this kind fired in which it is chosen again ahead of the ladder and
    /// the planner while its facts hold (a descent kept on, not undone by the next choice).
    #[serde(default)]
    pub hold: std::collections::BTreeMap<String, u64>,
}

impl AlwaysRules {
    pub fn parse(text: &str) -> Result<Self, String> {
        toml::from_str(text).map_err(|e| format!("config/always.toml: {e}"))
    }

    pub fn compiled() -> Result<Self, String> {
        Self::parse(ALWAYS_TOML)
    }
}

/// Whether the ladder is asked in this dimension: no list is everywhere, and an unknown
/// dimension is not asked under a list.
pub fn in_dimension(r: &AlwaysRules, dimension: Option<&str>) -> bool {
    r.dimensions.is_empty() || dimension.is_some_and(|d| r.dimensions.iter().any(|n| n == d))
}

/// Whether the ladder is asked under this aim: no list is every aim. An aim that holds still
/// (`hold`) idles on purpose, and the ladder would dig under it.
pub fn under_aim(r: &AlwaysRules, aim: crate::Aim) -> bool {
    r.aims.is_empty() || r.aims.iter().any(|n| crate::Aim::parse(n) == Some(aim))
}

pub type Cell = (i32, i32, i32);

/// What the planner knows when it would idle.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AlwaysView {
    pub food: i32,
    /// Safe food held.
    pub food_held: bool,
    /// Uses left over the held pickaxes (any tier).
    pub pickaxe_uses: i32,
    /// A falling block (gravel, sand) in the feet or head cell, or over a cell a refused step
    /// would open: the nearest such cell.
    pub falling: Option<Cell>,
    /// Water or lava beside a cell a refused step would open: that fluid cell.
    pub fluid_beside: Option<Cell>,
    /// Every explore heading refused as explored already.
    pub explored_ring: bool,
    /// Night, and the night gate held the mining back with no shelter made.
    pub night_unsheltered: bool,
    /// The night's shelter is being made or held (a hut, a shaft, a pocket, a bed): its idle is
    /// a wait on purpose. Switch-on replay 1075: the ladder dug out of a hut being built and
    /// dropped the bot 35 blocks into a cave.
    pub night_hold: bool,
    /// A solid block beside the feet or head a pickaxe breaks (not a fluid's wall, not over a
    /// falling block): the cell to dig out through.
    pub dig_out: Option<Cell>,
    /// The cell under the feet when a held pickaxe or the hand breaks it and a solid floor lies
    /// under it (a drop of one): the way down off a peak with no walk. Switch-on replay 1079:
    /// hp 1 on a peak at y 160, every explore and food walk NoPath, 24 forages to the cap.
    pub dig_down: Option<Cell>,
    /// Rungs refused for a while (`rung_rest_ticks`) because they changed nothing.
    pub resting: Vec<Rung>,
}

/// A rung of the ladder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rung {
    /// The planner's memory forgotten: a fresh planner for the same aim chooses from the world
    /// (director, Dec 18 8:30: probe 1067 and 1064, a fresh planner acted in 5 of 12 stuck
    /// cases where the restored one idled).
    Forget,
    /// Eat the safe food held.
    Eat,
    /// No food held and hungry: the food walk, the explored ring set aside.
    Forage,
    /// Dig the falling block at the cell (again as more falls into it).
    DigFalling(Cell),
    /// Place a block into the fluid cell beside the step.
    SealFluid(Cell),
    /// Forget the explored-already ring and explore on.
    ForgetExplored,
    /// Dig a shelter pocket into the wall with the pickaxe held.
    Shelter,
    /// Dig the solid cell beside the body to get out.
    DigOut(Cell),
    /// Dig the cell under the feet: down one block onto a floor.
    DigDown(Cell),
    /// Nothing holds: a bounded wait (the rung rest), noted.
    Wait,
}

impl Rung {
    /// The rung's kind, for the rest list (cells aside).
    #[must_use]
    pub fn kind(self) -> &'static str {
        match self {
            Rung::Forget => "forget",
            Rung::Eat => "eat",
            Rung::Forage => "forage",
            Rung::DigFalling(_) => "dig falling",
            Rung::SealFluid(_) => "seal fluid",
            Rung::ForgetExplored => "forget explored",
            Rung::Shelter => "shelter",
            Rung::DigOut(_) => "dig out",
            Rung::DigDown(_) => "dig down",
            Rung::Wait => "wait",
        }
    }
}

/// The first rung whose facts hold and that is not resting; `Wait` when none.
#[must_use]
pub fn choose(v: &AlwaysView, r: &AlwaysRules) -> Rung {
    let hungry = v.food < r.hungry_below;
    let digs = v.pickaxe_uses > 0;
    if v.night_hold {
        return if hungry && v.food_held {
            Rung::Eat
        } else {
            Rung::Wait
        };
    }
    let ladder = [
        Some(Rung::Forget),
        (hungry && v.food_held).then_some(Rung::Eat),
        (hungry && !v.food_held).then_some(Rung::Forage),
        v.falling.map(Rung::DigFalling),
        v.fluid_beside.map(Rung::SealFluid),
        v.explored_ring.then_some(Rung::ForgetExplored),
        (v.night_unsheltered && digs).then_some(Rung::Shelter),
        v.dig_out.filter(|_| digs).map(Rung::DigOut),
        v.dig_down.map(Rung::DigDown),
    ];
    ladder
        .into_iter()
        .flatten()
        .find(|rung| !v.resting.iter().any(|s| s.kind() == rung.kind()))
        .unwrap_or(Rung::Wait)
}

/// A rung's firings in the current stretch and the tick it rests until (`Plan::always_rungs`).
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RungCount {
    pub kind: String,
    pub fired: u32,
    pub rest_until: u64,
    /// The tick it last fired.
    #[serde(default)]
    pub last: u64,
}

const SIDES4: [(i32, i32); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];

fn kind_at(w: &world::World, (x, y, z): Cell) -> Option<data::BlockKind> {
    w.block_at(world::BlockPos::new(x, y, z))
}

fn is_fluid(k: Option<data::BlockKind>) -> bool {
    matches!(k, Some(data::BlockKind::Water | data::BlockKind::Lava))
}

fn is_open(k: Option<data::BlockKind>) -> bool {
    matches!(
        k,
        Some(data::BlockKind::Air | data::BlockKind::CaveAir | data::BlockKind::VoidAir)
    )
}

/// The lowest falling block in the four columns beside the feet, from the feet's height to three
/// over the head: the one a dig from the side brings the rest of its column down into.
#[must_use]
pub fn falling_beside(w: &world::World, feet: Cell) -> Option<Cell> {
    (0..=3)
        .flat_map(|dy| {
            SIDES4
                .iter()
                .map(move |(dx, dz)| (feet.0 + dx, feet.1 + dy, feet.2 + dz))
        })
        .find(|c| crate::stairs::falls(kind_at(w, *c)))
}

/// Water or lava beside the feet, the head, or the cell over the head's side (a step's head).
#[must_use]
pub fn fluid_beside(w: &world::World, feet: Cell) -> Option<Cell> {
    (0..=2)
        .flat_map(|dy| {
            SIDES4
                .iter()
                .map(move |(dx, dz)| (feet.0 + dx, feet.1 + dy, feet.2 + dz))
        })
        .find(|c| is_fluid(kind_at(w, *c)))
}

/// A solid cell beside the feet or head that a held pickaxe breaks, with no fluid in it and
/// nothing falling over it: the head's first, so a level step opens.
#[must_use]
pub fn dig_out_beside(w: &world::World, feet: Cell, tools: &[data::ItemKind]) -> Option<Cell> {
    SIDES4.iter().find_map(|(dx, dz)| {
        let low = (feet.0 + dx, feet.1, feet.2 + dz);
        let high = (feet.0 + dx, feet.1 + 1, feet.2 + dz);
        let over = (feet.0 + dx, feet.1 + 2, feet.2 + dz);
        if crate::stairs::falls(kind_at(w, over)) || is_fluid(kind_at(w, over)) {
            return None;
        }
        let under_low = kind_at(w, (low.0, low.1 - 1, low.2));
        let low_floored = !is_open(under_low) && !is_fluid(under_low);
        [high, low].into_iter().find(|c| {
            let k = kind_at(w, *c);
            (*c == high || low_floored)
                && !is_open(k)
                && !is_fluid(k)
                && k.is_some_and(|b| {
                    tools.iter().any(|t| {
                        data::dig::break_ticks(b, Some(*t), false, true).is_some_and(|n| n <= 200)
                    })
                })
        })
    })
}

/// The cell under the feet, when it breaks by hand or by one of `tools` in 200 ticks, holds no
/// fluid, and a solid floor lies under it (one block down, never a fall), with no fluid beside it.
#[must_use]
pub fn dig_down_cell(w: &world::World, feet: Cell, tools: &[data::ItemKind]) -> Option<Cell> {
    let under = (feet.0, feet.1 - 1, feet.2);
    let floor = (feet.0, feet.1 - 2, feet.2);
    let k = kind_at(w, under)?;
    let f = kind_at(w, floor);
    let breaks = std::iter::once(None)
        .chain(tools.iter().map(|t| Some(*t)))
        .any(|t| data::dig::break_ticks(k, t, false, true).is_some_and(|n| n <= 200));
    let wet = SIDES4
        .iter()
        .any(|(dx, dz)| is_fluid(kind_at(w, (under.0 + dx, under.1, under.2 + dz))));
    (breaks
        && !is_open(Some(k))
        && !is_fluid(Some(k))
        && !is_open(f)
        && !is_fluid(f)
        && f.is_some()
        && !wet)
        .then_some(under)
}

/// Blocks a fluid cell is filled with, first held first (never one that falls).
const FILLERS: [data::ItemKind; 4] = [
    data::ItemKind::Cobblestone,
    data::ItemKind::CobbledDeepslate,
    data::ItemKind::Dirt,
    data::ItemKind::Netherrack,
];

impl crate::Plan {
    /// Item 2b: the ladder in place of `chosen` when it is due (config/always.toml): `chosen`
    /// Idle for `idle_choices` choices in a row, or `failed_tasks` tasks failed in a row. Each
    /// firing is noted "always: <rung>"; a rung fired `rung_tries` times rests
    /// `rung_rest_ticks` so the next one down is tried.
    pub(crate) fn always_gate(
        &mut self,
        w: &world::World,
        chosen: crate::Task,
        tick: u64,
    ) -> crate::Task {
        let Ok(r) = AlwaysRules::compiled() else {
            return chosen;
        };
        let idle = matches!(chosen, crate::Task::Idle);
        // A held rung (config/always.toml [hold]): fired within its hold and not resting.
        let held: Vec<String> = self
            .always_rungs
            .iter()
            .filter(|c| {
                r.hold
                    .get(&c.kind)
                    .is_some_and(|h| c.fired > 0 && tick < c.last + h && tick >= c.rest_until)
            })
            .map(|c| c.kind.clone())
            .collect();
        let due = r.enabled
            && in_dimension(&r, w.dimension.as_ref().map(|d| d.name.as_str()))
            && under_aim(&r, self.aim)
            && ((idle && self.idle_run + 1 >= u64::from(r.idle_choices))
                || self.failed_in_row >= r.failed_tasks
                || !held.is_empty());
        if !due {
            return chosen;
        }
        let Some(body) = w.body else {
            return chosen;
        };
        let feet = crate::path::feet_cell(body.pos);
        let tools = crate::food::night::dig_tools(w);
        let rules = self.table.as_ref().map(|t| t.survival.clone());
        let food_item = rules.as_ref().and_then(|s| crate::eat::best_food(w, s));
        let explored_ring = SIDES4.iter().all(|d| {
            let target = crate::explore::ahead_of(feet, *d, crate::EXPLORE_DISTANCE);
            self.explored
                .iter()
                .any(|e| crate::explore::explored_near(*e, target))
        });
        let resting: Vec<Rung> = self
            .always_rungs
            .iter()
            .filter(|c| tick < c.rest_until)
            .filter_map(|c| rung_of_kind(&c.kind))
            .collect();
        let view = AlwaysView {
            food: w.player.food.unwrap_or(20),
            food_held: food_item.is_some(),
            pickaxe_uses: crate::reserve::pick_uses(w),
            falling: falling_beside(w, feet),
            fluid_beside: fluid_beside(w, feet),
            explored_ring,
            night_unsheltered: matches!(self.food_up.night.phase, crate::food::night::Phase::Bare),
            night_hold: !matches!(
                self.food_up.night.phase,
                crate::food::night::Phase::Day
                    | crate::food::night::Phase::Out
                    | crate::food::night::Phase::Bare
            ),
            dig_out: dig_out_beside(w, feet, &tools),
            dig_down: dig_down_cell(w, feet, &tools),
            resting,
        };
        // A held descent goes on while there is a cell under the feet to dig (redo 1093: the
        // planner's stairs up laid a floor back into each cell dug down).
        let rung = match view.dig_down {
            Some(c) if held.iter().any(|k| k == Rung::DigDown(c).kind()) => Rung::DigDown(c),
            _ => choose(&view, &r),
        };
        // Due by the hold alone: only the held rung itself takes the choice from the planner.
        let normal_due = (idle && self.idle_run + 1 >= u64::from(r.idle_choices))
            || self.failed_in_row >= r.failed_tasks;
        if !normal_due && !matches!(rung, Rung::DigDown(_)) {
            return chosen;
        }
        if rung == Rung::Forget {
            self.forget_and_replan(tick, &r);
            return crate::Task::Idle;
        }
        let task = match rung {
            Rung::Eat => food_item.map(|f| crate::Task::Eat(crate::eat::Eat::new(w, f, tick))),
            Rung::Forage | Rung::ForgetExplored => {
                self.explored.clear();
                self.explore_walk(w, tick, "always: the explored ring forgotten")
            }
            Rung::DigFalling(c) | Rung::DigOut(c) | Rung::DigDown(c) => {
                Some(crate::Task::Dig(crate::dig::Dig::new(w, c, tick)))
            }
            Rung::SealFluid(c) => {
                // The click goes out as an act; the task stays Idle (as home_seal).
                self.seal_fluid(w, c, tick);
                None
            }
            Rung::Shelter => {
                // The night's own steps again, now with the tools held (`dig_with_tools`).
                self.food_up.night.phase = crate::food::night::Phase::Day;
                None
            }
            Rung::Wait | Rung::Forget => None,
        };
        let wait_noted = rung == Rung::Wait
            && self
                .events
                .iter()
                .rev()
                .find(|e| e.what == "always: wait")
                .is_some_and(|e| tick < e.tick + crate::IDLE_NOTE_TICKS);
        if !wait_noted {
            self.note(
                tick,
                format!("always: {}", rung.kind()),
                format!(
                    "{} ({:?}); food {}, {} pickaxe uses, idle run {}, failed in a row {}",
                    if task.is_some() { "a task" } else { "no task" },
                    rung,
                    view.food,
                    view.pickaxe_uses,
                    self.idle_run,
                    self.failed_in_row
                ),
            );
        }
        if rung != Rung::Wait {
            let rest = r.rung_rest_ticks;
            let tries = r.tries.get(rung.kind()).copied().unwrap_or(r.rung_tries);
            match self.always_rungs.iter_mut().find(|c| c.kind == rung.kind()) {
                Some(c) => {
                    if tick >= c.rest_until && c.fired >= tries {
                        c.fired = 0;
                    }
                    c.fired += 1;
                    c.last = tick;
                    if c.fired >= tries {
                        c.rest_until = tick + rest;
                    }
                }
                None => self.always_rungs.push(RungCount {
                    kind: rung.kind().to_owned(),
                    fired: 1,
                    rest_until: 0,
                    last: tick,
                }),
            }
        }
        task.unwrap_or(chosen)
    }
}

impl crate::Plan {
    /// Rung 0: the planner's memory (task, refusals, retry clocks, the reserve's climb, the
    /// explored ring, counters) replaced by a fresh planner's for the same aim and tables, as
    /// `replan` makes it. Kept: the ledger not yet written, the acts not yet sent, the
    /// ladder's own counts (Forget rests `rung_rest_ticks` after each), and what stands in the
    /// world for later stages (the home chest and cache, structures seen, beds, a death's
    /// drops), and the ledger's counters (events, task numbers, the task in hand to close).
    /// Noted "always: forget".
    pub(crate) fn forget_and_replan(&mut self, tick: u64, r: &AlwaysRules) {
        let mut fresh = crate::Plan::new(self.aim);
        fresh.table = self.table.clone();
        fresh.keep = self.keep.clone();
        fresh.events = std::mem::take(&mut self.events);
        fresh.records = std::mem::take(&mut self.records);
        fresh.acts = std::mem::take(&mut self.acts);
        fresh.stash = self.stash.clone();
        fresh.structures = self.structures.clone();
        fresh.recover = self.recover.clone();
        fresh.beds = self.beds.clone();
        // The ledger's own counters carry on: the shell takes `events_since` its last count, and
        // `track` closes the task in hand (`open`) as dropped this tick. A fresh count lost the
        // notes after a forget (switch-on replay 1073: no "always: forget" in the ledger, task
        // numbers from #7 again).
        fresh.event_count = self.event_count;
        fresh.task_serial = self.task_serial;
        fresh.task_counts = std::mem::take(&mut self.task_counts);
        fresh.open = self.open.take();
        let mut rungs = std::mem::take(&mut self.always_rungs);
        match rungs.iter_mut().find(|c| c.kind == Rung::Forget.kind()) {
            Some(c) => {
                c.fired += 1;
                c.rest_until = tick + r.rung_rest_ticks;
            }
            None => rungs.push(RungCount {
                kind: Rung::Forget.kind().to_owned(),
                fired: 1,
                rest_until: tick + r.rung_rest_ticks,
                last: tick,
            }),
        }
        let fired = rungs
            .iter()
            .find(|c| c.kind == Rung::Forget.kind())
            .map_or(0, |c| c.fired);
        let (task, idle_run, failed) = (self.task.name(), self.idle_run, self.failed_in_row);
        fresh.always_rungs = rungs;
        *self = fresh;
        self.note(
            tick,
            "always: forget".to_owned(),
            format!(
                "a fresh planner for {:?} in place of the old ({task} in hand, idle run {idle_run}, failed in a row {failed}); forget {fired} in the run",
                self.aim
            ),
        );
    }
}

/// Blocks from the eye a seal's click reaches (vanilla's 4.5, as home.rs's SEAL_REACH).
const SEAL_REACH: f64 = 4.5;

/// The top of a fluid column from `c` (a fall is sealed from the top down) and a solid cell
/// beside it with the face a click puts a block into it from: under it first, then the sides,
/// then over it. None when the top is out of `SEAL_REACH` of `eye` or nothing solid touches it.
#[must_use]
pub fn seal_click(w: &world::World, c: Cell, eye: [f64; 3]) -> Option<(Cell, Cell, i8)> {
    let mut top = c;
    while is_fluid(kind_at(w, (top.0, top.1 + 1, top.2))) {
        top = (top.0, top.1 + 1, top.2);
    }
    let d = (0..3)
        .map(|i| (eye[i] - (f64::from([top.0, top.1, top.2][i]) + 0.5)).powi(2))
        .sum::<f64>()
        .sqrt();
    if d > SEAL_REACH {
        return None;
    }
    let solid = |n: Cell| {
        let k = kind_at(w, n);
        k.is_some() && !is_open(k) && !is_fluid(k)
    };
    [
        ((top.0, top.1 - 1, top.2), 1),
        ((top.0 + 1, top.1, top.2), 4),
        ((top.0 - 1, top.1, top.2), 5),
        ((top.0, top.1, top.2 + 1), 2),
        ((top.0, top.1, top.2 - 1), 3),
        ((top.0, top.1 + 1, top.2), 0),
    ]
    .into_iter()
    .find(|(n, _)| solid(*n))
    .map(|(n, f)| (top, n, f))
}

impl crate::Plan {
    /// The seal rung's click (home_seal's way, home.rs): a filler held, used on a solid block's
    /// face beside the fluid cell's column top. Replay 1076: a `Place` into the water cell
    /// failed at once each time (it places only into an empty cell, on a floor's top).
    fn seal_fluid(&mut self, w: &world::World, c: Cell, tick: u64) {
        let Some(body) = w.body else {
            return;
        };
        let eye = [body.pos[0], body.pos[1] + 1.62, body.pos[2]];
        let Some((target, click, face)) = seal_click(w, c, eye) else {
            return;
        };
        let Some(item) = FILLERS
            .iter()
            .copied()
            .find(|k| crate::craft::count(w, *k) > 0)
        else {
            return;
        };
        if w.window.is_some() || w.click.is_some() || !self.acts.is_empty() {
            return;
        }
        match crate::hold::toward(w, item) {
            crate::hold::Hold::Held => {
                self.acts.push(world::Act::UseOn {
                    pos: world::BlockPos::new(click.0, click.1, click.2),
                    face,
                });
                self.note(
                    tick,
                    format!("always: fluid sealed at {target:?}"),
                    format!("{item:?} on {click:?} face {face}"),
                );
            }
            crate::hold::Hold::Act(act) => self.acts.push(act),
            crate::hold::Hold::Wait | crate::hold::Hold::Missing => {}
        }
    }
}

/// The rung of a kind name, a cell aside (for the rest list).
fn rung_of_kind(kind: &str) -> Option<Rung> {
    let z = (0, 0, 0);
    [
        Rung::Forget,
        Rung::Eat,
        Rung::Forage,
        Rung::DigFalling(z),
        Rung::SealFluid(z),
        Rung::ForgetExplored,
        Rung::Shelter,
        Rung::DigOut(z),
        Rung::DigDown(z),
        Rung::Wait,
    ]
    .into_iter()
    .find(|r| r.kind() == kind)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules() -> AlwaysRules {
        AlwaysRules::compiled().unwrap_or(AlwaysRules {
            enabled: false,
            idle_choices: 2,
            hungry_below: 14,
            rung_rest_ticks: 1200,
            failed_tasks: 6,
            rung_tries: 6,
            dimensions: Vec::new(),
            aims: Vec::new(),
            tries: std::collections::BTreeMap::new(),
            hold: std::collections::BTreeMap::new(),
        })
    }

    #[test]
    fn the_ladder_is_asked_only_in_its_listed_dimensions() {
        let mut r = rules();
        r.dimensions = vec!["minecraft:overworld".to_owned()];
        assert!(in_dimension(&r, Some("minecraft:overworld")));
        assert!(!in_dimension(&r, Some("minecraft:the_nether")));
        assert!(!in_dimension(&r, None));
        r.dimensions.clear();
        assert!(in_dimension(&r, Some("minecraft:the_nether")));
        assert!(in_dimension(&r, None));
        let compiled = AlwaysRules::parse(ALWAYS_TOML).unwrap();
        assert_eq!(compiled.dimensions, ["minecraft:overworld"]);
    }

    #[test]
    fn the_ladder_is_asked_only_under_its_listed_aims() {
        let mut r = rules();
        r.aims = vec!["race".to_owned()];
        assert!(under_aim(&r, crate::Aim::Race));
        assert!(!under_aim(&r, crate::Aim::Hold));
        r.aims.clear();
        assert!(under_aim(&r, crate::Aim::Hold));
        let compiled = AlwaysRules::parse(ALWAYS_TOML).unwrap();
        assert_eq!(compiled.aims, ["race"]);
        assert!(compiled.aims.iter().all(|n| crate::Aim::parse(n).is_some()));
    }

    /// A view whose Forget rung has fired and rests: the rungs under it are judged.
    fn fed() -> AlwaysView {
        AlwaysView {
            food: 20,
            food_held: true,
            pickaxe_uses: 100,
            resting: vec![Rung::Forget],
            ..AlwaysView::default()
        }
    }

    #[test]
    fn forget_comes_first_then_rests() {
        // Probe 1067: a fresh planner acted in 5 of 12 stuck cases (1035, 1050, 1051, 1052,
        // 1054) where the restored one idled.
        let v = AlwaysView {
            resting: Vec::new(),
            falling: Some((0, 2, 1)),
            ..fed()
        };
        assert_eq!(choose(&v, &rules()), Rung::Forget);
        assert_eq!(choose(&fed(), &rules()), Rung::Wait);
    }

    #[test]
    fn compiled_rules_parse_and_are_on() {
        let r = AlwaysRules::compiled().unwrap();
        assert!(r.enabled);
        assert_eq!(r.hungry_below, 14);
    }

    #[test]
    fn a_starved_bot_forages_and_a_hungry_one_eats() {
        // Cases 1049 and 1050: hp 1, food 0, no food held, idle to the cap.
        let v = AlwaysView {
            food: 0,
            food_held: false,
            pickaxe_uses: 0,
            resting: vec![Rung::Forget],
            ..AlwaysView::default()
        };
        assert_eq!(choose(&v, &rules()), Rung::Forage);
        let v = AlwaysView { food: 11, ..fed() };
        assert_eq!(choose(&v, &rules()), Rung::Eat);
    }

    #[test]
    fn gravel_over_the_step_is_dug_before_anything_but_food() {
        // Cases 1026/1034: (-67,43,-129), every heading "falling block over".
        let v = AlwaysView {
            falling: Some((-67, 45, -130)),
            dig_out: Some((-67, 44, -130)),
            ..fed()
        };
        assert_eq!(choose(&v, &rules()), Rung::DigFalling((-67, 45, -130)));
    }

    #[test]
    fn water_beside_the_step_is_sealed() {
        // Case 1028: every stair refused "water beside (64, 61, -75)".
        let v = AlwaysView {
            fluid_beside: Some((64, 61, -75)),
            ..fed()
        };
        assert_eq!(choose(&v, &rules()), Rung::SealFluid((64, 61, -75)));
    }

    #[test]
    fn the_explored_ring_is_forgotten() {
        // Case 1051: four wood explores "explored already", 148 waits.
        let v = AlwaysView {
            explored_ring: true,
            ..fed()
        };
        assert_eq!(choose(&v, &rules()), Rung::ForgetExplored);
    }

    #[test]
    fn the_night_shelter_is_dug_with_the_pickaxe_held() {
        // Case 1053: iron pickaxe 231 uses, "no shelter: granite does not dig by hand".
        let v = AlwaysView {
            night_unsheltered: true,
            ..fed()
        };
        assert_eq!(choose(&v, &rules()), Rung::Shelter);
        let v = AlwaysView {
            pickaxe_uses: 0,
            ..v
        };
        assert_eq!(choose(&v, &rules()), Rung::Wait);
    }

    #[test]
    fn dig_down_comes_last_before_the_wait() {
        // Replay 1079: hp 1 on a peak, no walk, no dig out: down one block at a time.
        let v = AlwaysView {
            dig_down: Some((55, 159, -148)),
            ..fed()
        };
        assert_eq!(choose(&v, &rules()), Rung::DigDown((55, 159, -148)));
        let v = AlwaysView {
            dig_out: Some((56, 160, -148)),
            ..v
        };
        assert_eq!(choose(&v, &rules()), Rung::DigOut((56, 160, -148)));
    }

    #[test]
    fn a_night_hold_only_eats_or_waits() {
        // Replay 1075: a hut being built; the ladder must not dig out of it.
        let v = AlwaysView {
            night_hold: true,
            resting: Vec::new(),
            falling: Some((0, 2, 1)),
            dig_out: Some((1, 0, 0)),
            ..fed()
        };
        assert_eq!(choose(&v, &rules()), Rung::Wait);
        let v = AlwaysView { food: 10, ..v };
        assert_eq!(choose(&v, &rules()), Rung::Eat);
    }

    #[test]
    fn granite_digs_in_with_a_pickaxe_not_by_hand() {
        // Case 1053: "Granite under the feet does not dig by hand", an iron pickaxe held.
        use data::{BlockKind, ItemKind};
        let granite = Some(BlockKind::Granite);
        assert!(!crate::food::night::tool_diggable(granite, &[], 40));
        assert!(crate::food::night::tool_diggable(
            granite,
            &[ItemKind::IronPickaxe],
            40
        ));
        assert!(crate::food::night::tool_diggable(
            Some(BlockKind::Deepslate),
            &[ItemKind::StonePickaxe],
            40
        ));
        // Dirt still digs by hand; a shovel is not a pickaxe for stone.
        assert!(crate::food::night::tool_diggable(
            Some(BlockKind::Dirt),
            &[],
            40
        ));
        assert!(!crate::food::night::tool_diggable(
            granite,
            &[ItemKind::WoodenShovel],
            40
        ));
    }

    #[test]
    fn a_resting_rung_gives_the_next_its_turn_and_none_left_waits() {
        let v = AlwaysView {
            falling: Some((0, 2, 1)),
            dig_out: Some((1, 0, 0)),
            resting: vec![Rung::Forget, Rung::DigFalling((0, 0, 0))],
            ..fed()
        };
        assert_eq!(choose(&v, &rules()), Rung::DigOut((1, 0, 0)));
        assert_eq!(choose(&fed(), &rules()), Rung::Wait);
    }
}
