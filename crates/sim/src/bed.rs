//! A bed used (issue 79's parity rows, docs/problems/beds.md), as the 26.1.2 jar takes it
//! (javap probes 46831610902 and 46832213548, brain/ruststeve/design/beds.md):
//! `BedBlock.useWithoutItem` turns a use on the foot to the head, then
//! `ServerPlayer.startSleepInBed` in order: the reach, the cells over the bed, the respawn point
//! set (`block.minecraft.set_spawn`, before the time and monster checks), the dark, a monster
//! in the box round the head. A refusal is an overlay with its translate key; a sleep is the
//! pose and the sleeping pos in the player's entity data, the bed occupied, and the sleep count
//! on the action bar. While asleep the server keeps the player at the bed
//! (`handleMovePlayer`: a move more than a block from it is sent back). The night's skip after
//! 100 ticks of sleep, the wake and the stand-up are not modelled: the rows end before it.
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

/// The model's bed state: the head slept in, and the respawn point set.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sleep {
    pub asleep: Option<(i32, i32, i32)>,
    pub respawn: Option<(i32, i32, i32)>,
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
        // `announceSleepStatus` on a dedicated server with the model's one player: enough asleep.
        out.push(overlay("sleep.skipping_night")?);
        Ok(out)
    }

    /// A move from a sleeping player (`handleMovePlayer`): one more than a block from where the
    /// server holds it is sent back there; the rest are not applied.
    pub(crate) fn on_move_asleep(&mut self, to: [f64; 3]) -> Result<Vec<Wire>, EncodeError> {
        let d2: f64 = (0..3).map(|i| (to[i] - self.pos[i]).powi(2)).sum();
        if d2 > 1.0 {
            let back = self.pos;
            self.corrections += 1;
            return Ok(vec![self.teleport(back)?]);
        }
        Ok(Vec::new())
    }
}
