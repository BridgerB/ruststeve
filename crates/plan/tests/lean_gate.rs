//! fx-ready (#167, docs/problems/lean-gate.md): on the lean route the gear gate stays passed once
//! its iron pickaxe was made. Lean races 48720736143 and 48752283833: 162 of 194 kit holders wore
//! the iron pickaxe out before the Nether and went back to the `gear-lean` row for iron.

use std::sync::Arc;

use data::{BlockKind, ItemKind};
use protocol::S2c;
use protocol::chunk::{Column, Paletted, Section};
use world::stage::Stage;
use world::{Event, World};

fn section(k: BlockKind) -> Section {
    Section {
        block_count: if k == BlockKind::Air { 0 } else { 4096 },
        fluid_count: 0,
        blocks: Paletted::Single(k.info().map(|i| i.default_state).unwrap_or(0)),
        biomes: Paletted::Single(0),
    }
}

/// Stone from y 0 to 64 and air over it, chunks -4 to 4, the bot on top by day.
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
    w.step(&Event::Packet(S2c::SetTime {
        game_time: 1_000,
        clocks: vec![protocol::ClockUpdate {
            clock: protocol::OVERWORLD_CLOCK,
            total_ticks: 1_000,
            partial_tick: 0.0,
            rate: 1.0,
        }],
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
    w
}

fn give(w: &mut World, slot: i16, item: ItemKind, n: i32) {
    w.inventory.slots.insert(slot, (item, n));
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

fn notes_after(w: &World, steps: u64) -> Vec<String> {
    let mut p = race_plan();
    for t in 0..steps {
        let mut w = w.clone();
        w.ticks = t;
        let _ = p.step(&w);
    }
    p.events_since(0)
        .iter()
        .map(|e| format!("{}: {} ({})", e.tick, e.what, e.why))
        .collect()
}

/// The gate itself: reached and the pickaxe gone is passed on the lean route; not yet reached is
/// not, whatever else is held. The stage's own bar (`Stage::Gear.holds`) stays "held now".
#[test]
fn the_lean_gate_stays_passed_once_gear_was_reached() {
    let lean = world::stage::ROUTE_LEAN;
    let mut w = World::new();
    give(&mut w, 36, ItemKind::StonePickaxe, 1);
    give(&mut w, 37, ItemKind::Bucket, 1);
    w.stage_reached = Some(Stage::StonePickaxe);
    assert!(!world::stage::gear_passed(&w));
    assert!(!plan::geared(&w));

    w.stage_reached = Some(Stage::Gear);
    assert!(!Stage::Gear.holds(&w), "no iron pickaxe is held");
    assert_eq!(world::stage::gear_passed(&w), lean);
    assert_eq!(plan::geared(&w), lean);

    w.stage_reached = Some(Stage::IronKit);
    assert_eq!(plan::geared(&w), lean);
}

/// The cast's kit reads whole with the iron pickaxe worn out: both buckets and flint and steel
/// held and the gate once passed.
#[test]
fn the_kit_is_made_without_the_worn_out_iron_pickaxe() {
    let lean = world::stage::ROUTE_LEAN;
    let mut w = World::new();
    give(&mut w, 36, ItemKind::StonePickaxe, 1);
    give(&mut w, 37, ItemKind::Bucket, 1);
    give(&mut w, 38, ItemKind::WaterBucket, 1);
    give(&mut w, 39, ItemKind::FlintAndSteel, 1);
    assert!(!plan::kit_made(&w), "the gate was never passed");
    w.stage_reached = Some(Stage::IronKit);
    assert_eq!(plan::kit_made(&w), lean);
}

/// The planner: a bot that reached gear and holds a stone pickaxe only is not sent back to the
/// `gear-lean` row; the kept gate is noted once.
#[test]
fn a_worn_out_iron_pickaxe_is_not_mined_for_again() {
    if !world::stage::ROUTE_LEAN {
        return;
    }
    let mut w = world();
    give(&mut w, 36, ItemKind::StonePickaxe, 1);
    w.stage_reached = Some(Stage::Gear);
    let all = notes_after(&w, 6);
    assert_eq!(
        all.iter()
            .filter(|n| n.contains(": lean route: gate kept, the iron pickaxe gone ("))
            .count(),
        1,
        "{all:#?}"
    );
    assert!(
        !all.iter().any(|n| n.contains("for goal gear-lean")),
        "{all:#?}"
    );
    assert!(
        !all.iter().any(|n| n.contains("lean route: gear-lean row")),
        "{all:#?}"
    );
}

/// Before the gate the lean row is still the row: a stone pickaxe and nothing reached past it.
#[test]
fn before_the_gate_the_lean_row_is_chosen() {
    if !world::stage::ROUTE_LEAN {
        return;
    }
    let mut w = world();
    give(&mut w, 36, ItemKind::StonePickaxe, 1);
    w.stage_reached = Some(Stage::StonePickaxe);
    let all = notes_after(&w, 6);
    assert!(
        all.iter().any(|n| n.contains("lean route: gear-lean row")),
        "{all:#?}"
    );
    assert!(
        !all.iter().any(|n| n.contains("lean route: gate kept")),
        "{all:#?}"
    );
}
