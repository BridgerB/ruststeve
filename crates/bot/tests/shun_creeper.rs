//! #175: a route keeps clear of a creeper (`path::SHUN_CREEPER`), as it does a skeleton; the cells
//! near the start stay free so a bot beside one still has a way off.

use data::EntityKind;
use plan::path::{Cells, SHUN_CREEPER, SHUN_FREE, shun_radius};
use sim::{Config, Sim, flat_world};
use world::{Event, World};

const CONFIG: Config = Config {
    view_distance: 2,
    simulation_distance: 2,
    peaceful: true,
};

fn with_creeper(at: [f64; 3]) -> World {
    let mut w = bot::lockstep::run(
        Sim::new(CONFIG, flat_world(2, 63).unwrap()),
        "rs-shun",
        1,
        30,
        20,
        |_, _| physics::Controls::default(),
    )
    .world;
    w.step(&Event::Packet(protocol::S2c::AddEntity {
        id: 99,
        uuid: [0; 16],
        kind: EntityKind::Creeper.id(),
        x: at[0],
        y: at[1],
        z: at[2],
        velocity: [0.0; 3],
    }));
    w
}

#[test]
fn a_route_keeps_clear_of_a_creeper() {
    assert_eq!(shun_radius(EntityKind::Creeper), Some(SHUN_CREEPER));
    let w = with_creeper([12.5, 64.0, 0.5]);
    let cells = Cells::far(&w);
    let start = (0, 64, 0);
    assert!(cells.shunned((8, 64, 0), start), "4.5 from the creeper");
    assert!(!cells.shunned((-8, 64, 0), start), "20 from it");
    // Within SHUN_FREE of the start the rule is off, whatever stands near.
    let near = with_creeper([2.5, 64.0, 0.5]);
    assert!(!Cells::far(&near).shunned((3, 64, 0), start));
    assert!(SHUN_FREE > 0.0);
}
