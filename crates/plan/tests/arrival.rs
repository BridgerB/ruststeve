//! Issue 19, the overworld arrival (agent Q7, docs/problems/eyes-arrival.md), on hand-built
//! worlds: the shaft straight up digs the cell over the head in rock, refuses a cave, a fluid or a
//! falling block over or beside it, rises into a cell it opened, and is out under the sky with a
//! side to walk off by; the way home's climb begins a shaft from under rock and digs.

use std::sync::Arc;

use data::{BlockKind, ItemKind};
use plan::arrival::{self, Step};
use plan::home;
use plan::{Aim, Plan, make};
use protocol::S2c;
use protocol::chunk::{Column, Paletted, Section};
use world::{Act, Event, World};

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

/// Stone from y 0 to 95, air over it, 7 by 7 chunk columns round the origin, the feet at `pos`.
fn world(pos: [f64; 3]) -> World {
    let mut sections = vec![section(BlockKind::Stone); 6];
    sections.extend(std::iter::repeat_n(section(BlockKind::Air), 10));
    let col = Arc::new(Column { min_y: 0, sections });
    let mut w = World::new();
    w.step(&Event::Packet(S2c::Login {
        entity_id: 1,
        view_distance: 8,
        simulation_distance: 3,
        dimension_type: 0,
        dimension: home::OVERWORLD.to_owned(),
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
    w.body = Some(physics::Body {
        pos,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(pos);
    w.player.health = Some(19.8);
    w.player.food = Some(10);
    w
}

fn set(w: &mut World, c: (i32, i32, i32), k: BlockKind) {
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos: c,
        state: state(k),
    }));
}

/// The feet in a cell cut at (8, 40, 8) in the rock.
fn in_rock() -> World {
    let mut w = world([8.5, 40.0, 8.5]);
    for y in 40..=41 {
        set(&mut w, (8, y, 8), BlockKind::Air);
    }
    w
}

const PICK: [ItemKind; 1] = [ItemKind::StonePickaxe];

#[test]
fn in_rock_the_shaft_digs_over_the_head() {
    let w = in_rock();
    assert_eq!(
        arrival::step(&w, (8, 40, 8), None, &PICK),
        Step::Dig((8, 42, 8))
    );
}

#[test]
fn the_shaft_refuses_a_cave_fluid_or_falling_block() {
    let refused = |w: &World| matches!(arrival::step(w, (8, 40, 8), None, &PICK), Step::Refused(_));
    // A cave beside the cell over the head.
    let mut w = in_rock();
    set(&mut w, (9, 42, 8), BlockKind::CaveAir);
    assert!(
        refused(&w),
        "{:?}",
        arrival::step(&w, (8, 40, 8), None, &PICK)
    );
    // Lava over it.
    let mut w = in_rock();
    set(&mut w, (8, 43, 8), BlockKind::Lava);
    assert!(refused(&w));
    // Water beside it.
    let mut w = in_rock();
    set(&mut w, (8, 42, 7), BlockKind::Water);
    assert!(refused(&w));
    // Gravel over it falls into the shaft.
    let mut w = in_rock();
    set(&mut w, (8, 43, 8), BlockKind::Gravel);
    assert!(refused(&w));
    // A cave over the head that this shaft did not open.
    let mut w = in_rock();
    set(&mut w, (8, 42, 8), BlockKind::CaveAir);
    assert!(refused(&w));
}

#[test]
fn the_shaft_rises_into_the_cell_it_opened() {
    let mut w = in_rock();
    set(&mut w, (8, 42, 8), BlockKind::Air);
    assert_eq!(
        arrival::step(&w, (8, 40, 8), Some((8, 42, 8)), &PICK),
        Step::Rise
    );
}

#[test]
fn under_the_sky_with_a_side_to_walk_off_the_shaft_is_out() {
    // The top stone is y 95: two under it the sky is over the head but no side is walkable, so
    // the shaft rises; at y 95 a side's stone has room over it to jump onto.
    let mut w = world([8.5, 94.0, 8.5]);
    for y in 94..=95 {
        set(&mut w, (8, y, 8), BlockKind::Air);
    }
    assert_eq!(arrival::step(&w, (8, 94, 8), None, &PICK), Step::Rise);
    // A block put into (8, 94, 8): the feet at y 95, level with the top stone's top face.
    set(&mut w, (8, 94, 8), BlockKind::Cobblestone);
    assert_eq!(arrival::step(&w, (8, 95, 8), None, &PICK), Step::Out);
}

#[test]
fn a_shaft_under_the_sky_with_no_side_ends_only_when_asked() {
    assert_eq!(home::HomeRules::default().shaft_sky_rises, 0, "ships off");
    assert!(!arrival::sky_risen(Some(72), 304, 0), "off: it rises on");
    assert!(!arrival::sky_risen(None, 304, 4), "the sky not seen yet");
    assert!(!arrival::sky_risen(Some(72), 75, 4));
    assert!(arrival::sky_risen(Some(72), 76, 4));
    assert!(arrival::sky_risen(Some(72), 304, 4));
}

#[test]
fn the_climb_from_under_rock_begins_a_shaft_and_digs() {
    let mut w = in_rock();
    w.inventory.slots.insert(36, (ItemKind::IronSword, 1));
    w.inventory.slots.insert(37, (ItemKind::StonePickaxe, 1));
    w.inventory
        .slots
        .insert(38, (ItemKind::CobbledDeepslate, 64));
    w.inventory.slots.insert(9, (ItemKind::EnderEye, 14));
    w.held = 0;
    w.stage_reached = Some(world::stage::Stage::Pearls12);
    let mut p = Plan::with_table(Aim::Race, table());
    let mut acts = Vec::new();
    for t in 100..140 {
        w.ticks = t;
        p.step(&w);
        acts.extend(p.take_acts());
    }
    let notes: Vec<String> = p.events.iter().map(|e| e.what.clone()).collect();
    assert!(
        notes
            .iter()
            .any(|n| n.starts_with("arrival: shaft up from (8, 40, 8)")),
        "{notes:?}"
    );
    // The pickaxe to hand, then the dig of the cell over the head.
    assert!(
        acts.iter()
            .any(|a| matches!(a, Act::Hold { .. } | Act::Click { .. } | Act::Dig { .. })),
        "{acts:?}"
    );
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
fn gravel_over_the_head_steps_aside_to_rock() {
    let mut w = in_rock();
    set(&mut w, (8, 42, 8), BlockKind::Gravel);
    assert!(matches!(
        arrival::step(&w, (8, 40, 8), None, &PICK),
        Step::Refused(_)
    ));
    assert_eq!(arrival::side_cell(&w, (8, 40, 8), &PICK), Some((9, 40, 8)));
    // Gravel over the east side too: another side.
    set(&mut w, (9, 42, 8), BlockKind::Gravel);
    assert_eq!(arrival::side_cell(&w, (8, 40, 8), &PICK), Some((7, 40, 8)));
    // A cave beside the side cell: not that side.
    set(&mut w, (6, 41, 8), BlockKind::CaveAir);
    let c = arrival::side_cell(&w, (8, 40, 8), &PICK);
    assert!(c != Some((7, 40, 8)) && c.is_some(), "{c:?}");
}

#[test]
fn on_the_surface_by_day_with_food_six_the_eyes_take_over() {
    let mut w = world([8.5, 96.0, 8.5]);
    w.step(&Event::Packet(S2c::SetTime {
        game_time: 1000,
        clocks: vec![protocol::ClockUpdate {
            clock: protocol::OVERWORLD_CLOCK,
            total_ticks: 1000,
            partial_tick: 0.0,
            rate: 1.0,
        }],
    }));
    w.inventory.slots.insert(36, (ItemKind::IronSword, 1));
    w.inventory.slots.insert(37, (ItemKind::StonePickaxe, 1));
    w.inventory.slots.insert(9, (ItemKind::EnderEye, 14));
    w.held = 0;
    w.stage_reached = Some(world::stage::Stage::Pearls12);
    let mut p = Plan::with_table(Aim::Race, table());
    for t in 100..110 {
        w.ticks = t;
        p.step(&w);
        p.take_acts();
    }
    let notes: Vec<String> = p.events.iter().map(|e| e.what.clone()).collect();
    assert!(
        notes
            .iter()
            .any(|n| n == "home: over on the surface, the eyes take over"),
        "{notes:?}"
    );
    assert!(p.home_done());
}

// >>> fx-late (docs/problems/seeds.md wall 1): the walk for animals reads its bearing from what
// was seen, never from the `typecraft` stronghold's point.

fn signs(logs: &[(i32, i32)], walked: &[(i32, i32)]) -> arrival::FoodSigns {
    arrival::FoodSigns {
        animals: Vec::new(),
        logs: logs.to_vec(),
        walked: walked.to_vec(),
    }
}

#[test]
fn an_animal_in_sight_draws_the_bearing_whatever_was_tried() {
    let mut s = signs(&[(200, 0)], &[]);
    s.animals = vec![[0.0, 90.0], [0.0, -150.0]];
    let (deg, sector, why) = arrival::food_bearing([0.0, 0.0], &s, 0xff);
    assert!((deg - 90.0).abs() < 1e-9, "{deg}");
    assert_eq!(sector, None);
    assert_eq!(why, arrival::FoodWhy::Animal(90.0));
}

#[test]
fn logs_on_unwalked_ground_pick_the_sector() {
    // Three logs west (sector 4), one north (sector 6), one too near to count.
    let s = signs(&[(-100, 2), (-120, -3), (-90, 0), (0, -100), (10, 0)], &[]);
    let (deg, sector, why) = arrival::food_bearing([0.0, 0.0], &s, 0);
    assert_eq!(sector, Some(4));
    assert!((deg - 180.0).abs() < 1e-9, "{deg}");
    assert_eq!(why, arrival::FoodWhy::Logs(3, 0));
    // Walked west: those logs' columns are walked ground, so north wins.
    let s = signs(
        &[(-100, 2), (-120, -3), (-90, 0), (0, -100)],
        &[(-7, 0), (-8, -1), (-6, 0)],
    );
    let (_, sector, why) = arrival::food_bearing([0.0, 0.0], &s, 0);
    assert_eq!(sector, Some(6));
    assert_eq!(why, arrival::FoodWhy::Logs(1, 0));
    // North tried: back to the most logs left, then the least walked.
    let (_, sector, _) = arrival::food_bearing([0.0, 0.0], &s, 1 << 6);
    assert_ne!(sector, Some(6));
}

#[test]
fn with_no_sign_the_least_walked_sector_is_new_ground() {
    // The trail went east (sector 0) and south-east (sector 1): the next untried is sector 2.
    let s = signs(&[], &[(3, 0), (5, 0), (3, 3), (5, 5)]);
    let (_, sector, why) = arrival::food_bearing([8.0, 8.0], &s, 0);
    assert_eq!(sector, Some(2));
    assert_eq!(why, arrival::FoodWhy::NewGround(0));
    // Every sector tried: the mask starts over.
    let (_, sector, _) = arrival::food_bearing([8.0, 8.0], &s, 0xff);
    assert_eq!(sector, Some(2));
}

#[test]
fn the_sectors_cover_the_circle() {
    assert_eq!(arrival::food_sector(0.0), 0);
    assert_eq!(arrival::food_sector(22.0), 0);
    assert_eq!(arrival::food_sector(23.0), 1);
    assert_eq!(arrival::food_sector(-90.0), 6);
    assert_eq!(arrival::food_sector(180.0), 4);
    assert_eq!(arrival::food_sector(-170.0), 4);
    assert_eq!(arrival::food_sector(350.0), 0);
}

#[test]
fn hungry_on_the_surface_by_day_the_walk_heads_by_what_was_seen() {
    let mut w = world([8.5, 96.0, 8.5]);
    w.step(&Event::Packet(S2c::SetTime {
        game_time: 1000,
        clocks: vec![protocol::ClockUpdate {
            clock: protocol::OVERWORLD_CLOCK,
            total_ticks: 1000,
            partial_tick: 0.0,
            rate: 1.0,
        }],
    }));
    w.player.food = Some(3);
    w.inventory.slots.insert(36, (ItemKind::IronSword, 1));
    w.inventory.slots.insert(37, (ItemKind::StonePickaxe, 1));
    w.inventory.slots.insert(9, (ItemKind::EnderEye, 14));
    w.held = 0;
    w.stage_reached = Some(world::stage::Stage::Pearls12);
    let mut p = Plan::with_table(Aim::Race, table());
    for t in 100..110 {
        w.ticks = t;
        p.step(&w);
        p.take_acts();
    }
    let notes: Vec<String> = p.events.iter().map(|e| e.what.clone()).collect();
    assert!(
        notes
            .iter()
            .any(|n| n.starts_with("arrival: a bearing for animals chosen")),
        "{notes:?}"
    );
    assert!(
        notes
            .iter()
            .any(|n| n.starts_with("arrival: a walk for animals to")),
        "{notes:?}"
    );
    assert!(
        p.events.iter().all(|e| !e.why.contains("1648")),
        "the old point is gone"
    );
}
// <<< fx-late

// >>> fx-late: walled in the night's hut by day, the walk for animals digs out first (race
// 47726295942 lane 0 bot 0 spent all 24 legs inside it).
#[test]
fn hungry_in_the_huts_walls_by_day_the_bot_digs_out_first() {
    let mut w = world([8.5, 96.0, 8.5]);
    w.step(&Event::Packet(S2c::SetTime {
        game_time: 1000,
        clocks: vec![protocol::ClockUpdate {
            clock: protocol::OVERWORLD_CLOCK,
            total_ticks: 1000,
            partial_tick: 0.0,
            rate: 1.0,
        }],
    }));
    for c in [(9, 96, 8), (7, 96, 8), (8, 96, 9), (8, 96, 7)] {
        set(&mut w, c, BlockKind::Cobblestone);
        set(&mut w, (c.0, 97, c.2), BlockKind::Cobblestone);
    }
    // Walls at the feet and the head and no roof: on the surface (open sky), walled in (a roof
    // would read as under the surface, and the climb would run first).
    w.player.food = Some(3);
    w.inventory.slots.insert(36, (ItemKind::IronSword, 1));
    w.inventory.slots.insert(37, (ItemKind::StonePickaxe, 1));
    w.inventory.slots.insert(9, (ItemKind::EnderEye, 14));
    w.held = 0;
    w.stage_reached = Some(world::stage::Stage::Pearls12);
    let mut p = Plan::with_table(Aim::Race, table());
    p.hut_blocks = 9;
    for t in 100..110 {
        w.ticks = t;
        p.step(&w);
        p.take_acts();
    }
    let notes: Vec<String> = p.events.iter().map(|e| e.what.clone()).collect();
    assert!(
        notes
            .iter()
            .any(|n| n.starts_with("arrival: out of the hut, dig")),
        "{notes:?}"
    );
    assert!(
        !notes
            .iter()
            .any(|n| n.starts_with("arrival: no walk for animals")),
        "{notes:?}"
    );
}
// <<< fx-late

// >>> fx-late: the climb's pickaxes wanted where none can be made (no table held or in reach, no
// wood): the shaft digs on with what is held (race 47744784468 stood in its shaft 24,000 ticks).
#[test]
fn with_no_table_or_wood_the_climb_digs_on_without_a_pickaxe_run() {
    let mut w = in_rock();
    w.inventory.slots.insert(36, (ItemKind::IronSword, 1));
    w.inventory
        .slots
        .insert(38, (ItemKind::CobbledDeepslate, 64));
    w.inventory.slots.insert(39, (ItemKind::Stick, 7));
    w.inventory.slots.insert(9, (ItemKind::EnderEye, 14));
    w.held = 0;
    w.stage_reached = Some(world::stage::Stage::Pearls12);
    let mut p = Plan::with_table(Aim::Race, table());
    for t in 100..140 {
        w.ticks = t;
        p.step(&w);
        p.take_acts();
    }
    let notes: Vec<String> = p.events.iter().map(|e| e.what.clone()).collect();
    assert!(
        notes
            .iter()
            .any(|n| n.starts_with("arrival: no pickaxes to make here")),
        "{notes:?}"
    );
    assert!(
        !notes
            .iter()
            .any(|n| n.starts_with("home: pickaxes for the climb")),
        "{notes:?}"
    );
    assert!(
        notes
            .iter()
            .any(|n| n.starts_with("arrival: shaft up from (8, 40, 8)")),
        "{notes:?}"
    );
    assert!(
        !notes.iter().any(|n| n.contains("the pickaxes first")),
        "{notes:?}"
    );
}
// <<< fx-late
