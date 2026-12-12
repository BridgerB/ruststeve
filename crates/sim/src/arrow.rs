//! Arrows (issue 76, the bow against mobs; brain/ruststeve/design/end-bow.md): a bow drawn and
//! let go, the arrow's flight, and what it hits, as the 26.1.2 jar has them (the constants
//! `plan::bow` reads from the same classes; issue 20's probe 46039452326).
//!
//! - `BowItem.use` starts the draw with an arrow in the inventory; `releaseUsing` (the use key
//!   let go, `player_action` 5) gives a power `(f² + 2f) / 3` for `f = ticks / 20`, capped at
//!   1, nothing under 0.1, and shoots at power × 3.0 along the look the server holds
//!   (`shootFromRotation`), from the eye less 0.1 (`AbstractArrow(type, owner, ...)`). One
//!   arrow is taken (survival).
//! - Each tick (`AbstractArrow.tick`) the segment from its position along its velocity is
//!   checked: a block that collides stops it (stuck, here gone), else the first mob whose box,
//!   grown by `clamp((age - 2) / 20, 0, 0.3)` (`ProjectileUtil.computeMargin`), the segment
//!   meets is hit. Then it moves, its velocity times 0.99, and 0.05 off its y.
//! - A hit (`onHitEntity`) deals `ceil(|velocity| × 2.0)` (base damage 2.0) as `arrow`, caused
//!   by the shooter, cut by the mob's natural armour (`natural_armor`, through
//!   `CombatRules.getDamageAfterAbsorb`): a damage event and the mob's health. Not modelled:
//!   the spread (the server's `triangle(0, 0.0172275)` an axis), the full-draw crit's random
//!   extra (`nextInt(d / 2 + 2)`, server RNG: so the model's arrows a kill are an upper bound,
//!   never evidence), armour a mob spawned wearing, knockback,
//!   an enderman's dodge (it is never a target here), the stuck arrow's pickup. An end crystal
//!   hit goes as a struck one does (`Sim::crystal_blown`).
//!
//! The walker (a parity row's `walk`): a placed mob moved a fixed step every tick for its
//! ticks, as the real side's command block teleports it, then still; the client is told every
//! `update_interval` ticks while it moved (`ServerEntity.sendChanges`), by a sync where the
//! server sends a relative move (the model encodes none; the bot's world takes both as a
//! position sample).

use data::{EntityKind, ItemKind};
use protocol::metadata::MetaValue;
use protocol::{EncodeError, S2c, State};

use crate::{PLAYER_ID, Sim, Wire, wire};

/// The arrow's speed at full power (`BowItem.releaseUsing`: power × 3.0).
pub const SPEED: f64 = 3.0;
/// Its velocity is times this each tick in air (`AbstractArrow.INERTIA`).
pub const DRAG: f64 = 0.99;
/// Taken off its y velocity each tick (`AbstractArrow.getDefaultGravity`).
pub const GRAVITY: f64 = 0.05;
/// It starts this far under the eye.
pub const START_DROP: f64 = 0.1;
/// Ticks of draw for full power (`BowItem.getPowerForTime`).
pub const FULL_DRAW: f64 = 20.0;
/// No arrow under this power (`BowItem.releaseUsing`).
pub const MIN_POWER: f64 = 0.1;
/// The arrow's base damage (`AbstractArrow.baseDamage`).
pub const BASE_DAMAGE: f64 = 2.0;
/// The box margin's cap (`ProjectileUtil.computeMargin`).
pub const MARGIN: f64 = 0.3;
/// Samples along a tick's segment for a block in the way.
const STEP: f64 = 0.1;
/// An arrow is followed at most this many ticks (a shot of 64 takes about 30).
const LIFE: u32 = 200;
/// An end crystal's box (`EntityType.END_CRYSTAL`: 2 by 2).
const CRYSTAL_HALF: f64 = 1.0;
const CRYSTAL_HEIGHT: f64 = 2.0;

