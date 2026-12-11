//! Heal first (#173, fx-stall's race 48798871521 lane 3): a bot at or under the danger line with
//! no hostile in view rests until the health is back before it goes on to work. That bot walked
//! to ore, dug and cut stairs for 1,700 ticks at 0.4 to 3.4 health after a creeper blast and was
//! shot dead at 0.38. `take_cover`'s rest is for the Nether and a seen shooter; here nothing is
//! in view, so the bot only waits (the eat row, ahead of this one, feeds the heal).
//!
//! Bounded (a progress invariant): at most `HEAL_FIRST_MAX` ticks a rest, and not again for
//! `HEAL_FIRST_COOL` ticks after one ends spent; none when nothing in the pack or the food bar
//! can heal (`can_heal`): waiting there changes nothing, and that is noted once.

use crate::{Plan, Task, can_heal, defend, eat};
use world::World;

/// Health over the danger line at which the rest ends: a creeper's blast is 14 at worst on the
/// bot, two zombie blows are 4.4; the rest ends with that in hand.
pub const HEAL_FIRST_ABOVE: f32 = 4.0;
/// The most ticks one rest lasts: regeneration is a point in 80 ticks at food 18 or over, so
/// from 2 to 12 health is 800; the cap gives it room (a progress invariant).
pub const HEAL_FIRST_MAX: u64 = 1800;
/// Ticks after a spent rest before another may begin.
pub const HEAL_FIRST_COOL: u64 = 3000;
/// A hostile within this many blocks puts the rest off (the defend rows own it).
pub const HEAL_FIRST_CLEAR: f64 = 24.0;

fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt()
}

impl Plan {
    /// The rest: `Some(Task::Idle)` while it holds, `None` when the bot goes on.
    pub fn heal_first(&mut self, w: &World, tick: u64) -> Option<Task> {
        let rules = self.table.as_ref().map(|t| t.survival.clone())?;
        let body = w.body?;
        let health = w.player.health?;
        if let Some(since) = self.heal_first_since {
            if health > rules.danger_health + HEAL_FIRST_ABOVE {
                self.heal_first_since = None;
                self.note(
                    tick,
                    "heal first: healed, on with the work".to_owned(),
                    format!(
                        "health {health:.1} after {} ticks",
                        tick.saturating_sub(since)
                    ),
                );
                return None;
            }
            if tick.saturating_sub(since) > HEAL_FIRST_MAX {
                self.heal_first_since = None;
                self.heal_first_cool = tick + HEAL_FIRST_COOL;
                self.note(
                    tick,
                    "heal first: spent, on with the work".to_owned(),
                    format!("health {health:.1} after {HEAL_FIRST_MAX} ticks"),
                );
                return None;
            }
        }
        if health > rules.danger_health && self.heal_first_since.is_none() {
            return None;
        }
        let hostile_near = w.entities.values().any(|e| {
            !e.dead && defend::hostile(e.kind) && distance(e.pos, body.pos) <= HEAL_FIRST_CLEAR
        });
        if hostile_near || tick < self.heal_first_cool || w.window.is_some() {
            self.heal_first_since = None;
            return None;
        }
        let food_held = eat::best_food(w, &rules).is_some();
        if !can_heal(w.player.food, food_held) {
            if tick >= self.heal_first_noted_at {
                self.heal_first_noted_at = tick + crate::FAILURE_MEMORY_TICKS;
                self.note(
                    tick,
                    "heal first: nothing to heal with, on".to_owned(),
                    format!(
                        "health {health:.1} at or under {}, food {:?} under {} and no safe food held",
                        rules.danger_health,
                        w.player.food,
                        eat::HEALS_FROM
                    ),
                );
            }
            self.heal_first_since = None;
            return None;
        }
        if self.heal_first_since.is_none() {
            self.heal_first_since = Some(tick);
            self.heal_firsts += 1;
            self.note(
                tick,
                "heal first: resting until the health is back".to_owned(),
                format!(
                    "health {health:.1} at or under {}, no hostile within {HEAL_FIRST_CLEAR}, \
                     food {:?}; until over {} or {HEAL_FIRST_MAX} ticks; {} in the run",
                    rules.danger_health,
                    w.player.food,
                    rules.danger_health + HEAL_FIRST_ABOVE,
                    self.heal_firsts
                ),
            );
        }
        self.retry_at = tick + crate::RETRY_TICKS;
        Some(Task::Idle)
    }
}
