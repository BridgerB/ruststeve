//! fix-scoop (docs/problems/no-water-to-scoop.md), on hand-built worlds: a geared racer that
//! holds two buckets and flint and steel wants only the water bucket; with no surface source on
//! record, in its own tunnel under rock, it cuts stairs up toward the open sky (race 46891835281:
//! it relocated in the rock 48 times instead), and on the surface it walks on as before.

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

fn table() -> Arc<make::Table> {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../config/goals.toml"
    ))
    .unwrap_or_default();
    let goals: make::Goals = toml::from_str(&text).unwrap_or_else(|e| panic!("goals.toml: {e}"));
    Arc::new(make::Table::new(&goals).unwrap_or_else(|e| panic!("table: {e}")))
}

fn set(w: &mut World, c: (i32, i32, i32), k: BlockKind) {
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos: c,
        state: state(k),
    }));
}

/// Stone from y 0 to 95, air over it, 7 by 7 chunk columns round the origin; the feet at
/// `feet` with the gear worn, two iron pickaxes, two buckets, flint and steel, food and the
/// home chest held.
fn world(feet: [f64; 3]) -> World {
    let mut sections = vec![section(BlockKind::Stone); 6];
    sections.extend(std::iter::repeat_n(section(BlockKind::Air), 10));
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
    for x in -3..=3 {
        for z in -3..=3 {
            w.step(&Event::Packet(S2c::LevelChunkWithLight {
                x,
                z,
                column: Arc::clone(&col),
            }));
        }
    }
    let kit = [
        (5, ItemKind::IronHelmet, 1),
        (6, ItemKind::IronChestplate, 1),
        (7, ItemKind::IronLeggings, 1),
        (36, ItemKind::IronSword, 1),
        (37, ItemKind::IronPickaxe, 1),
        (38, ItemKind::IronPickaxe, 1),
        (39, ItemKind::Bucket, 2),
        (40, ItemKind::FlintAndSteel, 1),
        (41, ItemKind::CookedBeef, 32),
        (9, ItemKind::OakLog, 16),
        (10, ItemKind::Stick, 30),
        (11, ItemKind::Cobblestone, 64),
        (12, ItemKind::CraftingTable, 1),
        // The home chest, carried (goals.toml `home-chest`): without it the next choice is its
        // planks (probes 46923287433, 46923639409).
        (13, ItemKind::Chest, 1),
    ];
    for (slot, k, n) in kit {
        w.inventory.slots.insert(slot, (k, n));
    }
    w.held = 0;
    w.body = Some(physics::Body {
        pos: feet,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(feet);
    w.player.health = Some(20.0);
    w.player.food = Some(20);
    w
}

fn notes(p: &Plan) -> Vec<String> {
    p.events
        .iter()
        .map(|e| format!("{} {} ({})", e.tick, e.what, e.why))
        .collect()
}

fn climbed(p: &Plan) -> usize {
    p.events
        .iter()
        .filter(|e| {
            e.what.starts_with("stairs up toward the surface") && e.why == plan::SCOOP_CLIMB_WHY
        })
        .count()
}

fn run(p: &mut Plan, w: &mut World, from: u64, ticks: u64) {
    for t in from..from + ticks {
        w.ticks = t;
        p.step(w);
        p.take_acts();
    }
}

#[test]
fn under_rock_with_no_water_on_record_the_scoop_climbs() {
    // The feet in a two-block cell cut at y 13, 83 blocks of stone overhead (the wall's bot
    // stood in its own tunnel at y 13).
    let mut w = world([8.5, 13.0, 8.5]);
    for y in 13..=14 {
        set(&mut w, (8, y, 8), BlockKind::Air);
    }
    let mut p = Plan::with_table(Aim::Race, table());
    run(&mut p, &mut w, 100, 3);
    assert!(climbed(&p) >= 1, "{:#?}", notes(&p));
    assert!(matches!(p.task, Task::Stairs(_)), "{:#?}", notes(&p));
    assert!(
        !p.events.iter().any(|e| e.what == "no water to scoop"),
        "{:#?}",
        notes(&p)
    );
}

#[test]
fn under_the_open_sky_the_scoop_does_not_climb() {
    // On the stone's top at y 96: the open sky, the climb never cut.
    let mut w = world([8.5, 96.0, 8.5]);
    let mut p = Plan::with_table(Aim::Race, table());
    run(&mut p, &mut w, 100, 3);
    assert_eq!(climbed(&p), 0, "{:#?}", notes(&p));
    assert!(!matches!(p.task, Task::Stairs(_)), "{:#?}", notes(&p));
}

/// The wall's bot under rock with its 8 ways up spent `spent_at` (#193).
fn spent(spent_at: (i32, i32, i32)) -> (Plan, World) {
    let mut w = world([8.5, 13.0, 8.5]);
    for y in 13..=14 {
        set(&mut w, (8, y, 8), BlockKind::Air);
    }
    let mut p = Plan::with_table(Aim::Race, table());
    p.surface_tries = 8;
    p.surface_spent_at = Some(spent_at);
    (p, w)
}

#[test]
fn ways_up_spent_elsewhere_are_tried_again_here() {
    // Race 47695350599's rs-l00-b01 spent its 8 at (96, 36, 162) and explored at y 10, 40 to
    // 90 blocks off, for 25,000 ticks with no climb tried again.
    let (mut p, mut w) = spent((8, 13, 8 + plan::SURFACE_PLACE_SPAN));
    run(&mut p, &mut w, 100, 3);
    assert!(
        p.events
            .iter()
            .any(|e| e.what == "surface: tries again from a new place"),
        "{:#?}",
        notes(&p)
    );
    assert!(climbed(&p) >= 1, "{:#?}", notes(&p));
    assert!(matches!(p.task, Task::Stairs(_)), "{:#?}", notes(&p));
}

#[test]
fn ways_up_spent_here_are_not_tried_again() {
    let (mut p, mut w) = spent((8, 13, 10));
    run(&mut p, &mut w, 100, 3);
    assert_eq!(climbed(&p), 0, "{:#?}", notes(&p));
    assert!(
        !p.events
            .iter()
            .any(|e| e.what == "surface: tries again from a new place"),
        "{:#?}",
        notes(&p)
    );
}

#[test]
fn a_place_is_new_at_the_span_on_any_axis() {
    let at = (96, 36, 162);
    assert!(!plan::surface_place_new(at, (100, 30, 170)));
    assert!(plan::surface_place_new(at, (96, 10, 162)));
    assert!(plan::surface_place_new(at, (55, 10, 247)));
}

/// fx-gear (docs/problems/nether-entry-descent.md wall 2): the feet in a room cut at y 13 with a
/// water source beside it under a stone ceiling (memory keeps surface water only, so none is on
/// record). `cut`: a staircase near the feet was already cut into water.
fn cave_water(cut: bool) -> (Plan, World) {
    let mut w = world([8.5, 13.0, 8.5]);
    for y in 13..=14 {
        set(&mut w, (8, y, 8), BlockKind::Air);
        set(&mut w, (9, y, 8), BlockKind::Air);
    }
    set(&mut w, (10, 13, 8), BlockKind::Water);
    let mut p = Plan::with_table(Aim::Race, table());
    if cut {
        p.water_cuts.push((30, 63, 8));
    }
    (p, w)
}

fn cut_scoops(p: &Plan) -> usize {
    p.events
        .iter()
        .filter(|e| e.what.starts_with("scoop the cut's water at "))
        .count()
}

#[test]
fn after_a_water_cut_the_water_beside_the_feet_is_scooped() {
    let (mut p, mut w) = cave_water(true);
    run(&mut p, &mut w, 100, 3);
    assert!(cut_scoops(&p) >= 1, "{:#?}", notes(&p));
    assert!(
        p.events
            .iter()
            .any(|e| e.what == "scoop the cut's water at (10, 13, 8)"),
        "{:#?}",
        notes(&p)
    );
    assert!(matches!(p.task, Task::Scoop(_)), "{:#?}", notes(&p));
    assert_eq!(climbed(&p), 0, "{:#?}", notes(&p));
}

#[test]
fn with_no_water_cut_the_cave_water_is_not_sought() {
    // The aquifer rule stands: cave water is not scooped before a cut shows the bot is at it.
    let (mut p, mut w) = cave_water(false);
    run(&mut p, &mut w, 100, 3);
    assert_eq!(cut_scoops(&p), 0, "{:#?}", notes(&p));
}