/// An arrow in flight.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arrow {
    pub id: i32,
    pub pos: [f64; 3],
    pub vel: [f64; 3],
    pub age: u32,
    /// `AbstractArrow.baseDamage`: a hit deals `ceil(|velocity| × base)`.
    pub base: f64,
}

/// A walker's step a tick for `lap` ticks from `home`, then still.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Walk {
    pub step: [f64; 3],
    pub home: [f64; 3],
    pub lap: u64,
    /// Ticks walked in this lap.
    pub walked: u64,
    /// Where the client was last told it is.
    pub told: [f64; 3],
}

/// The bow's power after `ticks` of draw (`BowItem.getPowerForTime`).
pub fn power(ticks: u64) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    let f = ticks as f64 / FULL_DRAW;
    ((f * f + 2.0 * f) / 3.0).min(1.0)
}

/// The unit vector along a Notchian yaw and pitch (`Projectile.shootFromRotation`).
fn direction(yaw: f32, pitch: f32) -> [f64; 3] {
    let (y, p) = (f64::from(yaw).to_radians(), f64::from(pitch).to_radians());
    [-y.sin() * p.cos(), -p.sin(), y.cos() * p.cos()]
}

/// Where along `a` to `b` (0 to 1) it first meets the box `lo`..`hi`, if it does.
fn segment_box(a: [f64; 3], b: [f64; 3], lo: [f64; 3], hi: [f64; 3]) -> Option<f64> {
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    for i in 0..3 {
        let d = b[i] - a[i];
        if d.abs() < 1e-12 {
            if a[i] < lo[i] || a[i] > hi[i] {
                return None;
            }
            continue;
        }
        let (mut u, mut w) = ((lo[i] - a[i]) / d, (hi[i] - a[i]) / d);
        if u > w {
            std::mem::swap(&mut u, &mut w);
        }
        t0 = t0.max(u);
        t1 = t1.min(w);
        if t0 > t1 {
            return None;
        }
    }
    Some(t0)
}

/// A kind's natural armour, the `ARMOR` attribute its `DefaultAttributes` supplier gives
/// (javap of the 26.1.2 jar, 2026-11-28): `Zombie.createAttributes` adds 2.0, and zombie,
/// husk, zombie villager, drowned and zombified piglin are built on it; skeleton, stray,
/// wither skeleton (`AbstractSkeleton`), bogged, blaze and ghast add none, so keep
/// `LivingEntity`'s 0. Toughness is 0 for all of them. Not in the generated mob table.
fn natural_armor(kind: EntityKind) -> f32 {
    if matches!(
        kind,
        EntityKind::Zombie
            | EntityKind::Husk
            | EntityKind::ZombieVillager
            | EntityKind::Drowned
            | EntityKind::ZombifiedPiglin
    ) {
        2.0
    } else {
        0.0
    }
}

/// An arrow's hit at `speed` on `kind`: `ceil(speed × 2)`, and that after the kind's armour.
/// The first is what the invulnerability window compares (`LivingEntity.hurtServer` holds the
/// amount before armour as `lastHurt`), the second what comes off the health.
fn arrow_damage(speed: f64, kind: EntityKind) -> (f32, f32) {
    #[allow(clippy::cast_possible_truncation)]
    let raw = (speed * BASE_DAMAGE).ceil() as f32;
    (raw, crate::life::after_armor(raw, natural_armor(kind)))
}

/// A kind's box, half width and height (the generated table; the crystal's own).
fn body(kind: EntityKind) -> Option<(f64, f64)> {
    if kind == EntityKind::EndCrystal {
        return Some((CRYSTAL_HALF, CRYSTAL_HEIGHT));
    }
    data::generated::mobs::mob(kind).map(|m| (m.width / 2.0, m.height))
}

fn margin(age: u32) -> f64 {
    ((f64::from(age) - 2.0) / 20.0).clamp(0.0, MARGIN)
}

