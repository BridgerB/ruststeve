//! Issue 78: a crop's age read from its block state, through the generated table.

use data::BlockKind;
use protocol::S2c;
use world::{BlockPos, CropAge, Event, World};

/// A world holding `state` at (1, 64, 1), as a `block_update` puts it there.
fn with(state: u32) -> World {
    let mut w = World::new();
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos: (1, 64, 1),
        state,
    }));
    w
}

fn first(kind: BlockKind) -> u32 {
    kind.info().map_or(0, |i| i.first_state)
}

const AT: BlockPos = BlockPos { x: 1, y: 64, z: 1 };

#[test]
fn wheat_counts_its_age_from_its_first_state() {
    let w = with(first(BlockKind::Wheat) + 3);
    assert_eq!(
        w.crop_age(AT),
        Some(CropAge {
            kind: BlockKind::Wheat,
            age: 3,
            max: 7,
        })
    );
    assert!(!w.crop_age(AT).is_some_and(CropAge::ripe));
    let ripe = with(first(BlockKind::Wheat) + 7);
    assert!(ripe.crop_age(AT).is_some_and(CropAge::ripe));
}

#[test]
fn beetroots_grow_to_three_and_carrots_and_potatoes_to_seven() {
    let b = with(first(BlockKind::Beetroots) + 3).crop_age(AT);
    assert_eq!(b.map(|c| (c.age, c.max)), Some((3, 3)));
    for kind in [BlockKind::Carrots, BlockKind::Potatoes] {
        let c = with(first(kind)).crop_age(AT);
        assert_eq!(c.map(|c| (c.kind, c.age, c.max)), Some((kind, 0, 7)));
    }
}

#[test]
fn no_age_for_other_blocks_or_unloaded_ground() {
    assert_eq!(with(first(BlockKind::Stone)).crop_age(AT), None);
    assert_eq!(World::new().crop_age(AT), None);
}
