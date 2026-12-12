//! #173: no dig-in is begun with a melee foe already in reach (a shaft block takes longer than a
//! zombie's blow: race 48798871521 lane 1 died in 60 ticks); the retreat goes on instead (never a
//! swing under the danger line). A foe a step off still gets the dig-in as before.

use data::EntityKind;
use plan::defend::{DIG_IN_REACH, Defend, Stance};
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

/// The bot at (0.5, 64, 0.5), 6 health, a zombie `gap` blocks east.
fn with_zombie(gap: f64) -> World {
    let mut w = bot::lockstep::run(
        Sim::new(CONFIG, flat_world(2, 63).unwrap()),
        "rs-dig",
        1,
        30,
        20,
        |_, _| physics::Controls::default(),
    )
    .world;
    w.player.health = Some(6.0);
    w.step(&Event::Packet(S2c::AddEntity {
        id: 7,
        uuid: [0; 16],
        kind: EntityKind::Zombie.id(),
        x: 0.5 + gap,
        y: 64.0,
        z: 0.5,
        velocity: [0.0; 3],
    }));
    w
}

#[test]
fn a_zombie_in_reach_gets_no_dig_in() {
    let r = rules();
    let w = with_zombie(1.0);
    let tick = w.session.server_ticks + 1;
    let mut d = Defend::new(&w, 7, EntityKind::Zombie, &r, 0);
    d.stance = Stance::Retreat;
    let _ = d.step(&w, &r, tick);
    assert!(d.dig_in.is_none(), "no dig-in begun");
    assert!(
        d.notes
            .iter()
            .any(|n| n.starts_with("dig in refused") && n.contains("is in reach")),
        "{:?}",
        d.notes
    );
    // Never a swing under the danger line (crates/plan/tests/foe.rs): the retreat goes on.
    assert_eq!(d.swings, 0);
}

#[test]
fn a_zombie_a_step_off_is_not_refused_for_its_reach() {
    let r = rules();
    let gap = DIG_IN_REACH + 0.3;
    let w = with_zombie(gap);
    let tick = w.session.server_ticks + 1;
    let mut d = Defend::new(&w, 7, EntityKind::Zombie, &r, 0);
    d.stance = Stance::Retreat;
    let _ = d.step(&w, &r, tick);
    assert!(
        !d.notes.iter().any(|n| n.contains("is in reach")),
        "{:?}",
        d.notes
    );
}
