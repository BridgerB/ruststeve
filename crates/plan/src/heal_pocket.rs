//! fx-late (#277, docs/problems/rods-low-health.md): the forest snapshot of race 47726287562 lane
//! 0 resumes a bot at 2.9 health beside the blaze spawner with its seven rods, 13 blazes in
//! range. The heal meal is held while a shooter sees it (wall 28: the leave walk is the cure),
//! the leave walk finds no way out under the shooters, the defend row's retreat runs it along
//! the bridge, and a fireball and its fire end it by tick 320 (main 2/2 of the first lanes).
//!
//! With the rods held, low health and a shooter in range, the bot walls itself in
//! where it stands (the endermen leg's pocket: the cells beside the feet and the head, the side
//! of the nearest blaze first, then the roof), eats inside it, and when healed (or after
//! `HEAL_POCKET_MAX_TICKS`) digs its side away from the spawner open and takes the leave walk.
//! Each step writes a "heal pocket: …" note.

use serde::{Deserialize, Serialize};
use world::World;

use crate::endermen::Pocket;
use crate::path::{self, Cell};
use crate::{Plan, Task, cover, craft};

/// Health at or under which the pocket goes up (four hearts: two small fireballs and their fire).
pub const HEAL_POCKET_BELOW: f32 = 8.0;
/// Health at which the pocket's rest is over.
pub const HEAL_POCKET_UNTIL: f32 = 16.0;
/// Ticks a pocket is held at most from its start, healed or not.
pub const HEAL_POCKET_MAX_TICKS: u64 = 2400;
/// Pockets a run: a bot hurt again on the walk away may wall in once more.
pub const HEAL_POCKETS_MAX: u32 = 3;
/// A spawner this near on the plane (the fortress's own ground) and a pocket may go up after
/// the leave walk is over; farther, the endermen leg's own rules rest the bot.
pub const SPAWNER_NEAR: f64 = 64.0;
/// Digs of the way out at most.
const EXIT_DIGS: u32 = 4;
/// Ticks after a pocket given up before another may begin (the lane-0 bot of race 48219975869
/// began three in one tick and gave each up at once).
pub const HEAL_POCKET_RETRY_TICKS: u64 = 100;

/// The heal pocket's state.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct HealPocket {
    /// When the pocket in hand began; `None` when none is.
    pub begun: Option<u64>,
    /// It is sealed: the meal may go.
    pub sealed: bool,
    /// Its rest is over: the side away from the spawner is being dug open.
    pub opening: bool,
    /// Digs of the way out so far.
    pub exit_digs: u32,
    /// Pockets begun in the run.
    pub count: u32,
    /// No new pocket before this tick.
    pub retry_at: u64,
    /// Number-key swaps of a block into the hand.
    pub swaps: u32,
}

impl HealPocket {
    /// A pocket is up or going up: the defend row's retreat waits.
    pub fn holds(&self) -> bool {
        self.begun.is_some() && !self.opening
    }
}

impl Plan {
    /// The heal pocket from the Nether task, before the armour, the junk drop and the full
    /// pack's wait: the rods held and a spawner on record within `SPAWNER_NEAR`. The judging arm
    /// (race 48228757066) began its pockets at tick 160, after four junk drops of 20 ticks each
    /// at 2.9 to 4.9 health, and five of 8 bots were alight before the third block.
    /// After the leave walk too, while the spawner is that near: lane 0 of race 48235950907 was
    /// out of its pocket at 16.9, found no way past 9 shooters, was down to 4.3 by tick 3,840 with
    /// the endermen leg begun and no second pocket, and burned at 3,960.
    pub(crate) fn heal_pocket_early(&mut self, w: &World, tick: u64) -> Option<Task> {
        if craft::count(w, data::ItemKind::BlazeRod) < self.rods_wanted(w) {
            return None;
        }
        let body = w.body?;
        let sp = world::stage::kind_near(w, data::BlockKind::Spawner, crate::FORTRESS_CHUNKS)
            .first()
            .copied()?;
        let flat = f64::from(sp.0) + 0.5 - body.pos[0];
        let flat_z = f64::from(sp.2) + 0.5 - body.pos[2];
        if self.heal_pocket.begun.is_none() && flat.hypot(flat_z) > SPAWNER_NEAR {
            return None;
        }
        self.heal_pocket_step(w, tick, sp)
    }

