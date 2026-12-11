//! #175: a bow shooter within `COVER_HELD_NEAR` is not left to a cover that "holds": behind a wall
//! with a skeleton 6 off the retreat goes on (and says so); with it 12 off the cover is what it
//! was and the defend is done in cover.

use data::{BlockKind, EntityKind};
use plan::defend::{COVER_HELD_NEAR, Defend, DefendStatus};
use plan::make::{Goals, SurvivalRules, Table};
use protocol::S2c;
use sim::{Config, Sim, flat_world};
use world::{Event, World};

const CONFIG: Config = Config {
    view_distance: 2,
    simulation_distance: 2,
    peaceful: true,
};

fn rules() -> SurvivalRules {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let goals: Goals = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    Table::new(&goals).unwrap().survival
}

/// The bot at (0.5, 64, 0.5); a stone wall three high along x = 3, z -6 to 6; a skeleton east of
/// the wall at `x`.
fn behind_a_wall(x: f64) -> World {
    let mut m = flat_world(3, 63).unwrap();
    for y in 64..=66 {
        for z in -6..=6 {
            m.set_block(3, y, z, BlockKind::Stone.info().unwrap().default_state)
                .unwrap();
        }
    }
    let mut w = bot::lockstep::run(Sim::new(CONFIG, m), "rs-ch", 1, 30, 20, |_, _| {
        physics::Controls::default()
    })
    .world;
    w.step(&Event::Packet(S2c::AddEntity {
        id: 9,
        uuid: [0; 16],
        kind: EntityKind::Skeleton.id(),
        x,
        y: 64.0,
        z: 0.5,
        velocity: [0.0; 3],
    }));
    w
}

#[test]
fn a_near_skeleton_keeps_the_retreat_going_behind_a_wall() {
    let r = rules();
    let w = behind_a_wall(6.5);
    let mut d = Defend::under_fire(&w, (9, EntityKind::Skeleton, 6.0), &r, 0);
    let (_, _, status) = d.step(&w, &r, 1);
    assert!(
        !matches!(status, DefendStatus::Done),
        "6 off: not done in cover"
    );
    assert!(
        d.notes.iter().any(|n| n.starts_with("cover not held")),
        "{:?}",
        d.notes
    );
}

#[test]
fn a_far_skeleton_leaves_the_cover_as_it_was() {
    let r = rules();
    let x = 0.5 + COVER_HELD_NEAR + 4.0;
    let w = behind_a_wall(x);
    let mut d = Defend::under_fire(&w, (9, EntityKind::Skeleton, x - 0.5), &r, 0);
    let (_, _, status) = d.step(&w, &r, 1);
    assert!(
        matches!(status, DefendStatus::Done),
        "12 off: in cover, done"
    );
    assert!(!d.notes.iter().any(|n| n.starts_with("cover not held")));
}
