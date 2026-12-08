//! fx-gear (#207, docs/problems/full-pack.md wall 4): a 2x2 craft with another task's window
//! left open closes it first, even with a click in flight. Hand-built world.

use std::sync::Arc;

use data::{BlockKind, ItemKind};
use protocol::S2c;
use protocol::chunk::{Column, Paletted, Section};
use world::{Event, World};

fn section(k: BlockKind) -> Section {
    Section {
        block_count: if k == BlockKind::Air { 0 } else { 4096 },
        fluid_count: 0,
        blocks: Paletted::Single(k.info().map(|i| i.default_state).unwrap_or(0)),
        biomes: Paletted::Single(0),
    }
}

/// Stone to y 63, air over it; the feet on the stone at (0, 64, 0).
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

/// Race 48044024988's rs-l05-b13 (why probe 48115143314, tick 127600): a furnace up (window 23,
/// menu 14, size 39), a birch log in slot 44 and the plank craft's click to slot 44 sent into
/// the furnace's window, never answered. Twelve crafts failed StaleWindow to "stuck". The craft
/// now closes the window (which drops the click), noted, then clicks in window 0.
#[test]
fn a_two_by_two_craft_closes_a_window_left_open_even_with_a_click_in_flight() {
    let mut w = world();
    w.inventory.slots.insert(44, (ItemKind::BirchLog, 1));
    w.window = Some(world::Window {
        id: 23,
        menu: 14,
        size: 39,
        ..world::Window::default()
    });
    w.click = Some(world::PendingClick {
        window: 23,
        slot: 44,
        state_id: 15,
        at_tick: 90,
    });
    let recipe = data::generated::recipes::RECIPES
        .iter()
        .find(|r| r.id == "birch_planks")
        .unwrap();
    let mut p = plan::Plan::new(plan::Aim::Table);
    p.task = plan::Task::Craft(plan::craft::Craft::new(recipe, 100));
    w.ticks = 100;
    let _ = p.step(&w);
    let acts = p.take_acts();
    assert!(acts.contains(&world::Act::CloseWindow), "{acts:?}");
    assert!(
        p.events
            .iter()
            .any(|e| e.what == "craft: a window left open closed"),
        "{:#?}",
        p.events
    );
    // The world closes it at once (and drops the click): no second close.
    w.window = None;
    w.click = None;
    w.ticks = 101;
    let _ = p.step(&w);
    assert!(
        !p.take_acts().contains(&world::Act::CloseWindow),
        "closed only while one is open"
    );
}

/// A table craft works in its own window: the guard is for window 0's crafts only.
#[test]
fn a_table_craft_is_not_a_window_zero_craft() {
    let recipe = data::generated::recipes::RECIPES
        .iter()
        .find(|r| r.id == "stone_pickaxe")
        .unwrap();
    assert!(!plan::craft::Craft::at_table(recipe, (1, 64, 0), 0).in_window0());
    assert!(plan::craft::Craft::new(recipe, 0).in_window0());
}
