//! Wall 24 (docs/problems/fortress-search.md; bot-failure #215, #218, #272): the food run. In the
//! Nether at or under the danger line with the food bar under 18 and no safe food held, no rest
//! ever heals (vanilla natural regeneration needs food 18: `eat::HEALS_FROM`), and the cover rest
//! (`Plan::take_cover`) and the endermen's pocket held 9 real bots hidden to the cap, 24,000 to
//! 140,000 ticks, at 1.4 to 7.9 health and food 9 to 17 (races 48092395396, 48044024988,
//! 48069648795, 48086848607, 48039565098). Going on hurt was tried and killed bots (gen-g4's
//! carry-on, wall 8: deaths 5 to 13); a player at three hearts with nothing to eat goes home.
//!
//! The run, in order, each step with its note:
//! 1. **begun** out of every shooter's sight and not burning, with the nearest nether portal on
//!    record (`home::portal_far`, memory's index, never a block not seen): the same legs as the
//!    way home's (`portal_way`, a far walk, the tunnel; `home_approach` within `approach`);
//!    seen or burning, the cover first (`take_cover`, by falling through). Given up when the feet
//!    come no nearer the portal for `LEG_STALL_TICKS` (a progress invariant), not again for
//!    `RETRY_AFTER`;
//! 2. **the overworld**: out of the portal block, food eaten when held, a hunt for an animal in
//!    view, the climb to the open sky (`home_climb`: stairs up in rock, never the caves), walks
//!    to look for animals; until the bar is at `fed` and `portal_food` points are held, or
//!    `HUNT_TICKS` have gone with the bar fed;
//! 3. **the rest** toward `heal_to` for `heal_ticks` at most, now that it heals;
//! 4. **back**: a walk into the overworld portal on record; over once the feet are in the Nether.

use world::World;

use crate::home::{self, NETHER, OVERWORLD};
use crate::path::{self, Cell, Goal};
use crate::walk::{Arrive, Walk};
use crate::{Aim, Plan, Task, cover, eat, escape};

/// Ticks the Nether leg may go without the feet coming nearer the portal on the plane before the
/// run is given up: two game minutes, the home rest's clock (`[home] heal_ticks`); a far walk or
/// a tunnel leg gains blocks well inside it.
pub const LEG_STALL_TICKS: u64 = 2_400;
/// Ticks after a run given up (or with no portal on record) before another may begin: five game
/// minutes, so a bot that cannot go waits in its cover rest as before.
pub const RETRY_AFTER: u64 = 6_000;
/// Ticks on the overworld side, once the bar is fed, the hunt may go on for `portal_food` points
/// to carry back: half a game day.
pub const HUNT_TICKS: u64 = 12_000;
/// Ticks a straight step into the portal may take before it fails: two blocks at walking pace
/// are about 10 ticks; 100 leaves room for a knock-back.
pub const STEP_IN_TICKS: u64 = 100;
/// Ticks between two notes of the same leg.
pub const NOTE_EVERY: u64 = 1_200;

/// The food run's state (`Plan::food_run`).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FoodRun {
    /// When the run began; `None` when no run is on.
    pub since: Option<u64>,
    /// The nether portal the run goes back through.
    pub portal: Option<Cell>,
    /// The nearest the feet have come to it on the plane, and when.
    pub best: i32,
    pub best_at: u64,
    /// When the feet came out in the overworld, and when the bar was fed there.
    pub out_at: Option<u64>,
    pub fed_at: Option<u64>,
    /// The walk back into the overworld portal is begun.
    pub back: bool,
    /// No run begins before this tick.
    pub refused_until: u64,
    /// When the leg's note was last written.
    pub noted_at: Option<u64>,
    /// Walks to look for animals on this run.
    pub walks: u32,
    /// Counted for the ledger: runs begun, overworld arrivals, returns, give-ups.
    pub begun: u32,
    pub arrived: u32,
    pub returned: u32,
    pub given_up: u32,
    /// Straight steps into the portal from its front (`food_run_step_in`).
    #[serde(default)]
    pub step_ins: u32,
}

/// Whether a run is wanted: at or under the danger line with no rest that heals.
pub fn wanted(health: Option<f32>, danger: f32, food: Option<i32>, food_held: bool) -> bool {
    health.is_some_and(|h| h <= danger) && !crate::can_heal(food, food_held)
}

