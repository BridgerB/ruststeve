//! fx-ready (#167, docs/problems/ready-night.md wall 2): the night the second stocking waits out,
//! short of food, spent on the lava hunt's own stairs. The lean races 48720736143 and 48752283833
//! (224 bots): 47 of the 194 that made the kit noted "stocking: the night waited, short of food"
//! and idled on the surface for 836,980 bot-ticks (median 13,180), 23 of them never readied; the
//! descent that followed the stocking cost about 40 ticks a block from the surface to the sea.
//!
//! Here, while that night is waited: a leg of the own stairs (`Plan::own_stairs`, six steps, dry)
//! in place of each idle, from where the bot stands, to the lava sea's feet height; at dawn a
//! walk back up those stairs (no digs) to where they began, and the look for animals from there
//! as before; and once the stocking is over, the cast's hunt walks back down them before it cuts
//! any stair of its own. Every step notes. The gate (#218, `Plan::provision_gate`) is not
//! touched: no cast and no portal by night, only the stairs.

use world::World;

use crate::path::{Cell, Goal};
use crate::walk::{Arrive, Walk};
use crate::{Plan, Task, path};

/// Legs in a row that leave the feet where they were before the night's stairs stop: the own
/// stairs' `OWN_LEGS_STUCK` (every heading refused: a ledge over a cave).
pub const NIGHT_LEGS_STILL: u8 = 2;
/// Hops of a walk along the night's stairs that may come no nearer before it is given up: the
/// dry hunt's `DRY_HOPS`.
pub const NIGHT_HOPS: u32 = 3;
/// Blocks from the stairs' foot at which the walk down counts as arrived: a leg's six steps.
pub const NIGHT_FOOT_NEAR: i32 = 6;

/// The night's stairs in hand.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct NightShaft {
    /// A night's stairs are being cut (from the first leg to the dawn after it).
    pub live: bool,
    /// Where they began, kept for the dawn's walk back up; cleared when reached or given up.
    pub top: Option<Cell>,
    /// The lowest feet cell they reached, kept for the cast's walk back down.
    pub foot: Option<Cell>,
    /// The feet the last leg began from, and legs in a row begun from that cell.
    pub last: Option<(Cell, u8)>,
    /// Legs cut by night this run.
    pub legs: u32,
    /// The walk in hand: the nearest it came to its end, and hops no nearer.
    pub best: Option<(f64, u32)>,
    /// The stop was noted this night.
    pub stopped: bool,
}

fn apart(a: Cell, b: Cell) -> f64 {
    f64::from((a.0 - b.0).pow(2) + (a.1 - b.1).pow(2) + (a.2 - b.2).pow(2)).sqrt()
}

/// The next count of hops no nearer: `d` from the end now, `best` the nearest before.
pub fn night_hops(best: Option<(f64, u32)>, d: f64) -> (f64, u32) {
    match best {
        Some((b, n)) if d > b - 1.0 => (b, n + 1),
        Some(_) | None => (d, 0),
    }
}

impl Plan {
    /// Whether this night's stairs hold the bot under rock: begun, and dusk near or night fallen.
    /// By day a live shaft is closed (its dawn has come).
    pub fn night_descent_on(&mut self, w: &World) -> bool {
        let night = w
            .day_time()
            .is_some_and(|t| world::time::ticks_to_dusk(t) < crate::DUSK_MARGIN);
        if !night {
            self.night_shaft.live = false;
            self.night_shaft.last = None;
            self.night_shaft.stopped = false;
        }
        night && self.night_shaft.live
    }

