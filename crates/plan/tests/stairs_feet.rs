//! Case 173-surface-explore with the portal gate on (probe run 51023954834), on a hand-built
//! overworld: gravel fell into the feet's own cell while stairs up were cut, the escape dug the
//! eyes' cell only, and every stair from there ended "the walk from (135, 38, 312) onto
//! (135, 39, 311) failed NoPath (... feet Some(Gravel), head Some(Air), over the head Some(Air),
//! step feet Some(Air), step head Some(Air))". With `feet_dig` the staircase digs that block
//! before it cuts or walks.

use std::sync::Arc;

use data::BlockKind;
use plan::stairs::{StairStage, Stairs, StairsStatus, fallen_at_feet};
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

/// Stone to y 63. A pocket: the feet's cell (8, 56, 8) is `at_feet`, the head and the cell over
/// it are open, and the stair ahead (9, 57, 8) with its head is open over a stone floor.
fn pocket(at_feet: BlockKind) -> World {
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
    let open = [(8, 57, 8), (8, 58, 8), (9, 57, 8), (9, 58, 8)];
    for pos in open {
        w.step(&Event::Packet(S2c::BlockUpdate {
            pos,
            state: state(BlockKind::Air),
        }));
    }
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos: (8, 56, 8),
        state: state(at_feet),
    }));
    let pos = [8.5, 56.0, 8.5];
    w.body = Some(physics::Body {
        pos,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(pos);
    w.player.health = Some(20.0);
    w.player.food = Some(20);
    w
}

#[test]
fn a_fallen_block_at_the_feet_is_dug_before_the_stair() {
    let w = pocket(BlockKind::Gravel);
    assert!(fallen_at_feet(&w, (8, 56, 8), [8.5, 56.0, 8.5]));
    let mut s = Stairs::up((1, 0), 0);
    s.feet_dig = true;
    let (_, _, status) = s.step(&w, 0);
    assert_eq!(status, StairsStatus::Running);
    assert_eq!(s.feet_dug, 1);
    assert_eq!(s.dig.as_ref().map(|d| d.target), Some((8, 56, 8)));
}

#[test]
fn with_the_switch_off_the_feet_are_left_as_before() {
    let w = pocket(BlockKind::Gravel);
    let mut s = Stairs::up((1, 0), 0);
    let (_, _, status) = s.step(&w, 0);
    assert_eq!(status, StairsStatus::Running);
    assert_eq!(s.feet_dug, 0);
    assert!(s.dig.is_none());
    assert!(matches!(s.stage, StairStage::Step { .. }));
}

#[test]
fn open_feet_and_feet_on_top_of_a_falling_block_are_not_dug() {
    // Open feet: nothing fell.
    let w = pocket(BlockKind::Air);
    assert!(!fallen_at_feet(&w, (8, 56, 8), [8.5, 56.0, 8.5]));
    // Standing on the gravel (feet a block up): the cell under the feet is not the feet's.
    let w = pocket(BlockKind::Gravel);
    assert!(!fallen_at_feet(&w, (8, 57, 8), [8.5, 57.0, 8.5]));
    // Stone at the feet is not a fallen block: the escape's and the walk's business.
    let w = pocket(BlockKind::Stone);
    assert!(!fallen_at_feet(&w, (8, 56, 8), [8.5, 56.0, 8.5]));
}
