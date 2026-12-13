//! A bed used (issue 79's parity rows, docs/problems/beds.md), as the 26.1.2 jar takes it
//! (javap probes 46831610902 and 46832213548, brain/ruststeve/design/beds.md):
//! `BedBlock.useWithoutItem` turns a use on the foot to the head, then
//! `ServerPlayer.startSleepInBed` in order: the reach, the cells over the bed, the respawn point
//! set (`block.minecraft.set_spawn`, before the time and monster checks), the dark, a monster
//! in the box round the head. A refusal is an overlay with its translate key; a sleep is the
//! pose and the sleeping pos in the player's entity data, the bed occupied, and the sleep count
//! on the action bar. While asleep the server keeps the player at the bed
//! (`handleMovePlayer`: a move more than a block from it is sent back). The sleep counter, the
//! night's skip, the wake and the stand-up (#176; javap probes 49080446082, 49081135575): see
//! `Sim::tick_sleep`.
//! Overworld only (the Nether's and the End's bed explodes: not modelled).

use data::BlockKind;
use protocol::metadata::MetaValue;
use protocol::{EncodeError, S2c, State};

use crate::survival::{property, with_property};
use crate::{PLAYER_ID, Sim, Wire, wire};

/// `ServerPlayer.isReachableBedBlock`: within 3 on x and z and 2 on y of the bottom centre of
/// the head or the foot (config/bed.toml `reach_xz`, `reach_y`).
const REACH_XZ: f64 = 3.0;
const REACH_Y: f64 = 2.0;
/// `startSleepInBed`'s monster box round the head's bottom centre (config/bed.toml
/// `monster_reach_xz`, `monster_reach_y`).
const MONSTER_XZ: f64 = 8.0;
const MONSTER_Y: f64 = 5.0;
/// The overworld's bed rule, "when_dark" in clear weather (config/bed.toml `sleep_from`,
/// `sleep_until`: the timeline's `sky_light_level` track).
const DARK_FROM: i64 = 12_523;
const DARK_UNTIL: i64 = 23_477;
/// A day's ticks (timeline day.json's period).
const DAY: i64 = 24_000;
/// `Pose.SLEEPING`'s ordinal, the pose's entity data index and the sleeping pos's
/// (`Entity.DATA_POSE` 6, `LivingEntity.SLEEPING_POS_ID` 14).
const POSE_SLEEPING: i32 = 2;
const POSE_INDEX: u8 = 6;
const SLEEPING_POS_INDEX: u8 = 14;
/// `LivingEntity.setPosToBed`: the sleeper at the head's middle, the bed's height (9/16) plus
/// `0.125` over its floor.
const BED_TOP: f64 = 0.6875;

/// `Player.isSleepingLongEnough`: the sleep counter at 100 (`Player.tick` bc 51-73 counts it
/// up a tick asleep and caps it there; config/bed.toml `deep_sleep_ticks`).
const DEEP_SLEEP: i32 = 100;
/// `ClientboundAnimatePacket`'s wake-up action (`ServerPlayer.stopSleepInBed` bc 15-24).
const WAKE_ANIMATE: u8 = 2;
/// `Pose.STANDING`'s ordinal (`LivingEntity.stopSleeping` bc 35-39).
const POSE_STANDING: i32 = 0;
/// `lambda$stopSleeping$1`: with no stand-up place, the cell over the bed, 0.1 up.
const OVER_BED_Y: f64 = 0.1;
/// The radians to degrees factor `lambda$stopSleeping$0` uses (bc 112: the double
/// 57.2957763671875, `Mth.RAD_TO_DEG` as a float).
const RAD_TO_DEG: f64 = 57.295_776_367_187_5;