    /// The heal pocket's step, from the spawner task with the rods held and the leave walk not
    /// over: `Some` while it is begun, built, rested in or opened; `None` when there is none.
    pub(crate) fn heal_pocket_step(&mut self, w: &World, tick: u64, spawner: Cell) -> Option<Task> {
        self.heal_pocket_with(
            w,
            tick,
            spawner,
            (
                HEAL_POCKET_BELOW,
                HEAL_POCKET_UNTIL,
                HEAL_POCKETS_MAX,
                "rods held",
            ),
        )
    }

    /// The heal pocket in the fight for the rods (config/post.toml `heal_fight`): hurt under
    /// `heal_below` with a shooter in range, the bot walls in where it stands, eats, and comes
    /// out healed to fight on, `heal_pockets` times a run at most, instead of the walk off to
    /// cover among the shooters. `None` with the switch off and when there is no pocket.
    pub(crate) fn heal_pocket_fight(
        &mut self,
        w: &World,
        tick: u64,
        spawner: Cell,
    ) -> Option<Task> {
        let rules = crate::post::PostRules::compiled();
        if !rules.heal_fight {
            return None;
        }
        self.heal_pocket_with(
            w,
            tick,
            spawner,
            (
                f32::from(rules.heal_below),
                f32::from(rules.heal_until),
                rules.heal_pockets,
                "the fight for the rods",
            ),
        )
    }

    fn heal_pocket_with(
        &mut self,
        w: &World,
        tick: u64,
        spawner: Cell,
        (below, until, max, why): (f32, f32, u32, &str),
    ) -> Option<Task> {
        let body = w.body?;
        let health = w.player.health.unwrap_or(20.0);
        let Some(begun) = self.heal_pocket.begun else {
            // Any shooter in range, seeing the body now or not: lane 3 of race 48219975869 was
            // out of the 13 blazes' sight at tick 100, took the leave walk among them and was
            // dead at 220.
            let eyes = cover::shooters(w);
            let seen = cover::seen_body(w, &eyes, body.pos);
            let block = crate::SHELTER_BLOCKS
                .iter()
                .any(|k| craft::count(w, *k) > 0);
            if health > below
                || eyes.is_empty()
                || !block
                || self.heal_pocket.count >= max
                || tick < self.heal_pocket.retry_at
            {
                return None;
            }
            self.heal_pocket = HealPocket {
                begun: Some(tick),
                count: self.heal_pocket.count + 1,
                swaps: self.heal_pocket.swaps,
                ..HealPocket::default()
            };
            self.note(
                tick,
                format!("heal pocket: begun ({} in the run)", self.heal_pocket.count),
                format!(
                    "health {health:.1}, food {:?}; {} shooters in range, seen {seen}; {why}",
                    w.player.food,
                    eyes.len()
                ),
            );
            return Some(Task::Idle);
        };
        let held = tick.saturating_sub(begun);
        if !self.heal_pocket.opening {
            if !self.heal_pocket.sealed {
                if self.block_to_hand(w, tick) {
                    return Some(Task::Idle);
                }
                match self.pocket_step(w, tick) {
                    Pocket::Building => return Some(Task::Idle),
                    Pocket::Closed => {
                        self.heal_pocket.sealed = true;
                        self.note(
                            tick,
                            "heal pocket: sealed".to_owned(),
                            format!(
                                "{} blocks in {held} ticks; health {health:.1}, food {:?}",
                                self.ender.pocket_blocks, w.player.food
                            ),
                        );
                    }
                    Pocket::Cannot(why) => {
                        self.heal_pocket.begun = None;
                        self.heal_pocket.retry_at = tick + HEAL_POCKET_RETRY_TICKS;
                        self.note(
                            tick,
                            "heal pocket: given up".to_owned(),
                            format!("{why}; health {health:.1}; the leave walk"),
                        );
                        return None;
                    }
                }
            }
            if health < until && held < HEAL_POCKET_MAX_TICKS {
                return Some(Task::Idle);
            }
            self.heal_pocket.opening = true;
            self.note(
                tick,
                "heal pocket: rest over".to_owned(),
                format!(
                    "health {health:.1}, food {:?} after {held} ticks; out on the side away \
                     from the spawner at {spawner:?}",
                    w.player.food
                ),
            );
        }
        let feet = path::stand_cell(w, body.pos);
        let side = away_side(feet, spawner);
        let shut: Option<Cell> = [0, 1]
            .into_iter()
            .map(|dy| (feet.0 + side.0, feet.1 + dy, feet.2 + side.1))
            .find(|c| {
                path::classify(w.state_at(world::BlockPos::new(c.0, c.1, c.2)))
                    != path::Class::Clear
            });
        match shut {
            Some(c) if self.heal_pocket.exit_digs < EXIT_DIGS => {
                self.heal_pocket.exit_digs += 1;
                self.note(
                    tick,
                    format!("heal pocket: opened at {c:?}"),
                    format!("dig {} of the way out", self.heal_pocket.exit_digs),
                );
                Some(Task::Dig(crate::dig::Dig::new(w, c, tick)))
            }
            _ => {
                self.heal_pocket.begun = None;
                self.heal_pocket.sealed = false;
                self.heal_pocket.opening = false;
                self.note(
                    tick,
                    "heal pocket: out".to_owned(),
                    format!(
                        "{} digs; health {health:.1}; the leave walk",
                        self.heal_pocket.exit_digs
                    ),
                );
                None
            }
        }
    }
}

