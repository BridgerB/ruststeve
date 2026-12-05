//! Issue 85 (docs/problems/potions.md wall 24): a batch left cooking whose collect stalls is
//! dropped, never collected again for ever (race 47472584550 b02: "collect 6 CookedBeef"
//! stalled 16 times, about 24,000 ticks).

use std::sync::Arc;

use data::{BlockKind, ItemKind};
use protocol::S2c;
use protocol::chunk::{Column, Paletted, Section};
use world::{Event, Window, World};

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

/// Stone up to y 64 in the overworld, a furnace at (2, 64, 0), the bot at (0.5, 64, 0.5) fed and
/// whole, the furnace's window open and empty (its beef taken by someone else).
fn world() -> World {
    let mut sections: Vec<Section> = (0..4).map(|_| section(BlockKind::Stone)).collect();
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
    for x in -4..=4 {
        for z in -4..=4 {
            w.step(&Event::Packet(S2c::LevelChunkWithLight {
                x,
                z,
                column: Arc::clone(&col),
            }));
        }
    }
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos: (2, 64, 0),
        state: state(BlockKind::Furnace),
    }));
    let pos = [0.5, 64.0, 0.5];
    w.body = Some(physics::Body {
        pos,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(pos);
    w.player.health = Some(20.0);
    w.player.food = Some(20);
    w.player.saturation = Some(5.0);
    w.window = Some(Window {
        id: 3,
        menu: 14,
        size: 39,
        ..Window::default()
    });
    w
}

fn race_plan() -> plan::Plan {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let goals: plan::make::Goals = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let mut p = plan::Plan::with_table(
        plan::Aim::Race,
        Arc::new(plan::make::Table::new(&goals).unwrap()),
    );
    p.stocked = true;
    p
}

fn notes(p: &plan::Plan) -> Vec<String> {
    p.events_since(0)
        .iter()
        .map(|e| format!("{}: {} ({})", e.tick, e.what, e.why))
        .collect()
}

/// The collect of 6 cooked beef at an empty furnace makes no progress; at the watchdog's
/// `STALL_TICKS` the smelt is cut and the batch dropped, noted, and not collected again.
#[test]
fn a_stalled_collect_drops_its_batch() {
    let mut w = world();
    let mut p = race_plan();
    let furnace = (2, 64, 0);
    p.batch = Some((furnace, ItemKind::CookedBeef, 6));
    p.task = plan::Task::Smelt(Box::new(plan::smelt::Smelt::collect(
        &w,
        furnace,
        ItemKind::CookedBeef,
        6,
        0,
    )));
    for t in 0..plan::STALL_TICKS + 40 {
        w.ticks = t;
        w.session.server_ticks = t;
        p.step(&w);
    }
    let all = notes(&p);
    assert!(
        all.iter()
            .any(|n| n.contains("smelt collect dropped: stalled")),
        "{all:#?}"
    );
    assert_eq!(p.batch, None, "{all:#?}");
}
