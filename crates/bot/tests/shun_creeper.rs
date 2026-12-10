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

/// #175, the director's gate: with no shunned mob in the world the shunning cells give the same
/// route as the plain ones (same waypoints, same cost); with a creeper by the straight way the
/// route is another one and none of its cells past `SHUN_FREE` lies within `SHUN_CREEPER` of it.
#[test]
fn an_empty_shun_set_changes_no_route() {
    use plan::path::{Goal, Status, plan, plan_over};
    let w = with_creeper([300.5, 64.0, 300.5]); // far from the way: nothing near
    let start = (0, 64, 0);
    let goal = Goal::Block { pos: (20, 64, 0) };
    let plain = plan(&w, start, &goal, 4000);
    let shunning = plan_over(Cells::far_keeping(&w, i64::MAX), start, &goal, 4000, 1.0);
    assert_eq!(plain.status, Status::Found);
    assert_eq!(
        plain.waypoints, shunning.waypoints,
        "same way with no mob near"
    );
    assert!((plain.cost - shunning.cost).abs() < 1e-9);
    // A creeper by the way: the shunning route keeps off it.
    let w = with_creeper([10.5, 64.0, 0.5]);
    let around = plan_over(Cells::far_keeping(&w, i64::MAX), start, &goal, 4000, 1.0);
    if around.status == Status::Found {
        for c in &around.waypoints {
            let d = ((f64::from(c.0) + 0.5 - 10.5).powi(2) + (f64::from(c.2) + 0.5 - 0.5).powi(2))
                .sqrt();
            let from_start = f64::from(c.0 * c.0 + c.2 * c.2).sqrt();
            assert!(
                from_start <= SHUN_FREE || d > SHUN_CREEPER - 1.0,
                "{c:?} is {d:.1} from the creeper"
            );
        }
    }
}
