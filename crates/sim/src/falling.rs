//! Gravel and sand as the 26.1.2 jar drops them (`FallingBlock`, `FallingBlockEntity`; javap
//! probe 49107127743), for #167: the model dropped a whole column into a freed cell at once,
//! where the game takes a block at a time, 2 ticks after its support goes, as an entity that
//! falls. A bot digging out of a gravel column is buried again by each block in turn (the
//! real rs-l05-b13 dug its head cell four times, 27 ticks apart; the model's bot once).
//!
//! - `FallingBlock.onPlace` and `updateShape` schedule the block's tick `getDelayAfterPlace`
//!   (2) ticks on; `tick`: when the cell under it `isFree` (air, `#fire`, a liquid, or
//!   `canBeReplaced`) and it is at or over the world's floor, `FallingBlockEntity.fall`: the
//!   cell set to its fluid's legacy block (air for gravel) with updates, an entity at the
//!   cell's centre (x + 0.5, y, z + 0.5) with no motion.
//! - `FallingBlockEntity.tick`: `time` + 1, gravity 0.04 (`getDefaultGravity`), the move with
//!   the blocks' collision; on the ground the motion is scaled (0.7, -0.5, 0.7) and the block
//!   is set in the entity's cell when that cell `canBeReplaced`, it `canSurvive` there and the
//!   cell under it is not free; else the entity drops its block as an item. Off the ground, at
//!   `time` over 100 outside the world's height, or over 600, it drops and goes. Last the
//!   motion is scaled by 0.98.
//!
//! Not modelled: the entity's packets (the bot reads no falling block: it sees the cell go to
//! air and the block land), its damage to what it lands on (anvils, dripstone), concrete
//! powder, and the falling blocks other than gravel, sand and red sand.

use std::collections::{BTreeMap, BTreeSet};

use data::BlockKind;
use data::types::Collision;
use protocol::EncodeError;

use crate::{Sim, Wire};

type Pos = (i32, i32, i32);

/// `FallingBlock.getDelayAfterPlace`.
const DELAY_AFTER_PLACE: u64 = 2;
/// `FallingBlockEntity.getDefaultGravity`.
const GRAVITY: f64 = 0.04;
/// `FallingBlockEntity.tick`'s motion scale after each tick.
const DRAG: f64 = 0.98;
/// `FallingBlockEntity.tick`: the vertical motion on landing (bc 271: -0.5).
const LAND_BOUNCE: f64 = -0.5;
/// `FallingBlockEntity.tick`: out of the world's height after 100 ticks, or 600 at all.
const LOST_OUTSIDE: u32 = 100;
const LOST_AFTER: u32 = 600;

/// A block falling as an entity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    /// The cell's centre in x and z; the bottom of the body in y.
    pub pos: [f64; 3],
    pub vy: f64,
    /// The block state it carries.
    pub state: u32,
    /// `time`: ticks since it began to fall.
    pub time: u32,
}

/// The model's scheduled block ticks of falling blocks, and the bodies in the air.
#[derive(Clone, Debug, Default)]
pub struct Falling {
    queue: BTreeMap<(u64, u64), Pos>,
    scheduled: BTreeSet<Pos>,
    next: u64,
    pub bodies: Vec<Body>,
    /// Blocks that began to fall, and that landed as a block.
    pub fell: u64,
    pub landed: u64,
}

/// The blocks that fall (`FallingBlock` subclasses the model plays).
pub(crate) fn falls(kind: Option<BlockKind>) -> bool {
    matches!(
        kind,
        Some(BlockKind::Gravel | BlockKind::Sand | BlockKind::RedSand)
    )
}

impl Sim {
    fn kind_at_pos(&self, (x, y, z): Pos) -> Option<BlockKind> {
        self.state_at(x, y, z).and_then(data::block_of_state)
    }

    /// `FallingBlock.isFree`: air, fire, a liquid, or a block a placement replaces.
    fn free_for_fall(&self, p: Pos) -> bool {
        let Some(state) = self.state_at(p.0, p.1, p.2) else {
            return false;
        };
        let kind = data::block_of_state(state);
        crate::survival::replaceable(kind)
            || matches!(kind, Some(BlockKind::Fire | BlockKind::SoulFire))
            || crate::fluid::fluid_of(state).is_some()
    }

    /// The block at `p` changed (`onPlace`) or a neighbour did (`updateShape`): a falling block
    /// there, or over it, gets its tick 2 ticks on (one tick pending at a time, as
    /// `LevelTicks` keeps it).
    pub(crate) fn schedule_falls(&mut self, p: Pos) {
        for c in [p, (p.0, p.1 + 1, p.2)] {
            if falls(self.kind_at_pos(c)) && self.falling.scheduled.insert(c) {
                let n = self.falling.next;
                self.falling.next += 1;
                self.falling
                    .queue
                    .insert((self.ticks + DELAY_AFTER_PLACE, n), c);
            }
        }
    }