    /// A leg of the own stairs for the waited night, or `None` where the wait stays a wait: no
    /// body, not the overworld, at the sea's height, no pickaxe held, or two legs that made no
    /// way.
    pub fn night_leg(&mut self, w: &World, tick: u64) -> Option<Task> {
        let body = w.body?;
        let feet = path::feet_cell(body.pos);
        let overworld = w
            .dimension
            .as_ref()
            .is_some_and(|d| d.name == "minecraft:overworld");
        if !overworld {
            return None;
        }
        let why_not = if feet.1 <= crate::SEA_FEET {
            Some("at the lava sea's height")
        } else if !crate::holds_pickaxe(w) {
            Some("no pickaxe held")
        } else if self
            .night_shaft
            .last
            .is_some_and(|(c, n)| c == feet && n >= NIGHT_LEGS_STILL)
        {
            Some("legs made no way from here")
        } else {
            None
        };
        if self.night_shaft.live && self.night_shaft.foot.is_none_or(|f| feet.1 < f.1) {
            self.night_shaft.foot = Some(feet);
        }
        if let Some(why) = why_not {
            if self.night_shaft.live && !self.night_shaft.stopped {
                self.night_shaft.stopped = true;
                self.note(
                    tick,
                    "night descent: the stairs wait for dawn".to_owned(),
                    format!(
                        "{why}; the feet at {feet:?}, {} legs cut by night",
                        self.night_shaft.legs
                    ),
                );
            }
            return None;
        }
        if !self.night_shaft.live {
            self.night_shaft = NightShaft {
                live: true,
                top: Some(feet),
                foot: Some(feet),
                legs: self.night_shaft.legs,
                ..NightShaft::default()
            };
            self.note(
                tick,
                "night descent: the waited night spent on the stairs".to_owned(),
                format!(
                    "short of food till dawn at {feet:?}: the lava hunt's own stairs now, the look for animals by day"
                ),
            );
        }
        self.night_shaft.last = Some(match self.night_shaft.last {
            Some((c, n)) if c == feet => (c, n + 1),
            Some(_) | None => (feet, 0),
        });
        self.night_shaft.legs += 1;
        // Where the descent began under the sky, the dry hunt's walk back (`hunt_dry`).
        if world::stage::open_sky(w) || self.reserve.own_top.is_none() {
            self.reserve.own_top = Some(feet);
        }
        Some(self.own_stairs(feet, None, tick))
    }

    /// At dawn, under rock in the night's stairs: a walk back up them to where they began (no
    /// digs), a hop at a time, given up after `NIGHT_HOPS` that come no nearer.
    pub fn night_climb(&mut self, w: &World, tick: u64) -> Option<Task> {
        let top = self.night_shaft.top?;
        let feet = path::feet_cell(w.body?.pos);
        if feet == top {
            self.night_shaft.top = None;
            self.night_shaft.best = None;
            return None;
        }
        let d = apart(top, feet);
        let (best, hops) = night_hops(self.night_shaft.best, d);
        self.night_shaft.best = Some((best, hops));
        let mut walk = Walk::new(top, Goal::Block { pos: top }, Arrive::Goal, tick);
        if hops < NIGHT_HOPS && !self.refused_now(top, tick) && walk.route_now(w, tick) {
            self.expanded += walk.expanded;
            self.walks += 1;
            self.note(
                tick,
                format!("night descent: dawn, back up the night's stairs to {top:?}"),
                format!("{d:.0} from {feet:?}, nearest {best:.0}, hop {hops}"),
            );
            return Some(Task::Explore(walk));
        }
        self.night_shaft.top = None;
        self.night_shaft.best = None;
        self.note(
            tick,
            format!("night descent: no walk back up to {top:?}"),
            format!(
                "{d:.0} from {feet:?}, {hops} hops no nearer than {best:.0}: the climb as before"
            ),
        );
        None
    }

    /// The cast's hunt with no site, the stocking over: a walk back down the night's stairs to
    /// their foot before any stair of its own, given up after `NIGHT_HOPS` that come no nearer.
    pub fn night_resume(&mut self, w: &World, tick: u64) -> Option<Task> {
        if self.night_shaft.live {
            return None;
        }
        let foot = self.night_shaft.foot?;
        let feet = path::feet_cell(w.body?.pos);
        let overworld = w
            .dimension
            .as_ref()
            .is_some_and(|d| d.name == "minecraft:overworld");
        if !overworld || feet.1 <= foot.1 {
            self.night_shaft.foot = None;
            self.night_shaft.best = None;
            return None;
        }
        let d = apart(foot, feet);
        if d <= f64::from(NIGHT_FOOT_NEAR) {
            self.night_shaft.foot = None;
            self.night_shaft.best = None;
            self.note(
                tick,
                format!("night descent: the hunt goes on from the night's stairs at {feet:?}"),
                format!(
                    "their foot at {foot:?}, {} legs cut by night",
                    self.night_shaft.legs
                ),
            );
            return None;
        }
        let (best, hops) = night_hops(self.night_shaft.best, d);
        self.night_shaft.best = Some((best, hops));
        let mut walk = Walk::new(foot, Goal::Block { pos: foot }, Arrive::Goal, tick);
        if hops < NIGHT_HOPS && !self.refused_now(foot, tick) && walk.route_now(w, tick) {
            self.expanded += walk.expanded;
            self.walks += 1;
            self.note(
                tick,
                format!("night descent: back down the night's stairs to {foot:?}"),
                format!("{d:.0} from {feet:?}, nearest {best:.0}, hop {hops}"),
            );
            return Some(Task::Explore(walk));
        }
        self.night_shaft.foot = None;
        self.night_shaft.best = None;
        self.note(
            tick,
            format!("night descent: the night's stairs not reached at {foot:?}"),
            format!(
                "{d:.0} from {feet:?}, {hops} hops no nearer than {best:.0}: own stairs from here"
            ),
        );
        None
    }
}