impl Sim {
    /// `BowItem.use`: a bow held and an arrow anywhere starts the draw. `true` when it did.
    pub(crate) fn use_bow(&mut self) -> bool {
        let bow = self
            .survival
            .held_stack()
            .is_some_and(|(k, _)| k == ItemKind::Bow);
        if !bow || self.arrow_slot().is_none() {
            return false;
        }
        self.survival.life.drawing_since = Some(self.ticks);
        true
    }

    fn arrow_slot(&self) -> Option<usize> {
        (0..self.survival.slots.len()).find(|&s| {
            self.survival
                .slots
                .get(s)
                .copied()
                .flatten()
                .is_some_and(|(k, _)| k == ItemKind::Arrow)
        })
    }

    /// `BowItem.releaseUsing`: the draw let go; an arrow loosed along the look the server holds
    /// if the draw gave power enough.
    pub(crate) fn release_bow(&mut self) -> Result<Vec<Wire>, EncodeError> {
        let Some(since) = self.survival.life.drawing_since.take() else {
            return Ok(Vec::new());
        };
        let p = power(self.ticks.saturating_sub(since));
        let Some(slot) = self.arrow_slot() else {
            return Ok(Vec::new());
        };
        if p < MIN_POWER {
            return Ok(Vec::new());
        }
        if let Some(s) = self.survival.slots.get_mut(slot) {
            *s = s.and_then(|(k, n)| (n > 1).then_some((k, n - 1)));
        }
        let d = direction(self.look.0, self.look.1);
        let pos = [
            self.pos[0],
            self.pos[1] + physics::EYE_HEIGHT - START_DROP,
            self.pos[2],
        ];
        let vel = d.map(|v| v * p * SPEED);
        let id = self.survival.next_id();
        self.survival.life.arrows.push(Arrow {
            id,
            pos,
            vel,
            age: 0,
            base: BASE_DAMAGE,
        });
        self.survival.life.arrows_shot += 1;
        let mut uuid = [0u8; 16];
        uuid[12..].copy_from_slice(&id.to_be_bytes());
        uuid[0] = 0xa7;
        Ok(vec![wire(
            State::Play,
            &S2c::AddEntity {
                id,
                uuid,
                kind: EntityKind::Arrow.id(),
                x: pos[0],
                y: pos[1],
                z: pos[2],
                velocity: vel,
            },
        )?])
    }

    /// Every arrow a tick: blocks, then mobs along its segment, then its move.
    pub(crate) fn tick_arrows(&mut self) -> Result<Vec<Wire>, EncodeError> {
        let mut out = Vec::new();
        let arrows = std::mem::take(&mut self.survival.life.arrows);
        let mut kept = Vec::new();
        for mut a in arrows {
            let b = [
                a.pos[0] + a.vel[0],
                a.pos[1] + a.vel[1],
                a.pos[2] + a.vel[2],
            ];
            let stop = self.arrow_block(a.pos, b);
            let end = stop.unwrap_or(1.0);
            if let Some(target) = self.arrow_target(a.pos, b, a.age, end) {
                out.extend(self.arrow_hit(a, target)?);
                out.push(wire(State::Play, &S2c::RemoveEntities { ids: vec![a.id] })?);
                continue;
            }
            if stop.is_some() || a.age >= LIFE {
                out.push(wire(State::Play, &S2c::RemoveEntities { ids: vec![a.id] })?);
                continue;
            }
            a.pos = b;
            a.vel = [a.vel[0] * DRAG, a.vel[1] * DRAG - GRAVITY, a.vel[2] * DRAG];
            a.age += 1;
            kept.push(a);
        }
        self.survival.life.arrows = kept;
        Ok(out)
    }

    /// Where along `a` to `b` the first cell that collides is, sampled every `STEP`. A partial
    /// block stops the arrow under its top only, as `Sim::sight` reads one: a skeleton's
    /// arrows, loosed 0.1 under its eye and climbing, flew over the pointed dripstone tip
    /// beside it in the recording and all ended in it here (#168, rs-l06-b11).
    fn arrow_block(&self, a: [f64; 3], b: [f64; 3]) -> Option<f64> {
        let len = (0..3).map(|i| (b[i] - a[i]).powi(2)).sum::<f64>().sqrt();
        let samples = (len / STEP).ceil().max(1.0);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let n = samples as u32;
        (0..=n).map(|s| f64::from(s) / samples).find(|t| {
            let q = [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t);
            #[allow(clippy::cast_possible_truncation)]
            let c = q.map(|v| v.floor() as i32);
            self.line_meets(c, q, a, b)
        })
    }

