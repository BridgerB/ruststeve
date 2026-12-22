//! The water box (three-arm armour race, runs 51057100390 rs-l03-b00 and 51029833364
//! rs-l00-b00), on a hand-built overworld: a bot in rock under a lake, water two cells over its
//! feet on every side. A dry stair up is refused on every heading, and so is a level step at the
//! feet's height; one cell lower a dry level tunnel has rock over its cut and is cut.

use std::sync::Arc;

use data::BlockKind;
use plan::stairs::{Stairs, StairsFailure, StairsStatus};
use plan::{shaft_cell_ok, shaft_cell_ok_laid};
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

/// Stone to y 63 with a sheet of water at y 58 from 3 to 13 on both axes, but for the cell over
/// the head at (8, 58, 8). The feet's column (8, feet..=57, 8) is open.
fn under_the_lake(feet: i32) -> World {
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
    for x in 3..=13 {
        for z in 3..=13 {
            if (x, z) != (8, 8) {
                w.step(&Event::Packet(S2c::BlockUpdate {
                    pos: (x, 58, z),
                    state: state(BlockKind::Water),
                }));
            }
        }
    }
    for y in feet..=57 {
        w.step(&Event::Packet(S2c::BlockUpdate {
            pos: (8, y, 8),
            state: state(BlockKind::Air),
        }));
    }
    let pos = [8.5, f64::from(feet), 8.5];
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
fn a_dry_stair_up_under_the_lake_is_boxed_on_every_heading() {
    let w = under_the_lake(56);
    let mut s = Stairs::up((1, 0), 0);
    s.dry = true;
    let (_, _, status) = s.step(&w, 0);
    assert_eq!(status, StairsStatus::Failed(StairsFailure::Boxed));
    assert!(s.water_refusals() >= 4, "{:?}", s.refusals);
}

#[test]
fn a_dry_level_tunnel_at_the_feets_height_is_boxed_too() {
    let w = under_the_lake(56);
    let mut s = Stairs::level((1, 0), 0);
    s.dry = true;
    let (_, _, status) = s.step(&w, 0);
    assert_eq!(status, StairsStatus::Failed(StairsFailure::Boxed));
}

#[test]
fn one_cell_lower_the_dry_level_tunnel_is_cut() {
    let w = under_the_lake(55);
    let mut s = Stairs::level((1, 0), 0);
    s.dry = true;
    let (_, _, status) = s.step(&w, 0);
    assert_eq!(status, StairsStatus::Running, "{:?}", s.refusals);
    assert_eq!(s.water_refusals(), 0, "{:?}", s.refusals);
    assert_eq!(s.dig.as_ref().map(|d| d.target.0), Some(9));
}

#[test]
fn the_boxed_shaft_takes_a_laid_floor_only_with_the_switch() {
    use BlockKind as K;
    assert!(!shaft_cell_ok(Some(K::Cobblestone), Some(K::Stone), 0));
    assert!(!shaft_cell_ok_laid(
        Some(K::Cobblestone),
        Some(K::Stone),
        0,
        false
    ));
    assert!(shaft_cell_ok_laid(
        Some(K::Cobblestone),
        Some(K::Stone),
        0,
        true
    ));
    assert!(shaft_cell_ok_laid(
        Some(K::CobbledDeepslate),
        Some(K::Air),
        2,
        true
    ));
    assert!(
        !shaft_cell_ok_laid(Some(K::Cobblestone), Some(K::Water), 0, true),
        "never over water"
    );
    assert!(!shaft_cell_ok_laid(Some(K::Dirt), Some(K::Stone), 0, true));
    assert!(shaft_cell_ok_laid(Some(K::Stone), Some(K::Stone), 0, true));
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let goals: plan::make::Goals = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let table = plan::make::Table::new(&goals).unwrap();
    assert!(
        table.survival.boxed_tunnels > 0,
        "the file has the switch on"
    );
}
