//! gen-g4 (docs/problems/fortress-search.md wall 8): under the danger line with nothing to heal
//! with, a rest is the end of the run. `take_cover` hid such a bot for good: from the fortress
//! snapshot of race 46868574843 lane 0 (health 9.76, food 13, no food held) one hit put a bot
//! under 8, and 8 of 14 bots of race 47144129965 then rested 8,360 to 20,500 ticks out of the
//! 24,000, food 12 to 13: a food bar under 18 heals nothing (`FoodData.tick`: natural healing
//! needs 18), so the rest could only end at the cap. The carry-on: when it is quiet (no hostile
//! within `CARRY_CLEAR` for `CARRY_QUIET` ticks, not burning, the portal way's rule) and no
//! spawner is awake within 16, the bot goes on with its task. Never a fight: the defend row
//! still backs away from every hostile under the danger line.

use world::World;

use crate::{Plan, cover, escape};

impl Plan {
    /// Under the danger line, nothing to heal with: `true` when the bot may go on (quiet, not
    /// burning, no spawner awake), noted every 20th time with the count.
    pub(crate) fn unhealed_carry_on(&mut self, w: &World, tick: u64) -> bool {
        let Some(body) = w.body else {
            return false;
        };
        if escape::touching_fire(w, body.pos)
            || !cover::spawners_awake(w, body.pos).is_empty()
            || !self.carry_quiet(w, tick)
        {
            return false;
        }
        self.travel.carry_ons += 1;
        if self.travel.carry_ons % 20 == 1 {
            self.note(
                tick,
                "no rest: on under the danger line".to_owned(),
                format!(
                    "health {:?}, food {:?}, nothing to heal with; no hostile within {} for {} \
                     ticks, no spawner awake; carry-on {}",
                    w.player.health,
                    w.player.food,
                    crate::portal_way::CARRY_CLEAR,
                    crate::portal_way::CARRY_QUIET,
                    self.travel.carry_ons
                ),
            );
        }
        true
    }
}
