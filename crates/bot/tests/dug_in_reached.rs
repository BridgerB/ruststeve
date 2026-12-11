//! #171: a bot held in an open shaft or on a pillar that a melee mob has reached strikes back
//! (it sat there with 0 swings while zombies took it from 20 health to 0: race 48848470653); with
//! no blow on it the hold is what it was.

use data::EntityKind;
use plan::defend::{Defend, Stance};
use plan::dig_in::DigIn;
use plan::make::{Goals, SurvivalRules, Table};
use protocol::S2c;
use sim::{Config, Sim, flat_world};
use world::{Act, Event, Hit, World};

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

/// The bot at (0.5, 64, 0.5) on a flat floor, a zombie one block east.
fn with_zombie() -> World {
    let mut w = bot::lockstep::run(
        Sim::new(CONFIG, flat_world(2, 63).unwrap()),
        "rs-reach",
        1,
        30,
        20,
        |_, _| physics::Controls::default(),
    )
    .world;
    w.step(&Event::Packet(S2c::AddEntity {
        id: 7,
        uuid: [0; 16],
        kind: EntityKind::Zombie.id(),
        x: 1.5,
        y: 64.0,
        z: 0.5,
        velocity: [0.0; 3],
    }));
    w
}

fn held(w: &World) -> Defend {
    let r = rules();
    let mut d = Defend::new(w, 7, EntityKind::Zombie, &r, 0);
    d.stance = Stance::Retreat;
    d.dig_in = Some(DigIn::held(w, 0));
    d
}

#[test]
fn a_held_bot_that_a_zombie_reached_strikes_back() {
    let mut w = with_zombie();
    let tick = w.session.server_ticks + 5;
    w.hits.push(Hit {
        at_tick: tick,
        damage_type: "mob_attack".into(),
        cause: Some(EntityKind::Zombie),
        direct: Some(EntityKind::Zombie),
    });
    let r = rules();
    let mut d = held(&w);
    let (_, act, _) = d.step(&w, &r, tick);
    assert!(matches!(act, Some(Act::Attack { entity: 7 })), "{act:?}");
    assert!(
        d.notes.iter().any(|n| n.starts_with("dug in but reached")),
        "{:?}",
        d.notes
    );
}

#[test]
fn a_held_bot_no_blow_has_reached_does_not_swing() {
    let w = with_zombie();
    let tick = w.session.server_ticks + 5;
    let r = rules();
    let mut d = held(&w);
    let (_, act, _) = d.step(&w, &r, tick);
    assert!(!matches!(act, Some(Act::Attack { .. })), "{act:?}");
    assert!(!d.notes.iter().any(|n| n.starts_with("dug in but reached")));
}
