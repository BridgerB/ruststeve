//! Issue 176 (race 48433277383 lane 3 bot 6, `why` at 40540 to 40700, probe 49057258584): the
//! drown guard, fired early under a shut cell, dug up into a cave's rock roof whose next cell was
//! rock too, while air stood 15 cells off through the water; it dug twice and drowned. A dig that
//! opens on no air waits for the swim to air the search finds.

use std::sync::Arc;

use data::{BlockKind, ItemKind};
use plan::{Aim, Plan, make};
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

/// Stone to y 63 in the overworld, air over it; the feet at `pos`.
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
    w.body = Some(physics::Body {
        pos,
        on_ground: true,
        in_water: true,
        eye_in_water: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(pos);
    w.player.health = Some(20.0);
    w.player.food = Some(20);
    w.inventory.slots.insert(36, (ItemKind::StonePickaxe, 1));
    w.held = 0;
    w
}

fn set(w: &mut World, c: (i32, i32, i32), k: BlockKind) {
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos: c,
        state: state(k),
    }));
}

fn racer() -> Plan {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../config/goals.toml"
    ))
    .unwrap_or_default();
    let goals: make::Goals = toml::from_str(&text).unwrap_or_else(|e| panic!("goals.toml: {e}"));
    Plan::with_table(
        Aim::Race,
        Arc::new(make::Table::new(&goals).unwrap_or_else(|e| panic!("table: {e}"))),
    )
}

fn noted(p: &Plan, what: &str) -> bool {
    p.events.iter().any(|e| e.what.starts_with(what))
}

fn notes(p: &Plan) -> Vec<String> {
    p.events.iter().map(|e| e.what.clone()).collect()
}

/// A flooded tunnel two high from (8, 38, 8) east to (13, 39, 8), stone over it at y 40 and 41,
/// air two high at (14, 38 to 39, 8): the feet on the floor at (8, 38, 8), the eye under the
/// shut cell (8, 40, 8). With rock over that cell the guard swims to the air, digs nothing; with
/// air over it, the one dig is taken as before.
#[test]
fn under_rock_with_no_air_over_the_lid_the_guard_swims_to_air_and_digs_nothing() {
    let cave = |over_lid: BlockKind| {
        let mut w = world([8.5, 38.0, 8.5]);
        for x in 8..=13 {
            for y in 38..=39 {
                set(&mut w, (x, y, 8), BlockKind::Water);
            }
        }
        for y in 38..=39 {
            set(&mut w, (14, y, 8), BlockKind::Air);
        }
        set(&mut w, (8, 41, 8), over_lid);
        w.player.air = Some(216);
        w
    };
    let w = cave(BlockKind::Stone);
    let mut p = racer();
    assert!(p.drown_guard(&w, 0).is_some(), "{:?}", notes(&p));
    assert!(
        noted(&p, "air: swim to air, not a dig into rock at (8, 40, 8)"),
        "{:?}",
        notes(&p)
    );
    assert!(noted(&p, "air: swim back to the air at"), "{:?}", notes(&p));
    assert!(
        !noted(&p, "air: dig up out of the water"),
        "{:?}",
        notes(&p)
    );
    assert_eq!(p.end.drown_rocks, 1);

    let w = cave(BlockKind::Air);
    let mut p = racer();
    assert!(p.drown_guard(&w, 0).is_some(), "{:?}", notes(&p));
    assert!(
        noted(&p, "air: dig up out of the water at (8, 40, 8)"),
        "{:?}",
        notes(&p)
    );
    assert!(!noted(&p, "air: swim to air, not a dig"), "{:?}", notes(&p));
}
