//! A rest pocket in the Nether (#312, the director 2026-12-10): the bots that died to piglin packs
//! met them at 0.8 to 12.6 health. Hurt under `REST_BELOW` with food to heal on, a block to wall
//! with and no hostile near, the bot begins a pocket, noted; healthy, or with a hostile near, not.

use std::sync::Arc;

use data::{BlockKind, EntityKind, ItemKind};
use plan::heal_pocket::REST_BELOW;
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

#[test]
fn a_hurt_bot_with_no_hostile_near_begins_a_rest_pocket() {
    let w = nether(10.0);
    let mut p = Plan::with_table(Aim::Race, goal_table());
    assert!(matches!(p.rest_pocket_early(&w, 1_000), Some(Task::Idle)));
    assert!(p.heal_pocket.rest && p.heal_pocket.begun.is_some());
    assert!(p.events.iter().any(|e| e.what == "rest pocket: begun"));
}

#[test]
fn a_healthy_bot_or_one_with_a_hostile_near_does_not() {
    let w = nether(REST_BELOW);
    let mut p = Plan::with_table(Aim::Race, goal_table());
    assert!(p.rest_pocket_early(&w, 1_000).is_none());
    let mut w = nether(10.0);
    w.step(&Event::Packet(S2c::AddEntity {
        id: 40,
        uuid: [0; 16],
        kind: EntityKind::Skeleton.id(),
        x: 6.5,
        y: 64.0,
        z: 0.5,
        velocity: [0.0; 3],
    }));
    let mut p = Plan::with_table(Aim::Race, goal_table());
    assert!(p.rest_pocket_early(&w, 1_000).is_none());
    assert!(p.heal_pocket.begun.is_none());
}
