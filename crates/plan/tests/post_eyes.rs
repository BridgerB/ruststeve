//! #219 (blaze fire at the spawner): the fight does not walk onto a deck that more than
//! `defend::POST_EYES` shooters see. Race 48972427419 lane 4 b12 rested out of sight of 8
//! shooters, healed to 17.2, was walked back to the post under the same 8 and died 460 ticks
//! later; race 49041659963's blaze fire deaths stood by the deck with 4 to 6 shooters seeing them.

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

/// Nether bricks up to y 64 over chunks -4 to 4 of the Nether, open air over them, a spawner at
/// (6, 64, 0); the bot at (0.5, 64, 0.5), off the deck.
fn by_the_spawner() -> World {
    let mut sections: Vec<Section> = (0..4).map(|_| section(BlockKind::NetherBricks)).collect();
    sections.extend(std::iter::repeat_n(section(BlockKind::Air), 12));
    let col = Arc::new(Column { min_y: 0, sections });
    let mut w = World::new();
    w.step(&Event::Packet(S2c::Login {
        entity_id: 1,
        view_distance: 8,
        simulation_distance: 3,
        dimension_type: 0,
        dimension: "minecraft:the_nether".to_owned(),
        game_type: 0,
    }));
    for x in -4..=4 {
        for z in -4..=4 {
            w.step(&Event::Packet(S2c::LevelChunkWithLight {
                x,
                z,
                column: Arc::clone(&col),
            }));
        }
    }
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos: (6, 64, 0),
        state: state(BlockKind::Spawner),
    }));
    let pos = [0.5, 64.0, 0.5];
    w.body = Some(physics::Body {
        pos,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(pos);
    w.player.health = Some(20.0);
    w
}

/// Blazes hovering over the deck, in the open: each sees every deck cell.
fn blazes(w: &mut World, at: &[[f64; 3]]) {
    for (i, p) in at.iter().enumerate() {
        w.step(&Event::Packet(S2c::AddEntity {
            id: 40 + i as i32,
            uuid: [0; 16],
            kind: data::EntityKind::Blaze.id(),
            x: p[0],
            y: p[1],
            z: p[2],
            velocity: [0.0; 3],
        }));
    }
}

const OVER: [[f64; 3]; 3] = [[6.5, 70.0, 6.5], [6.5, 70.0, -5.5], [12.5, 70.0, 0.5]];

#[test]
fn a_deck_two_shooters_see_is_still_the_post() {
    let mut w = by_the_spawner();
    blazes(&mut w, &OVER[..2]);
    let eyes = plan::cover::shooters(&w);
    assert_eq!(eyes.len(), 2);
    let (open, fewest) = plan::defend::open_post_cells(&w, (6, 64, 0), w.body.unwrap().pos, &eyes);
    assert!(!open.is_empty(), "{fewest:?}");
    assert_eq!(fewest, Some(2));
}

#[test]
fn a_deck_three_shooters_see_is_no_post() {
    let mut w = by_the_spawner();
    blazes(&mut w, &OVER);
    let eyes = plan::cover::shooters(&w);
    assert_eq!(eyes.len(), 3);
    let all = plan::defend::post_cells(&w, (6, 64, 0), w.body.unwrap().pos);
    assert!(!all.is_empty());
    let (open, fewest) = plan::defend::open_post_cells(&w, (6, 64, 0), w.body.unwrap().pos, &eyes);
    assert!(open.is_empty(), "{open:?}");
    assert_eq!(fewest, Some(3));
}

#[test]
fn a_shooter_behind_a_wall_does_not_count() {
    let mut w = by_the_spawner();
    // A third blaze east of the deck behind a brick wall from y 64 to y 75.
    for y in 64..=75 {
        for z in -6..=6 {
            w.step(&Event::Packet(S2c::BlockUpdate {
                pos: (10, y, z),
                state: state(BlockKind::NetherBricks),
            }));
        }
    }
    // One call: `blazes` numbers its entities from 40.
    blazes(&mut w, &[OVER[0], OVER[1], [13.5, 65.0, 0.5]]);
    let eyes = plan::cover::shooters(&w);
    assert_eq!(eyes.len(), 3);
    let (open, _) = plan::defend::open_post_cells(&w, (6, 64, 0), w.body.unwrap().pos, &eyes);
    assert!(!open.is_empty());
}
