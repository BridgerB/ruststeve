//! A band where arrows landed (#175): learned at runtime from the bot's own damage, never a
//! coordinate. Four bots of one prewall died in one cave band on the walk to a log, each by
//! arrows from a skeleton group (races 48642698224 and 48648969534); the walk's route is kept
//! clear of the cells where the bot was shot, so the next route (or the stairs up through rock,
//! when no walk avoids it) goes round.
//!
//! What the bot remembers: the feet cell where each arrow from a bow shooter hit it, for
//! `SHOT_MEMORY_TICKS` (5 game minutes) after the last arrow there, at most `SHOT_CAP` cells; one
//! cell within `SHOT_MERGE` of another only renews it. A walk shuns every cell within
//! `SHOT_RADIUS` of one (`path::Cells::shunning`), but never near its own start
//! (`path::SHUN_FREE`), so a bot standing in the band is still given a way out.

use crate::Plan;
use crate::path::{self, Cell};
use world::World;

/// Ticks an arrow's cell is remembered after the last arrow that landed there: 5 game minutes,
/// a skeleton group stays where it spawned, and a bot back in 5 minutes should still avoid it.
pub const SHOT_MEMORY_TICKS: u64 = 6000;
/// A route keeps this far from a cell the bot was shot at: a skeleton shoots from up to 15
/// (`path::SHUN_SKELETON`); 10 keeps the route out of the band without closing a cave.
pub const SHOT_RADIUS: f64 = 10.0;
/// A new arrow within this of a remembered cell renews it instead of adding one.
pub const SHOT_MERGE: f64 = 5.0;
/// Cells remembered at most.
pub const SHOT_CAP: usize = 16;

fn near(a: Cell, b: Cell, r: f64) -> bool {
    let d = |p: i32, q: i32| f64::from(p - q);
    (d(a.0, b.0).powi(2) + d(a.1, b.1).powi(2) + d(a.2, b.2).powi(2)).sqrt() <= r
}

/// The remembered cells a walk shuns from where the bot stands: not one the feet are inside of
/// (a bot in the band must still be given a way out, the walk's own `SHUN_FREE` only frees 6).
pub fn bands(w: &World, shot: &[Cell]) -> Vec<Cell> {
    let Some(body) = w.body else {
        return Vec::new();
    };
    let feet = path::feet_cell(body.pos);
    shot.iter()
        .copied()
        .filter(|c| !near(*c, feet, SHOT_RADIUS))
        .collect()
}

impl Plan {
    /// Reads the arrows that hit since the last tick, and drops the cells past their memory.
    pub fn learn_shots(&mut self, w: &World, tick: u64) {
        self.shot_cells
            .retain(|(_, at)| tick.saturating_sub(*at) < SHOT_MEMORY_TICKS);
        let Some(body) = w.body else {
            return;
        };
        let feet = path::feet_cell(body.pos);
        let fresh = w
            .hits
            .iter()
            .filter(|h| h.at_tick > self.shot_seen)
            .filter(|h| {
                h.cause
                    .is_some_and(|k| crate::defend::BOW_SHOOTERS.contains(&k))
            })
            .count();
        if let Some(latest) = w.hits.iter().map(|h| h.at_tick).max() {
            self.shot_seen = self.shot_seen.max(latest);
        }
        if fresh == 0 {
            return;
        }
        if let Some(e) = self
            .shot_cells
            .iter_mut()
            .find(|(c, _)| near(*c, feet, SHOT_MERGE))
        {
            e.1 = tick;
            return;
        }
        if self.shot_cells.len() >= SHOT_CAP {
            self.shot_cells.remove(0);
        }
        self.shot_cells.push((feet, tick));
        let n = self.shot_cells.len();
        self.note(
            tick,
            format!("shot here: a route keeps {SHOT_RADIUS} blocks from {feet:?}"),
            format!(
                "{fresh} arrow(s) from a bow shooter landed there; {n} cells remembered, each \
                 {SHOT_MEMORY_TICKS} ticks after its last arrow"
            ),
        );
    }

    /// The cells a walk keeps clear of, for `Walk::more.shot`.
    pub fn shot_band(&self) -> Vec<Cell> {
        self.shot_cells.iter().map(|(c, _)| *c).collect()
    }
}
