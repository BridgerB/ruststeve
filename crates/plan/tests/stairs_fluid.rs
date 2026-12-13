//! Issue 186 (race 49114926312 lane 0): stairs up toward (-142, 61, -478) under a frozen sea
//! failed four times "Some(Water) ... is still there after 8 digs for one stair", each into a
//! water escape that never cut them (they had ended), so the target stayed and the next stairs
//! cut into the same sea a stair higher. A stair's cell that stays a fluid refuses the target.

use std::sync::Arc;

use data::BlockKind;
use protocol::S2c;
use protocol::chunk::{Column, Paletted, Section};
use world::{Event, World};

fn state(k: BlockKind) -> u32 {
    k.info().map(|i| i.default_state).unwrap_or(0)
}

fn water() -> u32 {
    BlockKind::Water.info().map(|i| i.first_state).unwrap_or(0)
}

fn section(k: BlockKind) -> Section {
    Section {
        block_count: if k == BlockKind::Air { 0 } else { 4096 },
        fluid_count: 0,
        blocks: Paletted::Single(state(k)),
        biomes: Paletted::Single(0),
    }
}

/// Stone to y 63, air over it, chunk columns -1 to 2 each way; the feet at `pos` in a pocket.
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
        ..physics::Body::default()
    });
    w.player.pos = Some(pos);
    w.player.health = Some(20.0);
    w.player.food = Some(20);
    w.player.air = Some(300);
    w
}

fn set(w: &mut World, pos: (i32, i32, i32), state: u32) {
    w.step(&Event::Packet(S2c::BlockUpdate { pos, state }));
}

#[test]
fn a_stair_whose_cell_stays_water_refuses_the_target() {
    let mut w = world([8.5, 50.0, 8.5]);
    for y in 50..=51 {
        set(&mut w, (8, y, 8), state(BlockKind::Air));
    }
    w.inventory
        .slots
        .insert(36, (data::ItemKind::StonePickaxe, 1));
    w.inventory
        .slots
        .insert(37, (data::ItemKind::Cobblestone, 32));
    let target = (32, 74, 8);
    let mut p = plan::Plan::new(plan::Aim::Race);
    p.toward = Some((target, 40.0, 0));
    p.task = plan::Task::Stairs(Box::new(plan::stairs::Stairs::up((1, 0), 0)));
    let refused = format!("refused {target:?}");
    let done = (100..3100u64).find(|t| {
        w.ticks = *t;
        let _ = p.step(&w);
        for act in p.take_acts() {
            match act {
                // The sea flows back into every cell the stairs open.
                world::Act::Dig {
                    step: world::DigStep::Finish,
                    pos,
                    ..
                } => set(&mut w, (pos.x, pos.y, pos.z), water()),
                world::Act::Hold { slot } => w.held = slot,
                _ => {}
            }
        }
        p.events.iter().any(|e| e.what == refused)
    });
    assert!(
        done.is_some(),
        "no refusal; task {:?}; {:#?}",
        p.task.name(),
        p.events.iter().rev().take(12).collect::<Vec<_>>()
    );
    assert!(p.toward.is_none());
    // Refused long past `FAILURE_MEMORY_TICKS`, and the area round it with it (race 49133224001
    // lanes 0 and 1: logs one trunk apart came round every 600 ticks, 84 cuts into one sea).
    let at = done.unwrap_or(0);
    let later = at + plan::FAILURE_MEMORY_TICKS * 5;
    assert!(p.refused_now(target, later));
    assert!(p.refused_now((target.0, target.1 + 3, target.2 + 2), later));
    assert!(!p.refused_now(target, at + plan::WATER_CUT_MEMORY_TICKS + 1));
    assert!(
        p.events
            .iter()
            .any(|e| e.why.starts_with("its stairs met a fluid that stayed at")),
        "{:#?}",
        p.events
    );
}

/// Issue 186 (race 49172236879 lanes 0 and 1: 84 cuts into one sea from one place, twelve trees
/// in turn, every relocation forgetting the refusals): three water cuts from near the feet and no
/// stairs go up from there; from a place with none they do.
#[test]
fn no_stairs_up_from_a_place_whose_stairs_cut_into_water_three_times() {
    let mut w = world([8.5, 50.0, 8.5]);
    for y in 50..=51 {
        set(&mut w, (8, y, 8), state(BlockKind::Air));
    }
    w.inventory
        .slots
        .insert(36, (data::ItemKind::StonePickaxe, 1));
    w.ticks = 100;
    let mut fresh = plan::Plan::new(plan::Aim::Race);
    assert!(fresh.wood_climb(&w, 100).is_some(), "{:#?}", fresh.events);
    let mut p = plan::Plan::new(plan::Aim::Race);
    p.water_cut_places = vec![(9, 51, 8), (7, 49, 10), (12, 52, 4)];
    assert_eq!(plan::water_cuts_near(&p.water_cut_places, (8, 50, 8)), 3);
    assert!(p.wood_climb(&w, 100).is_none());
    assert!(
        p.events
            .iter()
            .any(|e| e.what == "climb: under water here, no stairs up from (8, 50, 8)"),
        "{:#?}",
        p.events
    );
    // Far from those places: none near.
    assert_eq!(plan::water_cuts_near(&p.water_cut_places, (30, 50, 8)), 0);
}
