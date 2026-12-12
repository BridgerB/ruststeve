//! Every exact case under `cases/` (brain/ruststeve/design/incident-to-regression.md), run in
//! the lockstep sim on every CI run. A case cut from a bot's recording (`replay case`) holds the
//! world round the bot, its memory, its plan and its kit at the cut; the bot is run from there
//! and judged by the case's `[expect]`:
//!
//! - `status = "passes"`: the bot must get past the stop (a stage above, or alive and moving
//!   `pass_ticks` past it). A regression fails here before it reaches main.
//! - `status = "fails"`: not fixed yet. The bot must still stop as it did, so the case stays
//!   honest; the PR that fixes it flips it to `"passes"` (and this test tells it to, when the
//!   bot gets past a case still marked failing).
//!
//! `CASE=<name>` runs one case and prints its ledger. `CASE_SHARD=<k>/<n>` runs the cases whose index
//! in the sorted list is k modulo n (CI runs four shards in parallel; k counts from 0).

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use bot::case::{self, Case, Status};

fn root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../cases")
}

/// `CASE_SHARD=<k>/<n>`: (k, n), or (0, 1) when unset.
fn shard() -> (usize, usize) {
    let Ok(v) = std::env::var("CASE_SHARD") else {
        return (0, 1);
    };
    let (k, n) = v.split_once('/').expect("CASE_SHARD is <k>/<n>");
    let (k, n) = (k.parse::<usize>().unwrap(), n.parse::<usize>().unwrap());
    assert!(n > 0 && k < n, "CASE_SHARD {v}: need k < n");
    (k, n)
}

fn goal_items() -> BTreeMap<String, i32> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let text = std::fs::read_to_string(path).unwrap();
    let goals: plan::make::Goals = toml::from_str(&text).unwrap();
    bot::progress::goal_items(&goals)
}

#[test]
fn every_case_stops_or_passes_as_it_says() {
    let goals = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let table = Arc::new(bot::goals_table(goals).unwrap());
    let only = std::env::var("CASE").ok();
    let mut wrong = Vec::new();
    let dirs = case::dirs(&root());
    let (k, n) = shard();
    for (i, dir) in dirs.iter().enumerate() {
        if i % n != k {
            continue;
        }
        let c = Case::read(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
        if only.as_ref().is_some_and(|o| *o != c.meta.name) {
            continue;
        }
        let ran = case::run(&c, &table, goal_items());
        let e = &c.meta.expect;
        let issue = e.issue.map_or_else(String::new, |n| format!(" (#{n})"));
        println!(
            "case {}{issue}: {:?} after {} ticks, expected {:?}",
            c.meta.name, ran.outcome, ran.ticks, e.status
        );
        if only.is_some() {
            println!("{}", ran.ledger.join("\n"));
        }
        let tail = ran.ledger[ran.ledger.len().saturating_sub(30)..].join("\n");
        match (e.status, ran.outcome.passed()) {
            (Status::Passes, false) => wrong.push(format!(
                "case {}{issue} stops again ({:?}): a regression\n{tail}",
                c.meta.name, ran.outcome
            )),
            (Status::Fails, true) => wrong.push(format!(
                "case {}{issue} now gets past ({:?}): mark it status = \"passes\" in its case.toml",
                c.meta.name, ran.outcome
            )),
            _ => {}
        }
    }
    println!(
        "{} of {} cases (shard {k}/{n})",
        dirs.iter().skip(k).step_by(n).count(),
        dirs.len()
    );
    assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
}
