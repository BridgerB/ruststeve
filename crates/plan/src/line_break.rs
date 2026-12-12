//! The line broken when cover fails (#168; docs/problems/under-fire.md wall 7).
//!
//! The exact case `cases/168-arrow-skeleton` (rs-l03-b04 of race 48957518927): one skeleton 5.6
//! to 8.8 blocks off, five retreats to cover in 140 ticks, each ended "in cover: none of 1
//! shooters sees the bot" and each followed within 2 to 26 ticks by "under fire: Skeleton sees
//! the bot" and another retreat; 14 health to dead in 200 ticks, no swing. A cover cell is judged
//! from its middle and the shooter walks: the bot chased cover cell to cell in the shooter's
//! sight. A shield raised there held bots in the line longer and lost more (shield wall 5).
//!
//! So when cover has failed once (the hold after a retreat from fire is on, the bot stands
//! idle, and the same shooter has a line to it again within `FAILED_TICKS`), the bot stops
//! walking and breaks the line where it stands: a held block into each cell the shooter's line
//! comes in through (`cover::shelter_block`, the Nether's shelter), one click a look, at most
//! `LINE_MAX` a hold. Behind it the hold goes on as before (a meal, the heal) and ends when no
//! shooter is near; hurt at the danger line with a shooter still near it does not end at its
//! longest (`fire_hold::HURT_MAX_TICKS`). First, though: one bow shooter alone within
//! `CLOSE_RANGE` with health over the danger line is closed on and fought, since a wall only
//! puts its next arrow off.

use data::EntityKind;
use world::World;

use crate::make::SurvivalRules;

/// Ticks after an under-fire defend began within which the same shooter seeing the bot again,
/// in the hold, counts as cover failed: `defend::UNDER_FIRE_TICKS`, the span an arrow keeps the
/// bot under fire.
pub const FAILED_TICKS: u64 = crate::defend::UNDER_FIRE_TICKS;
/// Blocks placed into the line in one hold: a line to the feet and one to the eye from one
/// shooter are two, a support under one a third; twice that for a shooter that walks.
pub const LINE_MAX: u32 = 6;
/// The farthest a lone shooter is closed on when the line cannot be broken: the case's
/// skeleton stood 5.6 to 8.8 off; at 8 the walk in is under two seconds, one arrow.
pub const CLOSE_RANGE: f64 = 8.0;
/// Ticks a hold waits for the feet to land before a block is clicked: a knock is under half
/// a second in the air.
pub const LINE_WAITS: u32 = 10;

/// What the under-fire row does when cover has failed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Broke {
    /// Cover has not failed, or nothing here answers it: the retreat to cover as before.
    No,
    /// The line is being broken: no new defend this tick.
    Wait,
    /// One shooter alone, near, health over the danger line: close on it (id, kind, distance).
    Close((i32, EntityKind, f64)),
}

/// Whether cover has failed: `last` is the shooter and tick of the last under-fire defend, `fire`
/// the shooter that has a line now.
pub fn failed(last: Option<(i32, u64)>, fire: i32, tick: u64) -> bool {
    last.is_some_and(|(foe, at)| foe == fire && tick.saturating_sub(at) <= FAILED_TICKS)
}

/// The eyes of the live bow shooters within `ranged_radius` of the feet.
fn eyes(w: &World, rules: &SurvivalRules) -> Vec<[f64; 3]> {
    let Some(body) = w.body else {
        return Vec::new();
    };
    w.entities
        .values()
        .filter(|e| {
            !e.dead
                && crate::defend::BOW_SHOOTERS.contains(&e.kind)
                && rules.ranged.contains(&e.kind)
                && crate::defend::distance(body.pos, e.pos) <= rules.ranged_radius
        })
        .map(|e| crate::cover::shooter_eye(e.pos))
        .collect()
}

