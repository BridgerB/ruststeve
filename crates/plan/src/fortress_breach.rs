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

/// Breaches begun from about one place (`STUCK_NEAR`) with no brick dug before the brick's area
/// is refused (wall 21). Twice `STUCK_LEGS`: a climb getting somewhere takes the feet past
/// `STUCK_NEAR` or digs a brick (which ends the run) well before; rs-l01-b07 began 229 from one
/// place. A guess, judged by the pair, not measured.
pub const BREACH_STALLS: u32 = 8;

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
            self.travel.breach_stuck.walked();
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
        // Wall 20: off rock (a causeway over the lava sea) with the breach brick over the head,
        // the pillar is climbed from inside it.
        if brick.1 > feet.1 + 1
            && !crate::walk::rock_to_tunnel(w, feet)
            && let Some(t) = self.breach_face(w, &bricks, tick)
        {
            return Some(t);
        }
        // Wall 21: breaches begun with the feet staying near where the run of them began and no
        // brick dug. Two bricks side by side at the top took turns as the nearest highest, so
        // `dig_toward`'s stall count (one target) began again at each, and race 47668462141
        // rs-l01-b07 cut "stairs up toward the fortress breach" 229 times at (211, 60, -45) and
        // (211, 60, -46) from one cell, 30,000 ticks. The area round the brick is refused.
        self.travel.breach_stuck.failed(body.pos);
        if self.travel.breach_stuck.legs > BREACH_STALLS {
            let legs = self.travel.breach_stuck.legs;
            let for_good = self.stalled_area(brick, tick);
            self.travel.breach_stuck.walked();
            self.note(
                tick,
                format!("fortress breach: stalled at the brick at {brick:?}, its area refused"),
                format!(
                    "{legs} breaches begun with the feet within {} of {feet:?} and no brick dug; \
                     for good: {for_good}",
                    crate::explore_stuck::STUCK_NEAR
                ),
            );
            return None;
        }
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

    /// Wall 20 (typecraft race 47368447219: eight bots on their own causeway at y 34, three
    /// blocks short of a fortress's brick foundation that stands in the lava sea up to its deck
    /// at y 61; stairs are never laid out over the sea and no tunnel crosses it, so every breach
    /// was refused for 36,000 ticks). A player bridges to the foundation's face and cuts stairs up
    /// inside it. A brick on record level with the feet beside them: stairs up into it (each stair
    /// stands on the brick under it). Otherwise the far walk, bridging, to the open cell before the
    /// nearest brick on record at about the feet's height.
    pub fn breach_face(&mut self, w: &World, bricks: &[Cell], tick: u64) -> Option<Task> {
        let feet = path::feet_cell(w.body?.pos);
        let on_record = |c: Cell| bricks.contains(&c);
        // One climb from a cell a while: a climb that cut no stair leaves the feet where they were
        // (race 47392304499 b05 began 11 from (-269, 38, 167) in 300 ticks).
        if self.travel.face_climbs < BREACHES
            && !self.refused_now(feet, tick)
            && let Some(dir) = FACINGS
                .into_iter()
                .find(|(dx, dz)| on_record((feet.0 + dx, feet.1, feet.2 + dz)))
        {
            self.refuse(feet, tick);
            self.travel.face_climbs += 1;
            self.note(
                tick,
                format!("fortress breach: stairs up into the pillar from {feet:?}"),
                format!(
                    "a brick level with the feet toward {dir:?}, the fortress over the head; climb {}",
                    self.travel.face_climbs
                ),
            );
            return Some(Task::Stairs(Box::new(crate::stairs::Stairs::up(dir, tick))));
        }
        let stands = face_stands(w, bricks, feet)
            .into_iter()
            .filter(|s| !self.refused_now(*s, tick))
            .take(if self.travel.face_walks < FACE_WALKS {
                FACE_TRIES
            } else {
                0
            })
            .collect::<Vec<_>>();
        for s in stands {
            let mut walk = crate::walk::Walk::far_to(s, path::Goal::Block { pos: s }, tick);
            if walk.route_now(w, tick) && walk.route == Some(path::Status::Found) {
                self.travel.face_walks += 1;
                self.note(
                    tick,
                    format!("fortress breach: bridge to the pillar's face at {s:?}"),
                    format!(
                        "{} to bridge, feet {feet:?}; walk {}",
                        walk.bridges_ahead(),
                        self.travel.face_walks
                    ),
                );
                return Some(Task::Explore(walk));
            }
            self.refuse(s, tick);
        }
        None
    }
}

/// The four headings, in the order tried.
const FACINGS: [(i32, i32); 4] = [(0, 1), (1, 0), (0, -1), (-1, 0)];

/// Face walks begun in a run.
const FACE_WALKS: u32 = 16;

/// Stands tried for a face walk a choice.
const FACE_TRIES: usize = 4;

/// The open cells before a brick face (`bricks` nearest first): a brick on record level with the
/// feet, the cell beside it and the one over that open. A stand there has the brick level with
/// its feet, the first stair's floor, and the bridge to it runs on at the feet's height (race
/// 47381924405: stands a block lower were routed 93 to 149 cells round and never reached).
pub fn face_stands(w: &World, bricks: &[Cell], feet: Cell) -> Vec<Cell> {
    let open = |c: Cell| {
        matches!(
            w.block_at(world::BlockPos::new(c.0, c.1, c.2)),
            Some(data::BlockKind::Air | data::BlockKind::CaveAir)
        )
    };
    bricks
        .iter()
        .filter(|b| b.1 == feet.1)
        .flat_map(|b| {
            FACINGS
                .into_iter()
                .map(move |(dx, dz)| (b.0 - dx, b.1, b.2 - dz))
        })
        .filter(|s| open(*s) && open((s.0, s.1 + 1, s.2)))
        .collect()
}
