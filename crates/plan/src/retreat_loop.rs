//! The retreat loop's progress invariant (issue 70, docs/problems/sprint.md wall L1): a work site
//! the bot keeps going back to while the foe it retreated from stays by it.
//!
//! Race 46142641530 rs-l00-b00: a zombie stood at the bot's furnace. The bot went round
//! "collect 3 IronIngot at (67, 20, 3) (a batch was left cooking)", then "defend Zombie 713
//! (Retreat)", four times, and the zombie killed it. Race 46121815604 rs-l06-b00 did the same
//! with a creeper six times. The collect was returned before anything asked whether the furnace
//! was refused, so even a creeper's `dangers` entry never held it, and each return counted as
//! fresh work.
//!
//! The gate in front of both collect paths (`Plan::decide` and `Plan::base_task`):
//! - a furnace that `refused_now` covers is held: no collect, the batch kept;
//! - a collect with a seen hostile within `flee_radius` of the furnace counts a return to that
//!   foe; past `retreat_returns` returns the furnace is held while that foe stays within
//!   `flee_clear` of it, and work round it is refused through a `dangers` entry;
//! - a held furnace never leaves the bot standing by it: within `flee_clear` of the foe (or the
//!   furnace) the bot walks out past it first.
//!
//! Every firing writes a ledger note starting "retreat loop:" or "collect held:".

use data::EntityKind;
use world::World;

use crate::path::{self, Cell, Goal};
use crate::walk::{Arrive, Walk};
use crate::{FAILURE_MEMORY_TICKS, Plan, Task};

/// The collects counted at one furnace with one foe by it.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Watch {
    pub site: Cell,
    pub foe: i32,
    pub returns: u32,
}

/// A furnace held: no collect until the foe is gone or past `flee_clear` of it, or `until`.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Hold {
    pub site: Cell,
    /// The foe the hold waits on; `None` for a hold from `refused_now` alone.
    pub foe: Option<(i32, EntityKind)>,
    pub until: u64,
    /// The `dangers` entry the hold pushed, taken out again when it lifts.
    pub danger: Option<(Cell, u64, f64)>,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RetreatLoop {
    pub watch: Option<Watch>,
    pub hold: Option<Hold>,
}

/// What a collect path does with the batch's furnace this time.
#[derive(Debug, PartialEq)]
pub enum Gate {
    /// Collect it.
    Collect,
    /// Held: plan other work, the batch kept.
    Held,
    /// Held, and the bot is by it: this walk out first.
    Out(Box<Task>),
}

/// The numbers the gate reads, from the goal table's `[survival]`.
#[derive(Clone, Copy, Debug)]
struct Numbers {
    flee_radius: f64,
    flee_clear: f64,
    returns: u32,
    /// Steps the walk out's end must run on (`Goal::AwayOpen`, `away_run`).
    run: u32,
}

fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt()
}

fn centre(c: Cell) -> [f64; 3] {
    [
        f64::from(c.0) + 0.5,
        f64::from(c.1) + 0.5,
        f64::from(c.2) + 0.5,
    ]
}

/// The nearest seen live hostile within `r` of `at`: the kinds a defend answers.
fn foe_by(w: &World, at: [f64; 3], r: f64) -> Option<(i32, EntityKind, f64)> {
    w.entities
        .iter()
        .filter(|(_, e)| {
            !e.dead && crate::defend::hostile(e.kind) && !crate::defend::NEVER_FOE.contains(&e.kind)
        })
        .map(|(id, e)| (*id, e.kind, distance(e.pos, at)))
        .filter(|(_, _, d)| *d <= r)
        .min_by(|a, b| a.2.total_cmp(&b.2).then(a.0.cmp(&b.0)))
}

impl Plan {
    fn retreat_numbers(&self) -> Numbers {
        let d = crate::make::Survival::default();
        self.table.as_ref().map_or(
            Numbers {
                flee_radius: d.flee_radius,
                flee_clear: d.flee_clear,
                returns: d.retreat_returns,
                run: d.away_run,
            },
            |t| Numbers {
                flee_radius: t.survival.flee_radius,
                flee_clear: t.survival.flee_clear,
                returns: t.survival.retreat_returns,
                run: t.survival.away_run,
            },
        )
    }

