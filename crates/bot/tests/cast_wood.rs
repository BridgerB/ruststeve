//! fx-gear (#312, docs/problems/nether-entry-descent.md wall 4): sprint 49131515250's bots made the
//! kit with a table and 20 to 27 sticks but under 4 logs, and cast first sent them up for logs
//! before the descent. The two cases here are cut from two of them just before that gate
//! (rs-l06-b04 at 15,600, its "logs before the descent" at 15,820 and its climb 13,980 ticks;
//! rs-l04-b09 at 21,600, its note at 22,780 and its climb 4,120; `replay case`, probe
//! 49140932430) and run in the lockstep sim from the recorded plan: the gate passes on the wood
//! held, the climb for logs is not begun, and the own stairs down begin.
//! They live out of `cases/`: their `[expect]` is the race's, not this wall's.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

fn goal_items() -> BTreeMap<String, i32> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let text = std::fs::read_to_string(path).unwrap();
    let goals: plan::make::Goals = toml::from_str(&text).unwrap();
    bot::progress::goal_items(&goals)
}

fn run_case(name: &str) -> Vec<String> {
    let goals = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let table = Arc::new(bot::goals_table(goals).unwrap());
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/cast_wood")
        .join(name);
    let case = bot::case::Case::read(&dir).unwrap();
    let ran = bot::case::run(&case, &table, goal_items());
    let keep = |l: &&String| {
        l.contains("cast first")
            || l.contains("own stairs down")
            || l.contains("stairs up toward the log")
    };
    for l in ran.ledger.iter().filter(keep) {
        println!("{name}: {l}");
    }
    println!("{name}: {:?} after {} ticks", ran.outcome, ran.ticks);
    ran.ledger
}

/// The tick of the first ledger line with `what`. The ledger prints a task's start line before the
/// plan's notes of the same step, so lines are ordered by tick, not by place.
fn first(ledger: &[String], what: &str) -> Option<u64> {
    ledger
        .iter()
        .filter(|l| l.contains(what))
        .filter_map(|l| l.split_whitespace().next()?.parse().ok())
        .min()
}

fn wood_counts_and_the_descent_begins(name: &str) {
    let ledger = run_case(name);
    let worth = first(&ledger, "cast first: the wood held is the logs' worth");
    let down = first(&ledger, "own stairs down");
    assert!(worth.is_some(), "{name}: the wood gate did not fire");
    assert!(
        first(&ledger, "cast first: logs before the descent").is_none(),
        "{name}: sent up for logs"
    );
    assert!(down.is_some(), "{name}: no own stairs down");
    assert!(worth <= down, "{name}: the descent before the gate");
}

#[test]
fn l6_goes_down_with_the_wood_it_holds() {
    wood_counts_and_the_descent_begins("312-cast-wood-l6");
}

#[test]
fn l4_goes_down_with_the_wood_it_holds() {
    wood_counts_and_the_descent_begins("312-cast-wood-l4");
}
