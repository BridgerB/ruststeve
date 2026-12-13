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

/// The hold aim chooses nothing: the first `IDLE_RUN` idle choices come a tick apart as before;
/// after them each waits `RETRY_TICKS`.
#[test]
fn idle_choices_in_a_row_wait_their_retry() {
    let mut p = Plan::with_table(Aim::Hold, table());
    let w = world();
    let run = plan::IDLE_RUN;
    for t in 0..run - 1 {
        let mut w = w.clone();
        w.ticks = t;
        let _ = p.step(&w);
    }
    assert_eq!(
        p.idle_run,
        run - 1,
        "a choice at every tick before the run is long"
    );
    assert_eq!(p.idle_waits, 0);
    for t in run - 1..run - 1 + plan::RETRY_TICKS {
        let mut w = w.clone();
        w.ticks = t;
        let _ = p.step(&w);
    }
    assert_eq!(p.idle_run, run, "one choice in the wait");
    assert_eq!(p.idle_waits, 1);
    assert_eq!(p.retry_at, run - 1 + plan::RETRY_TICKS);
}
