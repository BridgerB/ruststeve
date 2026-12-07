//! fx-stall (#231, docs/problems/water-dig.md): a dig whose stand is in the water is cut by the
//! water escape before it finishes, and the escape lands the bot back by the same block. Race
//! 47744845996's rs-l00-b12 cut one dig 433 times. The cut block is refused, with a ledger note.

use std::sync::Arc;

use data::{BlockKind, ItemKind};
use plan::dig::Dig;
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

/// Stone to y 63, air over it, chunk columns -1 to 2 each way; a pond 5 x 5 and 3 deep round
/// (8, 8), the body afloat in it at `pos`, still.
fn world(pos: [f64; 3]) -> World {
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
    for x in 6..=10 {
        for z in 6..=10 {
            for y in 61..=63 {
                w.step(&Event::Packet(S2c::BlockUpdate {
                    pos: (x, y, z),
                    state: state(BlockKind::Water),
                }));
            }
        }
    }
    w.body = Some(physics::Body {
        pos,
        in_water: true,
        on_ground: false,
        ..physics::Body::default()
    });
    w.player.pos = Some(pos);
    w.player.health = Some(20.0);
    w.player.food = Some(20);
    w.inventory.slots.insert(36, (ItemKind::WoodenPickaxe, 1));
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
fn a_dig_cut_by_the_water_escape_refuses_its_block() {
    // The pond's wall at x 11: the stone (11, 62, 8) under the water's top, dug from the water.
    let mut w = world([10.5, 61.4, 8.5]);
    let target = (11, 62, 8);
    let mut p = Plan::with_table(Aim::Race, table());
    p.task = Task::Dig(Dig::new(&w, target, 0));
    let mut cut = None;
    for tick in 0..(u64::from(plan::escape::AFLOAT_AFTER_TICKS) + 200) {
        let _ = p.step(&w);
        if matches!(p.task, Task::Escape(_)) {
            cut = Some(tick);
            break;
        }
        // The dig never lands: the block stays, the body stays afloat.
        if let Some(b) = w.body.as_mut() {
            b.vel = [0.0; 3];
        }
    }
    let notes: Vec<String> = p.events.iter().map(|e| e.what.clone()).collect();
    assert!(cut.is_some(), "no water escape cut the dig: {notes:?}");
    assert!(
        notes
            .iter()
            .any(|n| n == &format!("dig cut by water: refused {target:?}")),
        "{notes:?}"
    );
    assert!(p.refused.contains_key(&target), "{:?}", p.refused);
}
