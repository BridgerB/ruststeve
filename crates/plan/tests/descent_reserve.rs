//! fx-ready (#167, docs/problems/lean-gate.md wall 6): on cast first's descent the wood reserves
//! do not send the bot back up for wood. Race 49131515250 (main b363550c, cast first): of the 62
//! kit holders that missed the Nether, 11 ended in "stairs up toward the log ... (a log over the
//! feet with no walk to it)"; the cast-first ones at y -54 held 149 to 383 pickaxe uses against
//! the climb reserve's 390 to y 64, and the lava hunt's wood step walked back toward the trees
//! it saw from the top.
//!
//! A hand-built world: stone to y 63, the bot in a two-cell pocket at (0, 20, 0) under rock,
//! the cast's kit held, no sticks or table (no pickaxe makeable).

use std::sync::Arc;

use data::{BlockKind, ItemKind};
use plan::{Aim, Plan, Task};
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

/// The pocket world; the stone pickaxe (slot 36) with `stone_left` uses, the iron one (37) with
/// 10: the lean gate's iron pickaxe held, so the gate stays passed.
fn world(stone_left: i32) -> World {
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
    for y in [20, 21] {
        w.step(&Event::Packet(S2c::BlockUpdate {
            pos: (0, y, 0),
            state: state(BlockKind::Air),
        }));
    }
    let pos = [0.5, 20.0, 0.5];
    w.body = Some(physics::Body {
        pos,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(pos);
    w.player.health = Some(20.0);
    w.player.food = Some(20);
    for (slot, item, n) in [
        (36, ItemKind::StonePickaxe, 1),
        (37, ItemKind::IronPickaxe, 1),
        (38, ItemKind::WaterBucket, 1),
        (39, ItemKind::Bucket, 1),
        (40, ItemKind::FlintAndSteel, 1),
        (9, ItemKind::Cobblestone, 32),
    ] {
        w.inventory.slots.insert(slot, (item, n));
    }
    w.inventory.wear.insert(
        36,
        Wear {
            damage: Some(131 - stone_left),
            max_damage: Some(131),
        },
    );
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

fn table() -> Arc<plan::make::Table> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let goals: plan::make::Goals = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    Arc::new(plan::make::Table::new(&goals).unwrap())
}

/// A race plan; `descent`: cast first's descent (the kit whole, the second stocking skipped).
fn planner(descent: bool) -> Plan {
    let mut p = Plan::with_table(Aim::Race, table());
    p.stocked = true;
    p.cast_first = true;
    p.readied = descent;
    p
}

fn notes(p: &Plan) -> Vec<String> {
    p.events_since(0)
        .iter()
        .map(|e| format!("{}: {} ({})", e.tick, e.what, e.why))
        .collect()
}

fn has(all: &[String], part: &str) -> usize {
    all.iter().filter(|n| n.contains(part)).count()
}

fn dig(w: &World) -> Task {
    Task::Dig(plan::dig::Dig::new(w, (1, 20, 0), 0))
}

/// The rule's numbers: 141 uses at y 20 is under the climb's 168 (3 a rise to y 64, and the
/// margin 36) and over a cast's 131.
#[test]
fn the_case_is_between_a_cast_and_the_climb() {
    let w = world(131);
    let r = table().tool_reserve.clone();
    assert_eq!(r.cast_digs, 131);
    assert_eq!(plan::reserve::pick_uses(&w), 141);
    assert_eq!(r.climb_digs * (r.climb_to - 20) + r.climb_margin, 168);
    assert!(!world::stage::open_sky(&w));
}

/// On the descent with a cast's uses held: the dig goes on, no climb for wood, said once.
#[test]
fn on_the_descent_no_climb_out_for_wood() {
    let w = world(131);
    let mut p = planner(true);
    assert!(p.cast_descent(&w));
    let t = p.reserve_gate(&w, dig(&w), 10);
    assert!(matches!(t, Task::Dig(_)), "{t:?}");
    let t = p.reserve_gate(&w, dig(&w), 30);
    assert!(matches!(t, Task::Dig(_)), "{t:?}");
    let all = notes(&p);
    assert_eq!(
        has(&all, ": cast first: no climb out for wood ("),
        1,
        "{all:#?}"
    );
    assert_eq!(has(&all, "tool reserve: climb out for wood"), 0, "{all:#?}");
    assert!(!p.reserve.climbing);
    assert_eq!(p.reserve.descent_climbs_kept, 2);
}

/// Before the descent (not readied) the climb reserve holds as before.
#[test]
fn before_the_descent_the_climb_stands() {
    let w = world(131);
    let mut p = planner(false);
    assert!(!p.cast_descent(&w));
    let _ = p.reserve_gate(&w, dig(&w), 10);
    let all = notes(&p);
    assert_eq!(
        has(&all, ": tool reserve: climb out for wood ("),
        1,
        "{all:#?}"
    );
    assert!(p.reserve.climbing);
}

/// Under a cast's uses (21 held) the climb is the last resort, on the descent too.
#[test]
fn under_a_casts_uses_the_climb_stands() {
    let w = world(11);
    let mut p = planner(true);
    let _ = p.reserve_gate(&w, dig(&w), 10);
    let all = notes(&p);
    assert_eq!(
        has(&all, ": tool reserve: climb out for wood ("),
        1,
        "{all:#?}"
    );
    assert_eq!(
        has(&all, "cast first: no climb out for wood"),
        0,
        "{all:#?}"
    );
}

/// The lava hunt's wood step under rock on the descent: no trip, said once a retry; off the
/// descent it is not refused so.
#[test]
fn on_the_descent_no_wood_trip_from_below() {
    let w = world(131);
    assert!(plan::hunt_wood::hunt_dig_budget(&w) < plan::hunt_wood::HUNT_DIGS);
    let mut p = planner(true);
    assert!(p.hunt_wood(&w, 10).is_none());
    assert!(p.hunt_wood(&w, 30).is_none());
    let all = notes(&p);
    assert_eq!(
        has(&all, ": cast first: no wood trip from below ("),
        1,
        "{all:#?}"
    );
    assert_eq!(p.reserve.descent_wood_kept, 2);
    assert!(!p.reserve.hunt_wood);

    let mut off = planner(false);
    let _ = off.hunt_wood(&w, 10);
    let all = notes(&off);
    assert_eq!(
        has(&all, "cast first: no wood trip from below"),
        0,
        "{all:#?}"
    );
}
