//! #175: a rider sits on its mount. The server sends no position for a passenger (the jar's
//! `ServerEntity.sendChanges`), so a spider jockey's skeleton is placed on the spider as the
//! spider moves, syncs or teleports. Race 48301435000: two bots were shot dead by a skeleton the
//! world still held at its spawn spot.

use data::EntityKind;
use protocol::S2c;
use world::{Event, World};

const SPIDER: i32 = 40;
const SKELETON: i32 = 41;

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
    for (id, kind) in [
        (SPIDER, EntityKind::Spider),
        (SKELETON, EntityKind::Skeleton),
    ] {
        w.step(&Event::Packet(S2c::AddEntity {
            id,
            uuid: [0; 16],
            kind: kind.id(),
            x: 0.5,
            y: 64.0,
            z: 0.5,
            velocity: [0.0; 3],
        }));
    }
    w.step(&Event::Packet(S2c::SetPassengers {
        vehicle: SPIDER,
        passengers: vec![SKELETON],
    }));
    w
}

fn at(w: &World, id: i32) -> [f64; 3] {
    w.entities[&id].pos
}

fn close(a: [f64; 3], b: [f64; 3], why: &str) {
    assert!(
        a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-9),
        "{a:?} vs {b:?}: {why}"
    );
}

#[test]
fn a_jockey_s_rider_moves_with_its_spider() {
    let mut w = world();
    close(
        at(&w, SKELETON),
        [0.5, 64.765, 0.5],
        "seated on the mount at once",
    );
    w.step(&Event::Packet(S2c::MoveEntity {
        id: SPIDER,
        dx: 3.0,
        dy: 0.0,
        dz: -2.0,
        yaw: None,
    }));
    close(at(&w, SKELETON), [3.5, 64.765, -1.5], "on the mount");
    w.step(&Event::Packet(S2c::EntityPositionSync {
        id: SPIDER,
        x: 10.5,
        y: 65.0,
        z: 4.5,
    }));
    close(at(&w, SKELETON), [10.5, 65.765, 4.5], "on the mount");
}

#[test]
fn a_dismounted_rider_keeps_its_own_moves() {
    let mut w = world();
    w.step(&Event::Packet(S2c::SetPassengers {
        vehicle: SPIDER,
        passengers: vec![],
    }));
    w.step(&Event::Packet(S2c::MoveEntity {
        id: SPIDER,
        dx: 3.0,
        dy: 0.0,
        dz: 0.0,
        yaw: None,
    }));
    close(
        at(&w, SKELETON),
        [0.5, 64.765, 0.5],
        "left where it got off",
    );
}
