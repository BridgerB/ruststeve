//! fx-ready (docs/problems/ready-climb.md wall 1), on a hand-built overworld: a stair up from a
//! cave's floor, whose next stair has only air under it, lays that floor first. Scoreboard race
//! 47778094173's rs-l00-b08 failed "the walk from (212, 6, -191) onto (211, 7, -191) failed
//! NoPath (its floor Some(Air))" on every heading, task after task, and spent its climb's tries.

use std::sync::Arc;

use data::{BlockKind, ItemKind};
use plan::stairs::{NO_FLOOR, StairStage, Stairs, StairsStatus};
use protocol::S2c;
use protocol::chunk::{Column, Paletted, Section};
use protocol::slot::{Slot, Wear};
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

/// Stone to y 63; a cave room y 56..=59 over x 4..=12, z 4..=12; the feet on its floor at
/// (8, 56, 8); `blocks` cobblestone in the hand.
fn cave(blocks: i32) -> World {
    cave_at(blocks, 0)
}

/// `cave`, the cobblestone in player inventory slot `slot` (0-8 the hotbar, 9-35 the pack).
fn cave_at(blocks: i32, slot: i32) -> World {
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
    for x in 4..=12 {
        for y in 56..=59 {
            for z in 4..=12 {
                w.step(&Event::Packet(S2c::BlockUpdate {
                    pos: (x, y, z),
                    state: state(BlockKind::Air),
                }));
            }
        }
    }
    if blocks > 0 {
        w.step(&Event::Packet(S2c::SetPlayerInventory {
            slot,
            item: Slot::Item {
                item: ItemKind::Cobblestone.id(),
                count: blocks,
                wear: Wear {
                    damage: None,
                    max_damage: None,
                },
            },
        }));
    }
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
fn a_stair_up_over_a_caves_air_lays_its_floor_first() {
    let w = cave(32);
    let mut s = Stairs::up((1, 0), 0);
    let (_, first, status) = s.step(&w, 0);
    assert_eq!(status, StairsStatus::Running);
    let StairStage::Lay { lays, to, .. } = &s.stage else {
        panic!("a stair over air is laid first: {:?}", s.stage);
    };
    assert_eq!(*to, (9, 57, 8));
    // The floor (9, 56, 8) onto the cave floor's top (9, 55, 8).
    assert_eq!(lays.as_slice(), &[((9, 56, 8), (9, 55, 8), 1)]);
    assert_eq!(s.floors, 1);
    // The click is sent from the hand, in the tick the stage began or a later one.
    let act = first.or_else(|| (1..10).find_map(|t| s.step(&w, t).1));
    assert!(
        matches!(act, Some(world::Act::UseOn { .. })),
        "the floor is clicked: {act:?}"
    );
}

#[test]
fn with_no_block_held_the_heading_turns_at_once() {
    let w = cave(0);
    let mut s = Stairs::up((1, 0), 0);
    let (_, _, status) = s.step(&w, 0);
    // Every heading up has the room's air under it and nothing to lay: each is refused in the
    // one plan, saying why, and a level step along the cave's floor is taken instead.
    assert_eq!(status, StairsStatus::Running);
    assert_eq!(s.floors, 0);
    assert_eq!(
        s.refusals
            .iter()
            .filter(|r| r.starts_with(NO_FLOOR))
            .count(),
        4,
        "each heading refused for its floor: {:?}",
        s.refusals
    );
    assert!(
        matches!(
            s.stage,
            StairStage::Cut { level: true, .. } | StairStage::Step { level: true, .. }
        ),
        "a level step: {:?}",
        s.stage
    );
}

/// Race 47831720043: a block only in the pack was swapped through the cursor with the pack near
/// full, and the swap stalled 1,200 ticks a stair. With the pack near full (fewer than
/// `PACK_FLOOR_FREE` main slots free) and the cobblestone in it, the heading is refused at once;
/// with slots free the pack's block is laid (ready-wood.md wall 9, `hunt_wood.rs`).
#[test]
fn a_block_only_in_the_pack_lays_no_floor() {
    let mut w = cave_at(32, 20);
    for slot in 9i16..=35 {
        w.inventory
            .slots
            .entry(slot)
            .or_insert((ItemKind::Stick, 1));
    }
    let mut s = Stairs::up((1, 0), 0);
    let (_, act, status) = s.step(&w, 0);
    assert_eq!(status, StairsStatus::Running);
    assert_eq!(s.floors, 0);
    assert_eq!(s.floor_turns, 4, "each heading up turned, counted");
    assert!(act.is_none(), "no click: {act:?}");
    assert!(
        s.refusals
            .iter()
            .any(|r| r.starts_with(NO_FLOOR) && r.ends_with("no block in the hotbar")),
        "refused for the hotbar: {:?}",
        s.refusals
    );
}
