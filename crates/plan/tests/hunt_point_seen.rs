//! docs/problems/seeds.md wall 3 on hand-built memory: the pearl hunt's point picked from the
//! warped forests seen (the column with the most warped signs less basalt signs), never a
//! coordinate measured on one world.

use data::BlockKind;
use memory::{Seen, sight};
use plan::pearls::seen_hunt_point;
use protocol::S2c;
use sim::nether::{NETHER, Stage, nether_type};
use world::{Event, World};

fn load(at: [f64; 3]) -> World {
    let model = Stage::over((-8, 8), (-8, 8), 57, 70).build().unwrap();
    let mut w = World::new();
    w.step(&Event::Packet(S2c::Login {
        entity_id: 1,
        view_distance: 8,
        simulation_distance: 3,
        dimension_type: nether_type(),
        dimension: NETHER.to_owned(),
        game_type: 0,
    }));
    for ((x, z), c) in &model.columns {
        w.step(&Event::Packet(S2c::LevelChunkWithLight {
            x: *x,
            z: *z,
            column: c.column.clone(),
        }));
    }
    w.step(&Event::Packet(S2c::PlayerPosition {
        teleport_id: 1,
        x: at[0],
        y: at[1],
        z: at[2],
        yaw: 0.0,
        pitch: 0.0,
        flags: 0,
    }));
    w
}

/// `n` cells of `kind` seen with an open face in chunk column (cx, 0), at height `y`.
fn signs(w: &mut World, cx: i32, y: i32, kind: BlockKind, n: i32) {
    let air = Some(BlockKind::Air.info().unwrap().default_state);
    let state = kind.info().unwrap().default_state;
    for i in 0..n {
        let pos = (cx * 16 + i % 16, y, i / 16);
        let seen = Seen::check(NETHER, pos, state, [air; 6], Some(sight::Source::Walked)).unwrap();
        w.memory.record_sign(&seen);
    }
}

#[test]
fn no_forest_seen_no_point() {
    let w = load([0.5, 58.0, 0.5]);
    assert_eq!(seen_hunt_point(&w, (0, 58, 0)), None);
}

/// Two forests: the one with more warped signs, though farther, is the hunt's point.
#[test]
fn the_forest_with_most_warped_signs_is_the_point() {
    let mut w = load([0.5, 58.0, 0.5]);
    signs(&mut w, 0, 40, BlockKind::WarpedNylium, 12);
    signs(&mut w, 5, 40, BlockKind::WarpedNylium, 40);
    assert_eq!(w.memory.forests().len(), 2);
    let (c, score, warped) = seen_hunt_point(&w, (0, 58, 0)).unwrap();
    assert_eq!((c, score, warped), ([88, 8], 40, 40));
}

/// Delta ground counts against a forest (magma cubes): the cleaner forest wins.
#[test]
fn basalt_counts_against_a_forest() {
    let mut w = load([0.5, 58.0, 0.5]);
    signs(&mut w, 0, 40, BlockKind::WarpedNylium, 20);
    signs(&mut w, 5, 40, BlockKind::WarpedNylium, 40);
    signs(&mut w, 5, 45, BlockKind::Basalt, 30);
    assert_eq!(w.memory.biome_signs_in_column(5, 0).basalt, 30);
    let (c, ..) = seen_hunt_point(&w, (0, 58, 0)).unwrap();
    assert_eq!(c, [8, 8]);
}

/// Equal forests: the nearer one.
#[test]
fn a_tie_goes_to_the_nearer_forest() {
    let mut w = load([0.5, 58.0, 0.5]);
    signs(&mut w, 5, 40, BlockKind::WarpedNylium, 20);
    signs(&mut w, 1, 40, BlockKind::WarpedNylium, 20);
    let (c, ..) = seen_hunt_point(&w, (0, 58, 0)).unwrap();
    assert_eq!(c, [24, 8]);
}