    /// The gate in front of a collect of the batch at `furnace` (the module's doc).
    pub fn collect_gate(&mut self, w: &World, furnace: Cell, tick: u64) -> Gate {
        let n = self.retreat_numbers();
        let site = centre(furnace);
        // A hold for another furnace is stale: the batch moved on.
        if self.retreat.hold.is_some_and(|h| h.site != furnace) {
            self.lift(tick, "the batch is at another furnace".to_owned());
        }
        if let Some(h) = self.retreat.hold {
            let gone = h.foe.filter(|(id, _)| {
                w.entities
                    .get(id)
                    .is_none_or(|e| e.dead || distance(e.pos, site) > n.flee_clear)
            });
            if let Some((id, kind)) = gone {
                self.lift(
                    tick,
                    format!("{kind:?} {id} gone or past {:.0}", n.flee_clear),
                );
            } else if tick >= h.until {
                self.lift(tick, "the hold's time ran out".to_owned());
            } else if h.foe.is_none() && !self.refused_now(furnace, tick) {
                self.lift(tick, "the refusal over it ran out".to_owned());
            } else {
                return self.held_out(w, furnace, n, tick);
            }
        }
        if self.refused_now(furnace, tick) {
            self.retreat.hold = Some(Hold {
                site: furnace,
                foe: None,
                until: tick + FAILURE_MEMORY_TICKS,
                danger: None,
            });
            self.note(
                tick,
                format!("collect held: {furnace:?} refused, the batch kept"),
                "a danger or a refusal covers the furnace (a creeper fled from by it)".to_owned(),
            );
            return self.held_out(w, furnace, n, tick);
        }
        let Some((id, kind, d)) = foe_by(w, site, n.flee_radius) else {
            self.retreat.watch = None;
            return Gate::Collect;
        };
        let returns = match self.retreat.watch {
            Some(wt) if wt.site == furnace && wt.foe == id => wt.returns + 1,
            _ => 1,
        };
        // Never a return to a shooter at danger health: its arrows reach the furnace from where
        // it stands (G3: 61c9ec8a pale-garden rs-l01-b02 went back at 5 health to a skeleton 5
        // from the furnace and died to its next arrow, the batch's iron in the furnace). A melee
        // foe keeps its one return (wall L1's zombie, met at 6.3).
        let (danger, ranged) = self.table.as_ref().map_or((8.0, false), |t| {
            (t.survival.danger_health, t.survival.ranged.contains(&kind))
        });
        let hurt = ranged && w.player.health.is_some_and(|h| h <= danger);
        if hurt {
            self.note(
                tick,
                format!("retreat loop: no return to {furnace:?} at danger health"),
                format!(
                    "{kind:?} {id} at {d:.1} from it, health {:?} at or under {danger}",
                    w.player.health
                ),
            );
        }
        if returns <= n.returns && !hurt {
            self.retreat.watch = Some(Watch {
                site: furnace,
                foe: id,
                returns,
            });
            self.note(
                tick,
                format!(
                    "retreat loop: return {returns} of {} to {furnace:?}",
                    n.returns
                ),
                format!("{kind:?} {id} at {d:.1} from it"),
            );
            return Gate::Collect;
        }
        let danger = (furnace, tick + FAILURE_MEMORY_TICKS, n.flee_clear);
        self.dangers.retain(|(_, until, _)| tick < *until);
        self.dangers.push(danger);
        self.retreat.watch = None;
        self.retreat.hold = Some(Hold {
            site: furnace,
            foe: Some((id, kind)),
            until: danger.1,
            danger: Some(danger),
        });
        self.note(
            tick,
            format!(
                "retreat loop: {furnace:?} refused {FAILURE_MEMORY_TICKS} ticks, the batch kept"
            ),
            format!(
                "{kind:?} {id} at {d:.1} from it after {} returns; held while it is within {:.0}",
                n.returns, n.flee_clear
            ),
        );
        self.held_out(w, furnace, n, tick)
    }

    /// The hold ends: its danger is taken out and the next collect goes ahead.
    fn lift(&mut self, tick: u64, why: String) {
        let Some(h) = self.retreat.hold.take() else {
            return;
        };
        if let Some(d) = h.danger {
            self.dangers.retain(|x| *x != d);
        }
        self.retreat.watch = None;
        self.note(tick, format!("retreat loop: {:?} free again", h.site), why);
    }

    /// Held: by the foe (or the furnace), the bot walks out past `flee_clear` first.
    fn held_out(&mut self, w: &World, furnace: Cell, n: Numbers, tick: u64) -> Gate {
        let Some(body) = w.body else {
            return Gate::Held;
        };
        let from = self
            .retreat
            .hold
            .and_then(|h| h.foe)
            .and_then(|(id, _)| w.entities.get(&id))
            .map_or(centre(furnace), |e| e.pos);
        if distance(body.pos, from) > n.flee_clear {
            return Gate::Held;
        }
        let pos = path::feet_cell(from);
        // Out to ground that runs on past the range, never a pocket (wall L3).
        let goal = Goal::AwayOpen {
            pos,
            range: n.flee_clear,
            run: n.run,
        };
        let mut walk = Walk::new(pos, goal, Arrive::Goal, tick);
        let what = format!(
            "retreat loop: out past {:.0} while {furnace:?} is held",
            n.flee_clear
        );
        if walk.route_now(w, tick) && walk.route == Some(path::Status::Found) {
            self.walks += 1;
            self.note(tick, what, format!("away from {pos:?} by the route"));
            return Gate::Out(Box::new(Task::Explore(walk)));
        }
        self.expanded += walk.expanded;
        if let Some(t) = self.explore_walk(w, tick, "retreat loop: no route away") {
            self.note(
                tick,
                what,
                format!("no route away from {pos:?}: an explore instead"),
            );
            return Gate::Out(Box::new(t));
        }
        self.note(
            tick,
            format!("retreat loop: no way out past {:.0}", n.flee_clear),
            format!("{furnace:?} is held; other work is planned"),
        );
        Gate::Held
    }
}
