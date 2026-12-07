//! fx-gear, ready-leg wall 1 (docs/problems/ready-leg.md): the bank climb's stall count is kept
//! by the cell aimed at, and scoreboard race 47778094173's rs-l07-b08 aimed at two sources of
//! one lake by turns, (-106, 63, 382) and (-103, 63, 382), from 34 blocks under them: the count
//! began again at every task and it cut 487 stair tasks in 24,240 ticks. A bank within
//! `BANK_SAME` of the one held is that one; three tasks that come no nearer give it up, with
//! the pool round it.

use plan::{Aim, Plan, Task};
use world::World;

/// The bot's feet, 34 blocks under the lake's surface sources at y 62.
const FEET: [f64; 3] = [-103.5, 29.0, 382.5];
const A: (i32, i32, i32) = (-106, 62, 382);
const B: (i32, i32, i32) = (-103, 62, 382);

fn under_the_lake() -> World {
    let mut w = World::new();
    w.body = Some(physics::Body {
        pos: FEET,
        ..physics::Body::default()
    });
    w.dimension = Some(world::Dimension {
        type_id: 0,
        name: plan::home::OVERWORLD.to_owned(),
        min_y: Some(-64),
        height: Some(384),
    });
    w
}

fn told(p: &Plan) -> Vec<String> {
    p.events
        .iter()
        .map(|e| format!("{}: {}", e.what, e.why))
        .collect()
}

#[test]
fn two_sources_of_one_lake_by_turns_are_given_up_after_three_stalls() {
    let w = under_the_lake();
    let mut p = Plan::new(Aim::Race);
    let mut tasks = 0;
    // The bot never comes nearer (its stairs up refused under the water): the sources by turns.
    for (i, s) in [A, B, A, B, A, B, A, B].into_iter().enumerate() {
        match p.stairs_to_bank(&w, s, 100 + i as u64 * 60) {
            Some(Task::Stairs(_)) => tasks += 1,
            Some(_) => panic!("the bank is cut to by stairs"),
            None => break,
        }
    }
    assert_eq!(
        tasks, 3,
        "the first task and two stalls; the third stall gives up"
    );
    let t = told(&p);
    assert!(
        t.iter()
            .any(|n| n.starts_with("bank given up: (-106, 63, 382)")),
        "the give-up writes its ledger line: {t:?}"
    );
    // Either source of the pool is refused now, for a while.
    assert!(p.stairs_to_bank(&w, A, 700).is_none());
    assert!(p.stairs_to_bank(&w, B, 700).is_none());
}

#[test]
fn a_source_farther_than_bank_same_is_its_own_bank() {
    let w = under_the_lake();
    let mut p = Plan::new(Aim::Race);
    assert!(p.stairs_to_bank(&w, A, 100).is_some());
    // 10 blocks off: a new aim, its count begun afresh.
    let far = (A.0 + 10, A.1, A.2);
    assert!(p.stairs_to_bank(&w, far, 160).is_some());
    assert_eq!(
        p.toward.map(|(c, _, n)| (c, n)),
        Some(((far.0, 63, far.2), 0))
    );
}

#[test]
fn a_held_ore_aim_near_the_bank_is_not_the_bank() {
    let w = under_the_lake();
    let mut p = Plan::new(Aim::Race);
    // Another dig-toward (an ore seen with no walk to it) holds `toward` 2 blocks from the bank.
    let ore = (-104, 63, 382);
    p.toward = Some((ore, 34.0, 2));
    assert!(p.stairs_to_bank(&w, A, 100).is_some());
    assert_eq!(p.toward.map(|(c, _, n)| (c, n)), Some(((A.0, 63, A.2), 0)));
}
