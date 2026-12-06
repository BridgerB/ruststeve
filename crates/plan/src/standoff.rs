//! #178 (docs/problems/creeper-standoff.md): a never-fought foe (a creeper) held after a
//! standoff. The defend's retreat ends when for `standoff_ticks` neither the bot gains on the foe
//! nor the foe closes (`defend::Defend::standoff_ends`); the planner then does not flee that foe
//! while it stays past its distance then, less `retreat_stall_gain`, and past `standoff_min` (a
//! creeper's blast reach). Closing past that line breaks the hold at once, noted and counted: the
//! retreat is the answer again. Race 47626280828 rs-l06-b09 stood 6,700 ticks in a dead end
//! "retreating" from an idle creeper 8 to 10 off, until it came round and blew.

use world::World;

use crate::make::SurvivalRules;

impl crate::Plan {
    /// The ids held this tick. Holds past their clock or whose foe is gone are dropped; a foe
    /// inside its line breaks its hold (noted, counted, dropped).
    pub fn standoff_held(&mut self, w: &World, rules: &SurvivalRules, tick: u64) -> Vec<i32> {
        let Some(feet) = w.body.map(|b| b.pos) else {
            return Vec::new();
        };
        let mut held = Vec::new();
        let mut broken = Vec::new();
        self.standoff_holds.retain(|&(id, until, left)| {
            if tick >= until {
                return false;
            }
            let Some(e) = w.entities.get(&id).filter(|e| !e.dead) else {
                return false;
            };
            let d = (0..3)
                .map(|i| (feet[i] - e.pos[i]).powi(2))
                .sum::<f64>()
                .sqrt();
            let line = (left - rules.retreat_stall_gain).max(rules.standoff_min);
            if d >= line {
                held.push(id);
                true
            } else {
                broken.push((id, e.kind, d, line));
                false
            }
        });
        for (id, kind, d, line) in broken {
            self.standoff_breaks += 1;
            self.note(
                tick,
                format!("standoff hold broken: {kind:?} {id} at {d:.1}"),
                format!(
                    "inside its line {line:.1}: fled from again; {} breaks of {} holds in the run",
                    self.standoff_breaks, self.standoffs
                ),
            );
        }
        held
    }
}
