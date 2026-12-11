//! The wood explore (G2, docs/problems/seeds.md): with no log in view, a leg along the held
//! compass quarter.
//!
//! The leg used to be `Goal::Afar` from the feet: any cell 44 blocks away, in any direction. On
//! the `shore` seed (race 46906365366, 14 of 14 bots, no log in 4,800 ticks) the cheapest such
//! cell was where the last leg began, so each bot paced between two points about 40 blocks
//! apart inside an 80 by 80 block corner of stony shore and badlands; the heading was never
//! walked, and the legs "toward" it failed `NoProgress` on a target the route did not go to.
//!
//! - **Holds direction**: the leg is `Goal::Ahead` along the heading's quarter (`gain` 44 of
//!   `EXPLORE_DISTANCE` 48, as far again aside at most), so a leg that ends is ground gained
//!   on that axis, and the walk's progress invariant (`walk::PATIENCE_TICKS` without getting
//!   closer to the target) fails a leg that stops gaining.
//! - **Turns, never paces**: a leg with no route turns the heading a quarter (the lane seed's
//!   side), as before. A skip of legs ending near an explored end was tried and fired 0 times
//!   in race 46911032862 (its legs fail `NoPath` first), so it is not kept.
//! - **Counted**: each leg's start note says the farthest the bot has stood from its start
//!   on the plane, so a ledger shows whether the explore is getting anywhere.
//!
//! Strict no X-ray: the legs read only the walker's cells (blocks seen); the log is still found
//! by sight (`nearest_log`) after each leg.

use world::World;

use crate::path::{self, Cell, Goal};
use crate::walk::{Arrive, Walk};
use crate::{CANDIDATES_PER_TICK, EXPLORE_DISTANCE, EXPLORED_NEAR, Plan, Task};

/// The compass step of a heading in the planner's degrees (0 is +z, 90 is -x, 180 is -z, 270
/// is +x: `choose`'s `[x - sin d, z + cos d]`). Headings are quarters (`lane_seed::QUARTERS`
/// plus quarter turns); any other angle goes to the nearest quarter.
pub fn quarter(heading: f64) -> (i32, i32) {
    let (s, c) = heading.to_radians().sin_cos();
    if c.abs() >= s.abs() {
        (0, if c >= 0.0 { 1 } else { -1 })
    } else {
        (if s >= 0.0 { -1 } else { 1 }, 0)
    }
}

/// An explore end within `EXPLORED_NEAR` of `target` on the plane (`explore_walk`'s test).
pub fn explored_near(end: Cell, target: Cell) -> bool {
    f64::from((end.0 - target.0).pow(2) + (end.2 - target.2).pow(2)).sqrt() < EXPLORED_NEAR
}

/// The cell `d` blocks along `dir` from `from`, at its height.
pub fn ahead_of(from: Cell, dir: (i32, i32), d: i32) -> Cell {
    (from.0 + dir.0 * d, from.1, from.2 + dir.1 * d)
}

impl Plan {
    /// The next wood explore leg, or `None` when no quarter tried this tick has a way (the
    /// caller counts a failed choice). Turns the heading on every quarter it passes over.
    pub(crate) fn wood_explore(
        &mut self,
        w: &World,
        pos: [f64; 3],
        min_distance: f64,
        tick: u64,
    ) -> Option<Task> {
        let feet = path::feet_cell(pos);
        if let Some(o) = self.origin {
            let d = ((pos[0] - o[0]).powi(2) + (pos[2] - o[2]).powi(2)).sqrt();
            self.explore_reach = self.explore_reach.max(d);
        }
        for _ in 0..CANDIDATES_PER_TICK {
            let dir = quarter(self.heading);
            let target = ahead_of(feet, dir, EXPLORE_DISTANCE);
            // fx-idle (#179): never a leg to an end already reached. Race 47626280828 (typecraft)
            // rs-l00-b07 and b08 "explored to (28, 63, -67)" 9 and 8 times, each log walk after
            // it failing and bringing the feet back to where the same leg began, until
            // no-progress ended them at about 27,000 ticks; `explore_walk` keeps this rule.
            if self.explored.iter().any(|e| explored_near(*e, target)) {
                self.note(
                    tick,
                    format!("wood explore: {target:?} explored already"),
                    format!(
                        "an explore already ended within {EXPLORED_NEAR} of it; heading {} turned",
                        self.heading
                    ),
                );
                self.heading = self.turned(); // >>> lane seed (gen): the seed's side
                continue;
            }
            let mut walk = Walk::new(
                target,
                Goal::Ahead {
                    from: feet,
                    dir,
                    gain: EXPLORE_DISTANCE - 4,
                },
                Arrive::Goal,
                tick,
            );
            if walk.route_now(w, tick) {
                self.walks += 1;
                self.explore_legs += 1;
                // fx-idle (#174): a leg begun with the reach no farther than when the run began
                // counts toward the climb out (`Plan::wood_climb_flat`).
                if self.explore_reach > self.wood_flat.1 + 1.0 {
                    self.wood_flat = (0, self.explore_reach);
                } else {
                    self.wood_flat.0 += 1;
                }
                self.note(
                    tick,
                    format!("explore toward {target:?}"),
                    format!(
                        "no log in view at least {min_distance} blocks from the start with a way; heading {}, leg {}, farthest from the start {:.0}",
                        self.heading, self.explore_legs, self.explore_reach
                    ),
                );
                return Some(Task::Explore(walk));
            }
            self.expanded += walk.expanded;
            self.heading = self.turned(); // >>> lane seed (gen): the seed's side
        }
        None
    }

