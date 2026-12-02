//! Wall G4 (docs/problems/fortress-search.md): the Nether's search for a fortress with no bricks
//! in view, by sight only (strict no X-ray). Called from `crate::tunnel::Plan::explore_tunnel`,
//! the search's one entry; every rule here notes when it fires.
//!
//! 1. **The band** (`SearchRules::band`): each leg's target height is held inside the fortress
//!    band. A tunnel sees only its own walls, floor and roof: race 46818615337's bots tunnelled
//!    north at y 69 to 74 straight over the bricks at (-34, 58, -369) and never saw them, while
//!    race 46868574843's bot on the same line at y 63 struck them.
//! 2. **Open ground first** (`Plan::search_walk`): a leg is walked where a found route runs over
//!    open ground (a look's rays reach 128 in open air, nothing through rock), then walked with a
//!    few bridges, and tunnelled only when neither has a route.

use world::World;

use crate::path::{self, Cell, Goal};
use crate::walk::{Arrive, Walk};
use crate::{Plan, Task};

/// `[fortress_search]` in `config/goals.toml`; the defaults are the config's (a test holds them
/// equal).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct SearchRules {
    /// The leg target's lowest and highest height (the feet's), inside the fortress's band.
    pub band: (i32, i32),
    /// Walks begun for one leg before its tunnel.
    pub walk_tries: u32,
    /// The most bridge cells a leg's far walk may lay.
    pub far_bridges: i64,
    /// Filler kept back by a leg's far walk.
    pub keep: i64,
    /// Within this many blocks on the plane of the leg's target, the leg is done.
    pub reach: i32,
}

impl Default for SearchRules {
    fn default() -> Self {
        Self {
            band: (54, 62),
            walk_tries: 3,
            far_bridges: 6,
            keep: 32,
            reach: 5,
        }
    }
}

/// How a leg's walk was found, for the note.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LegWalk {
    /// A plain route over open ground.
    Open,
    /// A far walk laying at most `far_bridges`.
    Bridged,
}

impl LegWalk {
    fn name(self) -> &'static str {
        match self {
            LegWalk::Open => "walk",
            LegWalk::Bridged => "far walk",
        }
    }
}

/// The leg target's height: the feet's, held inside `band`.
pub fn band_y(feet_y: i32, (lo, hi): (i32, i32)) -> i32 {
    feet_y.clamp(lo, hi.max(lo))
}

/// The search's rules from the table, else the defaults.
pub fn rules(p: &Plan) -> SearchRules {
    p.table
        .as_ref()
        .map(|t| t.fortress_search.clone())
        .unwrap_or_default()
}

/// Whether the feet are within `reach` of the leg's target on the plane (a walk ends at the
/// ground's height, not the band's).
pub fn leg_reached(feet: Cell, target: Cell, reach: i32) -> bool {
    (feet.0 - target.0).abs() + (feet.2 - target.2).abs() <= reach
}

impl Plan {
    /// The leg to `target` by open ground: a plain route found, else a far walk with at most
    /// `far_bridges` to lay and `keep` held back; `None` (the tunnel's turn) once the leg's
    /// `walk_tries` are spent or neither has a route. Notes either way.
    pub(crate) fn search_walk(
        &mut self,
        w: &World,
        target: Cell,
        why: &str,
        tick: u64,
    ) -> Option<Task> {
        let r = rules(self);
        if self.travel.walk_tries >= r.walk_tries {
            return None;
        }
        self.travel.walk_tries += 1;
        let goal = Goal::Plane {
            pos: target,
            range: f64::from(r.reach - 1),
        };
        let filler = path::bridge_blocks(w);
        let mut refusals: Vec<String> = Vec::new();
        for how in [LegWalk::Open, LegWalk::Bridged] {
            let mut walk = match how {
                LegWalk::Open => Walk::new(target, goal, Arrive::Goal, tick),
                LegWalk::Bridged => {
                    let mut walk = Walk::far_to(target, goal, tick);
                    walk.more.keep = Some(r.keep);
                    walk
                }
            };
            // Piglins and magma cubes kept clear, as the heading's travel does.
            walk.more.shun = true;
            let found = walk.route_now(w, tick) && walk.route == Some(path::Status::Found);
            self.expanded += walk.expanded;
            let bridges = i64::try_from(walk.bridges_ahead()).unwrap_or(i64::MAX);
            let ok = found
                && match how {
                    LegWalk::Open => bridges == 0,
                    LegWalk::Bridged => bridges <= r.far_bridges && bridges <= filler - r.keep,
                };
            if ok {
                let cells = walk.waypoints.as_ref().map_or(0, Vec::len);
                self.walks += 1;
                self.note(
                    tick,
                    format!("search leg by {} toward {target:?}", how.name()),
                    format!(
                        "{why}; a route of {cells} cells, {bridges} to bridge, {} expansions; \
                         try {} of {}",
                        walk.expanded, self.travel.walk_tries, r.walk_tries
                    ),
                );
                return Some(Task::Explore(walk));
            }
            refusals.push(if found {
                format!("{}: {bridges} to bridge ({filler} filler)", how.name())
            } else {
                format!("{}: {:?}", how.name(), walk.route)
            });
        }
        self.note(
            tick,
            format!("search leg: no open way toward {target:?}"),
            format!("{}; the tunnel next", refusals.join(", ")),
        );
        None
    }
}