/// The model's bed state: the head slept in, the respawn point set, and the sleep counter
/// (`Player.sleepCounter`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sleep {
    pub asleep: Option<(i32, i32, i32)>,
    pub respawn: Option<(i32, i32, i32)>,
    pub counter: i32,
    /// The nights skipped and the wakes by the bed rule, counted (a path that fires is counted).
    pub skips: u32,
    pub dawn_wakes: u32,
    /// The sleeps the client ended itself (STOP_SLEEPING).
    pub left: u32,
    /// `SleepStatus.sleepersNeeded`: max(1, ceil(the level's active players x 100 / 100)).
    /// The model holds one player; a case sets the recording's server count (a race lane's
    /// server holds every bot of the race, #176: "1 of 9 asleep"), the others awake. 0 reads
    /// as 1.
    pub needed: i32,
}

/// Any colour's bed block.
pub fn is_bed(k: Option<BlockKind>) -> bool {
    k.and_then(BlockKind::name)
        .is_some_and(|n| n.ends_with("_bed"))
}

fn step_of(facing: &str) -> Option<(i32, i32)> {
    match facing {
        "north" => Some((0, -1)),
        "south" => Some((0, 1)),
        "west" => Some((-1, 0)),
        "east" => Some((1, 0)),
        _ => None,
    }
}

fn monster(k: data::EntityKind) -> bool {
    data::generated::mobs::MOBS
        .iter()
        .any(|m| m.entity == k && m.category == data::generated::mobs::MobCategory::Monster)
}

fn overlay(text: &str) -> Result<Wire, EncodeError> {
    wire(
        State::Play,
        &S2c::SystemChat {
            text: text.to_owned(),
            overlay: true,
        },
    )
}

impl Sim {
    fn bed_cell_update(&self, (x, y, z): (i32, i32, i32)) -> Result<Wire, EncodeError> {
        wire(
            State::Play,
            &S2c::BlockUpdate {
                pos: (x, y, z),
                state: self.state_at(x, y, z).unwrap_or(0),
            },
        )
    }

