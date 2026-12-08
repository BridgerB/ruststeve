//! fx-gear (docs/problems/gear-smelt.md): one batch over several furnaces. Each part is loaded in
//! turn, then each part's results are taken in turn, and the task is done when they are held.

use std::sync::Arc;

use data::{BlockKind, ItemKind};
use protocol::S2c;
use protocol::chunk::{Column, Paletted, Section};
use world::{Act, Event, Window, World};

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

const A: (i32, i32, i32) = (2, 64, 0);
const B: (i32, i32, i32) = (0, 64, 2);

/// Stone up to y 64, furnaces at A and B, the bot at (0.5, 64, 0.5) holding 6 raw iron and
/// 2 coal.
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
    for x in -2..=2 {
        for z in -2..=2 {
            w.step(&Event::Packet(S2c::LevelChunkWithLight {
                x,
                z,
                column: Arc::clone(&col),
            }));
        }
    }
    for pos in [A, B] {
        w.step(&Event::Packet(S2c::BlockUpdate {
            pos,
            state: state(BlockKind::Furnace),
        }));
    }
    let pos = [0.5, 64.0, 0.5];
    w.body = Some(physics::Body {
        pos,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(pos);
    w.player.health = Some(20.0);
    w.player.food = Some(20);
    w.inventory.slots.insert(36, (ItemKind::RawIron, 6));
    w.inventory.slots.insert(37, (ItemKind::Coal, 2));
    w
}

/// A furnace's window with `input` raw iron and `fuel` coal in it, and `result` ingots out.
fn window(input: i32, fuel: i32, result: i32) -> Window {
    let mut slots = std::collections::BTreeMap::new();
    if input > 0 {
        slots.insert(plan::smelt::INPUT, (ItemKind::RawIron, input));
    }
    if fuel > 0 {
        slots.insert(plan::smelt::FUEL, (ItemKind::Coal, fuel));
    }
    if result > 0 {
        slots.insert(plan::smelt::RESULT, (ItemKind::IronIngot, result));
    }
    Window {
        id: 3,
        menu: 14,
        size: 39,
        slots,
        ..Window::default()
    }
}

fn iron() -> &'static data::types::Smelt {
    data::generated::recipes::SMELTING
        .iter()
        .find(|r| r.result == ItemKind::IronIngot && r.input.contains(&ItemKind::RawIron))
        .unwrap()
}

/// Steps the task until it asks to open a furnace or ends, at most `n` ticks.
fn until_open(
    sm: &mut plan::smelt::Smelt,
    w: &World,
    t: &mut u64,
    n: u64,
) -> Option<(Option<Act>, plan::smelt::SmeltStatus)> {
    for _ in 0..n {
        *t += 1;
        let (_, act, st) = sm.step(w, *t);
        if matches!(act, Some(Act::UseOn { .. })) || st != plan::smelt::SmeltStatus::Running {
            return Some((act, st));
        }
    }
    None
}

