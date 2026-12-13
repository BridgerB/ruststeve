//! Wall 36 (docs/problems/fortress-search.md; bot-failure #218): the stock run. A rods run eats
//! what it brings (every bot of races 48787495726 and 48805720175 that reached the spawner ate
//! the 41 to 49 food points it entered with), and nothing may hold the descent or the cast for
//! food: entering the Nether is the road's worst step (the director, 2026-12-12 1:00 PM). So the
//! Nether's food is stocked after the first entry, once, from the portal: the stage is reached
//! first and the trip costs the entry nothing.
//!
//! The run, in order, each step with its note:
//! 1. **begun** in the Nether before the fortress stage, healthy, with fewer than `nether_food`
//!    points of safe food held, `DAY_LEFT` ticks of daylight left, and the nether portal on
//!    record within `NEAR` blocks: back through
//!    it (`home_approach`, the way home's own last leg). Given up when the feet come no nearer
//!    the portal for `LEG_STALL_TICKS` (a progress invariant);
//! 2. **the overworld**: out of the portal block, the climb to the open sky (`home_climb`), then
//!    the look for animals under the provision gate (`provision_gate`, `gate_turn`,
//!    `animal_look`): until the floor is met, the gate's clocks are spent, the relocations are
//!    spent, or dusk is near (no night is spent outside);
//! 3. **back**: a walk into the overworld portal on record, a tunnel toward it when no walk
//!    reaches; given up after `BACK_TICKS` (the portal task's own look then enters any portal).
//!
//! One run a race (`StockRun::done`). Not the food run of wall 24 (hurt at the spawner, 200
//! blocks from the portal, 3 of 3 killed on the walk): this one begins at the portal, unhurt.

use world::World;

use crate::home::{self, NETHER, OVERWORLD};
use crate::path::{self, Cell, Goal};
use crate::walk::{Arrive, Walk};
use crate::{Aim, Plan, Task, cover, eat, escape};

/// Blocks on the plane from the nether portal on record inside which a run may begin: the bot
/// has just stepped out of it (the arrival walks a few cells clear); farther is a bot resumed in
/// the Nether, and a walk back under the Nether's mobs is wall 24's lethal leg.
pub const NEAR: i32 = 24;
/// Ticks the Nether leg may go without the feet coming nearer the portal before the run is
/// given up: one game minute for at most `NEAR` blocks.
pub const LEG_STALL_TICKS: u64 = 1_200;
/// The gate's clock on the trip is the stocking's `provision_ticks` over this: with
/// `GATE_CLOCKS` 4 the look is 12,000 ticks at most, half a game day (wall 24's `HUNT_TICKS`).
pub const CLOCK_SHARE: u64 = 2;
/// Ticks the way back to the overworld portal may take before the run is given up: five game
/// minutes; the climb up from a portal at y -53 took 600 to 1,400 ticks in race 48165649457.
pub const BACK_TICKS: u64 = 6_000;
/// Ticks of daylight left (to dusk) a run needs to begin: the climb from a portal at y -53 took
/// 600 to 1,400 ticks (race 48165649457) and the look stops at dusk near (`DUSK_MARGIN` 1,200
/// before dusk). Race 49063425400: every bot arrived at day time 18,285 (night), went through,
/// found "dusk near" 8 ticks later and came back with nothing, 8 of 8.
pub const DAY_LEFT: i64 = 4_000;
/// Ticks between two notes of the same leg.
pub const NOTE_EVERY: u64 = 1_200;

/// The stock run's state (`Plan::stock_run`).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct StockRun {
    /// When the run began; `None` when no run is on.
    pub since: Option<u64>,
    /// The nether portal the run goes back through.
    pub portal: Option<Cell>,
    /// The nearest the feet have come to it on the plane, and when.
    pub best: i32,
    pub best_at: u64,
    /// When the feet came out in the overworld.
    pub out_at: Option<u64>,
    /// When the way back into the overworld portal began.
    pub back_at: Option<u64>,
    /// The race's one run is over (made, refused or given up).
    pub done: bool,
    /// When the leg's note was last written.
    pub noted_at: Option<u64>,
    /// Counted for the ledger: runs begun, overworld arrivals, returns, give-ups.
    pub begun: u32,
    pub arrived: u32,
    pub returned: u32,
    pub given_up: u32,
}

