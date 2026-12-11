//! #173: at or under the danger line with no hostile in view the bot rests until the health is
//! back (bounded), instead of walking to work at 0.4 to 3.4 health (race 48798871521 lane 3).

use std::sync::Arc;

use data::EntityKind;
use plan::heal_first::{HEAL_FIRST_ABOVE, HEAL_FIRST_MAX};
use plan::make::{Goals, Table};
use plan::{Aim, Plan, Task};
use protocol::S2c;
use sim::{Config, Sim, flat_world};
use world::{Event, World};

const CONFIG: Config = Config {
    view_distance: 2,
    simulation_distance: 2,
    peaceful: true,
};

fn table() -> Arc<Table> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let goals: Goals = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    Arc::new(Table::new(&goals).unwrap())
}

fn flat(health: f32, food: i32) -> World {
    let mut w = bot::lockstep::run(
        Sim::new(CONFIG, flat_world(2, 63).unwrap()),
        "rs-heal",
        1,
        30,
        20,
        |_, _| physics::Controls::default(),
    )
    .world;
    w.player.health = Some(health);
    w.player.food = Some(food);
    w
}

fn noted(p: &Plan, what: &str) -> usize {
    p.events.iter().filter(|e| e.what.starts_with(what)).count()
}

#[test]
fn a_hurt_bot_with_nothing_in_view_rests_then_goes_on() {
    let mut p = Plan::with_table(Aim::Race, table());
    let w = flat(3.0, 20);
    let t = w.session.server_ticks;
    assert!(matches!(p.heal_first(&w, t), Some(Task::Idle)));
    assert!(matches!(p.heal_first(&w, t + 40), Some(Task::Idle)));
    assert_eq!(noted(&p, "heal first: resting"), 1, "{:?}", p.events);
    // Healed over the line: it goes on, noted once.
    let healed = flat(8.0 + HEAL_FIRST_ABOVE + 1.0, 20);
    assert!(p.heal_first(&healed, t + 80).is_none());
    assert_eq!(noted(&p, "heal first: healed"), 1);
}

#[test]
fn a_rest_is_bounded() {
    let mut p = Plan::with_table(Aim::Race, table());
    let w = flat(3.0, 20);
    let t = w.session.server_ticks;
    assert!(p.heal_first(&w, t).is_some());
    assert!(p.heal_first(&w, t + HEAL_FIRST_MAX + 1).is_none());
    assert_eq!(noted(&p, "heal first: spent"), 1);
    // Not begun again in its cooling.
    assert!(p.heal_first(&w, t + HEAL_FIRST_MAX + 2).is_none());
}

#[test]
fn a_hostile_in_view_or_nothing_to_heal_with_is_no_rest() {
    let mut p = Plan::with_table(Aim::Race, table());
    let mut w = flat(3.0, 20);
    w.step(&Event::Packet(S2c::AddEntity {
        id: 7,
        uuid: [0; 16],
        kind: EntityKind::Zombie.id(),
        x: 10.5,
        y: 64.0,
        z: 0.5,
        velocity: [0.0; 3],
    }));
    let t = w.session.server_ticks;
    assert!(p.heal_first(&w, t).is_none(), "a zombie 10 off");
    // Food 12 and nothing to eat: waiting heals nothing; noted, on with it.
    let mut q = Plan::with_table(Aim::Race, table());
    let starving = flat(3.0, 12);
    assert!(q.heal_first(&starving, t).is_none());
    assert_eq!(noted(&q, "heal first: nothing to heal with"), 1);
    // Over the danger line: no rest.
    let mut r = Plan::with_table(Aim::Race, table());
    assert!(r.heal_first(&flat(15.0, 20), t).is_none());
}
