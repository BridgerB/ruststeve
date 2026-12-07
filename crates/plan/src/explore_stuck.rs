//! gen-g4 (docs/problems/fortress-search.md wall 6): explore legs that stop getting farther.
//!
//! An explore leg that fails turns the heading a quarter and the next leg is tried from the same
//! feet. In a pit beside a fortress's bricks every way out was a route the walk then lost:
//! race 47126571691 (the far-fortress fortress snapshot, race-46868574843 lane 0) had 10 of 14
//! bots fail 250 to 365 legs each "NoPath (turn the heading a quarter)" from one cell near
//! (-35, 61, -368) until the cap, never reaching the spawner, while the bricks they had walked to
//! were refused and the search had nothing else to try. The invariant: legs that fail with the
//! feet still within `STUCK_NEAR` of where the run of failures began are counted, and at
//! `STUCK_LEGS` (a full turn of quarters) the walk is given up for another mode: in the Nether
//! the search tunnel (`explore_tunnel`), which cuts its own way and loads new columns.

use world::World;

use crate::{Plan, Task};

/// Feet within this of where a run of failed legs began have not got farther: a leg is
/// `EXPLORE_DISTANCE` (48) or at its shortest 8, so 8 is the least a walked leg covers.
pub const STUCK_NEAR: f64 = 8.0;

/// Failed legs in a row, the feet staying near, before another mode: each turns the heading a
/// quarter, so four have tried every way.
pub const STUCK_LEGS: u32 = 4;

/// Where a run of failed explore legs began and how many have failed since.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Stuck {
    pub from: Option<[f64; 3]>,
    pub legs: u32,
    /// Times the walk was given up for another mode in the run (the ledger counts it too).
    pub switched: u32,
}

impl Stuck {
    /// A leg failed with the feet at `feet`: counted if they are still near the run's start,
    /// else a new run begins here.
    pub fn failed(&mut self, feet: [f64; 3]) {
        let near = self.from.is_some_and(|f| {
            (0..3).map(|i| (f[i] - feet[i]).powi(2)).sum::<f64>().sqrt() <= STUCK_NEAR
        });
        if near {
            self.legs += 1;
        } else {
            self.from = Some(feet);
            self.legs = 1;
        }
    }

    /// A leg was walked to its end: the run is over.
    pub fn walked(&mut self) {
        self.from = None;
        self.legs = 0;
    }

    /// The legs have stopped getting farther.
    pub fn is_stuck(&self) -> bool {
        self.legs >= STUCK_LEGS
    }
}

impl Plan {
    /// An explore leg failed: counted against the progress invariant.
    pub fn explore_leg_failed(&mut self, w: &World) {
        if let Some(b) = w.body {
            self.travel.stuck.failed(b.pos);
        }
    }

    /// With the explore legs stuck: in the Nether the search tunnel instead of another walk.
    /// `None` when the legs still get farther, outside the Nether, or the tunnel has no way.
    pub fn unstick_explore(&mut self, w: &World, tick: u64, why: &str) -> Option<Task> {
        if !self.travel.stuck.is_stuck() || !world::stage::in_nether(w) {
            return None;
        }
        let legs = self.travel.stuck.legs;
        let from = self.travel.stuck.from;
        let task = self.explore_tunnel(w, tick, why)?;
        self.travel.stuck.switched += 1;
        self.travel.stuck.walked();
        self.note(
            tick,
            "explore legs stuck: the search tunnel instead".to_owned(),
            format!(
                "{legs} legs failed in a row with the feet within {STUCK_NEAR} of {from:?}; \
                 switch {} in the run; {why}",
                self.travel.stuck.switched
            ),
        );
        Some(task)
    }

    /// fx-nether (fortress-search.md wall 21): the spawner search's last resort, after the
    /// breaches are spent, every brick seen stood near and no explore walk: the search tunnel.
    /// Race 47726287562 rs-l00-b07 spent its 48 breaches by 24,380 and then chose nothing,
    /// 15,600 ticks to the cap, writing no note. `None` when the tunnel has no way either.
    pub fn last_resort_tunnel(&mut self, w: &World, tick: u64) -> Option<Task> {
        let t = self.explore_tunnel(w, tick, "no spawner, no brick to breach, no walk")?;
        self.travel.last_tunnels += 1;
        self.note(
            tick,
            "fortress search: the search tunnel, nothing else left".to_owned(),
            format!(
                "breaches {} of {}; tunnel {} in the run",
                self.travel.breaches,
                crate::fortress_breach::BREACHES,
                self.travel.last_tunnels
            ),
        );
        Some(t)
    }
}