    /// The first live mob (no enderman) the segment meets before `end`, by its grown box.
    fn arrow_target(&self, a: [f64; 3], b: [f64; 3], age: u32, end: f64) -> Option<i32> {
        let m = margin(age);
        self.survival
            .life
            .mobs
            .iter()
            .filter(|(_, mob)| mob.dead_at.is_none() && mob.kind != EntityKind::Enderman)
            .filter_map(|(id, mob)| {
                let (half, height) = body(mob.kind)?;
                let (h, p) = (half + m, mob.pos);
                let lo = [p[0] - h, p[1] - m, p[2] - h];
                let hi = [p[0] + h, p[1] + height + m, p[2] + h];
                segment_box(a, b, lo, hi)
                    .filter(|t| *t <= end)
                    .map(|t| (t, *id))
            })
            .min_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)))
            .map(|(_, id)| id)
    }

    /// `AbstractArrow.onHitEntity`: `ceil(|v| × 2)` as `arrow`, the shooter its cause, less
    /// the mob's armour.
    fn arrow_hit(&mut self, a: Arrow, target: i32) -> Result<Vec<Wire>, EncodeError> {
        let Some(kind) = self.survival.life.mobs.get(&target).map(|m| m.kind) else {
            return Ok(Vec::new());
        };
        if kind == EntityKind::EndCrystal {
            return self.crystal_blown(target);
        }
        let speed = (0..3).map(|i| a.vel[i].powi(2)).sum::<f64>().sqrt();
        let (damage, dealt) = arrow_damage(speed, kind);
        let ticks = self.ticks;
        let life = &mut self.survival.life;
        let Some(m) = life.mobs.get_mut(&target) else {
            return Ok(Vec::new());
        };
        if m.invulnerable > crate::life::INVULNERABLE_HALF && damage <= m.last_hurt {
            return Ok(Vec::new());
        }
        m.invulnerable = crate::life::INVULNERABLE_TICKS;
        m.last_hurt = damage;
        m.health = (m.health - dealt).max(0.0);
        let health = m.health;
        life.arrow_hits += 1;
        let source_type = data::generated::registries::DAMAGE_TYPE
            .iter()
            .position(|n| *n == "arrow")
            .and_then(|i| i32::try_from(i).ok())
            .unwrap_or(-1);
        let mut out = vec![
            wire(
                State::Play,
                &S2c::DamageEvent {
                    entity_id: target,
                    source_type,
                    cause: Some(PLAYER_ID),
                    direct: Some(a.id),
                },
            )?,
            wire(
                State::Play,
                &S2c::SetEntityData {
                    id: target,
                    entries: vec![(9, MetaValue::Float(health))],
                },
            )?,
        ];
        if health <= 0.0 {
            m.dead_at = Some(ticks);
            out.push(wire(
                State::Play,
                &S2c::EntityEvent {
                    id: target,
                    status: 3,
                },
            )?);
        }
        Ok(out)
    }

    /// Make a placed mob a walker: `step` a tick for `lap` ticks, then still.
    pub fn walk(&mut self, id: i32, step: [f64; 3], lap: u64) {
        if let Some(m) = self.survival.life.mobs.get_mut(&id) {
            m.walk = Some(Walk {
                step,
                home: m.pos,
                lap: lap.max(1),
                walked: 0,
                told: m.pos,
            });
        }
    }

    /// The walkers a tick: a step, told every `update_interval` ticks.
    pub(crate) fn tick_walkers(&mut self) -> Result<Vec<Wire>, EncodeError> {
        let mut out = Vec::new();
        let every = |k: EntityKind| {
            data::generated::mobs::mob(k).map_or(3, |m| u64::from(m.update_interval.max(1)))
        };
        let tick = self.ticks;
        for (id, m) in &mut self.survival.life.mobs {
            let Some(mut w) = m.walk else {
                continue;
            };
            if m.dead_at.is_some() {
                continue;
            }
            if w.walked < w.lap {
                m.pos = [0, 1, 2].map(|i| m.pos[i] + w.step[i]);
                w.walked += 1;
            }
            // Told on the kind's cadence while it has moved since (none for a still one). The
            // real server sends a relative move; the model's protocol encodes no moves, so a sync
            // with the same position, which the bot's world takes as the same sample.
            if tick.is_multiple_of(every(m.kind)) && m.pos != w.told {
                w.told = m.pos;
                out.push(wire(
                    State::Play,
                    &S2c::EntityPositionSync {
                        id: *id,
                        x: m.pos[0],
                        y: m.pos[1],
                        z: m.pos[2],
                    },
                )?);
            }
            m.walk = Some(w);
        }
        Ok(out)
    }
}