    /// A use on a bed block at `pos` (`BedBlock.useWithoutItem`, then `startSleepInBed`).
    pub(crate) fn on_bed_use(&mut self, pos: (i32, i32, i32)) -> Result<Vec<Wire>, EncodeError> {
        let Some(state) = self.state_at(pos.0, pos.1, pos.2) else {
            return Ok(Vec::new());
        };
        if self.world.dimension_type != 0 {
            self.violations
                .push("a bed used outside the overworld (not modelled)".to_owned());
            return Ok(Vec::new());
        }
        let Some((dx, dz)) = property(state, "facing").and_then(step_of) else {
            return Ok(Vec::new());
        };
        let (head, foot) = if property(state, "part") == Some("head") {
            (pos, (pos.0 - dx, pos.1, pos.2 - dz))
        } else {
            ((pos.0 + dx, pos.1, pos.2 + dz), pos)
        };
        // Asleep already: nothing said.
        if self.sleep.asleep.is_some() {
            return Ok(Vec::new());
        }
        if self
            .state_at(head.0, head.1, head.2)
            .and_then(|s| property(s, "occupied"))
            == Some("true")
        {
            return Ok(vec![overlay("block.minecraft.bed.occupied")?]);
        }
        let p = self.pos;
        let reach = |c: (i32, i32, i32)| {
            (p[0] - (f64::from(c.0) + 0.5)).abs() <= REACH_XZ
                && (p[1] - f64::from(c.1)).abs() <= REACH_Y
                && (p[2] - (f64::from(c.2) + 0.5)).abs() <= REACH_XZ
        };
        if !reach(head) && !reach(foot) {
            return Ok(vec![overlay("block.minecraft.bed.too_far_away")?]);
        }
        // `bedBlocked`: the cells over the head and the foot suffocate (a full block).
        let full = |c: (i32, i32, i32)| {
            crate::survival::block_kind(self, (c.0, c.1 + 1, c.2))
                .and_then(data::generated::shapes::collision)
                == Some(data::types::Collision::Full)
        };
        if full(head) || full(foot) {
            return Ok(vec![overlay("block.minecraft.bed.obstructed")?]);
        }
        let mut out = Vec::new();
        // `setRespawnPosition` with its message, only when the point moves.
        if self.sleep.respawn != Some(head) {
            self.sleep.respawn = Some(head);
            out.push(wire(
                State::Play,
                &S2c::SystemChat {
                    text: "block.minecraft.set_spawn".to_owned(),
                    overlay: false,
                },
            )?);
        }
        if !(DARK_FROM..=DARK_UNTIL).contains(&self.day_time.rem_euclid(DAY)) {
            out.push(overlay("block.minecraft.bed.no_sleep")?);
            return Ok(out);
        }
        let c = [
            f64::from(head.0) + 0.5,
            f64::from(head.1),
            f64::from(head.2) + 0.5,
        ];
        let near = self.survival.life.mobs.values().any(|m| {
            m.dead_at.is_none()
                && monster(m.kind)
                && (m.pos[0] - c[0]).abs() <= MONSTER_XZ
                && (m.pos[1] - c[1]).abs() <= MONSTER_Y
                && (m.pos[2] - c[2]).abs() <= MONSTER_XZ
        });
        if near {
            out.push(overlay("block.minecraft.bed.not_safe")?);
            return Ok(out);
        }
        // `startSleeping`: the pose, the sleeping pos, the bed occupied (the head set, the foot
        // following it in `updateShape`), the player at the bed.
        self.sleep.asleep = Some(head);
        // `Player.startSleepInBed` bc 5-7: the counter from 0.
        self.sleep.counter = 0;
        for cell in [head, foot] {
            if let Some(s) = self
                .state_at(cell.0, cell.1, cell.2)
                .and_then(|s| with_property(s, "occupied", "true"))
            {
                self.world.set_block(cell.0, cell.1, cell.2, s)?;
                out.push(self.bed_cell_update(cell)?);
            }
        }
        self.pos = [c[0], c[1] + BED_TOP, c[2]];
        out.push(wire(
            State::Play,
            &S2c::SetEntityData {
                id: PLAYER_ID,
                entries: vec![
                    (POSE_INDEX, MetaValue::Pose(POSE_SLEEPING)),
                    (SLEEPING_POS_INDEX, MetaValue::BlockPos(Some(head))),
                ],
            },
        )?);
        // `announceSleepStatus` bc 29-144 on a dedicated server (javap probe 49080446082): the
        // model's one sleeper against the level's need.
        out.push(self.sleep_status(1)?);
        Ok(out)
    }

    /// A move from a sleeping player (`handleMovePlayer` bc 275-378, javap probe 49091730555):
    /// measured from the tick's first good place (`firstGoodX/Y/Z`, the body as the tick began:
    /// the standing place in the use's own tick, the bed after it), one of more than a block is
    /// sent back to where the server holds the sleeper; the rest are not applied.
    pub(crate) fn on_move_asleep(&mut self, to: [f64; 3]) -> Result<Vec<Wire>, EncodeError> {
        let d2: f64 = (0..3).map(|i| (to[i] - self.first_good[i]).powi(2)).sum();
        if d2 > 1.0 {
            let back = self.pos;
            self.corrections += 1;
            return Ok(vec![self.teleport(back)?]);
        }
        Ok(Vec::new())
    }