#[test]
fn a_fan_loads_each_furnace_then_takes_each_batch() {
    let mut w = world();
    let mut sm = plan::smelt::Smelt::fanned(&w, &[A, B], iron(), &[3, 3], 0).unwrap();
    let mut t = 0;
    // Part A: opened, found loaded (the server's slots), so its load is in.
    let (act, _) = until_open(&mut sm, &w, &mut t, 10).unwrap();
    assert_eq!(
        act,
        Some(Act::UseOn {
            pos: world::BlockPos::new(2, 64, 0),
            face: 1
        })
    );
    w.window = Some(window(3, 1, 0));
    w.inventory.slots.insert(36, (ItemKind::RawIron, 3));
    w.inventory.slots.insert(37, (ItemKind::Coal, 1));
    let mut closed = false;
    for _ in 0..10 {
        t += 1;
        let (_, act, _) = sm.step(&w, t);
        if act == Some(Act::CloseWindow) {
            closed = true;
            break;
        }
    }
    assert!(closed, "the window closes once A is loaded");
    assert!(sm.fan[0].loaded_at.is_some());
    assert_eq!(sm.furnace, B, "B is the part in hand");
    w.window = None;
    // Part B: the same.
    let (act, _) = until_open(&mut sm, &w, &mut t, 10).unwrap();
    assert_eq!(
        act,
        Some(Act::UseOn {
            pos: world::BlockPos::new(0, 64, 2),
            face: 1
        })
    );
    w.window = Some(window(3, 1, 0));
    w.inventory.slots.remove(&36);
    w.inventory.slots.remove(&37);
    for _ in 0..10 {
        t += 1;
        if sm.step(&w, t).1 == Some(Act::CloseWindow) {
            break;
        }
    }
    assert!(sm.fan[1].loaded_at.is_some());
    assert_eq!(
        (sm.furnace, sm.collect),
        (A, true),
        "back to A to take its batch"
    );
    // Both cook at once: the batch's results are taken from A, then from B.
    w.window = None;
    until_open(&mut sm, &w, &mut t, 10).unwrap();
    w.window = Some(window(0, 0, 3));
    let mut took = false;
    for _ in 0..10 {
        t += 1;
        let (_, act, _) = sm.step(&w, t);
        if act
            == Some(Act::Click {
                slot: plan::smelt::RESULT,
                button: 0,
                mode: 1,
            })
        {
            took = true;
            w.window = Some(window(0, 0, 0));
            w.inventory.slots.insert(38, (ItemKind::IronIngot, 3));
        }
        if act == Some(Act::CloseWindow) {
            break;
        }
    }
    assert!(took, "A's results shift-clicked out");
    assert!(sm.fan[0].done);
    assert_eq!(sm.furnace, B);
    w.window = None;
    until_open(&mut sm, &w, &mut t, 10).unwrap();
    w.window = Some(window(0, 0, 3));
    let mut end = None;
    for _ in 0..10 {
        t += 1;
        let (_, act, st) = sm.step(&w, t);
        if act
            == Some(Act::Click {
                slot: plan::smelt::RESULT,
                button: 0,
                mode: 1,
            })
        {
            w.window = Some(window(0, 0, 0));
            w.inventory.slots.insert(38, (ItemKind::IronIngot, 6));
        }
        if st != plan::smelt::SmeltStatus::Running {
            end = Some(st);
            break;
        }
    }
    assert_eq!(end, Some(plan::smelt::SmeltStatus::Done));
    // The whole wait was one share's (3 x 200), not the batch's (6 x 200): the test's clock never
    // waited at all, and nothing was left behind.
    assert!(sm.left_batches(&w).is_empty());
}

/// A fan cut after its first part is loaded leaves that part to be collected.
#[test]
fn a_cut_fan_leaves_its_loaded_parts() {
    let mut w = world();
    let mut sm = plan::smelt::Smelt::fanned(&w, &[A, B], iron(), &[3, 3], 0).unwrap();
    let mut t = 0;
    until_open(&mut sm, &w, &mut t, 10).unwrap();
    w.window = Some(window(3, 1, 0));
    for _ in 0..10 {
        t += 1;
        if sm.step(&w, t).1 == Some(Act::CloseWindow) {
            break;
        }
    }
    assert_eq!(sm.left_batches(&w), vec![(A, ItemKind::IronIngot, 3)]);
}

/// config/smelt.toml's `[fan]` is the core's constants.
#[test]
fn the_fan_is_config_smelt_toml() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/smelt.toml");
    let v: toml::Value = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let fan = &v["fan"];
    assert_eq!(
        fan["max"].as_integer(),
        Some(i64::from(plan::smelt::FAN_MAX))
    );
    assert_eq!(
        fan["min_share"].as_integer(),
        Some(i64::from(plan::smelt::FAN_MIN_SHARE))
    );
}

/// fx-stall (#276): a collect of 13 cut after 5 came out leaves 8 to come, and none once all 13
/// are held (race 48017291753's rs-l00-b09 kept 13 at every cut and waited 23,000 ticks at an
/// empty furnace).
#[test]
fn a_cut_collect_leaves_only_what_is_still_to_come() {
    let mut w = world();
    let mut sm = plan::smelt::Smelt::collect(&w, A, ItemKind::IronIngot, 13, 0);
    let mut t = 0;
    until_open(&mut sm, &w, &mut t, 10).unwrap();
    w.window = Some(window(8, 1, 0));
    for _ in 0..5 {
        t += 1;
        let _ = sm.step(&w, t);
    }
    assert!(sm.loaded(), "the collect waits on the cook");
    assert_eq!(sm.left_batches(&w), vec![(A, ItemKind::IronIngot, 13)]);
    w.inventory.slots.insert(20, (ItemKind::IronIngot, 5));
    assert_eq!(sm.left_batches(&w), vec![(A, ItemKind::IronIngot, 8)]);
    w.inventory.slots.insert(20, (ItemKind::IronIngot, 13));
    assert!(sm.left_batches(&w).is_empty());
}