/// `Skeleton.performRangedAttack` shoots at 1.6 (`AbstractSkeleton`: `getArrowVelocity` 1.6).
const MOB_ARROW_SPEED: f64 = 1.6;
/// The races' difficulty id (`Difficulty`: peaceful 0, easy 1, normal 2, hard 3;
/// config/race.toml runs normal).
const DIFFICULTY_ID: f64 = 2.0;
/// Its inaccuracy (`AbstractSkeleton.performRangedAttack`, 26.1.2 jar, bytecode 115 to 139:
/// `14 - getDifficulty().getId() * 4`): 6 on normal.
const MOB_INACCURACY: f64 = 14.0 - DIFFICULTY_ID * 4.0;
/// `Projectile.getMovementToShoot`: each axis of the unit aim gets
/// `random.triangle(0, 0.0172275 × inaccuracy)`.
const SHOOT_SPREAD: f64 = 0.0172275;
/// A mob's arrow (`ProjectileUtil.getMobArrow` calls `AbstractArrow.setBaseDamageFromMob(power)`,
/// bytecode 0 to 33): base damage `power × 2 + random.triangle(difficulty id × 0.11, 0.57425)`,
/// with the bow's power 1 at the goal's 20 ticks of draw (`RangedBowAttackGoal`:
/// `BowItem.getPowerForTime(ticksUsingItem)`).
const MOB_BASE_SPREAD: f64 = 0.57425;
const MOB_BASE_STEP: f64 = 0.11;
/// `RangedBowAttackGoal`: attack radius 15 (`attackRadiusSqr` 225), the draw it holds before a
/// shot (20 ticks of use) and the gap to the next draw (`attackIntervalMin` 40 off hard).
const MOB_RANGE: f64 = 15.0;
const MOB_DRAW: u64 = 20;
const MOB_INTERVAL: i32 = 40;
/// Ticks out of sight after which the goal lets a draw go and starts none (`seeTime` under
/// -60, bytecode 413-429 and 503-509); the sim also takes it as the target forgotten.
const MOB_UNSEEN: i32 = -60;

/// A skeleton's `RangedBowAttackGoal` fields (26.1.2 jar, `tick` bytecode 46-100 and 398-529):
/// `attackTime` counts down every tick the bow is not in use, in sight or out of it, and a
/// draw starts when it is at or under 0; `seeTime` counts ticks in sight up and out of sight
/// down, from 0 at each change; a draw held 20 ticks is loosed on a tick with sight, and sets
/// `attackTime` to the interval. A break in sight neither ends a draw nor shortens the wait.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BowGoal {
    pub attack_time: i32,
    pub see_time: i32,
    pub drawing_since: Option<u64>,
}
/// A skeleton's eye over its feet (1.99 high, eye 1.74), and the player's body third the arrow
/// is aimed at (`getY(0.3333)`).
const SKELETON_EYE: f64 = 1.74;
const AIM_AT: f64 = 0.3333;
/// The player's box grows by the arrow's margin (`ProjectileUtil`, as the fireball's).
const HIT_MARGIN: f64 = 0.3;
/// The most mob arrows whose end a run keeps (`Life::mob_arrow_ends`).
const ARROW_ENDS: usize = 24;

