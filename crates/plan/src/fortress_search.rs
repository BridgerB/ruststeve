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
    /// Pickaxe uses under which, with no wood for the next pickaxe's sticks, a stem seen is dug.
    pub wood_below: i32,
    /// Wood gathered to, in sticks' worth (a stick 1, a plank 2, a log or stem 8).
    pub wood_want: i32,
    /// The farthest stem on the plane a walk goes for.
    pub wood_reach: i32,
    /// Walks for wood in a run.
    pub wood_walks: u32,
    // >>> gen-g4 (fortress-search.md wall 4)
    /// The lowest feet height a leg's walk route may pass: under it the route is refused.
    pub walk_floor: i32,
    // <<< gen-g4
}

impl Default for SearchRules {
    fn default() -> Self {
        Self {
            band: (54, 62),
            walk_tries: 3,
            far_bridges: 48,
            keep: 32,
            reach: 5,
            wood_below: 20,
            wood_want: 16,
            wood_reach: 24,
            wood_walks: 48,
            walk_floor: 48,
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

/// Wood held in sticks' worth: a stick 1, a log or stem four planks, planks four sticks a pair.
/// fx-ready (#167, ready-wood.md wall 8): a plank alone makes nothing (sticks are two planks),
/// though it was counted two sticks: race 48185698354's rs-l05-b07 held one stick and one jungle
/// plank, "a pickaxe makeable" held its climb out for wood back, and its pickaxe rounds found no
/// craft, 24 times, while it cut stairs by hand at y 5 to the cap.
pub fn wood_sticks(w: &World) -> i32 {
    let planks = crate::base::planks_held(w) + 4 * crate::base::logs_held(w);
    crate::craft::count(w, data::ItemKind::Stick) + 4 * (planks / 2)
}

// >>> gen-g4
/// The lowest feet height on a walk's route, `None` with no route.
pub fn route_lowest(walk: &Walk) -> Option<i32> {
    walk.waypoints.as_ref()?.iter().map(|c| c.1).min()
}
// <<< gen-g4

impl Plan {
    /// Wood for the tool reserve's pickaxes (`crate::reserve`): under `wood_below` pickaxe uses
    /// with under two sticks' worth of wood, a log or stem seen within `wood_reach` is walked to
    /// and dug, and more after it while one is near, up to `wood_want`. Race 46907034154's bots
    /// made the two pickaxes their five sticks allowed, then dug by hand for 28,060 to 41,440
    /// ticks; most had seen a warped forest's blocks on the way.
    pub(crate) fn search_wood(&mut self, w: &World, tick: u64) -> Option<Task> {
        let r = rules(self);
        let uses = crate::endermen::pickaxe_uses_left(w);
        let wood = wood_sticks(w);
        let begin = uses < r.wood_below && wood < 2;
        if !(begin || self.reserve.wood_gathering) || wood >= r.wood_want {
            self.reserve.wood_gathering = false;
            return None;
        }
        if self.reserve.wood_walks >= r.wood_walks {
            return None;
        }
        let body = w.body?;
        let feet = path::feet_cell(body.pos);
        let log = self
            .nearest_log(w, body.pos, 0.0, tick)
            .filter(|c| (c.0 - feet.0).abs() + (c.2 - feet.2).abs() <= r.wood_reach);
        let Some(log) = log else {
            if self.reserve.wood_gathering {
                self.reserve.wood_gathering = false;
                self.note(
                    tick,
                    "search: no more wood near".to_owned(),
                    format!("{wood} sticks' worth held, pickaxe uses {uses}"),
                );
            }
            return None;
        };
        let eye = [body.pos[0], body.pos[1] + physics::EYE_HEIGHT, body.pos[2]];
        let centre = [
            f64::from(log.0) + 0.5,
            f64::from(log.1) + 0.5,
            f64::from(log.2) + 0.5,
        ];
        let d = (0..3)
            .map(|i| (eye[i] - centre[i]).powi(2))
            .sum::<f64>()
            .sqrt();
        self.reserve.wood_gathering = true;
        if d <= crate::walk::REACH {
            self.note(
                tick,
                format!("search: wood dug at {log:?}"),
                format!(
                    "{wood} sticks' worth held of {}; pickaxe uses {uses}",
                    r.wood_want
                ),
            );
            return Some(Task::Dig(crate::dig::Dig::new(w, log, tick)));
        }
        let mut walk = Walk::to_dig(log, tick);
        let found = walk.route_now(w, tick) && walk.route == Some(path::Status::Found);
        self.expanded += walk.expanded;
        if !found {
            self.refuse(log, tick);
            self.note(
                tick,
                format!("search: no walk to the wood at {log:?}"),
                format!("{:?}; refused a while", walk.route),
            );
            return None;
        }
        self.reserve.wood_walks += 1;
        self.walks += 1;
        self.note(
            tick,
            format!("search: wood walk to {log:?}"),
            format!(
                "{wood} sticks' worth held of {}; pickaxe uses {uses}; walk {} of {}",
                r.wood_want, self.reserve.wood_walks, r.wood_walks
            ),
        );
        Some(Task::Explore(walk))
    }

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
            // >>> gen-g4: a route down toward the lava sea is refused (race 47055356172's far
            // walkers died to fire at y 33 and to ghasts).
            let lowest = route_lowest(&walk);
            let low = lowest.is_some_and(|y| y < r.walk_floor);
            // <<< gen-g4
            let ok = !low
                && found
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
            refusals.push(if found && low {
                format!(
                    "{}: dips to y {} under {}",
                    how.name(),
                    lowest.unwrap_or_default(),
                    r.walk_floor
                )
            } else if found {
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
