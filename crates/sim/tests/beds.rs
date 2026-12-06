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
    // A move from where the player stood, two blocks off the bed, is sent back to it.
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