    /// The sleep's tick, in the level's order: `ServerLevel.tick` bc 60-195 first (the model's
    /// one player is the whole level: `SleepStatus.sleepersNeeded` is max(1, ceil(1 x 100 /
    /// 100)) = 1, so one sleeper at the counter's 100 skips the night: the overworld clock to
    /// its `wake_up_from_sleep` marker and everyone woken), then the player's (`Player.tick`
    /// bc 44-122: the counter up a tick, capped at 100; woken when the bed rule stops allowing
    /// sleep, "when_dark").
    pub(crate) fn tick_sleep(&mut self) -> Result<Vec<Wire>, EncodeError> {
        let mut out = Vec::new();
        if self.sleep.asleep.is_none() {
            return Ok(out);
        }
        if self.sleep.counter >= DEEP_SLEEP && 1 >= self.sleepers_needed() {
            // `ServerClockManager.moveToTimeMarker` -> `ClockTimeMarker.resolveTimeToMoveTo`:
            // the marker at 0 of a 24,000 period (timeline day.json), so the clock goes on to
            // the next multiple of 24,000, a whole day on from one exactly on it
            // (`durationToNext`: d = 0 - total % 24,000; d > 0 ? d : 24,000 + d). `modifyClock`
            // tells every player the clock's new state (a `set_time` with the clock).
            self.day_time += DAY - self.day_time.rem_euclid(DAY);
            self.clocks_sent = false;
            let p = self.set_time();
            out.push(wire(State::Play, &p)?);
            self.sleep.skips += 1;
            out.extend(self.wake()?);
            return Ok(out);
        }
        self.sleep.counter = (self.sleep.counter + 1).min(DEEP_SLEEP);
        if !(DARK_FROM..=DARK_UNTIL).contains(&self.day_time.rem_euclid(DAY)) {
            self.sleep.dawn_wakes += 1;
            out.extend(self.wake()?);
            // `Player.stopSleepInBed(false, true)`: the level's list updated and the count told.
            out.push(self.sleep_status(0)?);
        }
        Ok(out)
    }

    /// `ServerPlayer.stopSleepInBed` bc 0-67 with `LivingEntity.stopSleeping`: the wake-up
    /// animate to the player, the bed no longer occupied, the player stood up beside it facing
    /// it, the pose standing and the sleeping pos cleared, and the place sent as a teleport.
    /// The client's STOP_SLEEPING (`handlePlayerCommand` bc 102-132): a sleeper woken, counted.
    pub(crate) fn on_stop_sleeping(&mut self) -> Result<Vec<Wire>, EncodeError> {
        if self.sleep.asleep.is_none() {
            return Ok(Vec::new());
        }
        self.sleep.left += 1;
        let mut out = self.wake()?;
        // `stopSleepInBed(false, true)`: the level's list updated and the count told.
        out.push(self.sleep_status(0)?);
        Ok(out)
    }

    fn sleepers_needed(&self) -> i32 {
        self.sleep.needed.max(1)
    }

    /// `announceSleepStatus` bc 46-104: "sleep.skipping_night" when enough are asleep, else
    /// "sleep.players_sleeping <asleep> <needed>", to every player as an overlay.
    fn sleep_status(&self, asleep: i32) -> Result<Wire, EncodeError> {
        let needed = self.sleepers_needed();
        if asleep >= needed {
            overlay("sleep.skipping_night")
        } else {
            overlay(&format!("sleep.players_sleeping {asleep} {needed}"))
        }
    }

