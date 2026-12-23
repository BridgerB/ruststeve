//! docs/problems/stairs-suffocation.md, on a hand-built overworld: a stair up opens two columns,
//! the room over the head and the step ahead, and a falling block over EITHER refuses it. Only
//! the step's column was looked over, so gravel or sand over the head came down on the bot as it
//! cut ("hit in_wall" on 19 to 30 bots of 84 an arm, races 51278289723, 51319114381, 51314109941).

use std::sync::Arc;

use data::BlockKind;
use plan::stairs::{falling_over, refusal, up_step};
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

/// Stone to y 63, air over it, with `gravel` cells of gravel set in the rock.
fn rock(gravel: &[(i32, i32, i32)]) -> World {
    let col = Arc::new(Column {
        min_y: 0,
        sections: std::iter::repeat_n(section(BlockKind::Stone), 4)
            .chain(std::iter::repeat_n(section(BlockKind::Air), 12))
            .collect(),
    });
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
    for pos in gravel {
        w.step(&Event::Packet(S2c::BlockUpdate {
            pos: *pos,
            state: state(BlockKind::Gravel),
        }));
    }
    w
}

const FEET: (i32, i32, i32) = (20, 40, 20);
const EAST: (i32, i32) = (1, 0);

#[test]
fn gravel_over_the_heads_own_column_refuses_the_stair_up() {
    // The stair east from FEET opens (20, 42, 20) over the head, then (21, 42, 20) and (21, 41, 20).
    let (to, cells) = up_step(FEET, EAST);
    assert_eq!(to, (21, 41, 20));
    assert_eq!(cells, vec![(20, 42, 20), (21, 42, 20), (21, 41, 20)]);
    let w = rock(&[(20, 43, 20)]);
    assert_eq!(falling_over(&w, &cells), Some((20, 42, 20)));
    let floor = (to.0, to.1 - 1, to.2);
    assert_eq!(
        refusal(&w, &cells, floor).as_deref(),
        Some("falling block over (20, 42, 20)")
    );
}

#[test]
fn gravel_over_the_step_ahead_refuses_it_as_before() {
    let (to, cells) = up_step(FEET, EAST);
    let w = rock(&[(21, 43, 20)]);
    assert_eq!(falling_over(&w, &cells), Some((21, 42, 20)));
    assert!(refusal(&w, &cells, (to.0, to.1 - 1, to.2)).is_some());
}

#[test]
fn plain_rock_over_both_columns_refuses_nothing() {
    let (to, cells) = up_step(FEET, EAST);
    // Gravel beside the columns and two over them is no block that falls into what is opened.
    let w = rock(&[(22, 43, 20), (20, 44, 20), (19, 42, 20)]);
    assert_eq!(falling_over(&w, &cells), None);
    assert_eq!(refusal(&w, &cells, (to.0, to.1 - 1, to.2)), None);
}

#[test]
fn only_the_top_of_a_column_is_looked_over() {
    // (21, 41, 20) has (21, 42, 20) of the same stair over it: gravel THERE is a cell to dig, not
    // a block over the stair, and what counts is the cell over the column's top.
    let (_, cells) = up_step(FEET, EAST);
    let w = rock(&[(21, 42, 20)]);
    assert_eq!(falling_over(&w, &cells), None);
}