impl Sim {
    /// The skeletons' tick (`RangedBowAttackGoal.tick`), for a case's replay (`mobs_shoot`):
    /// one that has seen the player within 15 draws 20 ticks, looses an arrow on a tick with
    /// sight, and waits 40 before drawing again, whatever its sight does meanwhile (`BowGoal`).
    /// The goal runs from the first tick with sight (the target taken) until the mob is dead,
    /// out of range or 60 ticks without sight. Mobs stand where the recording's track puts
    /// them; no strafing.
    pub(crate) fn tick_skeletons(&mut self) -> Result<Vec<Wire>, EncodeError> {
        let mut out = Vec::new();
        if !self.survival.life.mobs_shoot {
            return Ok(out);
        }
        let ids: Vec<i32> = self.survival.life.mobs.keys().copied().collect();
        for id in ids {
            let Some(m) = self.survival.life.mobs.get(&id).copied() else {
                continue;
            };
            if !matches!(m.kind, EntityKind::Skeleton | EntityKind::Stray) {
                continue;
            }
            let eye = [m.pos[0], m.pos[1] + SKELETON_EYE, m.pos[2]];
            let head = [self.pos[0], self.pos[1] + physics::EYE_HEIGHT, self.pos[2]];
            let d2: f64 = (0..3).map(|i| (head[i] - eye[i]).powi(2)).sum();
            let live = m.dead_at.is_none() && self.health > 0.0 && self.ticking(m.pos);
            if !(live && d2 <= MOB_RANGE * MOB_RANGE) {
                self.survival.life.skeleton_bow.remove(&id);
                continue;
            }
            let sees = self.sight(eye, head);
            let mut goal = match self.survival.life.skeleton_bow.get(&id) {
                Some(g) => *g,
                None if sees => BowGoal {
                    attack_time: -1,
                    see_time: 0,
                    drawing_since: None,
                },
                None => continue,
            };
            if sees != (goal.see_time > 0) {
                goal.see_time = 0;
            }
            goal.see_time += if sees { 1 } else { -1 };
            if goal.see_time < MOB_UNSEEN {
                self.survival.life.skeleton_bow.remove(&id);
                continue;
            }
            let mut looses = false;
            match goal.drawing_since {
                Some(since) => {
                    if sees && self.ticks >= since + MOB_DRAW {
                        goal.drawing_since = None;
                        goal.attack_time = MOB_INTERVAL;
                        looses = true;
                    }
                }
                None => {
                    goal.attack_time -= 1;
                    if goal.attack_time <= 0 {
                        goal.drawing_since = Some(self.ticks);
                    }
                }
            }
            self.survival.life.skeleton_bow.insert(id, goal);
            if !looses {
                continue;
            }
            let from = [eye[0], eye[1] - START_DROP, eye[2]];
            let (dx, dz) = (self.pos[0] - from[0], self.pos[2] - from[2]);
            let dy = self.pos[1] + 1.8 * AIM_AT - from[1] + dx.hypot(dz) * 0.2;
            let len = (dx * dx + dy * dy + dz * dz).sqrt().max(1e-9);
            // `RandomSource.triangle(mode, deviation)`: mode + deviation × (a - b).
            let base = BASE_DAMAGE
                + DIFFICULTY_ID * MOB_BASE_STEP
                + MOB_BASE_SPREAD * (self.survival.next_double() - self.survival.next_double());
            let mut gauss = || {
                SHOOT_SPREAD
                    * MOB_INACCURACY
                    * (self.survival.next_double() - self.survival.next_double())
            };
            let vel = [
                (dx / len + gauss()) * MOB_ARROW_SPEED,
                (dy / len + gauss()) * MOB_ARROW_SPEED,
                (dz / len + gauss()) * MOB_ARROW_SPEED,
            ];
            let aid = self.survival.next_id();
            self.survival.life.mob_arrows.push(Arrow {
                id: aid,
                pos: from,
                vel,
                age: 0,
                base,
            });
            self.survival.life.mob_arrows_shot += 1;
            self.survival.life.mob_arrow_from.insert(aid, id);
            let mut uuid = [0u8; 16];
            uuid[12..].copy_from_slice(&aid.to_be_bytes());
            uuid[0] = 0xa8;
            out.push(wire(
                State::Play,
                &S2c::AddEntity {
                    id: aid,
                    uuid,
                    kind: EntityKind::Arrow.id(),
                    x: from[0],
                    y: from[1],
                    z: from[2],
                    velocity: vel,
                },
            )?);
        }
        Ok(out)
    }

