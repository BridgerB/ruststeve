//! The wood explore (G2, docs/problems/seeds.md): with no log in view, a leg along the held
//! compass quarter, never back over ground already explored.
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
//! - **Never paces**: a leg whose end would be within `EXPLORED_NEAR` of a leg end already
//!   reached is not walked; the heading turns a quarter (the lane seed's side) instead.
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

/// The cell `d` blocks along `dir` from `from`, at its height.
pub fn ahead_of(from: Cell, dir: (i32, i32), d: i32) -> Cell {
    (from.0 + dir.0 * d, from.1, from.2 + dir.1 * d)
}

/// Is `target` within `EXPLORED_NEAR` of a leg end already reached, on the plane?
pub fn explored_near(explored: &[Cell], target: Cell) -> bool {
    explored.iter().any(|e| {
        f64::from((e.0 - target.0).pow(2) + (e.2 - target.2).pow(2)).sqrt() < EXPLORED_NEAR
    })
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
            if explored_near(&self.explored, target) {
                self.note(
                    tick,
                    format!("explore: ground ahead already explored, {target:?}"),
                    format!(
                        "a leg end within {EXPLORED_NEAR} of it was reached; heading {} turns",
                        self.heading
                    ),
                );
                self.heading = self.turned();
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
                self.note(
                    tick,
                    format!("explore toward {target:?}"),
                    format!(
                        "no log in view at least {min_distance} blocks from the start with a way; heading {}, leg {} along it, farthest from the start {:.0}",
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
}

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
    fn explored_ends_are_not_walked_again() {
        let explored = vec![(54, 67, 9), (64, 68, -31)];
        assert!(explored_near(&explored, (50, 67, 7)));
        assert!(!explored_near(&explored, (110, 68, 24)));
        assert_eq!(ahead_of((62, 68, 17), (1, 0), 48), (110, 68, 17));
    }
}
