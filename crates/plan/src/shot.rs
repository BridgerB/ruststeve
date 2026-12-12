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

/// Melee blows within `CROWD_TICKS` that make a crowd (#171): one zombie lands 2 or 3 in a duel,
/// so 4 in 100 ticks are from several (races 48848470653, 48869592310, 48885176855: 24 bots in
/// one cave with 10 to 14 zombies each, 5 of 8 dead every time).
pub const CROWD_BLOWS: usize = 4;
/// The window the blows are counted in.
pub const CROWD_TICKS: u64 = 100;
/// Cells a crowd is remembered at most, and how near a new one renews an old.
pub const CROWD_CAP: usize = 8;
pub const CROWD_MERGE: f64 = 8.0;
/// A target (ore, log, site) this near a crowd cell is refused while it is remembered, and walks
/// keep `SHOT_RADIUS` from it.
pub const CROWD_REFUSE: f64 = 10.0;

/// Whether `c` is within `CROWD_REFUSE` of a crowd cell still remembered at `tick`.
pub fn crowd_refuses(cells: &[(Cell, u64)], c: Cell, tick: u64) -> bool {
    cells.iter().any(|(at, last)| {
        tick.saturating_sub(*last) < SHOT_MEMORY_TICKS && near(*at, c, CROWD_REFUSE)
    })
}

impl Plan {
    /// Reads the melee blows of the last `CROWD_TICKS`: `CROWD_BLOWS` or more of `mob_attack`
    /// make the feet cell a crowd cell, for `SHOT_MEMORY_TICKS` after the last such blow; one
    /// cell within `CROWD_MERGE` of another only renews it.
    pub fn learn_crowd(&mut self, w: &World, tick: u64) {
        self.crowd_cells
            .retain(|(_, at)| tick.saturating_sub(*at) < SHOT_MEMORY_TICKS);
        let Some(body) = w.body else {
            return;
        };
        let blows = w
            .hits
            .iter()
            .filter(|h| {
                h.damage_type == "mob_attack" && h.at_tick.saturating_add(CROWD_TICKS) >= tick
            })
            .count();
        if blows < CROWD_BLOWS {
            return;
        }
        let feet = path::feet_cell(body.pos);
        if let Some(e) = self
            .crowd_cells
            .iter_mut()
            .find(|(c, _)| near(*c, feet, CROWD_MERGE))
        {
            e.1 = tick;
            return;
        }
        if self.crowd_cells.len() >= CROWD_CAP {
            self.crowd_cells.remove(0);
        }
        self.crowd_cells.push((feet, tick));
        let n = self.crowd_cells.len();
        self.note(
            tick,
            format!("crowd hurt here: walks and targets keep {CROWD_REFUSE} blocks from {feet:?}"),
            format!(
                "{blows} melee blows in {CROWD_TICKS} ticks; {n} cells remembered, each \
                 {SHOT_MEMORY_TICKS} ticks after its last blow"
            ),
        );
    }
}

/// Zombies in view that make a crowd to keep clear of before it has hurt the bot (#171): the
/// three runs of the beached-wreck case (24 bots) met 10 to 14 in one cave, and the crowd cells
/// above are learned from blows, 100 to 360 ticks into the fatal fight.
pub const CROWD_SEEN: usize = 3;
/// The hostile melee kinds a crowd is counted of.
pub const CROWD_KINDS: &[data::EntityKind] = &[
    data::EntityKind::Zombie,
    data::EntityKind::ZombieVillager,
    data::EntityKind::Husk,
    data::EntityKind::Drowned,
];
/// A route keeps this far from each zombie of a crowd in view (a zombie follows from 35 but
/// reaches 2: 6 is a few steps of notice).
pub const CROWD_MOB_RADIUS: f64 = 6.0;
/// Only zombies this near the bot are counted.
pub const CROWD_SEEN_RANGE: f64 = 24.0;

/// The positions of the zombies of a crowd in view of the bot: all of them when `CROWD_SEEN` or
/// more stand within `CROWD_SEEN_RANGE`, none otherwise (so with fewer, every route is the plain
/// one).
pub fn crowd_seen(w: &World) -> Vec<[f64; 3]> {
    let Some(body) = w.body else {
        return Vec::new();
    };
    let near: Vec<[f64; 3]> = w
        .entities
        .values()
        .filter(|e| !e.dead && CROWD_KINDS.contains(&e.kind))
        .filter(|e| {
            (0..3)
                .map(|i| (e.pos[i] - body.pos[i]).powi(2))
                .sum::<f64>()
                .sqrt()
                <= CROWD_SEEN_RANGE
        })
        .map(|e| e.pos)
        .collect();
    if near.len() >= CROWD_SEEN {
        near
    } else {
        Vec::new()
    }
}
