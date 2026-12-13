//! The stronghold search on a real recording's world (fx-eyes, the Dec 13 rule "no race without a
//! firing"): each case in `STRONGHOLD_CASES` (directories, comma-separated) cut by `replay case`
//! from race 47824376629 at a bot's arrival near the fix, run in the lockstep sim with the eyes'
//! fix (1648, -16) given to its plan (the recording is from before plan checkpoints: the cut's
//! plan is fresh). Prints the count of each of the search's notes and its story; asserts nothing
//! (a probe's read, not CI's). Skipped when the variable is unset.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use bot::case::{self, Case};

fn goal_items() -> BTreeMap<String, i32> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let text = std::fs::read_to_string(path).unwrap();
    let goals: plan::make::Goals = toml::from_str(&text).unwrap();
    bot::progress::goal_items(&goals)
}

/// The notes the search's new paths write, counted in each run.
const NOTES: &[&str] = &[
    "overland arrived at the fix",
    "stronghold search stairs down leg",
    "stronghold search: stone bricks seen at",
    "stronghold search at depth",
    "stronghold corridor walk",
    "stronghold corridor: no route",
    "stronghold corridor: bars opened",
    "stronghold wall broken",
    "stronghold search leg",
    "portal room found",
    "stronghold way kept",
    "in the portal room",
    "end kit: begun",
];

#[test]
fn the_search_on_the_real_world() {
    let Ok(dirs) = std::env::var("STRONGHOLD_CASES") else {
        return;
    };
    let goals = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let table = Arc::new(bot::goals_table(goals).unwrap());
    for dir in dirs.split(',').filter(|d| !d.is_empty()) {
        let mut c = Case::read(Path::new(dir)).unwrap_or_else(|e| panic!("{dir}: {e}"));
        // The eyes' fix the race's bots held (err 2 to 3): `locate`'s point.
        c.plan.fix = Some(plan::eyes::Fix {
            point: [1648.5, -15.5],
            err_along: 3.0,
            err_across: 3.0,
        });
        let ran = case::run(&c, &table, goal_items());
        println!(
            "== {dir}: {:?} after {} ticks (cut at {}, plan recorded {})",
            ran.outcome, ran.ticks, c.meta.at, c.meta.plan_recorded
        );
        for n in NOTES {
            let k = ran.ledger.iter().filter(|l| l.contains(n)).count();
            println!("  {k:>5}  {n}");
        }
        for l in ran.ledger.iter().filter(|l| {
            (l.contains("stronghold") || l.contains("portal room") || l.contains("end kit: begun"))
                && !l.contains("stronghold walk to")
        }) {
            println!("  | {}", l.chars().take(300).collect::<String>());
        }
    }
}
