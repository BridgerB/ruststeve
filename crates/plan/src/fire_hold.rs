//! The hold after fire (#168, docs/problems/under-fire.md): a bot that went to cover under fire
//! (`defend::under_fire`) stays where it is, choosing no task, until its health is back to
//! `engage_health`, or no bow shooter has been within `ranged_radius` for `CLEAR_TICKS`, or the
//! hold has lasted `MAX_TICKS`. Race 47649430534 (cold, stone_pickaxe snapshot): the retreat
//! reached cover 21 times in two bots, and each time the next task walked back out into the same
//! skeleton's line; both were shot dead, 16 to 0 health and 6 to 0. The always-rows still run
//! during the hold (a new arrow, a melee foe, a meal to heal).
//!
//! Healed ends the hold only on a tick with no bow shooter near. Race 47722087854 (wide, on
//! 5e97f667, after the hold merged): 168 of 179 holds ended "healed", 100 of them within 20 ticks
//! (an under-fire defend begun at or near full health is healed at once), and the next task walked
//! back into the same skeleton's line: rs-l03-b00 went to cover and back to its ore 9 times under
//! one skeleton, rs-l04-b03 55 times, and both were shot dead. Health says nothing about the line;
//! a shooter still in range does.

use world::World;

/// Ticks with no bow shooter near that end the hold: the iron search's own `hold_clear`.
pub const CLEAR_TICKS: u64 = 200;
/// The longest hold: a minute. At food 18 or more the bot heals one point every 80 ticks
/// (vanilla `FoodData`), so a minute heals 15 health, from the danger line to full.
pub const MAX_TICKS: u64 = 1_200;

/// Under-fire defends in one hold before the line is sealed instead: the first goes to cover;
/// under fire again there, the shooter has a line into the cover.
pub const SEAL_AFTER: u32 = 2;
/// Seal blocks in one hold at most: a line comes in through one cell, a body has two aims, and a
/// shooter that walks round opens a few more (`take_cover`'s own cap is for a whole Nether rest).
pub const SEAL_MAX: u32 = 6;

/// Why a hold ends, or `None` while it holds. A closed set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Over {
    Healed,
    Clear,
    Long,
}

impl Over {
    pub fn name(self) -> &'static str {
        match self {
            Over::Healed => "healed",
            Over::Clear => "no shooter near",
            Over::Long => "held its longest",
        }
    }
}

/// Whether a live bow shooter (`defend::BOW_SHOOTERS`, a `ranged` kind) is within
/// `ranged_radius` of the feet.
fn shooter_near(w: &World, rules: &crate::make::SurvivalRules) -> bool {
    let Some(body) = w.body else {
        return false;
    };
    w.entities.values().any(|e| {
        !e.dead
            && crate::defend::BOW_SHOOTERS.contains(&e.kind)
            && rules.ranged.contains(&e.kind)
            && (0..3)
                .map(|i| (e.pos[i] - body.pos[i]).powi(2))
                .sum::<f64>()
                .sqrt()
                <= rules.ranged_radius
    })
}

/// Health back to `engage_health`.
fn healed(w: &World, rules: &crate::make::SurvivalRules) -> bool {
    w.player.health.is_some_and(|h| h >= rules.engage_health)
}

/// Whether the hold begun at `from` ends now: healed with no shooter near this tick (`shooter_at`
/// before `tick`), clear for `CLEAR_TICKS` since `shooter_at`, or `MAX_TICKS` long.
pub fn over(
    w: &World,
    rules: &crate::make::SurvivalRules,
    from: u64,
    shooter_at: u64,
    tick: u64,
) -> Option<Over> {
    if healed(w, rules) && shooter_at < tick {
        return Some(Over::Healed);
    }
    if tick.saturating_sub(shooter_at) >= CLEAR_TICKS {
        return Some(Over::Clear);
    }
    if tick.saturating_sub(from) >= MAX_TICKS {
        return Some(Over::Long);
    }
    None
}

impl crate::Plan {
    /// Begun with each under-fire defend; noted when it begins.
    pub fn fire_hold_begin(&mut self, tick: u64) {
        if self.fire_hold.is_none() {
            self.fire_holds += 1;
            self.fire_hold_kept = false;
            self.fire_hold_defends = 0;
            self.fire_seals = 0;
            self.note(
                tick,
                "fire hold: begun".to_owned(),
                format!(
                    "under fire: no task until healed, no shooter near for {CLEAR_TICKS} ticks, \
                     or {MAX_TICKS} ticks; {} in the run",
                    self.fire_holds
                ),
            );
        }
        self.fire_hold = Some((tick, tick));
        self.fire_hold_defends += 1;
    }

