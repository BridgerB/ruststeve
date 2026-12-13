//! Issue 79: the model's bed (`sim::bed`), as the 26.1.2 jar takes a use on it
//! (`BedBlock.useWithoutItem`, `ServerPlayer.startSleepInBed`, brain/ruststeve/design/beds.md):
//! asleep at night on a flat field, refused with a zombie near or by day, held at the bed.

use data::{BlockKind, EntityKind};
use protocol::metadata::MetaValue;
use protocol::{C2s, S2c, decode};
use sim::{Config, In, Sim, Wire, flat_world};

const CONFIG: Config = Config {
    view_distance: 2,
    simulation_distance: 2,
    peaceful: false,
};

fn packets(out: Vec<Wire>) -> Vec<S2c> {
    out.iter()
        .filter_map(|w| decode(w.state, w.id, &w.body).ok())
        .collect()
}

fn send(sim: &mut Sim, p: C2s) -> Vec<S2c> {
    packets(sim.step(&In::Packet(p)).unwrap())
}

fn bed(part: &str) -> u32 {
    let base = BlockKind::WhiteBed.info().unwrap().default_state;
    let s = sim::survival::with_property(base, "facing", "south").unwrap();
    sim::survival::with_property(s, "part", part).unwrap()
}

/// Joined on the grass at (0.5, 64, 0.5) at `day_time`, a white bed laid south of the feet
/// (its foot at z 1, its head at z 2), and a zombie at `zombie` if one is asked.
fn joined(day_time: i64, zombie: Option<[f64; 3]>) -> Sim {
    let mut world = flat_world(2, 63).unwrap();
    world.set_block(0, 64, 1, bed("foot")).unwrap();
    world.set_block(0, 64, 2, bed("head")).unwrap();
    let mut sim = Sim::new(CONFIG, world).seeded(5);
    sim.day_time = day_time;
    if let Some(at) = zombie {
        sim.summon(EntityKind::Zombie, at);
    }
    for p in protocol::session::opening(775, "model", 0, "rs-test") {
        send(&mut sim, p);
    }
    send(&mut sim, C2s::LoginAcknowledged);
    send(&mut sim, C2s::SelectKnownPacks);
    send(&mut sim, C2s::FinishConfiguration);
    send(&mut sim, C2s::AcceptTeleportation { teleport_id: 1 });
    send(&mut sim, C2s::MovePlayerStatusOnly { flags: 1 });
    sim
}

fn use_head(sim: &mut Sim) -> Vec<S2c> {
    send(
        sim,
        C2s::UseItemOn {
            hand: 0,
            pos: (0, 64, 2),
            face: 1,
            cursor: [0.5, 0.5625, 0.5],
            inside: false,
            sequence: 1,
        },
    )
}

fn said(out: &[S2c]) -> Vec<(String, bool)> {
    out.iter()
        .filter_map(|p| match p {
            S2c::SystemChat { text, overlay } => Some((text.clone(), *overlay)),
            _ => None,
        })
        .collect()
}

fn asleep(out: &[S2c]) -> bool {
    out.iter().any(|p| {
        matches!(p, S2c::SetEntityData { entries, .. }
            if entries.contains(&(6, MetaValue::Pose(2)))
                && entries.contains(&(14, MetaValue::BlockPos(Some((0, 64, 2))))))
    })
}

#[test]
fn at_night_on_a_flat_field_the_bed_is_slept_in_and_the_player_held_at_it() {
    let mut sim = joined(14_000, None);
    let out = use_head(&mut sim);
    assert!(asleep(&out));
    assert_eq!(
        said(&out),
        vec![
            ("block.minecraft.set_spawn".to_owned(), false),
            ("sleep.skipping_night".to_owned(), true)
        ]
    );
    assert_eq!(sim.sleep.asleep, Some((0, 64, 2)));
    let head = sim.state_at(0, 64, 2).unwrap();
    assert_eq!(sim::survival::property(head, "occupied"), Some("true"));
    // A move from where the player stood, two blocks off the bed, a tick on (the tick's first
    // good place is then the bed: `handleMovePlayer` measures from it), is sent back to it.
    tick(&mut sim);
    let back = send(
        &mut sim,
        C2s::MovePlayerPosRot {
            x: 0.5,
            y: 64.0,
            z: 0.5,
            yaw: 0.0,
            pitch: 0.0,
            flags: 1,
        },
    );
    assert!(back.iter().any(|p| matches!(
        p,
        S2c::PlayerPosition { z, y, .. } if (*z - 2.5).abs() < 1e-9 && (*y - 64.6875).abs() < 1e-9
    )));
}

