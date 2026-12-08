//! Leave an active trial chamber (#168, docs/problems/trial-chamber.md). A trial spawner that
//! detects a player spawns a wave of its mobs and goes on spawning until they are dead: at
//! stone tools a bot that fights its skeletons fights three shooters at once and is shot down
//! (race 48173091290 on #168's beached-wreck snapshot: 2 of 8 bots, each from 20 to dead within
//! 300 ticks of the spawner's first sign, a fight on one archer while more spawned). The spawner shows itself by its own
//! particles at its block (`particles_trial_spawner_*`, sent at the spawner's position) and by
//! the block, which must show a face to the air: what a player sees, never X-ray.

use world::World;

/// How long a spawner's particles keep its chamber a danger: a wave spawns over a few seconds
/// and its mobs live on; a minute with no new sign and the chamber is left to the planner.
pub const ALARM_TICKS: u64 = 1200;

/// How near the spawner must be for the alarm: its player detection range (14 blocks, the
/// Minecraft wiki's Trial Spawner page) and a margin.
pub const ALARM_RANGE: f64 = 18.0;

/// How far from the spawner a retreat from its mobs runs before it is out: past the detection
/// range and its mobs' bow range (15) from the spawner's side.
pub const CLEAR: f64 = 20.0;

/// The reason the stairs up carry in the ledger.
pub const TRIAL_WHY: &str = "an active trial spawner: up and out of the chamber";

/// The level events a trial spawner sends at its own block (not `spawn_mob_at`, which is the
/// mob's cell, nor `spawn_item`, the reward).
fn spawner_event(name: &str) -> bool {
    matches!(
        name,
        "particles_trial_spawner_spawn"
            | "particles_trial_spawner_detect_player"
            | "particles_trial_spawner_detect_player_ominous"
            | "particles_trial_spawner_become_ominous"
    )
}

/// What raised the alarm: its tick, the spawner's cell, its centre and how far from the body.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Alarm {
    pub at_tick: u64,
    pub cell: (i32, i32, i32),
    pub pos: [f64; 3],
    pub distance: f64,
}

/// The newest trial spawner sign within `ALARM_RANGE` of `body` and `ALARM_TICKS` of `tick`:
/// a spawner event at a cell that holds a trial spawner with a face to the air.
pub fn alarm(w: &World, body: [f64; 3], tick: u64) -> Option<Alarm> {
    w.level_events
        .iter()
        .filter(|e| tick.saturating_sub(e.at_tick) <= ALARM_TICKS)
        .filter(|e| e.name.as_deref().is_some_and(spawner_event))
        .filter(|e| {
            w.block_at(world::BlockPos::new(e.pos.0, e.pos.1, e.pos.2))
                == Some(data::BlockKind::TrialSpawner)
                && crate::escape::exposed(w, e.pos)
        })
        .map(|e| {
            let pos = [
                f64::from(e.pos.0) + 0.5,
                f64::from(e.pos.1) + 0.5,
                f64::from(e.pos.2) + 0.5,
            ];
            let distance = (0..3)
                .map(|i| (pos[i] - body[i]).powi(2))
                .sum::<f64>()
                .sqrt();
            Alarm {
                at_tick: e.at_tick,
                cell: e.pos,
                pos,
                distance,
            }
        })
        .filter(|a| a.distance <= ALARM_RANGE)
        .max_by_key(|a| a.at_tick)
}

impl crate::Plan {
    /// At a choice in the overworld under rock, with a trial alarm (`alarm`): stairs up toward
    /// the open sky, noted once an alarm. `None` with no alarm, under the open sky, or with no
    /// way up (noted).
    pub(crate) fn trial_leave(&mut self, w: &World, tick: u64) -> Option<crate::Task> {
        let overworld = w
            .dimension
            .as_ref()
            .is_some_and(|d| d.name == "minecraft:overworld");
        let body = w.body?;
        if !overworld || world::stage::open_sky(w) {
            return None;
        }
        let now = w.session.server_ticks;
        let a = alarm(w, body.pos, now)?;
        let first = self.trial_noted != a.at_tick;
        if first {
            self.trial_noted = a.at_tick;
            self.note(
                tick,
                "trial: leave the chamber".to_owned(),
                format!(
                    "trial spawner at {:?} {:.0} off, seen {} ticks ago; up toward the open sky",
                    a.cell,
                    a.distance,
                    now.saturating_sub(a.at_tick)
                ),
            );
        }
        let t = self.stairs_to_surface_for(w, TRIAL_WHY, tick);
        if t.is_none() && first {
            self.note(
                tick,
                "trial: no way up".to_owned(),
                format!(
                    "trial spawner at {:?} {:.0} off: no stairs up from here",
                    a.cell, a.distance
                ),
            );
        }
        t
    }
}
