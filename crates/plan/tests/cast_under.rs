//! fx-ready (#167, docs/problems/lean-gate.md wall 7): cast first's log step under rock. With the
//! kit made whole under ground and no logs, the bot climbed to the surface for `READY_LOGS`
//! (race 49154108809: 6 of 7 cast-first bots, from y 0 to 45, with a table, 9 to 11 sticks and two
//! stone pickaxes; l01 took 27,980 ticks). When the digs held and makeable cover the stairs down
//! to the lava sea, a cast and a margin, the descent begins where it stands.
//!
//! A hand-built world: stone to y 63; the bot in a two-cell pocket at (0, 20, 0) under rock, or on
//! the stone at y 64 under the open sky.

use std::sync::Arc;

use data::{BlockKind, ItemKind};
use protocol::S2c;
use protocol::chunk::{Column, Paletted, Section};
use protocol::slot::Wear;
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

/// The world, the bot at `feet_y` (20: in the pocket under rock; 64: on top), the cast's kit
/// held with a table and `sticks` sticks, no logs.
fn world(feet_y: i32, sticks: i32) -> World {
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
    for x in -4..=4 {
        for z in -4..=4 {
            w.step(&Event::Packet(S2c::LevelChunkWithLight {
                x,
                z,
                column: Arc::clone(&col),
            }));
        }
    }
    if feet_y < 64 {
        for y in [feet_y, feet_y + 1] {
            w.step(&Event::Packet(S2c::BlockUpdate {
                pos: (0, y, 0),
                state: state(BlockKind::Air),
            }));
        }
    }
    w.step(&Event::Packet(S2c::SetTime {
        game_time: 1_000,
        clocks: vec![protocol::ClockUpdate {
            clock: protocol::OVERWORLD_CLOCK,
            total_ticks: 1_000,
            partial_tick: 0.0,
            rate: 1.0,
        }],
    }));
    let pos = [0.5, f64::from(feet_y), 0.5];
    w.body = Some(physics::Body {
        pos,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(pos);
    w.player.health = Some(20.0);
    w.player.food = Some(20);
    w.player.saturation = Some(5.0);
    for (slot, item, n) in [
        (36, ItemKind::StonePickaxe, 1),
        (37, ItemKind::IronPickaxe, 1),
        (38, ItemKind::WaterBucket, 1),
        (39, ItemKind::Bucket, 1),
        (40, ItemKind::FlintAndSteel, 1),
        (9, ItemKind::Cobblestone, 32),
        (10, ItemKind::CraftingTable, 1),
    ] {
        w.inventory.slots.insert(slot, (item, n));
    }
    if sticks > 0 {
        w.inventory.slots.insert(11, (ItemKind::Stick, sticks));
    }
    w.inventory.wear.insert(
        37,
        Wear {
            damage: Some(240),
            max_damage: Some(250),
        },
    );
    w.held = 0;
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
    p.cast_first = true;
    p
}

fn run(w: &World, p: &mut plan::Plan) -> Vec<String> {
    for t in 0..20 {
        let mut w = w.clone();
        w.ticks = t;
        let _ = p.step(&w);
    }
    p.events_since(0)
        .iter()
        .map(|e| format!("{}: {} ({})", e.tick, e.what, e.why))
        .collect()
}

fn has(all: &[String], part: &str) -> usize {
    all.iter().filter(|n| n.contains(part)).count()
}

/// The numbers: at y 20 the descent wants 3 a stair for 74 stairs, a cast's 131 and the margin
/// 36; the pack holds 141 uses and five stone pickaxes' makings (11 sticks, 32 cobblestone).
#[test]
fn the_need_and_the_budget() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let goals: plan::make::Goals = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let rules = plan::make::Table::new(&goals).unwrap().tool_reserve;
    assert_eq!(plan::hunt_wood::descent_need(20, &rules), 389);
    assert_eq!(plan::hunt_wood::descent_need(-54, &rules), 167);
    let w = world(20, 11);
    assert_eq!(plan::hunt_wood::hunt_dig_budget(&w), 141 + 5 * 131);
    assert!(!world::stage::open_sky(&w));
}

/// Under rock with the digs held: no climb for the logs, the descent begins, noted once.
#[test]
fn under_rock_with_the_digs_held_the_descent_begins() {
    let w = world(20, 11);
    let mut p = race_plan();
    let all = run(&w, &mut p);
    assert_eq!(
        has(&all, ": cast first: the descent's digs held under rock ("),
        1,
        "{all:#?}"
    );
    assert_eq!(
        has(&all, ": cast first: no second stocking ("),
        1,
        "{all:#?}"
    );
    assert_eq!(
        has(&all, ": cast first: logs before the descent"),
        0,
        "{all:#?}"
    );
    assert!(p.readied);
}

/// Under rock short of the digs (no sticks): the logs first, as before.
#[test]
fn under_rock_short_of_the_digs_the_logs_come_first() {
    let w = world(20, 0);
    let mut p = race_plan();
    let all = run(&w, &mut p);
    assert_eq!(
        has(&all, ": cast first: logs before the descent ("),
        1,
        "{all:#?}"
    );
    assert_eq!(has(&all, "the descent's digs held"), 0, "{all:#?}");
    assert!(!p.readied);
}

/// Under the open sky the logs come first, whatever is held (the trees are at hand there).
#[test]
fn under_the_sky_the_logs_come_first() {
    let w = world(64, 11);
    assert!(world::stage::open_sky(&w));
    let mut p = race_plan();
    let all = run(&w, &mut p);
    assert_eq!(
        has(&all, ": cast first: logs before the descent ("),
        1,
        "{all:#?}"
    );
    assert_eq!(has(&all, "the descent's digs held"), 0, "{all:#?}");
}