    fn wake(&mut self) -> Result<Vec<Wire>, EncodeError> {
        let Some(head) = self.sleep.asleep.take() else {
            return Ok(Vec::new());
        };
        let mut out = vec![wire(
            State::Play,
            &S2c::Animate {
                id: PLAYER_ID,
                action: WAKE_ANIMATE,
            },
        )?];
        // `Player.stopSleepInBed` bc 28-39: woken by the skip or the bed rule, not at once:
        // the counter left at 100.
        self.sleep.counter = DEEP_SLEEP;
        let facing = self
            .state_at(head.0, head.1, head.2)
            .filter(|_| is_bed(crate::survival::block_kind(self, head)))
            .and_then(|s| property(s, "facing"))
            .and_then(step_of);
        let mut stand = [
            f64::from(head.0) + 0.5,
            f64::from(head.1 + 1) + OVER_BED_Y,
            f64::from(head.2) + 0.5,
        ];
        let mut yaw = self.look.0;
        if let Some(f) = facing {
            // `lambda$stopSleeping$0` bc 19-53: the bed's OCCUPIED false (head; the foot follows
            // in `updateShape`).
            let foot = (head.0 - f.0, head.1, head.2 - f.1);
            for cell in [head, foot] {
                if let Some(s) = self
                    .state_at(cell.0, cell.1, cell.2)
                    .and_then(|s| with_property(s, "occupied", "false"))
                {
                    self.world.set_block(cell.0, cell.1, cell.2, s)?;
                    out.push(self.bed_cell_update(cell)?);
                }
            }
            if let Some(p) = self.stand_up(head, f) {
                stand = p;
            }
            // bc 85-123: the look turned to the bed's bottom centre.
            let d = [
                f64::from(head.0) + 0.5 - stand[0],
                f64::from(head.2) + 0.5 - stand[2],
            ];
            let n = d[0].hypot(d[1]);
            if n > 0.0 {
                let deg = (d[1] / n).atan2(d[0] / n) * RAD_TO_DEG - 90.0;
                #[allow(clippy::cast_possible_truncation)]
                {
                    yaw = wrap_degrees(deg) as f32;
                }
            }
        }
        self.look = (yaw, 0.0);
        out.push(wire(
            State::Play,
            &S2c::SetEntityData {
                id: PLAYER_ID,
                entries: vec![
                    (POSE_INDEX, MetaValue::Pose(POSE_STANDING)),
                    (SLEEPING_POS_INDEX, MetaValue::BlockPos(None)),
                ],
            },
        )?);
        let teleport_id = self.next_teleport;
        self.next_teleport += 1;
        self.teleport_pending = Some(teleport_id);
        self.pos = stand;
        out.push(wire(
            State::Play,
            &S2c::PlayerPosition {
                teleport_id,
                x: stand[0],
                y: stand[1],
                z: stand[2],
                yaw,
                pitch: 0.0,
                flags: 0,
            },
        )?);
        Ok(out)
    }

    /// `BedBlock.findStandUpPosition` bc 0-85 (no bunk beds): the side is the facing's
    /// clockwise, its opposite when the player's look faces it (`Direction.isFacingAngle`);
    /// the offsets round the head (`bedSurroundStandUpOffsets`: S, S-F, S-2F, -2F, -S-2F, -S-F,
    /// -S, -S+F, F, S+F), then over it (`bedAboveStandUpOffsets`: the head, -F), tried first
    /// with the danger check and then without; the first place a body fits.
    fn stand_up(&self, head: (i32, i32, i32), f: (i32, i32)) -> Option<[f64; 3]> {
        // `Direction.getClockWise`: north to east, east to south, south to west, west to north.
        let cw = (-f.1, f.0);
        let a = f64::from(self.look.0).to_radians();
        let faces = f64::from(cw.0) * -a.sin() + f64::from(cw.1) * a.cos() > 0.0;
        let s = if faces { (-cw.0, -cw.1) } else { cw };
        let offsets = [
            (s.0, s.1),
            (s.0 - f.0, s.1 - f.1),
            (s.0 - 2 * f.0, s.1 - 2 * f.1),
            (-2 * f.0, -2 * f.1),
            (-s.0 - 2 * f.0, -s.1 - 2 * f.1),
            (-s.0 - f.0, -s.1 - f.1),
            (-s.0, -s.1),
            (-s.0 + f.0, -s.1 + f.1),
            (f.0, f.1),
            (s.0 + f.0, s.1 + f.1),
            (0, 0),
            (-f.0, -f.1),
        ];
        [true, false].into_iter().find_map(|safe| {
            offsets
                .iter()
                .find_map(|(dx, dz)| self.dismount_at((head.0 + dx, head.1, head.2 + dz), safe))
        })
    }