    /// For a case's ledger: each live skeleton within `MOB_RANGE` + 1 of the player's eye, with
    /// the gates `tick_skeletons` puts on its shot (ticking, range, sight, and the first cell
    /// that ends the sight line), and the arrows the mobs have shot so far. A case whose bot was
    /// shot in the recording and is not in the sim reads its cause here.
    pub fn shooters_report(&self) -> Vec<String> {
        let head = [self.pos[0], self.pos[1] + physics::EYE_HEIGHT, self.pos[2]];
        let mut out = Vec::new();
        for (id, m) in &self.survival.life.mobs {
            if !matches!(m.kind, EntityKind::Skeleton | EntityKind::Stray) || m.dead_at.is_some() {
                continue;
            }
            let eye = [m.pos[0], m.pos[1] + SKELETON_EYE, m.pos[2]];
            let d = (0..3)
                .map(|i| (head[i] - eye[i]).powi(2))
                .sum::<f64>()
                .sqrt();
            if d > MOB_RANGE + 1.0 {
                continue;
            }
            // The cell that ends the line, with its block state.
            let stop = self
                .sight_stop(eye, head)
                .map(|c| (c, self.state_at(c.0, c.1, c.2)));
            out.push(format!(
                "skeleton {id} at ({:.1}, {:.1}, {:.1}), {d:.1} from the eye ({:.1}, {:.1}, {:.1}): ticking {}, sight {}, line ends at {stop:?}; {} mob arrows shot in the run, {} landed",
                m.pos[0],
                m.pos[1],
                m.pos[2],
                head[0],
                head[1],
                head[2],
                self.ticking(m.pos),
                self.sight(eye, head),
                self.survival.life.mob_arrows_shot,
                self.survival.life.mob_arrows_landed,
            ));
        }
        out
    }

