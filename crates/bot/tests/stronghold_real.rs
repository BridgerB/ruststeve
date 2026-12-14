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
    "stronghold search: the way down went flat",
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
        if let Ok(b) = std::env::var("STRONGHOLD_BOX") {
            print_box(&c, &b);
        }
        let ran = case::run(&c, &table, goal_items());
        println!(
            "== {dir}: {:?} after {} ticks (cut at {}, plan recorded {})",
            ran.outcome, ran.ticks, c.meta.at, c.meta.plan_recorded
        );
        for n in NOTES {
            let k = ran.ledger.iter().filter(|l| l.contains(n)).count();
            println!("  {k:>5}  {n}");
        }
        // `STRONGHOLD_WINDOW` = "from,to": every ledger line with its tick in it.
        if let Ok(win) = std::env::var("STRONGHOLD_WINDOW")
            && let Some((a, b)) = win.split_once(',')
            && let (Ok(a), Ok(b)) = (a.trim().parse::<u64>(), b.trim().parse::<u64>())
        {
            for l in &ran.ledger {
                let t = l
                    .split_whitespace()
                    .next()
                    .and_then(|n| n.parse::<u64>().ok());
                if t.is_some_and(|t| (a..=b).contains(&t)) {
                    println!("  w {}", l.chars().take(300).collect::<String>());
                }
            }
        }
        for l in ran.ledger.iter().filter(|l| {
            (l.contains("stronghold") || l.contains("portal room") || l.contains("end kit: begun"))
                && !l.contains("stronghold walk to")
        }) {
            println!("  | {}", l.chars().take(300).collect::<String>());
        }
    }
}

/// `STRONGHOLD_BOX` = "x0,x1,y0,y1,z0,z1": the case's world (the columns as the server sent
/// them, and the changes over them) in that box, a layer a y from the top, x across and z down,
/// each kind a letter with a legend. What the bot could see is not asked: this is the world.
fn print_box(c: &Case, spec: &str) {
    let v: Vec<i32> = spec
        .split(',')
        .filter_map(|n| n.trim().parse().ok())
        .collect();
    let [x0, x1, y0, y1, z0, z1] = v[..] else {
        println!("STRONGHOLD_BOX: six numbers");
        return;
    };
    let sim = sim::Sim::new(
        sim::Config {
            view_distance: 8,
            simulation_distance: 3,
            peaceful: true,
        },
        c.model().unwrap(),
    );
    let mut legend: Vec<String> = Vec::new();
    let letters: Vec<char> = ".#abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789"
        .chars()
        .collect();
    let mut letter = |name: String| {
        let i = legend.iter().position(|n| *n == name).unwrap_or_else(|| {
            legend.push(name);
            legend.len() - 1
        });
        letters.get(i).copied().unwrap_or('?')
    };
    // Air first ('.'), stone second ('#').
    letter("Air".to_owned());
    letter("Stone".to_owned());
    println!("box x {x0}..{x1} (across), z {z0}..{z1} (down), y {y1} to {y0}");
    for y in (y0..=y1).rev() {
        println!("y {y}");
        for z in z0..=z1 {
            let row: String = (x0..=x1)
                .map(|x| {
                    let name = sim
                        .state_at(x, y, z)
                        .and_then(data::block_of_state)
                        .map_or_else(|| "unloaded".to_owned(), |k| format!("{k:?}"));
                    let name = if name == "CaveAir" {
                        "Air".to_owned()
                    } else {
                        name
                    };
                    letter(name)
                })
                .collect();
            println!("  {z:>5} {row}");
        }
    }
    for (i, n) in legend.iter().enumerate() {
        println!("  {} = {n}", letters.get(i).copied().unwrap_or('?'));
    }
}