    /// `DismountHelper.findSafeDismountLocation` bc 0-216 (javap probe 49081655846): with
    /// `safe`, no dangerous block at the cell (`EntityType.isBlockDangerous`); the floor height
    /// (`BlockGetter.getBlockFloorHeight` bc 0-44 over `nonClimbableShape`: the cell's shape's
    /// top, or with the cell empty the cell under's top less one when that top is 1 or more,
    /// else none); a floor under 1 (`isBlockFloorValid`); with `safe` and a floor at 0 or
    /// under, no dangerous block under; the player's box (0.6 by 1.8) at the bottom centre
    /// raised by the floor meets no collision. The player's `INVALID_SPAWN_INSIDE` check and
    /// the world border are not modelled.
    fn dismount_at(&self, c: (i32, i32, i32), safe: bool) -> Option<[f64; 3]> {
        use data::types::Collision;
        let kind = |p: (i32, i32, i32)| crate::survival::block_kind(self, p);
        // `nonClimbableShape` bc 0-54: a climbable block (the CLIMBABLE tag; its members here
        // are the vanilla tag's, not read from the jar) or an open trapdoor has no shape.
        let top_of = |p: (i32, i32, i32)| -> Option<f64> {
            let name = kind(p).and_then(BlockKind::name).unwrap_or("air");
            let climbable = matches!(
                name,
                "ladder"
                    | "vine"
                    | "scaffolding"
                    | "weeping_vines"
                    | "weeping_vines_plant"
                    | "twisting_vines"
                    | "twisting_vines_plant"
                    | "cave_vines"
                    | "cave_vines_plant"
            );
            let open_trapdoor = name.ends_with("_trapdoor")
                && self
                    .state_at(p.0, p.1, p.2)
                    .and_then(|s| property(s, "open"))
                    == Some("true");
            if climbable || open_trapdoor {
                return None;
            }
            match kind(p).and_then(data::generated::shapes::collision) {
                Some(Collision::Full) => Some(1.0),
                Some(Collision::Partial { top }) => Some(top),
                Some(Collision::Empty) | None => None,
            }
        };
        // `EntityType.isBlockDangerous` bc 0-77 for the player (not fire immune):
        // `NodeEvaluator.isBurningBlock` (its blocks here are vanilla's, not read from the
        // jar: fire, soul fire, lava, magma, a lava cauldron, a lit campfire), a wither rose, a
        // sweet berry bush, a cactus, powder snow.
        let danger = |p: (i32, i32, i32)| {
            let Some(name) = kind(p).and_then(BlockKind::name) else {
                return false;
            };
            let lit_campfire = name.ends_with("campfire")
                && self
                    .state_at(p.0, p.1, p.2)
                    .and_then(|s| property(s, "lit"))
                    == Some("true");
            lit_campfire
                || matches!(
                    name,
                    "fire"
                        | "soul_fire"
                        | "lava"
                        | "magma_block"
                        | "lava_cauldron"
                        | "wither_rose"
                        | "sweet_berry_bush"
                        | "cactus"
                        | "powder_snow"
                )
        };
        if safe && danger(c) {
            return None;
        }
        let below = (c.0, c.1 - 1, c.2);
        let h = match top_of(c) {
            Some(top) => top,
            None => match top_of(below) {
                Some(top) if top >= 1.0 => top - 1.0,
                Some(_) | None => return None,
            },
        };
        if h >= 1.0 {
            return None;
        }
        if safe && h <= 0.0 && danger(below) {
            return None;
        }
        let y = f64::from(c.1) + h;
        // `getBlockCollisions` of the box: a cell in the box's height whose shape (taken from
        // its bottom up to its top) reaches over the feet.
        #[allow(clippy::cast_possible_truncation)]
        let (from, to) = ((y.floor() as i32) - 1, (y + 1.8 - 1e-7).floor() as i32);
        let clear = (from..=to).all(|cy| {
            let reach = match kind((c.0, cy, c.2)).and_then(data::generated::shapes::collision) {
                Some(Collision::Full) => 1.0,
                Some(Collision::Partial { top }) => top,
                Some(Collision::Empty) | None => return true,
            };
            f64::from(cy) + reach <= y + 1e-7
        });
        clear.then_some([f64::from(c.0) + 0.5, y, f64::from(c.2) + 0.5])
    }
}

/// `Mth.wrapDegrees`: into [-180, 180).
fn wrap_degrees(d: f64) -> f64 {
    let w = d % 360.0;
    if w >= 180.0 {
        w - 360.0
    } else if w < -180.0 {
        w + 360.0
    } else {
        w
    }
}
