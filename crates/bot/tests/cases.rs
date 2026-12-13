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
//! in the sorted list is k modulo n (CI runs four shards in parallel; k counts from 0). A shard's
//! cases run side by side, a thread each.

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

/// One case run to its end: the lines to print, and what is wrong with it if anything.
fn run_one(
    dir: &Path,
    table: &Arc<plan::make::Table>,
    only: Option<&str>,
) -> (Vec<String>, Option<String>) {
    let c = Case::read(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
    if only.is_some_and(|o| o != c.meta.name) {
        return (Vec::new(), None);
    }
    let from = std::time::Instant::now();
    let ran = case::run(&c, table, goal_items());
    let took = from.elapsed().as_secs();
    let e = &c.meta.expect;
    let issue = e.issue.map_or_else(String::new, |n| format!(" (#{n})"));
    let mut lines = vec![format!(
        "case {}{issue}: {:?} after {} ticks in {took} s, expected {:?}",
        c.meta.name, ran.outcome, ran.ticks, e.status
    )];
    if only.is_some() {
        lines.push(ran.ledger.join("\n"));
    }
    let tail = ran.ledger[ran.ledger.len().saturating_sub(30)..].join("\n");
    let wrong = match (e.status, ran.outcome.passed()) {
        (Status::Passes, false) => Some(format!(
            "case {}{issue} stops again ({:?}): a regression\n{tail}",
            c.meta.name, ran.outcome
        )),
        (Status::Fails, true) => Some(format!(
            "case {}{issue} now gets past ({:?}): mark it status = \"passes\" in its case.toml",
            c.meta.name, ran.outcome
        )),
        _ => None,
    };
    (lines, wrong)
}

#[test]
fn every_case_stops_or_passes_as_it_says() {
    let goals = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let table = Arc::new(bot::goals_table(goals).unwrap());
    let only = std::env::var("CASE").ok();
    let dirs = case::dirs(&root());
    let (k, n) = shard();
    // The shard's cases run side by side, a thread each (Dec 12: one after the other, shard 0's
    // two cases took 31 minutes while the other shards took 3 to 10): each case is its own sim
    // and shares nothing but the goals table, and the results are printed in the list's order.
    let ran: Vec<(Vec<String>, Option<String>)> = std::thread::scope(|scope| {
        let handles: Vec<_> = dirs
            .iter()
            .skip(k)
            .step_by(n)
            .map(|dir| {
                let (table, only) = (&table, only.as_deref());
                scope.spawn(move || run_one(dir, table, only))
            })
            .collect();
        handles
            .into_iter()
            .map(|h| match h.join() {
                Ok(r) => r,
                Err(e) => std::panic::resume_unwind(e),
            })
            .collect()
    });
    let mut wrong = Vec::new();
    for (lines, w) in ran {
        for l in lines {
            println!("{l}");
        }
        wrong.extend(w);
    }
    println!(
        "{} of {} cases (shard {k}/{n})",
        dirs.iter().skip(k).step_by(n).count(),
        dirs.len()
    );
    assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
}
