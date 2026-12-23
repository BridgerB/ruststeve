//! The cast's step up to a stand one over the feet (docs/problems/lean-gate.md wall 11):
//! `station::step_up_block` on a hand-built site. The shape is rs-l02-b13's of race
//! 51293060261: back from a lava refill the feet stood one under the pour's stand and two off,
//! and four walks to it ended NoProgress.

use std::sync::Arc;

use data::BlockKind;
use plan::station::step_up_block;
use protocol::S2c;
use protocol::chunk::{Column, Paletted, Section};
use world::{Event, World};

type Cell = (i32, i32, i32);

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

fn set(w: &mut World, c: Cell, k: BlockKind) {
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos: c,
        state: state(k),
    }));
}

const FEET: Cell = (0, 20, 0);
const STAND: Cell = (1, 21, 2);

/// Stone from y 0 to 63; the feet's cell and the stand's, each two high, cut in it.
fn site() -> World {
    let mut w = World::new();
    w.step(&Event::Packet(S2c::Login {
        entity_id: 1,
        view_distance: 8,
        simulation_distance: 3,
        dimension_type: 0,
        dimension: "minecraft:overworld".to_owned(),
        game_type: 0,
    }));
    let mut sections = vec![section(BlockKind::Stone); 4];
    sections.extend(std::iter::repeat_n(section(BlockKind::Air), 12));
    let col = Arc::new(Column { min_y: 0, sections });
    for x in -1..=1 {
        for z in -1..=1 {
            w.step(&Event::Packet(S2c::LevelChunkWithLight {
                x,
                z,
                column: Arc::clone(&col),
            }));
        }
    }
    for c in [FEET, STAND] {
        set(&mut w, c, BlockKind::Air);
        set(&mut w, (c.0, c.1 + 1, c.2), BlockKind::Air);
    }
    w
}

#[test]
fn the_first_cut_is_the_headroom_over_the_feet() {
    let w = site();
    // The way at the stand's height starts in the feet's own column: the head's cell is open,
    // the one over it is the jump's headroom.
    assert_eq!(step_up_block(&w, FEET, STAND, &[]), Some((0, 22, 0)));
}

#[test]
fn the_way_is_cut_to_the_stand_and_then_open() {
    let mut w = site();
    let mut cut = Vec::new();
    while let Some(c) = step_up_block(&w, FEET, STAND, &[]) {
        assert!(c.1 == 21 || c.1 == 22, "{c:?} is not at the stand's height");
        assert!(cut.len() < 8, "{cut:?}");
        set(&mut w, c, BlockKind::Air);
        cut.push(c);
    }
    // Over the feet, then the two columns between: body and head each. Never the stand's floor.
    assert_eq!(
        cut,
        vec![(0, 22, 0), (1, 21, 0), (1, 22, 0), (1, 21, 1), (1, 22, 1)]
    );
}

#[test]
fn only_a_stand_one_over_the_feet_is_stepped_up_to() {
    let w = site();
    assert_eq!(step_up_block(&w, FEET, (1, 20, 2), &[]), None);
    assert_eq!(step_up_block(&w, FEET, (1, 22, 2), &[]), None);
    assert_eq!(step_up_block(&w, FEET, (1, 19, 2), &[]), None);
}

#[test]
fn a_kept_cell_on_both_lines_bars_the_step() {
    let w = site();
    // The frame's rock and the cells the plan places are never a way's to dig.
    assert_eq!(step_up_block(&w, FEET, STAND, &[(0, 22, 0)]), None);
}