impl Plan {
    /// The food run's next task, in either dimension; `None` when no run is on, or when the
    /// planner's own rows are to choose (the cover while seen or burning).
    pub fn food_run_task(&mut self, w: &World, tick: u64) -> Option<Task> {
        if self.aim != Aim::Race {
            return None;
        }
        match home::dimension(w) {
            Some(NETHER) => self.food_run_nether(w, tick),
            Some(OVERWORLD) => self.food_run_overworld(w, tick),
            Some(_) | None => None,
        }
    }

    fn food_run_end(&mut self, tick: u64, what: &str, why: String) {
        self.food_run.since = None;
        self.food_run.portal = None;
        self.food_run.out_at = None;
        self.food_run.fed_at = None;
        self.food_run.back = false;
        self.food_run.walks = 0;
        self.note(tick, format!("food run: {what}"), why);
    }

    fn food_run_leg_note(&mut self, tick: u64, what: String, why: String) {
        if self
            .food_run
            .noted_at
            .is_none_or(|t| tick >= t + NOTE_EVERY)
        {
            self.food_run.noted_at = Some(tick);
            self.note(tick, what, why);
        }
    }

    fn food_run_nether(&mut self, w: &World, tick: u64) -> Option<Task> {
        let rules = self.table.as_ref().map(|t| t.survival.clone())?;
        let body = w.body?;
        let food_held = eat::best_food(w, &rules).is_some();
        if self.food_run.since.is_some() && self.food_run.out_at.is_some() {
            self.food_run.returned += 1;
            self.food_run_end(
                tick,
                "back in the Nether",
                format!(
                    "health {:?}, food {:?}, {} food points held; return {}",
                    w.player.health,
                    w.player.food,
                    eat::food_points(w, &rules),
                    self.food_run.returned
                ),
            );
            return None;
        }
        if self.food_run.since.is_none() {
            if !wanted(
                w.player.health,
                rules.danger_health,
                w.player.food,
                food_held,
            ) || tick < self.food_run.refused_until
            {
                return None;
            }
            let r = self.home_rules();
            let Some(portal) = home::portal_far(w, NETHER, body.pos, r.portal_chunks) else {
                self.food_run.refused_until = tick + RETRY_AFTER;
                self.note(
                    tick,
                    "food run: no portal on record".to_owned(),
                    format!(
                        "health {:?}, food {:?}, nothing to eat; none within {} chunks; the cover rest",
                        w.player.health, w.player.food, r.portal_chunks
                    ),
                );
                return None;
            };
            let feet = path::stand_cell(w, body.pos);
            let d = home::flat(feet, portal);
            self.food_run = crate::food_run::FoodRun {
                since: Some(tick),
                portal: Some(portal),
                best: d,
                best_at: tick,
                begun: self.food_run.begun + 1,
                ..self.food_run.clone()
            };
            // The approach's and the climb's counters start fresh (`home_approach`, `home_climb`).
            self.ender.home = home::HomeState::default();
            self.note(
                tick,
                format!("food run: back through the portal at {portal:?}"),
                format!(
                    "health {:?} at or under {}, food {:?} under {} and no safe food held: no rest heals; {d} off on the plane; run {}",
                    w.player.health,
                    rules.danger_health,
                    w.player.food,
                    eat::HEALS_FROM,
                    self.food_run.begun
                ),
            );
        }
        if food_held {
            self.food_run_end(
                tick,
                "over, food held",
                format!("food {:?}; a rest heals now", w.player.food),
            );
            return None;
        }
        let portal = self.food_run.portal?;
        let feet = path::stand_cell(w, body.pos);
        let d = home::flat(feet, portal);
        if d < self.food_run.best {
            self.food_run.best = d;
            self.food_run.best_at = tick;
        } else if tick.saturating_sub(self.food_run.best_at) > LEG_STALL_TICKS {
            self.food_run.given_up += 1;
            self.food_run.refused_until = tick + RETRY_AFTER;
            let best = self.food_run.best;
            let given = self.food_run.given_up;
            self.food_run_end(
                tick,
                "given up, no nearer the portal",
                format!(
                    "{d} off, the nearest {best}, none nearer for {LEG_STALL_TICKS} ticks; give-up {given}"
                ),
            );
            return None;
        }
        // Seen by a shooter or burning: the cover's rules choose (`take_cover`, by falling through).
        let eyes = cover::shooters(w);
        if escape::touching_fire(w, body.pos) || cover::seen_body(w, &eyes, body.pos) {
            return None;
        }
        let r = self.home_rules();
        if let Some(t) = self.food_run_step_in(w, tick, portal) {
            return Some(t);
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
            self.food_run_leg_note(
                tick,
                "food run: far walk toward the portal".to_owned(),
                format!("{d} off from {feet:?}"),
            );
            return Some(Task::Explore(walk));
        }
        self.expanded += walk.expanded;
        if let Some(t) = self.tunnel_toward(
            w,
            portal,
            ("the portal", "the food run: no walk to it"),
            tick,
        ) {
            self.food_run_leg_note(
                tick,
                "food run: tunnel toward the portal".to_owned(),
                format!("{d} off from {feet:?}; no far walk"),
            );
            return Some(t);
        }
        self.retry_at = tick + crate::RETRY_TICKS;
        Some(Task::Idle)
    }

