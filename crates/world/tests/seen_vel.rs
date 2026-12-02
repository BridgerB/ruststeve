//! Issue 76 (the bow against mobs): an entity's seen velocity, from consecutive moves over the
//! world's ticks rounded to its kind's move cadence (`EntityType.updateInterval`, 3 for a
//! skeleton), zero once it stops sending moves; a sync is a sample, a teleport or a jump starts
//! it again.

use data::EntityKind;
use protocol::S2c;
use world::{Event, World};

const ID: i32 = 40;

fn world() -> World {
    let mut w = World::new();
    w.step(&Event::Packet(S2c::Login {
        entity_id: 7,
        view_distance: 8,
        simulation_distance: 3,
        dimension_type: 0,
        dimension: "minecraft:overworld".to_owned(),
        game_type: 0,
    }));
    w.step(&Event::Packet(S2c::AddEntity {
        id: ID,
        uuid: [0; 16],
        kind: EntityKind::Skeleton.id(),
        x: 0.5,
        y: 64.0,
        z: 0.5,
        velocity: [0.0; 3],
    }));
    w
}

fn ticks(w: &mut World, n: u64) {
    for _ in 0..n {
        let now_ms = w.now_ms + 50;
        w.step(&Event::Tick { now_ms, seed: 1 });
    }
}

fn moved(w: &mut World, dx: f64, dy: f64, dz: f64) {
    w.step(&Event::Packet(S2c::MoveEntity {
        id: ID,
        dx,
        dy,
        dz,
        yaw: None,
    }));
}

fn vel(w: &World) -> Option<[f64; 3]> {
    w.entities.get(&ID).and_then(|e| e.seen_vel)
}

fn near(a: [f64; 3], b: [f64; 3]) -> bool {
    (0..3).all(|i| (a[i] - b[i]).abs() < 1e-9)
}

#[test]
fn the_kinds_cadence_is_the_jars() {
    assert_eq!(world::update_interval(EntityKind::Skeleton), 3);
}

#[test]
fn a_walk_at_4_blocks_a_second_is_seen_as_0_2_a_tick() {
    let mut w = world();
    assert_eq!(vel(&w), None, "no velocity from the spawn alone");
    // A move every 3 ticks of 0.6 along x: 0.2 a tick.
    ticks(&mut w, 3);
    moved(&mut w, 0.6, 0.0, 0.0);
    assert_eq!(
        vel(&w).map(|v| near(v, [0.2, 0.0, 0.0])),
        Some(true),
        "{:?}",
        vel(&w)
    );
    // Packets late and early by a tick: still 3 ticks a move.
    ticks(&mut w, 4);
    moved(&mut w, 0.6, 0.0, 0.0);
    assert_eq!(
        vel(&w).map(|v| near(v, [0.2, 0.0, 0.0])),
        Some(true),
        "{:?}",
        vel(&w)
    );
    ticks(&mut w, 2);
    moved(&mut w, 0.6, 0.0, 0.0);
    assert_eq!(
        vel(&w).map(|v| near(v, [0.2, 0.0, 0.0])),
        Some(true),
        "{:?}",
        vel(&w)
    );
    // A move skipped (it stood a moment): over the window's 9 ticks, 1.2 moved.
    ticks(&mut w, 6);
    moved(&mut w, 0.6, 0.0, 0.0);
    assert_eq!(
        vel(&w).map(|v| near(v, [1.2 / 9.0, 0.0, 0.0])),
        Some(true),
        "{:?}",
        vel(&w)
    );
}

#[test]
fn a_move_every_tick_is_taken_as_it_comes() {
    // The server's needsSync or dirty data: a move each tick, 0.2 each.
    let mut w = world();
    for _ in 0..5 {
        ticks(&mut w, 1);
        moved(&mut w, 0.2, 0.0, 0.0);
        assert_eq!(
            vel(&w).map(|v| near(v, [0.2, 0.0, 0.0])),
            Some(true),
            "{:?}",
            vel(&w)
        );
    }
}

#[test]
fn no_move_for_two_intervals_is_standing_still() {
    let mut w = world();
    ticks(&mut w, 3);
    moved(&mut w, 0.0, 0.3, 0.0);
    let now = w.ticks;
    let e = w.entities.get(&ID).cloned();
    let fresh = e.as_ref().and_then(|e| e.seen_vel_now(now));
    assert_eq!(
        fresh.map(|v| near(v, [0.0, 0.1, 0.0])),
        Some(true),
        "{fresh:?}"
    );
    assert_eq!(e.as_ref().and_then(|e| e.seen_vel_at), Some(now));
    let stale = e.as_ref().and_then(|e| e.seen_vel_now(now + 7));
    assert_eq!(stale, Some([0.0; 3]), "stale after 2 intervals of 3");
}

#[test]
fn a_sync_is_a_sample_and_a_teleport_or_a_jump_starts_again() {
    let mut w = world();
    ticks(&mut w, 3);
    moved(&mut w, 0.6, 0.0, 0.0);
    assert!(vel(&w).is_some());
    // A sync on the cadence (an on-ground change), 0.6 on: a sample like a move.
    ticks(&mut w, 3);
    w.step(&Event::Packet(S2c::EntityPositionSync {
        id: ID,
        x: 1.7,
        y: 64.0,
        z: 0.5,
    }));
    assert_eq!(
        vel(&w).map(|v| near(v, [0.2, 0.0, 0.0])),
        Some(true),
        "{:?}",
        vel(&w)
    );
    // A teleport is no walk.
    w.step(&Event::Packet(S2c::TeleportEntity {
        id: ID,
        x: 20.5,
        y: 64.0,
        z: 0.5,
        flags: 0,
        yaw: 0.0,
    }));
    assert_eq!(vel(&w), None, "a teleport starts the history again");
    ticks(&mut w, 3);
    moved(&mut w, 0.0, 0.0, -0.6);
    assert_eq!(
        vel(&w).map(|v| near(v, [0.0, 0.0, -0.2])),
        Some(true),
        "{:?}",
        vel(&w)
    );
    // Thirty blocks in one interval: over 4 a tick, no walk, dropped.
    ticks(&mut w, 3);
    moved(&mut w, 30.0, 0.0, 0.0);
    assert_eq!(vel(&w), None, "{:?}", vel(&w));
}