impl crate::Plan {
    /// Called by the under-fire row before it begins another retreat to cover. `idle`: no task
    /// is in hand (the hold after the last retreat).
    pub(crate) fn cover_failed_step(
        &mut self,
        w: &World,
        rules: &SurvivalRules,
        idle: bool,
        tick: u64,
    ) -> Broke {
        let Some(fire) = crate::defend::under_fire(w, rules) else {
            return Broke::No;
        };
        if !idle || self.fire_hold.is_none() || !failed(self.fire_last, fire.0, tick) {
            return Broke::No;
        }
        let Some(body) = w.body else {
            return Broke::No;
        };
        // One shooter alone, near, with health over the danger line: closed on and killed. A
        // wall only puts the arrow off (probe 48979896526 on the case: the line broken at 4
        // health, a hold of 1,200 ticks with nothing to heal with, then the walk out into the
        // same skeleton, dead 1,100 ticks later than without).
        let refused = self
            .close_in_refused
            .iter()
            .any(|(f, until)| *f == fire.0 && tick < *until);
        if !refused
            && eyes(w, rules).len() == 1
            && fire.2 <= CLOSE_RANGE
            && w.player.health.is_some_and(|h| h > rules.danger_health)
        {
            return Broke::Close(fire);
        }
        // In the air (an arrow's knock): the block is clicked from the ground, a tick on.
        if !body.on_ground && self.line_waits < LINE_WAITS {
            self.line_waits += 1;
            self.retry_at = tick + 1;
            return Broke::Wait;
        }
        // A block just placed: its update is a tick or two away; the line is read again then.
        if tick < self.shelter_at {
            self.retry_at = self.shelter_at;
            return Broke::Wait;
        }
        let item = crate::SHELTER_BLOCKS
            .iter()
            .copied()
            .find(|k| crate::craft::count(w, *k) > 0);
        let spot = if body.on_ground && self.line_blocks < LINE_MAX {
            crate::cover::shelter_block(w, &eyes(w, rules), body.pos)
        } else {
            None
        };
        if let (Some(item), Some((cell, click, face))) = (item, spot) {
            // One click a look; a window open or a click not yet answered waits.
            self.retry_at = tick + 1;
            if w.window.is_some() || w.click.is_some() || !self.acts.is_empty() {
                return Broke::Wait;
            }
            match crate::hold::toward(w, item) {
                crate::hold::Hold::Held => {
                    self.shelter_at = tick + crate::SHELTER_EVERY_TICKS;
                    self.line_blocks += 1;
                    self.line_breaks += 1;
                    self.acts.push(world::Act::UseOn {
                        pos: world::BlockPos::new(click.0, click.1, click.2),
                        face,
                    });
                    self.note(
                        tick,
                        format!(
                            "line broken: block {} at {cell:?} against {:?} {}",
                            self.line_blocks, fire.1, fire.0
                        ),
                        format!(
                            "cover failed: seen again {:.1} off within {FAILED_TICKS} ticks of the \
                             last retreat; health {:?}; on {click:?} face {face}; {} in the run",
                            fire.2, w.player.health, self.line_breaks
                        ),
                    );
                    return Broke::Wait;
                }
                crate::hold::Hold::Act(a) => {
                    self.acts.push(a);
                    return Broke::Wait;
                }
                crate::hold::Hold::Wait => return Broke::Wait,
                crate::hold::Hold::Missing => {}
            }
        }
        // No block, no cell to put one in, or the hold's blocks spent: said once a hold, and
        // the retreat to cover as before.
        if !self.line_refused_noted {
            self.line_refused_noted = true;
            let why = if item.is_none() {
                "no block held"
            } else if !body.on_ground {
                "not on the ground"
            } else if self.line_blocks >= LINE_MAX {
                "the hold's blocks are spent"
            } else {
                "no cell on the line can be clicked"
            };
            self.note(
                tick,
                format!("line not broken: {why}"),
                format!(
                    "cover failed against {:?} {} {:.1} off; {} blocks placed this hold; \
                     health {:?}",
                    fire.1, fire.0, fire.2, self.line_blocks, w.player.health
                ),
            );
        }
        Broke::No
    }
}
