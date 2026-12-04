//! gen-g4 (docs/problems/fortress-search.md wall 5): a fortress seen only as a few bricks in
//! rock. The spawner search walks to bricks not yet stood near; once every brick seen has been
//! stood near and no spawner is on record, it explored at random: race 47055356172's two
//! fortress bots paced under the north fortress at y 43 to 45 for 23,000 ticks, beside the
//! bricks they had struck. A fortress is hollow (corridors, rooms, bridge decks) and its pillars
//! run up to it; a brick dug opens what lies behind it to sight. So: the highest brick seen is
//! dug, or tunnelled to, and the next highest after it, up the pillar and into the fortress, at
//! most `BREACHES` times a run. Strict no X-ray: only bricks on record (seen with an open face).

use std::cmp::Reverse;

use world::World;

use crate::path::{self, Cell};
use crate::{Plan, Task};

/// Chunk columns round the feet a breach takes bricks from: the spawner search's
/// (`CORRIDOR_CHUNKS`, 48 blocks; farther is another fortress).
pub const BREACH_CHUNKS: i32 = 3;

/// Breaches begun in a run: a pillar is at most 40 high (the band's top 70 less the lava sea at
/// 31), and each breach opens at least one brick; past this the search explores as before.
pub const BREACHES: u32 = 48;

/// The brick to breach from `bricks` (nearest first, as `world::stage::bricks_near` gives them):
/// the highest, the nearest of those on a tie.
pub fn breach_brick(bricks: &[Cell]) -> Option<Cell> {
    bricks
        .iter()
        .enumerate()
        .max_by_key(|(i, c)| (c.1, Reverse(*i)))
        .map(|(_, c)| *c)
}

impl Plan {
    /// The breach (see the module): `None` when no brick is on record near, the breaches are
    /// spent, or the brick is out of reach and no tunnel goes to it (then it is refused a while).
    pub(crate) fn fortress_breach(&mut self, w: &World, tick: u64) -> Option<Task> {
        if self.travel.breaches >= BREACHES {
            return None;
        }
        let body = w.body?;
        let bricks: Vec<Cell> = world::stage::bricks_near(w, BREACH_CHUNKS)
            .into_iter()
            .filter(|c| !self.refused_now(*c, tick))
            .collect();
        let brick = breach_brick(&bricks)?;
        let eye = [body.pos[0], body.pos[1] + physics::EYE_HEIGHT, body.pos[2]];
        let centre = [
            f64::from(brick.0) + 0.5,
            f64::from(brick.1) + 0.5,
            f64::from(brick.2) + 0.5,
        ];
        let d = (0..3)
            .map(|i| (eye[i] - centre[i]).powi(2))
            .sum::<f64>()
            .sqrt();
        let feet = path::feet_cell(body.pos);
        if d <= crate::walk::REACH {
            self.travel.breaches += 1;
            self.note(
                tick,
                format!("fortress breach: dig the brick at {brick:?}"),
                format!(
                    "no spawner seen, every brick seen stood near; the highest of {} seen near, \
                     feet {feet:?}; breach {} of {BREACHES}",
                    bricks.len(),
                    self.travel.breaches
                ),
            );
            return Some(Task::Dig(crate::dig::Dig::new(w, brick, tick)));
        }
        let why = format!(
            "no spawner seen, every brick seen stood near; the highest of {} seen near",
            bricks.len()
        );
        let task = self.dig_toward(w, brick, true, ("the fortress breach", &why), tick);
        if task.is_none() {
            self.refuse(brick, tick);
            self.note(
                tick,
                format!("fortress breach: no way to the brick at {brick:?}"),
                format!("feet {feet:?}; refused a while"),
            );
        }
        task
    }
}
