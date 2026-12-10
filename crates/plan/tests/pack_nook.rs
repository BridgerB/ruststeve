//! A tunnel nook against a piglin pack (#312, director 2026-12-10 item a): two piglins within 14
//! begin a nook (noted), one does not, and a piglin in melee reach is left to the defend row.

use std::sync::Arc;

use data::{BlockKind, EntityKind, ItemKind};

use plan::{Aim, Plan, Task};
use protocol::S2c;
use protocol::chunk::{Column, Paletted, Section};
use world::{Event, World};

fn state(k: BlockKind) -> u32 {
    k.info().map(|i| i.default_state).unwrap_or(0)
}

fn section(k: BlockKind) -> Section {
    Section {
        block_count: if k == BlockKind::Air { 0 } else { 4096 },
        fluid_count: 0,
        blocks: Paletted::Single(state(k)),
        biomes: Paletted::Single(0),
    }
}

fn goal_table() -> Arc<plan::make::Table> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let goals: plan::make::Goals = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    Arc::new(plan::make::Table::new(&goals).unwrap())
}

/// A nether world of netherrack to y 63 and air over it, the feet at (0.5, 64, 0.5).
fn nether(health: f32) -> World {
    let mut w = World::new();
    w.step(&Event::Packet(S2c::Login {
        entity_id: 1,
        view_distance: 8,
        simulation_distance: 3,
        dimension_type: 0,
        dimension: "minecraft:the_nether".to_owned(),
        game_type: 0,
    }));
    let mut sections = vec![section(BlockKind::Netherrack); 4];
    sections.extend(std::iter::repeat_n(section(BlockKind::Air), 12));
    let col = Arc::new(Column { min_y: 0, sections });
    for x in -2..=2 {
        for z in -2..=2 {
            w.step(&Event::Packet(S2c::LevelChunkWithLight {
                x,
                z,
                column: Arc::clone(&col),
            }));
        }
    }
    let pos = [0.5, 64.0, 0.5];
    w.body = Some(physics::Body {
        pos,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(pos);
    w.player.health = Some(health);
    w.player.food = Some(20);
    w.inventory.slots.insert(10, (ItemKind::Netherrack, 64));
    w.session.server_ticks = 1_000;
    w
}

fn piglin(w: &mut World, id: i32, x: f64) {
    w.step(&Event::Packet(S2c::AddEntity {
        id,
        uuid: [0; 16],
        kind: EntityKind::Piglin.id(),
        x,
        y: 64.0,
        z: 0.5,
        velocity: [0.0; 3],
    }));
}

#[test]
fn two_piglins_near_begin_a_nook_open_away_from_them() {
    let mut w = nether(20.0);
    piglin(&mut w, 40, 9.5);
    piglin(&mut w, 41, 11.5);
    let mut p = Plan::with_table(Aim::Race, goal_table());
    assert!(matches!(p.pack_nook_early(&w, 1_000), Some(Task::Idle)));
    assert!(p.pack_nook.holds());
    assert_eq!(p.pack_nook.side, (-1, 0));
    assert!(
        p.events
            .iter()
            .any(|e| e.what.starts_with("pack nook: begun"))
    );
}

#[test]
fn one_piglin_or_one_in_melee_begins_no_nook() {
    let mut w = nether(20.0);
    piglin(&mut w, 40, 9.5);
    let mut p = Plan::with_table(Aim::Race, goal_table());
    assert!(p.pack_nook_early(&w, 1_000).is_none());
    piglin(&mut w, 41, 2.5);
    assert!(p.pack_nook_early(&w, 1_000).is_none());
    assert!(!p.pack_nook.holds());
}
