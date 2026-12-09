//! fx-stall (#173): a relocation shut in a pocket of rock over a flooded cave, with no walk off,
//! no swim and no sky, cuts stairs up. Race 48259709703 lane 1 stood in such a pocket at
//! (125, 45, 403) on a stone cell over roofed water and cut "stairs down" into the water 893
//! times for 24,000 ticks.

use std::sync::Arc;

use data::{BlockKind, ItemKind};
use plan::{Aim, Plan, Task, make};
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

fn set(w: &mut World, pos: (i32, i32, i32), k: BlockKind) {
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos,
        state: state(k),
    }));
}

/// Stone to y 63, air over it. A pocket of air two high at (8..9, 52..53, 8), its floor the
/// stone cell (8, 51, 8) in a flooded cave at y 49 to 51 (x and z 4 to 12) shut by the rock.
fn world() -> World {
    let mut sections = vec![section(BlockKind::Stone); 4];
    sections.extend(std::iter::repeat_n(section(BlockKind::Air), 12));
    let col = Arc::new(Column { min_y: 0, sections });
    let mut w = World::new();
    w.step(&Event::Packet(S2c::Login {
        entity_id: 1,
        view_distance: 8,
        simulation_distance: 3,
        dimension_type: 0,
        dimension: "minecraft:overworld".to_owned(),
        game_type: 0,
    }));
    for x in -1..=2 {
        for z in -1..=2 {
            w.step(&Event::Packet(S2c::LevelChunkWithLight {
                x,
                z,
                column: Arc::clone(&col),
            }));
        }
    }
    for x in 4..=12 {
        for z in 4..=12 {
            for y in 49..=51 {
                if (x, y, z) != (8, 51, 8) {
                    set(&mut w, (x, y, z), BlockKind::Water);
                }
            }
        }
    }
    for c in [(8, 52, 8), (8, 53, 8), (9, 52, 8), (9, 53, 8)] {
        set(&mut w, c, BlockKind::Air);
    }
    let pos = [8.5, 52.0, 8.5];
    w.body = Some(physics::Body {
        pos,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(pos);
    w.player.health = Some(20.0);
    w.player.food = Some(20);
    w.inventory.slots.insert(36, (ItemKind::StonePickaxe, 1));
    w.inventory.slots.insert(37, (ItemKind::CookedBeef, 16));
    w.held = 0;
    w
}

fn table() -> Arc<make::Table> {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../config/goals.toml"
    ))
    .unwrap_or_default();
    let goals: make::Goals = toml::from_str(&text).unwrap_or_else(|e| panic!("goals.toml: {e}"));
    Arc::new(make::Table::new(&goals).unwrap_or_else(|e| panic!("table: {e}")))
}

#[test]
fn a_relocation_shut_in_rock_over_water_cuts_stairs_up() {
    let mut w = world();
    let mut p = Plan::with_table(Aim::Race, table());
    p.relocate = true;
    let mut up = false;
    for _ in 0..40 {
        let _ = p.step(&w);
        if matches!(p.task, Task::Stairs(_)) {
            up = true;
            break;
        }
        if let Some(b) = w.body.as_mut() {
            b.vel = [0.0; 3];
        }
    }
    let notes: Vec<String> = p.events.iter().map(|e| e.what.clone()).collect();
    assert!(up, "no stairs: {notes:?}");
    assert!(
        notes
            .iter()
            .any(|n| n.starts_with("relocate: stairs up from (8, 52, 8)")),
        "{notes:?}"
    );
}