impl Plan {
    /// The pocket's block (the first of `SHELTER_BLOCKS` held, as `pocket_step` takes it) in the
    /// main inventory and in no hotbar slot: a number-key swap into the selected hotbar slot, no
    /// cursor. With every main slot full the cursor's swap left the block on the cursor and the
    /// cursor rule dropped it (lane 2 of race 48219975869: its 40 cobblestone, then the bricks and
    /// the netherrack, and "no block held for a pocket" at tick 440). True when a swap was sent.
    fn block_to_hand(&mut self, w: &World, tick: u64) -> bool {
        let Some(kind) = crate::SHELTER_BLOCKS
            .iter()
            .copied()
            .find(|k| craft::count(w, *k) > 0)
        else {
            return false;
        };
        let has = |s: i16| w.inventory.slots.get(&s).is_some_and(|(k, _)| *k == kind);
        if (36i16..=44).any(has)
            || w.click.is_some()
            || w.window.is_some()
            || w.inventory.carried.is_some()
            || !self.acts.is_empty()
        {
            return false;
        }
        let Some(slot) = (9i16..=35).find(|s| has(*s)) else {
            return false;
        };
        self.heal_pocket.swaps += 1;
        self.acts.push(world::Act::Click {
            slot,
            button: i8::try_from(w.held).unwrap_or(0),
            mode: 2,
        });
        self.note(
            tick,
            format!("heal pocket: {kind:?} to the hand by its number key"),
            format!(
                "from slot {slot} to hotbar {}; {} swaps in the run",
                w.held, self.heal_pocket.swaps
            ),
        );
        true
    }
}

/// Whether a running always-row ends because a heal pocket holds: a defend, and only a defend (an
/// escape, a meal and a hunt keep their own rules).
pub fn defend_ends(holds: bool, running: Option<crate::make::Always>) -> bool {
    holds && running == Some(crate::make::Always::Defend)
}

/// The side of the four (a step on the plane) that points most away from `spawner`.
pub fn away_side(feet: Cell, spawner: Cell) -> (i32, i32) {
    let (dx, dz) = (feet.0 - spawner.0, feet.2 - spawner.2);
    if dx.abs() >= dz.abs() {
        (if dx >= 0 { 1 } else { -1 }, 0)
    } else {
        (0, if dz >= 0 { 1 } else { -1 })
    }
}
