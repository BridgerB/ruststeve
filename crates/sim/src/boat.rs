//! Boats in the model (issue 73): summoned, boarded, moved by their rider, left, broken. From the
//! 26.1.2 jar (probes 46961730374 and 46977428739, config/boat.toml):
//!
//! - boarding: `AbstractBoat.interact`, unless sneaking; the rider is put on the seat by a
//!   teleport, then `set_passengers` (`ServerPlayer.startRiding`);
//! - a rider's `move_vehicle` is judged as `handleMoveVehicle` judges it: too quick, or off by
//!   more than the bound into something it was not in, and the boat is put back;
//! - a sneaking rider leaves on its next tick (`Player.rideTick`), to the box's top on the boat
//!   (`Entity.getDismountLocationForPassenger`) or the block beside it (`AbstractBoat`'s);
//! - a blow adds ten times its damage, which falls 1 a tick; over 40 it breaks into its item.
//!
//! Not modelled: the push of flowing water, two riders, a boat under water ejecting its rider.

use physics::boat::{self, Boat, Keys};
use protocol::{S2c, State};

use crate::{EncodeError, Sim, Wire, wire};
use data::{EntityKind, ItemKind};

/// The eye's reach to a boat's box on an interact or a blow: 3.0 and the server's 1.0 more
/// (`MELEE_REACH`'s, `Player.canInteractWithEntity`).
const REACH: f64 = crate::life::MELEE_REACH;

/// Server ticks between the syncs of a boat nobody rides (`EntityType.clientTrackingRange` and
/// its update interval, 3).
const SYNC_EVERY: u64 = 3;

/// A boat in the model.
#[derive(Clone, Debug)]
pub struct ModelBoat {
    pub kind: EntityKind,
    pub boat: Boat,
    /// `VehicleEntity`'s damage.
    pub damage: f64,
    /// The bot rides it.
    pub ridden: bool,
    /// Last told place, and the place at the tick's start (`vehicleFirstGood`).
    told: [f64; 3],
    first_good: [f64; 3],
}

impl Sim {
    /// Put a boat down, at rest.
    pub fn summon_boat(&mut self, kind: EntityKind, pos: [f64; 3], yaw: f32) -> i32 {
        let id = self.survival.next_id();
        self.boats.insert(
            id,
            ModelBoat {
                kind,
                boat: Boat::at(pos, yaw),
                damage: 0.0,
                ridden: false,
                told: pos,
                first_good: pos,
            },
        );
        id
    }

    pub(crate) fn boats_added(&mut self) -> Result<Vec<Wire>, EncodeError> {
        let mut out = Vec::new();
        for (id, b) in &self.boats {
            let mut uuid = [0u8; 16];
            uuid[12..].copy_from_slice(&id.to_be_bytes());
            uuid[0] = 0xb0;
            let [x, y, z] = b.boat.pos;
            out.push(wire(
                State::Play,
                &S2c::AddEntity {
                    id: *id,
                    uuid,
                    kind: b.kind.id(),
                    x,
                    y,
                    z,
                    velocity: [0.0; 3],
                },
            )?);
        }
        Ok(out)
    }

    /// The boat the bot rides.
    pub fn ridden(&self) -> Option<i32> {
        self.boats.iter().find(|(_, b)| b.ridden).map(|(id, _)| *id)
    }

    fn rider_seat(b: &Boat) -> [f64; 3] {
        [b.pos[0], b.pos[1] + boat::HEIGHT / 3.0 - 0.6, b.pos[2]]
    }

    fn near(&self, b: &Boat) -> bool {
        let eye = [self.pos[0], self.pos[1] + physics::EYE_HEIGHT, self.pos[2]];
        let h = boat::hull(b.pos);
        let axis = |i: usize| (h[i] - eye[i]).max(0.0).max(eye[i] - h[i + 3]);
        (0..3).map(|i| axis(i).powi(2)).sum::<f64>() <= REACH * REACH
    }

    /// A right-click on a boat: the bot boards it.
    pub(crate) fn on_interact(
        &mut self,
        entity: i32,
        sneak: bool,
    ) -> Option<Result<Vec<Wire>, EncodeError>> {
        let b = self.boats.get(&entity)?.clone();
        if !self.near(&b.boat) {
            self.violations
                .push(format!("interact {entity} out of reach"));
            return Some(Ok(Vec::new()));
        }
        if sneak || b.ridden || self.ridden().is_some() {
            return Some(Ok(Vec::new()));
        }
        if let Some(b) = self.boats.get_mut(&entity) {
            b.ridden = true;
            b.told = b.boat.pos;
            b.first_good = b.boat.pos;
        }
        Some(self.board(entity, &b.boat))
    }

