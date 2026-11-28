//! Issue 82: gold goes through memory's shared seen rule, with no check of its own
//! (`memory::BARTER_WATCHED` only widens `memory::watched`). A nether gold ore beside a sealed air
//! pocket (air enclosed by rock on every side, never seen or walked) must never enter memory.
//! Today's rule counts any air neighbour as a face, so this fails until gen-xray's seen rule (eye
//! sight plus walked cells) stacks: docs/problems/barter.md wall 2.

use std::sync::Arc;

use data::BlockKind;
use protocol::S2c;
use protocol::chunk::{Column, Paletted, Section, block_index};
use world::{Event, World};

fn state(kind: BlockKind) -> u32 {
    kind.info().map(|i| i.default_state).unwrap()
}

#[test]
#[ignore = "barter.md wall 2: sealed-pocket faces count until gen-xray's seen rule stacks"]
fn a_gold_ore_beside_a_sealed_pocket_is_never_remembered() {
    let (rack, ore, air) = (
        state(BlockKind::Netherrack),
        state(BlockKind::NetherGoldOre),
        state(BlockKind::Air),
    );
    // One section of netherrack (y 0 to 15 of a column from y 0), the ore at (5, 10, 5) and a
    // one-cell air pocket over it at (5, 11, 5): every other neighbour of both is netherrack.
    let mut cells = vec![rack; 4096];
    cells[block_index(5, 10, 5)] = ore;
    cells[block_index(5, 11, 5)] = air;
    let solid = Section {
        block_count: 4096,
        fluid_count: 0,
        blocks: Paletted::Single(rack),
        biomes: Paletted::Single(0),
    };
    let pocket = Section {
        block_count: 4095,
        fluid_count: 0,
        blocks: Paletted::pack(&cells, 4),
        biomes: Paletted::Single(0),
    };
    let mut sections = vec![solid; 8];
    sections[0] = pocket;
    let mut w = World::new();
    w.step(&Event::Packet(S2c::Login {
        entity_id: 1,
        view_distance: 8,
        simulation_distance: 3,
        dimension_type: 0,
        dimension: "minecraft:the_nether".to_owned(),
        game_type: 0,
    }));
    w.step(&Event::Packet(S2c::LevelChunkWithLight {
        x: 0,
        z: 0,
        column: Arc::new(Column { min_y: 0, sections }),
    }));
    assert!(
        w.memory
            .latest("minecraft:the_nether", (5, 10, 5))
            .is_none(),
        "a gold ore whose only air is a sealed pocket is X-ray"
    );
}