#[test]
fn a_zombie_near_refuses_the_sleep_after_the_respawn_point_is_set() {
    let mut sim = joined(14_000, Some([3.5, 64.0, 2.5]));
    let out = use_head(&mut sim);
    assert!(!asleep(&out));
    assert_eq!(
        said(&out),
        vec![
            ("block.minecraft.set_spawn".to_owned(), false),
            ("block.minecraft.bed.not_safe".to_owned(), true)
        ]
    );
    assert_eq!(sim.sleep.asleep, None);
    // Out of the box (9 east of the head's centre): asleep.
    let mut sim = joined(14_000, Some([9.6, 64.0, 2.5]));
    assert!(asleep(&use_head(&mut sim)));
}

#[test]
fn by_day_the_bed_says_no_sleep() {
    let mut sim = joined(6_000, None);
    let out = use_head(&mut sim);
    assert!(!asleep(&out));
    assert_eq!(
        said(&out).last(),
        Some(&("block.minecraft.bed.no_sleep".to_owned(), true))
    );
}

fn tick(sim: &mut Sim) -> Vec<S2c> {
    packets(sim.step(&In::Tick).unwrap())
}

fn woken(out: &[S2c]) -> bool {
    out.iter()
        .any(|p| matches!(p, S2c::Animate { id: 1, action: 2 }))
        && out.iter().any(|p| {
            matches!(p, S2c::SetEntityData { entries, .. }
                if entries.contains(&(6, MetaValue::Pose(0)))
                    && entries.contains(&(14, MetaValue::BlockPos(None))))
        })
}

/// #176: the night passes after 100 ticks of sleep (`Player.isSleepingLongEnough`; the model's
/// one player is enough, `SleepStatus.sleepersNeeded` 1), the clock moved to the next day's 0
/// (`ClockTimeMarker.resolveTimeToMoveTo`, the `wake_up_from_sleep` marker) and the player
/// stood up beside the bed facing it (`BedBlock.findStandUpPosition`: the bed's clockwise side
/// first, west of a bed facing south).
#[test]
fn a_hundred_ticks_asleep_skip_the_night_and_stand_the_player_up_beside_the_bed() {
    let mut sim = joined(14_000, None);
    assert!(asleep(&use_head(&mut sim)));
    for t in 1..=100 {
        let out = tick(&mut sim);
        assert!(!woken(&out), "woken at tick {t}");
    }
    assert_eq!(sim.sleep.counter, 100);
    let out = tick(&mut sim);
    assert!(woken(&out));
    assert_eq!(sim.sleep.skips, 1);
    assert_eq!(sim.sleep.asleep, None);
    assert_eq!(sim.day_time, 24_000);
    assert!(
        out.iter().any(|p| matches!(p, S2c::SetTime { clocks, .. }
        if clocks.iter().any(|c| c.clock == protocol::OVERWORLD_CLOCK && c.total_ticks == 24_000)))
    );
    let head = sim.state_at(0, 64, 2).unwrap();
    assert_eq!(sim::survival::property(head, "occupied"), Some("false"));
    assert!(out.iter().any(|p| matches!(
        p,
        S2c::PlayerPosition { x, y, z, yaw, .. }
            if (*x + 0.5).abs() < 1e-9 && (*y - 64.0).abs() < 1e-9 && (*z - 2.5).abs() < 1e-9
                && (*yaw + 90.0).abs() < 1e-4
    )));
}

