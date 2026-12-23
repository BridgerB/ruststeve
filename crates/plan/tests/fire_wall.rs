//! docs/problems/under-fire.md wall 9, on a hand-built overworld: under fire, cover is made where
//! the bot stands. `cover::wall_block` gives the block that closes a shooter's line on the body,
//! then the next line's, and nothing once no line is open. Of 34 overworld arrow deaths in 672
//! from-spawn bots, 21 had walked to cover in their last 600 ticks and died anyway.

use std::sync::Arc;

use data::BlockKind;
use plan::cover::{seen_body, wall_block};
use plan::make::{Goals, Table};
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

/// Stone to y 63 and open air over it: a plain.
fn plain() -> World {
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
    w
}

fn put(w: &mut World, pos: (i32, i32, i32), k: BlockKind) {
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos,
        state: state(k),
    }));
}

/// The bot stands on the plain at (8, 64, 8); the shooter's eye is six blocks north of it.
const BOT: [f64; 3] = [8.5, 64.0, 8.5];
const EYE: [f64; 3] = [8.5, 65.6, 2.5];

#[test]
fn the_first_block_goes_on_the_floor_between_the_bot_and_the_shooter() {
    let w = plain();
    assert!(seen_body(&w, &[EYE], BOT));
    let (cell, click, face) = wall_block(&w, &[EYE], BOT, true).expect("a line is open");
    // The cell north of the feet, clicked onto the floor's top: the head's cell beside it has
    // nothing to click until this one stands.
    assert_eq!(cell, (8, 64, 7));
    assert_eq!((click, face), ((8, 63, 7), 1));
}

#[test]
fn two_blocks_close_one_shooters_lines_and_then_there_is_none() {
    let mut w = plain();
    let mut placed = Vec::new();
    while let Some((cell, _, _)) = wall_block(&w, &[EYE], BOT, true) {
        assert!(
            placed.len() < 2,
            "a third block asked for: {placed:?} then {cell:?}"
        );
        put(&mut w, cell, BlockKind::Cobblestone);
        placed.push(cell);
    }
    assert_eq!(placed, vec![(8, 64, 7), (8, 65, 7)]);
    assert!(!seen_body(&w, &[EYE], BOT));
}

#[test]
fn a_second_shooter_from_the_side_gets_its_own_wall() {
    let mut w = plain();
    let east = [14.5, 65.6, 8.5];
    let mut placed = Vec::new();
    while let Some((cell, _, _)) = wall_block(&w, &[EYE, east], BOT, true) {
        assert!(placed.len() < 4, "more than two a shooter: {placed:?}");
        put(&mut w, cell, BlockKind::Cobblestone);
        placed.push(cell);
    }
    assert!(
        placed.contains(&(8, 65, 7)) && placed.contains(&(9, 65, 8)),
        "{placed:?}"
    );
    assert!(!seen_body(&w, &[EYE, east], BOT));
}

#[test]
fn behind_rock_already_nothing_is_placed() {
    let mut w = plain();
    put(&mut w, (8, 64, 5), BlockKind::Stone);
    put(&mut w, (8, 65, 5), BlockKind::Stone);
    put(&mut w, (8, 66, 5), BlockKind::Stone);
    assert_eq!(wall_block(&w, &[EYE], BOT, true), None);
}

#[test]
fn the_rule_is_on_in_the_goals() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let goals: Goals = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert_eq!(Table::new(&goals).unwrap().survival.fire_wall_blocks, 6);
}

/// Behind the wall the bot eats once if it can, then tunnels level away from the shooter on the
/// axis they are further apart on; under the open sky there is no tunnel.
#[test]
fn behind_the_wall_a_meal_then_a_tunnel_away_from_the_shooter() {
    use plan::defend::{WallNext, away_heading, wall_next};
    let feet = (8, 40, 8);
    let north = (8, 40, 2);
    assert_eq!(away_heading(feet, north), (0, 1));
    assert_eq!(away_heading(feet, (20, 44, 6)), (-1, 0));
    assert_eq!(away_heading(feet, (-3, 40, 12)), (1, 0));
    assert_eq!(away_heading(feet, (8, 46, 8)), (1, 0));
    assert_eq!(wall_next(feet, north, true, false, false), WallNext::Eat);
    assert_eq!(wall_next(feet, north, true, false, true), WallNext::Eat);
    assert_eq!(
        wall_next(feet, north, true, true, false),
        WallNext::Tunnel((0, 1))
    );
    assert_eq!(
        wall_next(feet, north, false, false, false),
        WallNext::Tunnel((0, 1))
    );
    assert_eq!(wall_next(feet, north, false, false, true), WallNext::Open);
}