    /// gen-g4 (docs/problems/fortress-search.md wall 9): `explore_walk`'s leg along the
    /// heading's quarter, the full distance then `AHEAD_SHORT`, each quarter turned to in turn;
    /// `None` when none has a way (the caller falls back to an `Afar` leg). A leg that ends is
    /// ground gained on that axis, so the walk's progress invariant measures the way the route
    /// goes.
    pub fn explore_ahead(&mut self, w: &World, tick: u64, why: &str) -> Option<Task> {
        let feet = path::feet_cell(w.body?.pos);
        // gen-g4 (fortress-search.md wall 12): at or under the danger line with no open sky,
        // no leg into ground not yet walked. Race 47192183444 (cold, from gear) b11 at 3.9
        // health, food 11 (no regeneration under 18), walked ahead legs for food and a relocate
        // through a cave at y -10 to -23 into a zombie and a skeleton and died; on main the
        // `Afar` leg stays near ground already walked. The `Afar` fallback still answers.
        let danger = self
            .table
            .as_ref()
            .map_or(8.0, |t| t.survival.danger_health);
        if let Some(h) = w.player.health.filter(|h| *h <= danger)
            && !world::stage::open_sky(w)
        {
            self.note(
                tick,
                "explore: no leg ahead under rock at the danger line".to_owned(),
                format!("{why}; health {h:.1} at or under {danger}"),
            );
            return None;
        }
        if let Some(t) = self.unstick_overworld(w, tick, why) {
            return Some(t);
        }
        for d in [EXPLORE_DISTANCE, AHEAD_SHORT] {
            for _ in 0..4 {
                let dir = quarter(self.heading);
                let target = ahead_of(feet, dir, d);
                let goal = Goal::Ahead {
                    from: feet,
                    dir,
                    gain: d - 4,
                };
                let stranded = self.stranded(w);
                let mut walk = if stranded {
                    Walk::far_to(target, goal, tick)
                } else {
                    Walk::new(target, goal, Arrive::Goal, tick)
                };
                if walk.route_now(w, tick) {
                    self.walks += 1;
                    self.travel.ahead_legs += 1;
                    if stranded {
                        self.stranded_legs += 1;
                    }
                    self.note(
                        tick,
                        format!("explore toward {target:?}"),
                        format!(
                            "{why}; ahead on the quarter {dir:?}, {d} blocks, leg {} ahead and {} any way{}",
                            self.travel.ahead_legs,
                            self.travel.any_legs,
                            if stranded {
                                format!(
                                    "; stranded: {} legs failed from these feet, a far leg that bridges ({} so far)",
                                    self.travel.stuck.legs, self.stranded_legs
                                )
                            } else {
                                String::new()
                            }
                        ),
                    );
                    return Some(Task::Explore(walk));
                }
                self.expanded += walk.expanded;
                self.heading = self.turned(); // >>> lane seed (gen): the seed's side
            }
        }
        None
    }
}

/// The shorter leg ahead when no quarter has a full one: a bot on a shore or a ledge may have
/// only a short way off it (docs/problems/iron-kit.md wall 7, `explore_walk`'s 16).
pub const AHEAD_SHORT: i32 = 16;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quarters_match_the_heading_convention() {
        // choose's point: [x - sin(h) d, z + cos(h) d].
        assert_eq!(quarter(0.0), (0, 1));
        assert_eq!(quarter(90.0), (-1, 0));
        assert_eq!(quarter(180.0), (0, -1));
        assert_eq!(quarter(270.0), (1, 0));
        assert_eq!(quarter(360.0), (0, 1));
    }

    #[test]
    fn a_leg_ends_along_the_quarter() {
        assert_eq!(ahead_of((62, 68, 17), (1, 0), 48), (110, 68, 17));
        assert_eq!(ahead_of((62, 68, 17), quarter(180.0), 48), (62, 68, -31));
    }
}