    /// On the portal's front (its standing cell or the cell behind it): a straight step into the
    /// portal block in line, the route not asked. No route enters a cell with lava beside it, and
    /// lava behind a portal cannot be sealed from its front: race 48116257575's four bots stood
    /// at (-48, 44, 3) two blocks from the portal at (-48, 44, 1), lava at (-48, 44, 0) behind
    /// it (why probe 48128526863), "approach found no way" every 100 ticks until the piglins came
    /// (2 of 4 killed) or the run was given up. The body in a portal cell touches no neighbour.
    fn food_run_step_in(&mut self, w: &World, tick: u64, portal: Cell) -> Option<Task> {
        let body = w.body?;
        let feet = path::stand_cell(w, body.pos);
        let lit: Vec<Cell> = home::portal_cells(w, NETHER, portal)
            .into_iter()
            .filter(|c| {
                w.block_at(world::BlockPos::new(c.0, c.1, c.2))
                    == Some(data::BlockKind::NetherPortal)
            })
            .collect();
        let f = home::portal_front(w, &lit, body.pos)?;
        let c = (f.stand.0 - f.normal.0, f.stand.1, f.stand.2 - f.normal.1);
        if !lit.contains(&c) || (feet != f.stand && feet != f.tunnel) || self.refused_now(c, tick) {
            return None;
        }
        let points = if feet == f.tunnel {
            vec![f.stand, c]
        } else {
            vec![c]
        };
        let mut walk = Walk::new(c, Goal::Block { pos: c }, Arrive::Goal, tick);
        walk.more.kinds = vec![path::MoveKind::Walk; points.len()];
        walk.waypoints = Some(points);
        walk.route = Some(path::Status::Found);
        self.walks += 1;
        self.food_run.step_ins += 1;
        self.note(
            tick,
            format!("food run: step into the portal at {c:?}"),
            format!(
                "from {feet:?} on its front, the route not asked; step-in {}",
                self.food_run.step_ins
            ),
        );
        Some(Task::Enter(Box::new(crate::Enter {
            walk,
            cell: c,
            inside_since: None,
            from: Some(NETHER.to_owned()),
            straight: true,
        })))
    }