/// Whether a run is wanted at this moment in the Nether: a floor set, no run made yet, the
/// fortress stage not reached, fewer points held than the floor, and health over the danger
/// line (a hurt bot's walk is wall 24's).
pub fn wanted(
    points: i32,
    floor: i32,
    health: Option<f32>,
    danger: f32,
    past_fortress: bool,
    done: bool,
) -> bool {
    floor > 0 && !done && !past_fortress && points < floor && health.is_some_and(|h| h > danger)
}

/// Whether the look on the overworld side goes on: the gate holds and dusk is not near.
pub fn looks_on(gated: bool, dusk: bool) -> bool {
    gated && !dusk
}

impl Plan {
    /// The stock run's next task, in either dimension; `None` when no run is on or wanted, or
    /// when the planner's own rows are to choose.
    pub fn stock_run_task(&mut self, w: &World, tick: u64) -> Option<Task> {
        if self.aim != Aim::Race {
            return None;
        }
        match home::dimension(w) {
            Some(NETHER) => self.stock_run_nether(w, tick),
            Some(OVERWORLD) => self.stock_run_overworld(w, tick),
            Some(_) | None => None,
        }
    }

    /// The run is over, with its note; never begun again this race.
    pub fn stock_run_end(&mut self, tick: u64, what: &str, why: String) {
        self.stock_run.since = None;
        self.stock_run.portal = None;
        self.stock_run.out_at = None;
        self.stock_run.back_at = None;
        self.stock_run.done = true;
        self.note(tick, format!("stock run: {what}"), why);
    }

    fn stock_run_leg_note(&mut self, tick: u64, what: String, why: String) {
        if self
            .stock_run
            .noted_at
            .is_none_or(|t| tick >= t + NOTE_EVERY)
        {
            self.stock_run.noted_at = Some(tick);
            self.note(tick, what, why);
        }
    }

    /// Whether a run begins now, from what the caller read of the world: the pure half of
    /// `stock_run_nether`, with its notes. `near` is the nether portal on record and its
    /// distance on the plane, if any.
    pub fn stock_run_begin(
        &mut self,
        points: i32,
        health: Option<f32>,
        past_fortress: bool,
        near: Option<(Cell, i32)>,
        to_dusk: i64,
        tick: u64,
    ) -> bool {
        let Some(rules) = self.table.as_ref().map(|t| t.survival.clone()) else {
            return false;
        };
        if !wanted(
            points,
            rules.nether_food,
            health,
            rules.danger_health,
            past_fortress,
            self.stock_run.done,
        ) {
            return false;
        }
        if to_dusk < DAY_LEFT {
            self.stock_run_end(
                tick,
                "not begun, too late in the day",
                format!(
                    "{points} of {} food points held; {to_dusk} ticks to dusk, under {DAY_LEFT}",
                    rules.nether_food
                ),
            );
            return false;
        }
        let Some((portal, d)) = near else {
            self.stock_run_end(
                tick,
                "not begun, no portal on record",
                format!("{points} of {} food points held", rules.nether_food),
            );
            return false;
        };
        if d > NEAR {
            self.stock_run_end(
                tick,
                "not begun, the portal is far",
                format!(
                    "{points} of {} food points held; the portal at {portal:?} is {d} off, over {NEAR}",
                    rules.nether_food
                ),
            );
            return false;
        }
        self.stock_run = StockRun {
            since: Some(tick),
            portal: Some(portal),
            best: d,
            best_at: tick,
            begun: self.stock_run.begun + 1,
            ..self.stock_run.clone()
        };
        // The gate, the look and the climb start fresh for the trip.
        self.gate_since = None;
        self.gate_over = false;
        self.hunt_over = false;
        self.failed_in_row = 0;
        self.ender.home = home::HomeState::default();
        self.note(
            tick,
            format!("stock run: back through the portal at {portal:?}"),
            format!(
                "{points} of {} food points held on arrival, health {health:?}; {d} off on the plane; run {}",
                rules.nether_food, self.stock_run.begun
            ),
        );
        true
    }