    fn board(&mut self, entity: i32, b: &Boat) -> Result<Vec<Wire>, EncodeError> {
        Ok(vec![
            self.teleport(Self::rider_seat(b))?,
            wire(
                State::Play,
                &S2c::SetPassengers {
                    vehicle: entity,
                    passengers: vec![crate::PLAYER_ID],
                },
            )?,
        ])
    }

    /// `handleMoveVehicle`: the rider's report of the boat's pose.
    pub(crate) fn on_move_vehicle(
        &mut self,
        to: [f64; 3],
        yaw: f32,
        on_ground: bool,
    ) -> Result<Vec<Wire>, EncodeError> {
        if self.teleport_pending.is_some() {
            return Ok(Vec::new());
        }
        let Some(id) = self.ridden() else {
            return Ok(Vec::new());
        };
        if !to.iter().all(|v| v.is_finite()) {
            return self.kick("invalid move vehicle packet received");
        }
        let Some(b) = self.boats.get(&id).cloned() else {
            return Ok(Vec::new());
        };
        let sq = |a: [f64; 3], b: [f64; 3]| (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>();
        let speed_sq = b.boat.vel.iter().map(|v| v * v).sum::<f64>();
        let from = b.boat.pos;
        if sq(to, b.first_good) - speed_sq > boat::TOO_QUICK_SQ {
            self.violations
                .push(format!("boat moved too quickly to {to:?}"));
            return self.put_back(&b.boat);
        }
        let solid = |x, y, z| self.solid(x, y, z);
        let moved = self.slide_hull(&b.boat, to);
        let mut err = [to[0] - moved[0], to[1] - moved[1], to[2] - moved[2]];
        if err[1] > -crate::Y_SLACK && err[1] < crate::Y_SLACK {
            err[1] = 0.0;
        }
        let wrongly = err.iter().map(|e| e * e).sum::<f64>() > boat::WRONGLY_SQ;
        if (wrongly && boat::fits(&solid, from)) || self.hull_colliding_new(from, to) {
            self.violations
                .push(format!("boat moved wrongly to {to:?}"));
            return self.put_back(&b.boat);
        }
        if let Some(m) = self.boats.get_mut(&id) {
            m.boat.pos = to;
            m.boat.yaw = yaw;
            m.boat.on_ground = on_ground;
            self.pos = Self::rider_seat(&m.boat);
        }
        self.chunks_around()
    }

    fn slide_hull(&self, b: &Boat, to: [f64; 3]) -> [f64; 3] {
        let solid = |x, y, z| self.solid(x, y, z);
        let vel = [to[0] - b.pos[0], to[1] - b.pos[1], to[2] - b.pos[2]];
        boat::slid(&solid, b.pos, vel)
    }

    fn hull_colliding_new(&self, from: [f64; 3], to: [f64; 3]) -> bool {
        let deflate = |b: physics::Aabb| {
            let d = crate::DEFLATE;
            [b[0] + d, b[1] + d, b[2] + d, b[3] - d, b[4] - d, b[5] - d]
        };
        let (new_box, old_box) = (deflate(boat::hull(to)), deflate(boat::hull(from)));
        self.collisions(new_box)
            .iter()
            .any(|c| !(0..3).all(|axis| physics::overlaps(&old_box, c, axis)))
    }

    fn put_back(&mut self, b: &Boat) -> Result<Vec<Wire>, EncodeError> {
        self.corrections += 1;
        let [x, y, z] = b.pos;
        Ok(vec![wire(
            State::Play,
            &S2c::MoveVehicle {
                x,
                y,
                z,
                yaw: b.yaw,
                pitch: 0.0,
            },
        )?])
    }

    /// A blow on a boat; `None` for another entity.
    pub(crate) fn on_attack_boat(&mut self, entity: i32) -> Option<Result<Vec<Wire>, EncodeError>> {
        let b = self.boats.get(&entity)?.clone();
        if !self.near(&b.boat) {
            self.violations
                .push(format!("attack {entity} out of reach"));
            return Some(Ok(Vec::new()));
        }
        let blow = f64::from(self.swing_damage());
        self.survival.life.attack_ticker = 0;
        let damage = b.damage + blow * boat::DAMAGE_SCALE;
        if damage <= boat::BREAK_OVER {
            if let Some(b) = self.boats.get_mut(&entity) {
                b.damage = damage;
            }
            return Some(Ok(Vec::new()));
        }
        Some(self.break_boat(entity, &b))
    }

    fn break_boat(&mut self, entity: i32, b: &ModelBoat) -> Result<Vec<Wire>, EncodeError> {
        self.boats.remove(&entity);
        let mut out = Vec::new();
        if b.ridden {
            out.extend(self.unseat(&b.boat)?);
        }
        out.push(wire(
            State::Play,
            &S2c::RemoveEntities { ids: vec![entity] },
        )?);
        if let Some(item) = b.kind.name().and_then(ItemKind::from_name) {
            out.extend(self.spawn_item((item, 1), b.boat.pos, [0.0; 3], 10)?);
        }
        Ok(out)
    }

    /// `getDismountLocationForPassenger`: beside the hull where the player can stand, else on it.
    fn unseat(&mut self, b: &Boat) -> Result<Vec<Wire>, EncodeError> {
        let top = b.pos[1] + boat::HEIGHT;
        let spot = self.beside(b, top).unwrap_or([b.pos[0], top, b.pos[2]]);
        Ok(vec![self.teleport(spot)?])
    }

    /// `getCollisionHorizontalEscapeVector` from the rider's yaw, for the widths of a boat and a
    /// player: the point beside the hull's side it faces, the block at the box's top, the floor
    /// of that cell or the one below when dry and free.
    fn beside(&self, b: &Boat, top: f64) -> Option<[f64; 3]> {
        let yaw = f64::from(self.look.0).to_radians();
        let reach = (boat::WIDTH * std::f64::consts::SQRT_2 + 0.6 + 1.0e-5) / 2.0;
        let (sx, sz) = (-yaw.sin(), yaw.cos());
        let longest = sx.abs().max(sz.abs());
        let x = b.pos[0] + sx * reach / longest;
        let z = b.pos[2] + sz * reach / longest;
        let (cx, cy, cz) = (x.floor() as i32, top.floor() as i32, z.floor() as i32);
        if self.is_water(cx, cy - 1, cz) {
            return None;
        }
        [cy, cy - 1].into_iter().find_map(|y| {
            let floor = self.solid(cx, y - 1, cz).map(|t| f64::from(y - 1) + t);
            let at = floor?;
            (at <= f64::from(y) && at > f64::from(y) - 1.0)
                .then_some([x, at, z])
                .filter(|p| self.collisions(physics::aabb(*p)).is_empty())
        })
    }

    /// The fluid at a block, as the boat's motion reads it.
    fn fluid(&self, x: i32, y: i32, z: i32) -> Option<physics::Fluid> {
        let f = crate::fluid::fluid_of(self.state_at(x, y, z)?)?;
        let level = u8::try_from(f.level()).unwrap_or(0);
        let kind = match f.kind {
            crate::fluid::Kind::Water => physics::FluidKind::Water,
            crate::fluid::Kind::Lava => physics::FluidKind::Lava,
        };
        Some(physics::Fluid { kind, level })
    }

    fn is_water(&self, x: i32, y: i32, z: i32) -> bool {
        self.fluid(x, y, z)
            .is_some_and(|f| f.kind == physics::FluidKind::Water)
    }

    /// Every boat's tick: the damage's decay, an unridden hull afloat, a sneaking rider off it.
    pub(crate) fn tick_boats(&mut self) -> Result<Vec<Wire>, EncodeError> {
        let mut out = Vec::new();
        let ids: Vec<i32> = self.boats.keys().copied().collect();
        for id in ids {
            let Some(mut b) = self.boats.get(&id).cloned() else {
                continue;
            };
            b.damage = (b.damage - 1.0).max(0.0);
            b.first_good = b.boat.pos;
            if b.ridden {
                if self.survival.life.sneaking {
                    b.ridden = false;
                    self.survival.life.sneaking = false;
                    out.push(wire(
                        State::Play,
                        &S2c::SetPassengers {
                            vehicle: id,
                            passengers: Vec::new(),
                        },
                    )?);
                    self.boats.insert(id, b.clone());
                    out.extend(self.unseat(&b.boat)?);
                    continue;
                }
            } else {
                let solid = |x, y, z| self.solid(x, y, z);
                let fluid = |x, y, z| self.fluid(x, y, z);
                let friction = |x, y, z| self.friction(x, y, z);
                b.boat = boat::tick(&solid, &fluid, &friction, &b.boat, Keys::default());
                if self.ticks.is_multiple_of(SYNC_EVERY) && b.boat.pos != b.told {
                    b.told = b.boat.pos;
                    let [x, y, z] = b.boat.pos;
                    out.push(wire(State::Play, &S2c::EntityPositionSync { id, x, y, z })?);
                }
            }
            self.boats.insert(id, b);
        }
        Ok(out)
    }

    /// The friction under a hull; `None` for a lily pad.
    fn friction(&self, x: i32, y: i32, z: i32) -> Option<f32> {
        let block = self.state_at(x, y, z).and_then(data::block_of_state);
        match block {
            Some(data::BlockKind::LilyPad) => None,
            Some(b) => Some(data::generated::movement::movement(b).friction),
            None => Some(data::types::Movement::DEFAULT.friction),
        }
    }
}