    fn food_run_overworld(&mut self, w: &World, tick: u64) -> Option<Task> {
        self.food_run.since?;
        let rules = self.table.as_ref().map(|t| t.survival.clone())?;
        let body = w.body?;
        let r = self.home_rules();
        let feet = path::feet_cell(body.pos);
        let out_at = match self.food_run.out_at {
            Some(t) => t,
            None => {
                self.food_run.out_at = Some(tick);
                self.food_run.arrived += 1;
                // The climb's own counters start fresh, as the way home's do.
                self.surface_target = None;
                self.surface_tries = 0;
                self.toward = None;
                self.note(
                    tick,
                    format!("food run: in the overworld at {feet:?}"),
                    format!(
                        "health {:?}, food {:?}; open sky {}; arrival {}",
                        w.player.health,
                        w.player.food,
                        world::stage::open_sky(w),
                        self.food_run.arrived
                    ),
                );
                tick
            }
        };
        if self.food_run.back {
            return self.food_run_back(w, tick);
        }
        if w.block_at(world::BlockPos::new(feet.0, feet.1, feet.2))
            == Some(data::BlockKind::NetherPortal)
            && let Some(t) = self.home_out_of_portal(w, tick, feet)
        {
            return Some(t);
        }
        let food = w.player.food.unwrap_or(0);
        let points = eat::food_points(w, &rules);
        let fed = food >= r.fed;
        if fed && self.food_run.fed_at.is_none() {
            self.food_run.fed_at = Some(tick);
            self.note(
                tick,
                "food run: fed".to_owned(),
                format!(
                    "food {food} of {}, {points} food points held, {} ticks after the arrival",
                    r.fed,
                    tick.saturating_sub(out_at)
                ),
            );
        }
        let fed_for = self.food_run.fed_at.map(|t| tick.saturating_sub(t));
        let stock = points < crate::portal_food(&rules) && fed_for.is_none_or(|t| t < HUNT_TICKS);
        if !fed || stock {
            if !fed && let Some(f) = eat::best_food(w, &rules) {
                self.note(
                    tick,
                    format!("food run: eat {}", f.name().unwrap_or_default()),
                    format!("food {food} under {}", r.fed),
                );
                return Some(Task::Eat(eat::Eat::new(w, f, tick)));
            }
            if let Some(h) = self.choose_prey(w, &rules, tick) {
                self.note(
                    tick,
                    format!("food run: hunt {:?} {}", h.kind, h.prey),
                    format!("food {food}, {points} food points held"),
                );
                return Some(Task::Hunt(Box::new(h)));
            }
            if !world::stage::open_sky(w) {
                return self.home_climb(w, tick, &r);
            }
            if self.food_run.walks < r.animal_walks * 4 {
                self.food_run.walks += 1;
                let why = format!(
                    "food run: look for animals ({}), food {food}, {points} food points held",
                    self.food_run.walks
                );
                if let Some(t) = self.explore_walk(w, tick, &why) {
                    return Some(t);
                }
            }
            if !fed {
                self.retry_at = tick + crate::RETRY_TICKS * 10;
                return Some(Task::Idle);
            }
        }
        // Fed: a rest toward `heal_to` now heals.
        let health = w.player.health.unwrap_or(0.0);
        if health < r.heal_to && fed_for.is_some_and(|t| t < r.heal_ticks) {
            self.retry_at = tick + crate::RETRY_TICKS * 5;
            return Some(Task::Idle);
        }
        self.food_run.back = true;
        self.note(
            tick,
            "food run: back to the portal".to_owned(),
            format!(
                "health {health}, food {food}, {points} food points held; {} ticks in the overworld",
                tick.saturating_sub(out_at)
            ),
        );
        self.food_run_back(w, tick)
    }

    /// The walk into the overworld portal on record; `None` when there is none to walk to (the
    /// portal task's own look then enters any portal in view).
    fn food_run_back(&mut self, w: &World, tick: u64) -> Option<Task> {
        let body = w.body?;
        let r = self.home_rules();
        let portal = home::portal_far(w, OVERWORLD, body.pos, r.portal_chunks)?;
        let mut cells = home::portal_cells(w, OVERWORLD, portal);
        if cells.is_empty() {
            cells.push(portal);
        }
        let feet = path::stand_cell(w, body.pos);
        let open: Vec<Cell> = cells
            .into_iter()
            .filter(|c| !self.refused_now(*c, tick))
            .take(crate::CANDIDATES_PER_TICK)
            .collect();
        for c in open {
            let mut walk = Walk::new(c, Goal::Block { pos: c }, Arrive::Goal, tick);
            if walk.route_now(w, tick) && walk.route == Some(path::Status::Found) {
                self.walks += 1;
                self.food_run_leg_note(
                    tick,
                    format!("food run: enter the portal at {c:?}"),
                    format!("from {feet:?}"),
                );
                return Some(Task::Enter(Box::new(crate::Enter {
                    walk,
                    cell: c,
                    inside_since: None,
                    from: Some(OVERWORLD.to_owned()),
                    straight: false,
                })));
            }
            self.expanded += walk.expanded;
        }
        let t = self.tunnel_toward(
            w,
            portal,
            ("the portal", "the food run: no walk back into it"),
            tick,
        )?;
        self.food_run_leg_note(
            tick,
            format!("food run: tunnel back to the portal at {portal:?}"),
            format!("from {feet:?}, no walk in"),
        );
        Some(t)
    }
}
