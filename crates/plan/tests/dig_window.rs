//! fx-stall (#247): a dig whose pickaxe swap waited on a window left open (a crafting table a
//! ladder was clicked onto, a furnace a stalled smelt left) dug nothing for 24,000 ticks. A dig
//! closes such a window first, noted; and a ladder is never laid against a block a click opens.
//! Hand-built worlds.

use std::sync::Arc;

use data::{BlockKind, ItemKind};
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

/// Stone from y 0 to 63, air over it, 7 by 7 chunk columns round the origin; the feet at
/// (0, 64, 0) on the stone.
fn world() -> World {
    let mut w = World::new();
    w.step(&Event::Packet(S2c::Login {
        entity_id: 1,
        view_distance: 8,
        simulation_distance: 3,
        dimension_type: 0,
        dimension: "minecraft:overworld".to_owned(),
        game_type: 0,
    }));
    let mut sections = vec![section(BlockKind::Stone); 4];
    sections.extend(std::iter::repeat_n(section(BlockKind::Air), 12));
    let col = Arc::new(Column { min_y: 0, sections });
    for x in -3..=3 {
        for z in -3..=3 {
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
    w
}

fn set(w: &mut World, (x, y, z): (i32, i32, i32), k: BlockKind) {
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos: (x, y, z),
        state: state(k),
    }));
}

/// Race 48044024988's rs-l02-b07: the stone pickaxe in the pack, a ladder in hand, a crafting
/// table's window open (the ladder's clicks opened it). The dig closes the window first.
#[test]
fn a_dig_closes_a_window_left_open_before_it_holds_the_pickaxe() {
    let mut w = world();
    w.inventory.slots.insert(9, (ItemKind::StonePickaxe, 1));
    w.inventory.slots.insert(36, (ItemKind::Ladder, 4));
    w.window = Some(world::Window {
        id: 8,
        menu: 12,
        size: 10,
        ..world::Window::default()
    });
    let mut p = plan::Plan::new(plan::Aim::Table);
    p.task = plan::Task::Dig(plan::dig::Dig::new(&w, (1, 63, 0), 100));
    w.ticks = 100;
    let _ = p.step(&w);
    let acts = p.take_acts();
    assert!(acts.contains(&world::Act::CloseWindow), "{acts:?}");
    assert!(
        p.events
            .iter()
            .any(|e| e.what == "dig: a window left open closed"),
        "{:#?}",
        p.events
    );
    w.window = None;
    w.ticks = 101;
    let _ = p.step(&w);
    assert!(
        !p.take_acts().contains(&world::Act::CloseWindow),
        "closed only while one is open"
    );
}

/// The same pit as rs-l02-b07's: the only wall beside the rung's cell is a crafting table, so
/// no ladder goes there; a stone wall beside it takes the ladder.
#[test]
fn a_ladder_never_hangs_on_a_block_a_click_opens() {
    let mut w = world();
    // A 1x1 pit two deep at (0, 62..63, 0): stone on every side but the west, a table there.
    set(&mut w, (0, 63, 0), BlockKind::Air);
    set(&mut w, (0, 62, 0), BlockKind::Air);
    for (x, z) in [(0, -1), (0, 1), (1, 0)] {
        set(&mut w, (x, 62, z), BlockKind::Air);
    }
    set(&mut w, (-1, 62, 0), BlockKind::CraftingTable);
    let mut cells = plan::path::Cells::new(&w);
    assert_eq!(cells.ladder_wall((0, 62, 0)), None, "a table is no wall");
    set(&mut w, (0, 62, -1), BlockKind::Stone);
    let mut cells = plan::path::Cells::new(&w);
    assert_eq!(
        cells.ladder_wall((0, 62, 0)),
        Some(((0, 62, -1), 3)),
        "stone is"
    );
}
