//! The hold after fire (#168, docs/problems/under-fire.md): a bot that went to cover under fire
//! (`defend::under_fire`) stays where it is, choosing no task, until its health is back to
//! `engage_health`, or no bow shooter has been within `ranged_radius` for `CLEAR_TICKS`, or the
//! hold has lasted `MAX_TICKS`. Race 47649430534 (cold, stone_pickaxe snapshot): the retreat
//! reached cover 21 times in two bots, and each time the next task walked back out into the same
//! skeleton's line; both were shot dead, 16 to 0 health and 6 to 0. The always-rows still run
//! during the hold (a new arrow, a melee foe, a meal to heal).

use world::World;

/// Ticks with no bow shooter near that end the hold: the iron search's own `hold_clear`.
pub const CLEAR_TICKS: u64 = 200;
/// The longest hold: a minute. At food 18 or more the bot heals one point every 80 ticks
/// (vanilla `FoodData`), so a minute heals 15 health, from the danger line to full.
pub const MAX_TICKS: u64 = 1_200;
/// The longest hold with a bow shooter still near (the bot leaves only when none is): five
/// minutes, as long as a cell an arrow landed in is remembered (`shot::SHOT_MEMORY_TICKS`).
pub const NEAR_MAX_TICKS: u64 = 6_000;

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

/// Whether the hold begun at `from` ends now: healed, clear for `CLEAR_TICKS` since
/// `shooter_at`, or `MAX_TICKS` long.
pub fn over(
    w: &World,
    rules: &crate::make::SurvivalRules,
    from: u64,
    shooter_at: u64,
    tick: u64,
) -> Option<Over> {
    if w.player.health.is_some_and(|h| h >= rules.engage_health) {
        return Some(Over::Healed);
    }
    if tick.saturating_sub(shooter_at) >= CLEAR_TICKS {
        return Some(Over::Clear);
    }
    // #168: with a bow shooter near this tick the hold's longest is `NEAR_MAX_TICKS`: probe
    // 48979896526 on the case walked out of a broken line into the same skeleton 1,200 ticks
    // on and died within 40.
    let held = tick.saturating_sub(from);
    if held >= NEAR_MAX_TICKS || (held >= MAX_TICKS && shooter_at != tick) {
        return Some(Over::Long);
    }
    None
}

impl crate::Plan {
    /// Begun with each under-fire defend; noted when it begins.
    pub fn fire_hold_begin(&mut self, tick: u64) {
        if self.fire_hold.is_none() {
            self.fire_holds += 1;
            // #168: a new hold may break the line afresh.
            self.line_blocks = 0;
            self.line_waits = 0;
            self.line_refused_noted = false;
            self.fire_hold_kept = false;
            self.line_closed = false;
            self.line_centring = 0;
            self.line_away = None;
            self.line_away_tries = 0;
            self.line_away_over = false;
            self.line_move = None;
            self.line_exit = None;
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
        // #168: in a closed pocket at or under the danger line with a bow shooter still near,
        // the hold has no longest: the way out is into its arrows.
        let sealed = self.line_closed
            && shooter_at == tick
            && w.player.health.is_some_and(|h| h <= rules.danger_health);
        let ends = match over(w, &rules, from, shooter_at, tick) {
            Some(Over::Long) if sealed => None,
            other => other,
        };
        match ends {
            None => {
                self.fire_hold = Some((from, shooter_at));
                self.fire_held_ticks += 1;
                self.line_close_step(w, &rules, tick);
                if tick.saturating_sub(from) >= MAX_TICKS && !self.fire_hold_kept {
                    self.fire_hold_kept = true;
                    self.note(
                        tick,
                        "fire hold: kept past its longest".to_owned(),
                        format!(
                            "health {:?} and a bow shooter still near: held up to \
                             {NEAR_MAX_TICKS} ticks",
                            w.player.health
                        ),
                    );
                }
                true
            }
            Some(why) => {
                self.fire_hold = None;
                self.line_exit_begin(w, &rules, tick);
                self.line_closed = false;
                self.line_away = None;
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
