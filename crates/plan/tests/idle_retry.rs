//! #187 (docs/problems/reserve-idle.md wall 2): a choice that comes to nothing waits
//! `RETRY_TICKS` before the planner chooses again, so the whole choice does not run at every tick.

use std::sync::Arc;

use plan::{Aim, Plan};
use world::World;

fn table() -> Arc<plan::make::Table> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let goals: plan::make::Goals = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    Arc::new(plan::make::Table::new(&goals).unwrap())
}

fn world() -> World {
    let mut w = World::new();
    let pos = [0.5, 64.0, 0.5];
    w.body = Some(physics::Body {
        pos,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(pos);
    w.player.health = Some(20.0);
    w.player.food = Some(20);
    w
}

/// The hold aim chooses nothing: the first idle choice sets the retry, the ticks before it choose
/// nothing again, and the tick it comes due chooses once more.
#[test]
fn an_idle_choice_waits_its_retry() {
    let mut p = Plan::with_table(Aim::Hold, table());
    let w = world();
    for t in 0..20 {
        let mut w = w.clone();
        w.ticks = t;
        let _ = p.step(&w);
    }
    assert_eq!(
        p.idle_waits,
        1,
        "one choice in the first {} ticks",
        plan::RETRY_TICKS
    );
    assert_eq!(p.retry_at, plan::RETRY_TICKS);
    let mut w = w.clone();
    w.ticks = plan::RETRY_TICKS;
    let _ = p.step(&w);
    assert_eq!(p.idle_waits, 2);
}