    /// The falling blocks' scheduled ticks due now, in the chunks that tick (as the fluids').
    pub(crate) fn tick_fall_starts(&mut self) -> Result<Vec<Wire>, EncodeError> {
        let mut out = Vec::new();
        let (cx, cz) = crate::column_of(self.pos[0], self.pos[2]);
        let r = self.config.simulation_distance;
        let due: Vec<((u64, u64), Pos)> = self
            .falling
            .queue
            .range(..=(self.ticks, u64::MAX))
            .filter(|(_, p)| ((p.0 >> 4) - cx).abs() <= r && ((p.2 >> 4) - cz).abs() <= r)
            .map(|(k, v)| (*k, *v))
            .collect();
        for (key, p) in due {
            self.falling.queue.remove(&key);
            self.falling.scheduled.remove(&p);
            let Some(state) = self.state_at(p.0, p.1, p.2) else {
                continue;
            };
            if !falls(data::block_of_state(state)) || !self.free_for_fall((p.0, p.1 - 1, p.2)) {
                continue;
            }
            let air = BlockKind::Air.info().map_or(0, |i| i.default_state);
            self.falling.bodies.push(Body {
                pos: [f64::from(p.0) + 0.5, f64::from(p.1), f64::from(p.2) + 0.5],
                vy: 0.0,
                state,
                time: 0,
            });
            self.falling.fell += 1;
            out.extend(self.set_and_update(p, air)?);
        }
        Ok(out)
    }

    /// The top of the collision in the cell under a body's bottom, if it stops the body.
    fn floor_under(&self, cell: Pos) -> Option<f64> {
        let kind = self.kind_at_pos(cell)?;
        let top = match data::generated::shapes::collision(kind) {
            Some(Collision::Full) | None => 1.0,
            Some(Collision::Partial { top }) => top,
            Some(Collision::Empty) => return None,
        };
        Some(f64::from(cell.1) + top)
    }

    /// `FallingBlockEntity.tick` for every body in a ticking chunk.
    pub(crate) fn tick_falling_bodies(&mut self) -> Result<Vec<Wire>, EncodeError> {
        let mut out = Vec::new();
        let bodies = std::mem::take(&mut self.falling.bodies);
        let mut kept = Vec::new();
        for mut b in bodies {
            if !self.ticking(b.pos) {
                kept.push(b);
                continue;
            }
            b.time += 1;
            b.vy -= GRAVITY;
            // The move down with the blocks' collision: the first floor the bottom meets.
            let (x, z) = (b.pos[0].floor() as i32, b.pos[2].floor() as i32);
            let to = b.pos[1] + b.vy;
            let mut on_ground = false;
            if b.vy < 0.0 {
                let mut y = (b.pos[1] - 1e-7).floor() as i32;
                let lowest = to.floor() as i32 - 1;
                while y >= lowest {
                    if let Some(top) = self.floor_under((x, y, z))
                        && top <= b.pos[1] + 1e-7
                        && top >= to
                    {
                        b.pos[1] = top;
                        on_ground = true;
                        break;
                    }
                    y -= 1;
                }
            }
            if !on_ground {
                b.pos[1] = to;
            }
            let cell = (x, b.pos[1].floor() as i32, z);
            if on_ground {
                b.vy *= LAND_BOUNCE;
                let here = self.state_at(cell.0, cell.1, cell.2);
                let replaceable = here.is_some_and(|s| {
                    let k = data::block_of_state(s);
                    crate::survival::replaceable(k) || crate::fluid::fluid_of(s).is_some()
                });
                if replaceable && !self.free_for_fall((cell.0, cell.1 - 1, cell.2)) {
                    self.falling.landed += 1;
                    out.extend(self.set_and_update(cell, b.state)?);
                } else {
                    out.extend(self.drop_fallen(cell, b.state)?);
                }
                continue;
            }
            let min_y = self.world.min_y();
            let outside = cell.1 <= min_y || cell.1 > self.world.max_y();
            if (b.time > LOST_OUTSIDE && outside) || b.time > LOST_AFTER {
                out.extend(self.drop_fallen(cell, b.state)?);
                continue;
            }
            b.vy *= DRAG;
            kept.push(b);
        }
        kept.extend(std::mem::take(&mut self.falling.bodies));
        self.falling.bodies = kept;
        Ok(out)
    }

    /// `spawnAtLocation` of the block's item (`dropItem`, the `ENTITY_DROPS` rule on).
    fn drop_fallen(&mut self, cell: Pos, state: u32) -> Result<Vec<Wire>, EncodeError> {
        let item = data::block_of_state(state)
            .and_then(BlockKind::name)
            .and_then(data::ItemKind::from_name);
        match item {
            Some(item) => self.pop_resource(cell, (item, 1)),
            None => Ok(Vec::new()),
        }
    }
}

impl crate::ModelWorld {
    /// The world's floor: the lowest block y of its columns (`Level.getMinY`).
    pub fn min_y(&self) -> i32 {
        self.columns.values().next().map_or(-64, |c| c.column.min_y)
    }

    /// The world's top block y (`Level.getMaxY`).
    pub fn max_y(&self) -> i32 {
        self.columns.values().next().map_or(319, |c| {
            let n = i32::try_from(c.column.sections.len()).unwrap_or(24);
            c.column.min_y + n * 16 - 1
        })
    }
}
