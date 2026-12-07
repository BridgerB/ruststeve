//! fx-stall (#197): a placing in a pocket dug in sand makes its room by digging a wall the sand
//! over it falls into, again, until the column is open; never `NoRoom` at once. Hand-built worlds.

use std::sync::Arc;

use data::BlockKind;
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

/// Stone from y 0 to 63, air over it, 7 by 7 chunk columns round the origin; the feet at
/// (0, 20, 0) in a carved cell.
fn world() -> World {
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
    for x in -3..=3 {
        for z in -3..=3 {
            w.step(&Event::Packet(S2c::LevelChunkWithLight {
                x,
                z,
                column: Arc::clone(&col),
            }));
        }
    }
    let pos = [0.5, 20.0, 0.5];
    w.body = Some(physics::Body {
        pos,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(pos);
    carve(&mut w, (0, 20, 0));
    carve(&mut w, (0, 21, 0));
    w
}

fn set(w: &mut World, (x, y, z): (i32, i32, i32), k: BlockKind) {
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos: (x, y, z),
        state: state(k),
    }));
}

fn carve(w: &mut World, c: (i32, i32, i32)) {
    set(w, c, BlockKind::Air);
}

/// Race 47695350599's rs-l01-b03 dug in for the night at (-109, 62, 56): sand at y 62 to 64 round
/// the shaft, sandstone under, a log over the head (why probe 47774992803). Its table's place
/// failed `NoRoom` 819 times, every wall refused for the sand over it.
fn sand_pocket() -> World {
    let mut w = world();
    for x in -1..=1 {
        for z in -1..=1 {
            for y in 62..=64 {
                set(&mut w, (x, y, z), BlockKind::Sand);
            }
        }
    }
    carve(&mut w, (0, 62, 0));
    carve(&mut w, (0, 63, 0));
    set(&mut w, (0, 64, 0), BlockKind::OakLog);
    let pos = [0.5, 62.0, 0.5];
    w.body = Some(physics::Body {
        pos,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(pos);
    w.inventory
        .slots
        .insert(36, (data::ItemKind::CraftingTable, 1));
    w.held = 0;
    w
}

#[test]
fn a_table_in_a_sand_pocket_digs_its_room_under_the_falling_sand() {
    let w = sand_pocket();
    let mut p = plan::place::Place::new(BlockKind::CraftingTable, 100).unwrap();
    let (_, status) = p.step(&w, 100);
    assert_eq!(status, plan::place::PlaceStatus::Running);
    assert!(p.clearing.is_some(), "a wall under sand is dug: {p:?}");
    assert_eq!((p.falling_digs, p.cleared), (1, 0));
    // Its digs spent: `NoRoom`, as before.
    let mut p = plan::place::Place::new(BlockKind::CraftingTable, 100).unwrap();
    p.falling_digs = plan::place::MAX_FALLING_DIGS;
    let (_, status) = p.step(&w, 100);
    assert_eq!(
        status,
        plan::place::PlaceStatus::Failed(plan::place::PlaceFailure::NoRoom)
    );
}

/// With the sand dug out of one wall's column, the table goes in the opened cell on the
/// sandstone (here stone) under it.
#[test]
fn the_opened_wall_takes_the_table() {
    let mut w = sand_pocket();
    carve(&mut w, (1, 62, 0));
    carve(&mut w, (1, 63, 0));
    carve(&mut w, (1, 64, 0));
    let mut p = plan::place::Place::new(BlockKind::CraftingTable, 100).unwrap();
    let (act, status) = p.step(&w, 100);
    assert_eq!(status, plan::place::PlaceStatus::Running);
    assert!(
        matches!(act, Some(world::Act::UseOn { pos, face: 1 }) if (pos.x, pos.y, pos.z) == (1, 61, 0)),
        "{act:?}"
    );
}
