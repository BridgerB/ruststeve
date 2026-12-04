//! The fortress route to a bow (issue 76, docs/problems/bow-mobs.md walls 28 and 29) on a
//! hand-built Nether cavern, the pure planner with no ticks: in the rods stage a seen skeleton
//! past the defend's range is walked toward while no bow is held, and a dropped bow and arrows in
//! sight are picked up like a rod. The rules from the real config/goals.toml.

use data::{EntityKind, ItemKind};
use plan::{Aim, Plan, Task};
use protocol::S2c;
use protocol::slot::{Slot, Wear};
use sim::nether::{NETHER, Stage, nether_type};
use world::{Event, World};

fn table() -> std::sync::Arc<plan::make::Table> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let goals: plan::make::Goals = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    std::sync::Arc::new(plan::make::Table::new(&goals).unwrap())
}

/// An open cavern 48 long, the bot at its west end with `health`.
fn cavern(health: f32) -> World {
    let s = Stage::over((-8, 48), (-8, 8), 57, 70);
    let model = s.build().unwrap();
    let mut w = World::new();
    w.step(&Event::Packet(S2c::Login {
        entity_id: 1,
        view_distance: 8,
        simulation_distance: 3,
        dimension_type: nether_type(),
        dimension: NETHER.to_owned(),
        game_type: 0,
    }));
    for ((x, z), c) in &model.columns {
        w.step(&Event::Packet(S2c::LevelChunkWithLight {
            x: *x,
            z: *z,
            column: c.column.clone(),
        }));
    }
    w.step(&Event::Packet(S2c::PlayerPosition {
        teleport_id: 1,
        x: 0.5,
        y: 57.0,
        z: 0.5,
        yaw: 0.0,
        pitch: 0.0,
        flags: 0,
    }));
    w.step(&Event::Packet(S2c::SetHealth {
        health,
        food: 20,
        saturation: 5.0,
    }));
    w
}

fn give(w: &mut World, slot: i32, item: ItemKind, n: i32) {
    w.step(&Event::Packet(S2c::SetPlayerInventory {
        slot,
        item: Slot::Item {
            item: item.id(),
            count: n,
            wear: Wear {
                damage: None,
                max_damage: None,
            },
        },
    }));
}

fn add(w: &mut World, id: i32, kind: EntityKind, at: [f64; 3]) {
    w.step(&Event::Packet(S2c::AddEntity {
        id,
        uuid: [0; 16],
        kind: kind.id(),
        x: at[0],
        y: at[1],
        z: at[2],
        velocity: [0.0; 3],
    }));
}

fn item(w: &mut World, id: i32, k: ItemKind, n: i32, at: [f64; 3]) {
    add(w, id, EntityKind::Item, at);
    w.step(&Event::Packet(S2c::SetEntityData {
        id,
        entries: vec![(
            8,
            protocol::metadata::MetaValue::Item(protocol::slot::Slot::item(k.id(), n)),
        )],
    }));
}

fn notes(p: &Plan) -> Vec<String> {
    p.events
        .iter()
        .map(|e| format!("{} ({})", e.what, e.why))
        .collect()
}

fn rods_stage(w: &World) -> (Task, Vec<String>) {
    let mut p = Plan::with_table(Aim::Race, table());
    let t = p.spawner_task(w, 0);
    let n = notes(&p);
    (t, n)
}

#[test]
fn a_seen_skeleton_past_the_defend_is_walked_toward_with_no_bow() {
    let mut w = cavern(20.0);
    add(&mut w, 50, EntityKind::Skeleton, [24.5, 57.0, 0.5]);
    let (t, n) = rods_stage(&w);
    assert!(
        n.iter().any(|n| n.starts_with("hunt: toward Skeleton 50")),
        "{t:?} {n:#?}"
    );
    assert!(matches!(t, Task::Explore(_)), "{t:?}");
}

#[test]
fn no_hunt_with_a_bow_held_or_under_engage_health() {
    let mut w = cavern(20.0);
    give(&mut w, 36, ItemKind::Bow, 1);
    add(&mut w, 50, EntityKind::Skeleton, [24.5, 57.0, 0.5]);
    let (_, n) = rods_stage(&w);
    assert!(!n.iter().any(|n| n.starts_with("hunt:")), "{n:#?}");
    let mut w = cavern(8.0);
    add(&mut w, 50, EntityKind::Skeleton, [24.5, 57.0, 0.5]);
    let (_, n) = rods_stage(&w);
    assert!(!n.iter().any(|n| n.starts_with("hunt:")), "{n:#?}");
}

#[test]
fn a_skeleton_past_the_hunt_radius_is_not_walked_toward() {
    let mut w = cavern(20.0);
    add(&mut w, 50, EntityKind::Skeleton, [40.5, 57.0, 0.5]);
    let (_, n) = rods_stage(&w);
    assert!(!n.iter().any(|n| n.starts_with("hunt:")), "{n:#?}");
}

#[test]
fn a_dropped_bow_in_sight_is_picked_up_with_none_held() {
    let mut w = cavern(20.0);
    item(&mut w, 60, ItemKind::Bow, 1, [5.5, 57.0, 0.5]);
    let (t, n) = rods_stage(&w);
    assert!(
        n.iter().any(|n| n.starts_with("pick up 1 bow at")),
        "{t:?} {n:#?}"
    );
}

#[test]
fn a_dropped_bow_is_left_with_one_held_and_its_arrows_are_taken() {
    let mut w = cavern(20.0);
    give(&mut w, 36, ItemKind::Bow, 1);
    item(&mut w, 60, ItemKind::Bow, 1, [5.5, 57.0, 0.5]);
    let (_, n) = rods_stage(&w);
    assert!(!n.iter().any(|n| n.contains(" bow at ")), "{n:#?}");
    item(&mut w, 61, ItemKind::Arrow, 2, [4.5, 57.0, 0.5]);
    let (_, n) = rods_stage(&w);
    assert!(
        n.iter().any(|n| n.starts_with("pick up 2 arrow at")),
        "{n:#?}"
    );
}
