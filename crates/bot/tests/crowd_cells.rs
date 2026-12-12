//! #171: four melee blows in 100 ticks make the feet cell a crowd cell (learned at runtime); a
//! target near it is refused and a walk keeps clear of it, until its memory runs out.

use data::EntityKind;
use plan::shot::{CROWD_BLOWS, CROWD_REFUSE, SHOT_MEMORY_TICKS};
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
        "rs-crowd",
        1,
        30,
        20,
        |_, _| physics::Controls::default(),
    )
    .world
}

fn blow(at_tick: u64) -> Hit {
    Hit {
        at_tick,
        damage_type: "mob_attack".into(),
        cause: Some(EntityKind::Zombie),
        direct: Some(EntityKind::Zombie),
    }
}

#[test]
fn a_crowd_of_blows_is_remembered_refuses_targets_and_is_forgotten() {
    let mut w = flat();
    let t = w.session.server_ticks + 1;
    let feet = plan::path::feet_cell(w.body.unwrap().pos);
    let mut p = Plan::new(Aim::Hold);
    // Three blows are a duel's, not a crowd.
    for i in 0..(CROWD_BLOWS as u64 - 1) {
        w.hits.push(blow(t + i));
    }
    p.learn_crowd(&w, t + 5);
    assert!(p.crowd_cells.is_empty(), "{:?}", p.crowd_cells);
    // The fourth makes one cell, noted once; more blows only renew it.
    w.hits.push(blow(t + 6));
    p.learn_crowd(&w, t + 7);
    assert_eq!(p.crowd_cells.len(), 1);
    p.learn_crowd(&w, t + 8);
    assert_eq!(p.crowd_cells.len(), 1);
    assert_eq!(
        p.events
            .iter()
            .filter(|e| e.what.starts_with("crowd hurt here"))
            .count(),
        1
    );
    // A target near it is refused; one far off is not.
    let near = (feet.0 + 3, feet.1, feet.2);
    let far = (feet.0 + CROWD_REFUSE as i32 + 20, feet.1, feet.2);
    assert!(p.refused_now(near, t + 10));
    assert!(!p.refused_now(far, t + 10));
    // Its memory ends 6000 ticks after the last blow.
    p.learn_crowd(&w, t + 8 + SHOT_MEMORY_TICKS);
    assert!(p.crowd_cells.is_empty());
    assert!(!p.refused_now(near, t + 8 + SHOT_MEMORY_TICKS));
}
