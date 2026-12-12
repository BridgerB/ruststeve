//! #175: the cells where a bow shooter's arrows hit the bot are learned at runtime and kept clear
//! of by a walk's route; with none remembered the route is the plain one (the director's gate).

use data::EntityKind;
use plan::path::{Cells, Goal, Status, plan, plan_over};
use plan::shot::{SHOT_MEMORY_TICKS, SHOT_RADIUS, bands};
use plan::{Aim, Plan};
use sim::{Config, Sim, flat_world};
use world::{Hit, World};

const CONFIG: Config = Config {
    view_distance: 2,
    simulation_distance: 2,
    peaceful: true,
};

fn flat() -> World {
    bot::lockstep::run(
        Sim::new(CONFIG, flat_world(2, 63).unwrap()),
        "rs-shot",
        1,
        30,
        20,
        |_, _| physics::Controls::default(),
    )
    .world
}

fn arrow(at_tick: u64, cause: EntityKind) -> Hit {
    Hit {
        at_tick,
        damage_type: "arrow".into(),
        cause: Some(cause),
        direct: None,
    }
}

#[test]
fn an_arrow_from_a_skeleton_is_remembered_and_forgotten() {
    let mut w = flat();
    let mut p = Plan::new(Aim::Hold);
    let t = w.session.server_ticks + 1;
    w.hits.push(arrow(t, EntityKind::Skeleton));
    p.learn_shots(&w, t);
    assert_eq!(p.shot_cells.len(), 1, "one cell for the arrow");
    // The same hit read again, and a second arrow in the same place: no new cell.
    p.learn_shots(&w, t + 1);
    w.hits.push(arrow(t + 5, EntityKind::Skeleton));
    p.learn_shots(&w, t + 5);
    assert_eq!(p.shot_cells.len(), 1);
    assert_eq!(p.shot_cells[0].1, t + 5, "renewed");
    // A zombie's blow is not an arrow.
    let mut q = Plan::new(Aim::Hold);
    let mut w2 = flat();
    w2.hits.push(Hit {
        at_tick: t,
        damage_type: "mob_attack".into(),
        cause: Some(EntityKind::Zombie),
        direct: Some(EntityKind::Zombie),
    });
    q.learn_shots(&w2, t);
    assert!(q.shot_cells.is_empty());
    // Past its memory it is dropped.
    p.learn_shots(&w, t + 5 + SHOT_MEMORY_TICKS);
    assert!(p.shot_cells.is_empty());
}

#[test]
fn the_band_is_not_shunned_from_inside_it_and_an_empty_one_changes_no_route() {
    let w = flat();
    let body = w.body.unwrap();
    let feet = plan::path::feet_cell(body.pos);
    // The feet are inside the band: nothing shunned from here.
    assert!(bands(&w, &[(feet.0 + 3, feet.1, feet.2)]).is_empty());
    // Far from it: kept.
    let far = (feet.0 + 40, feet.1, feet.2);
    assert_eq!(bands(&w, &[far]), vec![far]);

    let start = feet;
    let goal = Goal::Block {
        pos: (feet.0 + 12, feet.1, feet.2),
    };
    let plain = plan(&w, start, &goal, 4000);
    let none = plan_over(
        Cells::new(&w).shunning(&[], SHOT_RADIUS),
        start,
        &goal,
        4000,
        1.0,
    );
    assert_eq!(plain.status, Status::Found);
    assert_eq!(
        plain.waypoints, none.waypoints,
        "an empty band: the plain way"
    );
    assert!((plain.cost - none.cost).abs() < 1e-9);

    // A band on the way: its cells are shunned, past the start's free ring.
    let band = [(feet.0 + 8, feet.1, feet.2)];
    let cells = Cells::new(&w).shunning(&band, SHOT_RADIUS);
    assert!(cells.shunned((feet.0 + 9, feet.1, feet.2), start));
    assert!(!cells.shunned((feet.0 - 9, feet.1, feet.2 + 9), start));
    let around = plan_over(cells, start, &goal, 4000, 1.0);
    if around.status == Status::Found {
        for c in &around.waypoints {
            let from_start = f64::from((c.0 - start.0).pow(2) + (c.2 - start.2).pow(2)).sqrt();
            let d = f64::from((c.0 - band[0].0).pow(2) + (c.2 - band[0].2).pow(2)).sqrt();
            assert!(
                from_start <= plan::path::SHUN_FREE || d > SHOT_RADIUS - 1.5,
                "{c:?}"
            );
        }
    }
}