    fn stock_run_nether(&mut self, w: &World, tick: u64) -> Option<Task> {
        let rules = self.table.as_ref().map(|t| t.survival.clone())?;
        let body = w.body?;
        let points = eat::food_points(w, &rules);
        if self.stock_run.since.is_some() && self.stock_run.out_at.is_some() {
            self.stock_run.returned += 1;
            self.stock_run_end(
                tick,
                "back in the Nether",
                format!(
                    "{points} of {} food points held, health {:?}; return {}",
                    rules.nether_food, w.player.health, self.stock_run.returned
                ),
            );
            return None;
        }
        let r = self.home_rules();
        let feet = path::stand_cell(w, body.pos);
        if self.stock_run.since.is_none() {
            if self.stock_run.done {
                return None;
            }
            let past = w
                .stage_reached
                .is_some_and(|s| s >= world::stage::Stage::Fortress);
            let near = home::portal_far(w, NETHER, body.pos, r.portal_chunks)
                .map(|p| (p, home::flat(feet, p)));
            let to_dusk = world::time::ticks_to_dusk(w.day_time().unwrap_or(0));
            if !self.stock_run_begin(points, w.player.health, past, near, to_dusk, tick) {
                return None;
            }
        }
        let portal = self.stock_run.portal?;
        let d = home::flat(feet, portal);
        if d < self.stock_run.best {
            self.stock_run.best = d;
            self.stock_run.best_at = tick;
        } else if tick.saturating_sub(self.stock_run.best_at) > LEG_STALL_TICKS {
            self.stock_run.given_up += 1;
            let best = self.stock_run.best;
            self.stock_run_end(
                tick,
                "given up, no nearer the portal",
                format!(
                    "{d} off, the nearest {best}, none nearer for {LEG_STALL_TICKS} ticks; on to the fortress"
                ),
            );
            return None;
        }
        // Seen by a shooter or burning: the planner's own rows choose.
        let eyes = cover::shooters(w);
        if escape::touching_fire(w, body.pos) || cover::seen_body(w, &eyes, body.pos) {
            return None;
        }
        if d <= r.approach {
            return self.home_approach(w, tick, portal);
        }
        if let Some(t) = self.portal_way(w, tick, portal, d) {
            return Some(t);
        }
        let goal = Goal::Near {
            pos: portal,
            range: f64::from(r.approach),
        };
        let mut walk = Walk::far_to(portal, goal, tick);
        if walk.route_now(w, tick) {
            self.walks += 1;
            self.stock_run_leg_note(
                tick,
                "stock run: walk toward the portal".to_owned(),
                format!("{d} off from {feet:?}"),
            );
            return Some(Task::Explore(walk));
        }
        self.expanded += walk.expanded;
        None
    }

