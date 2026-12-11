//! Issue 326: the water escape's walk to a bank refuses a ledge on the way, on a hand-built
//! world: a flat floor at y 63 with a pit cut in the column east of the bot.

use data::BlockKind;
use plan::escape::ledge_ahead;
use sim::{Config, Sim, flat_world};
use world::World;

const CONFIG: Config = Config {
    view_distance: 2,
    simulation_distance: 2,
    peaceful: true,
};

fn state(k: BlockKind) -> u32 {
    k.info().unwrap().default_state
}

/// The bot at (0.5, 64, 0.5); the columns x 1 and 2 at z 0 dug out from y 40 up.
fn pit() -> World {
    let mut m = flat_world(2, 63).unwrap();
    for x in 1..=2 {
        for y in 40..=63 {
            m.set_block(x, y, 0, state(BlockKind::Air)).unwrap();
        }
    }
    bot::lockstep::run(Sim::new(CONFIG, m), "rs-ledge", 1, 30, 20, |_, _| {
        physics::Controls::default()
    })
    .world
}

/// East is yaw -90 (forward is (-sin, cos)): the pit lies on the way; west and south do not.
#[test]
fn a_pit_ahead_is_a_ledge_and_a_floor_is_not() {
    let w = pit();
    let pos = [0.5, 64.0, 0.5];
    assert!(ledge_ahead(&w, pos, -90.0), "east: the pit");
    assert!(!ledge_ahead(&w, pos, 90.0), "west: the floor");
    assert!(!ledge_ahead(&w, pos, 0.0), "south: the floor");
}

/// Water under the way is no ledge: a fall into it costs nothing.
#[test]
fn water_under_the_way_is_no_ledge() {
    let mut m = flat_world(2, 63).unwrap();
    for x in 1..=2 {
        for y in 40..=63 {
            let k = if y >= 61 {
                BlockKind::Water
            } else {
                BlockKind::Air
            };
            m.set_block(x, y, 0, state(k)).unwrap();
        }
    }
    let w = bot::lockstep::run(Sim::new(CONFIG, m), "rs-ledge", 1, 30, 20, |_, _| {
        physics::Controls::default()
    })
    .world;
    assert!(!ledge_ahead(&w, [0.5, 64.0, 0.5], -90.0));
}
