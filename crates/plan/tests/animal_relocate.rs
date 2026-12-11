//! #218 (wall 34): the stocking's look for animals moves to another region after
//! `ANIMAL_EMPTY_LEGS` legs that gained no food, a counted "animals: relocate" note, and not
//! before; a leg that gained food begins the count again.

use std::sync::Arc;

use data::{BlockKind, ItemKind};
use plan::{ANIMAL_EMPTY_LEGS, Aim, Plan};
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

fn goal_table() -> Arc<plan::make::Table> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let goals: plan::make::Goals = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    Arc::new(plan::make::Table::new(&goals).unwrap())
}

/// An overworld of stone to y 63 and air over it, 6 chunks each way, the feet at (0.5, 64, 0.5).
fn overworld() -> World {
    let mut w = World::new();
    w.step(&Event::Packet(S2c::Login {
        entity_id: 1,
        view_distance: 8,
        simulation_distance: 3,
        dimension_type: 0,
        dimension: "minecraft:overworld".to_owned(),
        game_type: 0,
    }));
    let mut sections = vec![section(BlockKind::Stone); 8];
    sections.extend(std::iter::repeat_n(section(BlockKind::Air), 8));
    let col = Arc::new(Column { min_y: 0, sections });
    for x in -6..=6 {
        for z in -6..=6 {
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
    w.player.health = Some(20.0);
    w.player.food = Some(20);
    w.inventory.slots.insert(10, (ItemKind::Stone, 64));
    w.session.server_ticks = 1_000;
    w
}

#[test]
fn ten_empty_legs_move_the_look_and_a_leg_with_food_begins_the_count_again() {
    let w = overworld();
    let mut p = Plan::with_table(Aim::Race, goal_table());
    for i in 0..ANIMAL_EMPTY_LEGS - 1 {
        p.animal_look(
            &w,
            1_000 + u64::from(i),
            "provisions 0 of 30 pieces: look for animals",
            0,
        );
    }
    assert!(
        !p.events
            .iter()
            .any(|e| e.what.starts_with("animals: relocate"))
    );
    // A leg that gained food: the count begins again.
    p.animal_look(&w, 1_100, "provisions 1 of 30 pieces: look for animals", 8);
    for i in 0..ANIMAL_EMPTY_LEGS - 1 {
        p.animal_look(
            &w,
            1_200 + u64::from(i),
            "provisions 1 of 30 pieces: look for animals",
            8,
        );
    }
    assert!(
        !p.events
            .iter()
            .any(|e| e.what.starts_with("animals: relocate"))
    );
    // The tenth empty leg since: the relocation.
    let t = p.animal_look(&w, 1_300, "provisions 1 of 30 pieces: look for animals", 8);
    assert!(t.is_some());
    assert_eq!(p.animal_moves, 1);
    assert!(
        p.events
            .iter()
            .any(|e| e.what.starts_with("animals: relocate hop 1 of 3"))
    );
    assert_eq!(p.provision_since, Some(1_300));
    // The next legs go on as hops on the same heading, then it is over; food found ends it.
    assert!(p.animal_look(&w, 1_400, "x", 8).is_some());
    assert!(
        p.events
            .iter()
            .any(|e| e.what.starts_with("animals: relocate hop 2 of 3"))
    );
    p.animal_look(&w, 1_500, "x", 16);
    assert_eq!(p.animal_hops, 0);
}