/// Asleep at 23,400, the bed rule ("when_dark", to 23,477) ends the sleep before the 100 ticks:
/// woken at dawn, the clock not moved.
#[test]
fn the_dawn_wakes_a_sleeper_the_skip_has_not_reached() {
    let mut sim = joined(23_400, None);
    assert!(asleep(&use_head(&mut sim)));
    let mut woke = None;
    for t in 1..=100 {
        if woken(&tick(&mut sim)) {
            woke = Some(t);
            break;
        }
    }
    assert_eq!(woke, Some(78));
    assert_eq!(sim.sleep.dawn_wakes, 1);
    assert_eq!(sim.sleep.skips, 0);
    assert_eq!(sim.day_time, 23_478);
}

/// #176: the client's STOP_SLEEPING wakes a sleeper at once (`handlePlayerCommand`:
/// `stopSleepInBed(false, true)`), the clock not moved; the model used to keep it asleep.
#[test]
fn stop_sleeping_from_the_client_stands_the_sleeper_up() {
    let mut sim = joined(14_000, None);
    assert!(asleep(&use_head(&mut sim)));
    for _ in 0..10 {
        tick(&mut sim);
    }
    let out = send(
        &mut sim,
        C2s::PlayerCommand {
            entity: 1,
            action: protocol::PlayerCommandAction::StopSleeping,
            data: 0,
        },
    );
    assert!(woken(&out));
    assert_eq!(sim.sleep.asleep, None);
    assert_eq!(sim.sleep.left, 1);
    assert_eq!(sim.sleep.counter, 100);
    assert_eq!(sim.day_time, 14_010);
    assert!(sim.violations.is_empty(), "{:?}", sim.violations);
}

/// #176: on a server whose level needs 9 sleepers (a race's bots), one asleep is told "1 of 9",
/// the night does not pass however long it sleeps, and its STOP_SLEEPING tells "0 of 9".
#[test]
fn with_nine_needed_the_night_does_not_pass_and_the_count_is_told() {
    let mut sim = joined(14_000, None);
    sim.sleep.needed = 9;
    let out = use_head(&mut sim);
    assert!(asleep(&out));
    assert!(said(&out).contains(&("sleep.players_sleeping 1 9".to_owned(), true)));
    for _ in 0..200 {
        assert!(!woken(&tick(&mut sim)));
    }
    assert_eq!(sim.sleep.skips, 0);
    assert_eq!(sim.day_time, 14_200);
    let out = send(
        &mut sim,
        C2s::PlayerCommand {
            entity: 1,
            action: protocol::PlayerCommandAction::StopSleeping,
            data: 0,
        },
    );
    assert!(woken(&out));
    assert!(said(&out).contains(&("sleep.players_sleeping 0 9".to_owned(), true)));
}

/// #176: a bed item laid faces the player's look and lays its head beyond the foot
/// (`BedBlock.getStateForPlacement`, `setPlacedBy`); the model laid the foot alone, and the
/// bot's bed placing timed out on the missing head.
#[test]
fn a_bed_laid_faces_the_look_and_lays_its_head() {
    let mut sim = joined(14_000, None);
    sim.survival.slots[36] = Some((data::ItemKind::BrownBed, 1));
    sim.survival.held = 0;
    // Looking west (yaw 90): the foot on the clicked grass's top at (2, 64, 0), the head west
    // of it at (1, 64, 0).
    sim.look = (90.0, 0.0);
    send(
        &mut sim,
        C2s::UseItemOn {
            hand: 0,
            pos: (2, 63, 0),
            face: 1,
            cursor: [0.5, 1.0, 0.5],
            inside: false,
            sequence: 2,
        },
    );
    let foot = sim.state_at(2, 64, 0).unwrap();
    let head = sim.state_at(1, 64, 0).unwrap();
    assert_eq!(sim::survival::property(foot, "part"), Some("foot"));
    assert_eq!(sim::survival::property(foot, "facing"), Some("west"));
    assert_eq!(sim::survival::property(head, "part"), Some("head"));
    assert_eq!(sim::survival::property(head, "facing"), Some("west"));
    assert_eq!(sim.survival.slots[36], None);
}