    /// Under fire again in a hold that has already gone to cover (`SEAL_AFTER` under-fire
    /// defends): a held block into the cell the shooter's line comes in through
    /// (`cover::shelter_block`, as `take_cover` does in the Nether), not another retreat.
    /// Race 47767104105 rs-l01-b00: each cover cell reached was seen again once the skeleton,
    /// 4 to 5 below, walked; five cells in 400 ticks and an arrow or two at each, to death. A
    /// cell is cover only from where the shooter stands; a block in the line holds wherever it
    /// walks to on that side. `None` when not due, nothing to place, no cell to place it in, or
    /// `SEAL_MAX` placed this hold: the retreat goes on as before.
    pub fn fire_seal(&mut self, w: &World, tick: u64) -> Option<crate::Task> {
        if self.fire_hold.is_none()
            || self.fire_hold_defends < SEAL_AFTER
            || self.fire_seals >= SEAL_MAX
        {
            return None;
        }
        let body = w.body?;
        if !body.on_ground || crate::escape::touching_fire(w, body.pos) {
            return None;
        }
        // A block just placed: its update is a tick or two away; the line is read again then.
        if tick < self.shelter_at {
            return Some(crate::Task::Idle);
        }
        let item = crate::SHELTER_BLOCKS
            .iter()
            .copied()
            .find(|k| crate::craft::count(w, *k) > 0)?;
        let eyes = crate::cover::shooters(w);
        let (cell, click, face) = crate::cover::shelter_block(w, &eyes, body.pos)?;
        if w.window.is_some() || w.click.is_some() || !self.acts.is_empty() {
            return Some(crate::Task::Idle);
        }
        match crate::hold::toward(w, item) {
            crate::hold::Hold::Held => {
                self.shelter_at = tick + crate::SHELTER_EVERY_TICKS;
                self.fire_seals += 1;
                self.acts.push(world::Act::UseOn {
                    pos: world::BlockPos::new(click.0, click.1, click.2),
                    face,
                });
                self.note(
                    tick,
                    format!("fire seal {} at {cell:?}", self.fire_seals),
                    format!(
                        "under fire again in a hold ({} under-fire defends); health {:?}; a block \
                         into the line, on {click:?} face {face}",
                        self.fire_hold_defends, w.player.health
                    ),
                );
                Some(crate::Task::Idle)
            }
            crate::hold::Hold::Act(a) => {
                self.acts.push(a);
                Some(crate::Task::Idle)
            }
            crate::hold::Hold::Wait => Some(crate::Task::Idle),
            crate::hold::Hold::Missing => None,
        }
    }

    /// While a hold runs and no task is in hand: `true` to choose nothing this tick. Its end
    /// is noted with why and how long.
    pub fn fire_hold_step(&mut self, w: &World, tick: u64) -> bool {
        let Some((from, mut shooter_at)) = self.fire_hold else {
            return false;
        };
        let Some(rules) = self.table.as_ref().map(|t| t.survival.clone()) else {
            self.fire_hold = None;
            return false;
        };
        if shooter_near(w, &rules) {
            shooter_at = tick;
        }
        match over(w, &rules, from, shooter_at, tick) {
            None => {
                if !self.fire_hold_kept && healed(w, &rules) {
                    self.fire_hold_kept = true;
                    self.note(
                        tick,
                        "fire hold: healed, kept (a shooter near)".to_owned(),
                        format!(
                            "health {:?}, a bow shooter within {} of the feet; held until none \
                             for {CLEAR_TICKS} ticks or {MAX_TICKS} in all",
                            w.player.health, rules.ranged_radius
                        ),
                    );
                }
                self.fire_hold = Some((from, shooter_at));
                self.fire_held_ticks += 1;
                true
            }
            Some(why) => {
                self.fire_hold = None;
                self.note(
                    tick,
                    format!("fire hold: over, {}", why.name()),
                    format!(
                        "after {} ticks, health {:?}",
                        tick.saturating_sub(from),
                        w.player.health
                    ),
                );
                false
            }
        }
    }
}