    fn stock_run_overworld(&mut self, w: &World, tick: u64) -> Option<Task> {
        self.stock_run.since?;
        let rules = self.table.as_ref().map(|t| t.survival.clone())?;
        let body = w.body?;
        let r = self.home_rules();
        let feet = path::feet_cell(body.pos);
        let points = eat::food_points(w, &rules);
        let out_at = match self.stock_run.out_at {
            Some(t) => t,
            None => {
                self.stock_run.out_at = Some(tick);
                self.stock_run.arrived += 1;
                // The climb's own counters start fresh, as the way home's do.
                self.surface_target = None;
                self.surface_tries = 0;
                self.note(
                    tick,
                    format!("stock run: in the overworld at {feet:?}"),
                    format!(
                        "{points} of {} food points held; open sky {}; arrival {}",
                        rules.nether_food,
                        world::stage::open_sky(w),
                        self.stock_run.arrived
                    ),
                );
                tick
            }
        };
        if self.stock_run.back_at.is_some() {
            return self.stock_run_back(w, tick);
        }
        if w.block_at(world::BlockPos::new(feet.0, feet.1, feet.2))
            == Some(data::BlockKind::NetherPortal)
            && let Some(t) = self.home_out_of_portal(w, tick, feet)
        {
            return Some(t);
        }
        let gated = self.provision_gate(
            points,
            rules.nether_food,
            rules.provision_ticks / CLOCK_SHARE,
            tick,
        );
        let dusk = self.dusk_near(w, tick);
        let mut why_back = if !gated {
            "the gate is over"
        } else if dusk {
            "dusk near: no night outside"
        } else {
            ""
        };
        if looks_on(gated, dusk) {
            if let Some(h) = self.choose_prey(w, &rules, tick) {
                self.note(
                    tick,
                    format!("stock run: hunt {:?} {}", h.kind, h.prey),
                    format!("{points} of {} food points held", rules.nether_food),
                );
                return Some(Task::Hunt(Box::new(h)));
            }
            if !world::stage::open_sky(w) {
                if let Some(t) = self.home_climb(w, tick, &r) {
                    return Some(t);
                }
                why_back = "no way up to the open sky";
            } else if self.failed_in_row >= crate::HUNT_WALK_FAILS && !self.gate_turn(tick) {
                why_back = "the relocations are spent";
            } else {
                let why = format!(
                    "stock run: look for animals, {points} of {} food points held",
                    rules.nether_food
                );
                if let Some(t) = self.animal_look(w, tick, &why, points) {
                    return Some(t);
                }
                why_back = "no walk to look from here";
            }
        }
        self.stock_run.back_at = Some(tick);
        self.note(
            tick,
            "stock run: back to the portal".to_owned(),
            format!(
                "{why_back}; {points} of {} food points held; {} ticks in the overworld",
                rules.nether_food,
                tick.saturating_sub(out_at)
            ),
        );
        self.stock_run_back(w, tick)
    }

    /// The walk into the overworld portal on record, a tunnel toward it when no walk reaches;
    /// `None` once given up (the portal task's own look then enters any portal in view).
    fn stock_run_back(&mut self, w: &World, tick: u64) -> Option<Task> {
        let body = w.body?;
        let r = self.home_rules();
        let feet = path::stand_cell(w, body.pos);
        let spent = tick.saturating_sub(self.stock_run.back_at.unwrap_or(tick));
        let portal = home::portal_far(w, OVERWORLD, body.pos, r.portal_chunks);
        let (Some(portal), true) = (portal, spent <= BACK_TICKS) else {
            self.stock_run.given_up += 1;
            self.stock_run_end(
                tick,
                "the way back given up",
                format!(
                    "{spent} ticks toward the portal {portal:?} from {feet:?}; the portal task goes on"
                ),
            );
            return None;
        };
        let mut cells = home::portal_cells(w, OVERWORLD, portal);
        if cells.is_empty() {
            cells.push(portal);
        }
        let open: Vec<Cell> = cells
            .into_iter()
            .filter(|c| !self.refused_now(*c, tick))
            .take(crate::CANDIDATES_PER_TICK)
            .collect();
        for c in open {
            let mut walk = Walk::new(c, Goal::Block { pos: c }, Arrive::Goal, tick);
            if walk.route_now(w, tick) && walk.route == Some(path::Status::Found) {
                self.walks += 1;
                self.stock_run_leg_note(
                    tick,
                    format!("stock run: enter the portal at {c:?}"),
                    format!("from {feet:?}"),
                );
                return Some(Task::Enter(Box::new(crate::Enter {
                    walk,
                    cell: c,
                    inside_since: None,
                    from: Some(OVERWORLD.to_owned()),
                })));
            }
            self.expanded += walk.expanded;
        }
        let t = self.tunnel_toward(
            w,
            portal,
            ("the portal", "the stock run: no walk back into it"),
            tick,
        )?;
        self.stock_run_leg_note(
            tick,
            format!("stock run: tunnel back to the portal at {portal:?}"),
            format!("from {feet:?}, no walk in"),
        );
        Some(t)
    }
}