    /// The mobs' arrows in flight: a block ends one, the player's box takes `ceil(|v| × 2)` as
    /// `arrow` (`AbstractArrow.onHitEntity`, less armour; a raised shield stops it).
    pub(crate) fn tick_mob_arrows(&mut self) -> Result<Vec<Wire>, EncodeError> {
        let mut out = Vec::new();
        let arrows = std::mem::take(&mut self.survival.life.mob_arrows);
        let mut kept = Vec::new();
        for mut a in arrows {
            let b = [
                a.pos[0] + a.vel[0],
                a.pos[1] + a.vel[1],
                a.pos[2] + a.vel[2],
            ];
            let stop = self.arrow_block(a.pos, b);
            let end = stop.unwrap_or(1.0);
            let body = physics::aabb(self.pos);
            let lo = [0, 1, 2].map(|i| body[i] - HIT_MARGIN);
            let hi = [0, 1, 2].map(|i| body[i + 3] + HIT_MARGIN);
            let hit = self.health > 0.0 && segment_box(a.pos, b, lo, hi).is_some_and(|t| t <= end);
            let mut how = "flew out its life";
            if hit {
                let speed = (0..3).map(|i| a.vel[i].powi(2)).sum::<f64>().sqrt();
                #[allow(clippy::cast_possible_truncation)]
                let damage = (speed * a.base).ceil() as f32;
                how = "met the player's box and took no health";
                if let Some(slot) = self.shield_stops(a.pos) {
                    how = "stopped by the shield";
                    out.extend(self.shield_takes(slot, damage)?);
                } else {
                    // The shooter is the damage's cause, as the server sends it.
                    self.survival.life.blow_cause =
                        self.survival.life.mob_arrow_from.get(&a.id).copied();
                    let landed = self.hit_from(damage, "arrow", "death.attack.arrow", a.pos)?;
                    self.survival.life.blow_cause = None;
                    if !landed.is_empty() {
                        how = "landed";
                        self.survival.life.mob_arrows_landed += 1;
                    }
                    out.extend(landed);
                }
            }
            if hit || stop.is_some() || a.age >= LIFE {
                // Where it ended, for a case's ledger (`Life::mob_arrow_ends`).
                if self.survival.life.mob_arrow_ends.len() < ARROW_ENDS {
                    let at = [0, 1, 2].map(|i| a.pos[i] + (b[i] - a.pos[i]) * end);
                    #[allow(clippy::cast_possible_truncation)]
                    let c = at.map(|v| v.floor() as i32);
                    let what = if !hit && stop.is_some() {
                        format!(
                            "ended in the block at ({}, {}, {}), state {:?}",
                            c[0],
                            c[1],
                            c[2],
                            self.state_at(c[0], c[1], c[2])
                        )
                    } else {
                        how.to_owned()
                    };
                    self.survival.life.mob_arrow_ends.push(format!(
                        "arrow {} of mob {:?} at age {} {what}, at ({:.2}, {:.2}, {:.2}); the player's feet ({:.2}, {:.2}, {:.2})",
                        a.id,
                        self.survival.life.mob_arrow_from.get(&a.id),
                        a.age,
                        at[0],
                        at[1],
                        at[2],
                        self.pos[0],
                        self.pos[1],
                        self.pos[2]
                    ));
                }
                self.survival.life.mob_arrow_from.remove(&a.id);
                out.push(wire(State::Play, &S2c::RemoveEntities { ids: vec![a.id] })?);
                continue;
            }
            a.pos = b;
            a.vel = [a.vel[0] * DRAG, a.vel[1] * DRAG - GRAVITY, a.vel[2] * DRAG];
            a.age += 1;
            out.push(wire(
                State::Play,
                &S2c::EntityPositionSync {
                    id: a.id,
                    x: a.pos[0],
                    y: a.pos[1],
                    z: a.pos[2],
                },
            )?);
            kept.push(a);
        }
        self.survival.life.mob_arrows = kept;
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_power_at_20_ticks() {
        assert!((power(20) - 1.0).abs() < 1e-12);
        assert!((power(40) - 1.0).abs() < 1e-12);
        assert!(power(1) < MIN_POWER);
        assert!((power(10) - 1.25 / 3.0).abs() < 1e-12);
    }

    /// The real husk's hits were 9.84 and 7.872 (crits of 10 and 8 at armour 2, × 0.984);
    /// the model's full-speed arrow, no crit, is 6 × 0.984.
    #[test]
    fn armour_cuts_an_arrow_on_a_husk() {
        let (raw, dealt) = arrow_damage(SPEED, EntityKind::Husk);
        assert!((raw - 6.0).abs() < 1e-6);
        assert!((dealt - 5.904).abs() < 1e-5, "{dealt}");
        assert!((crate::life::after_armor(10.0, 2.0) - 9.84).abs() < 1e-5);
        assert!((crate::life::after_armor(8.0, 2.0) - 7.872).abs() < 1e-5);
        let (_, skeleton) = arrow_damage(SPEED, EntityKind::Skeleton);
        assert!((skeleton - 6.0).abs() < 1e-6);
    }

    #[test]
    fn the_margin_grows_with_age() {
        assert!(margin(2).abs() < 1e-12);
        assert!((margin(12) - 0.3).abs() < 1e-12);
    }
}
