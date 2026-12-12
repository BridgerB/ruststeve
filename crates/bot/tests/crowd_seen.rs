//! #171: three zombies in view are a crowd the walk keeps clear of; two are not, and then every
//! route is the plain one.

use data::EntityKind;
use plan::path::{Cells, Goal, Status, plan, plan_over};
use plan::shot::{CROWD_MOB_RADIUS, crowd_seen};
use protocol::S2c;
use sim::{Config, Sim, flat_world};
use world::{Event, World};

const CONFIG: Config = Config {
    view_distance: 2,
    simulation_distance: 2,
    peaceful: true,
};

fn with_zombies(at: &[[f64; 3]]) -> World {
    let mut w = bot::lockstep::run(
        Sim::new(CONFIG, flat_world(2, 63).unwrap()),
        "rs-cs",
        1,
        30,
        20,
        |_, _| physics::Controls::default(),
    )
    .world;
    for (i, p) in at.iter().enumerate() {
        w.step(&Event::Packet(S2c::AddEntity {
            id: 50 + i32::try_from(i).unwrap(),
            uuid: [0; 16],
            kind: EntityKind::Zombie.id(),
            x: p[0],
            y: p[1],
            z: p[2],
            velocity: [0.0; 3],
        }));
    }
    w
}

#[test]
fn three_zombies_are_a_crowd_and_two_are_not() {
    let three = with_zombies(&[[8.5, 64.0, 0.5], [9.5, 64.0, 2.5], [10.5, 64.0, -1.5]]);
    assert_eq!(crowd_seen(&three).len(), 3);
    let two = with_zombies(&[[8.5, 64.0, 0.5], [9.5, 64.0, 2.5]]);
    assert!(crowd_seen(&two).is_empty());
}

#[test]
fn with_no_crowd_the_route_is_the_plain_one_and_with_one_it_keeps_clear() {
    let two = with_zombies(&[[8.5, 64.0, 0.5], [9.5, 64.0, 2.5]]);
    let start = plan::path::feet_cell(two.body.unwrap().pos);
    let goal = Goal::Block {
        pos: (start.0 + 16, start.1, start.2),
    };
    let plain = plan(&two, start, &goal, 4000);
    let none = plan_over(
        Cells::new(&two).shunning_mobs(&crowd_seen(&two), CROWD_MOB_RADIUS),
        start,
        &goal,
        4000,
        1.0,
    );
    assert_eq!(plain.status, Status::Found);
    assert_eq!(plain.waypoints, none.waypoints, "no crowd: the plain way");
    // Three zombies on the straight way: the cells by them are shunned.
    let three = with_zombies(&[[8.5, 64.0, 0.5], [9.5, 64.0, 2.5], [10.5, 64.0, -1.5]]);
    let cells = Cells::new(&three).shunning_mobs(&crowd_seen(&three), CROWD_MOB_RADIUS);
    assert!(cells.shunned((start.0 + 8, start.1, start.2), start));
    assert!(!cells.shunned((start.0 - 8, start.1, start.2), start));
}
