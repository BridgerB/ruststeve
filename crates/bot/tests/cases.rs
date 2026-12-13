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
//! `CASE=<name>` runs one case and prints its ledger. `CASE_SHARD=<k>/<n>` runs shard k of n (CI runs
//! two in parallel; k counts from 0). The split comes from each case's CPU seconds in
//! `cases/costs.toml` (see [`shards`]); a shard's cases run side by side, a thread each.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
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

/// Each case's CPU seconds (`cases/costs.toml`, `<name> = <seconds>`).
fn costs() -> BTreeMap<String, f64> {
    let text = std::fs::read_to_string(root().join("costs.toml")).unwrap_or_default();
    toml::from_str(&text).expect("cases/costs.toml is <name> = <seconds>")
}

/// The CI runner's cores (ubuntu-24.04: 4). A constant, not this machine's count: every shard
/// computes the split on its own runner and they must agree, or a case runs twice or never.
const CORES: f64 = 4.0;

/// A shard's run in seconds: its cases start together, a thread each, and share `CORES` evenly
/// (a thread never gets more than one core), so the run ends when the last case's CPU is spent.
fn wall(cpu: &[f64]) -> f64 {
    let mut c = cpu.to_vec();
    c.sort_by(f64::total_cmp);
    let (mut t, mut done) = (0.0, 0.0);
    for (i, &x) in c.iter().enumerate() {
        let running = (c.len() - i) as f64;
        t += (x - done) / (CORES / running).min(1.0);
        done = x;
    }
    t
}

/// Shard `k`'s predicted run, `s` giving each case's shard (`usize::MAX`: none yet).
fn shard_wall(cpu: &[f64], s: &[usize], k: usize) -> f64 {
    let mine: Vec<f64> = cpu
        .iter()
        .zip(s)
        .filter(|&(_, &x)| x == k)
        .map(|(c, _)| *c)
        .collect();
    wall(&mine)
}

/// A split's score, lower is better: the slowest shard's run, then the sum of the runs' squares.
/// The second breaks the tie of two equally slow shards, where every single move or swap makes
/// one of them slower (Dec 13: stuck at 202 s a shard against 178 s with it).
fn score(cpu: &[f64], s: &[usize], n: usize) -> (f64, f64) {
    let w: Vec<f64> = (0..n).map(|k| shard_wall(cpu, s, k)).collect();
    (
        w.iter().copied().fold(0.0, f64::max),
        w.iter().map(|x| x * x).sum(),
    )
}

/// The shard of each case in `dirs` (same order), for `n` shards, so that the slowest shard's
/// predicted run (`wall`) is short. Dec 13: balancing the cases' summed seconds still left
/// 395-nether-entry-b13 (177 CPU seconds, a fifth of all) running alone at the tail of a shard
/// as full as the other (probe 49141122111: 232 s against 166 s); its shard must hold less.
/// The cases go out longest first, each to the shard whose run grows least; then single moves
/// and pairwise swaps are taken while they improve the `score`. Ties keep the earlier
/// choice, so every runner computes the same split. A case missing from the costs counts the
/// median until its CPU seconds are written there. Every case gets exactly one shard.
fn shards(dirs: &[PathBuf], costs: &BTreeMap<String, f64>, n: usize) -> Vec<usize> {
    let name = |d: &PathBuf| d.file_name().unwrap().to_string_lossy().into_owned();
    let mut known: Vec<f64> = costs.values().copied().collect();
    known.sort_by(f64::total_cmp);
    let median = known.get(known.len() / 2).copied().unwrap_or(1.0);
    let cpu: Vec<f64> = dirs
        .iter()
        .map(|d| costs.get(&name(d)).copied().unwrap_or(median))
        .collect();
    let mut order: Vec<usize> = (0..dirs.len()).collect();
    order.sort_by(|&a, &b| cpu[b].total_cmp(&cpu[a]).then(dirs[a].cmp(&dirs[b])));
    let mut s = vec![usize::MAX; dirs.len()];
    for i in order {
        let mut best = (f64::INFINITY, 0);
        for k in 0..n {
            let mut t = s.clone();
            t[i] = k;
            let w = shard_wall(&cpu, &t, k);
            if w < best.0 {
                best = (w, k);
            }
        }
        s[i] = best.1;
    }
    let mut now = score(&cpu, &s, n);
    // Each pass either improves the score or ends; 100 passes is far past any seen (5 on Dec 13).
    for _ in 0..100 {
        let mut better = false;
        let mut take = |t: Vec<usize>, s: &mut Vec<usize>| {
            let w = score(&cpu, &t, n);
            if w.0 < now.0 - 1e-9 || (w.0 <= now.0 + 1e-9 && w.1 < now.1 - 1e-9) {
                *s = t;
                now = w;
                better = true;
            }
        };
        for i in 0..s.len() {
            for k in 0..n {
                if k != s[i] {
                    let mut t = s.clone();
                    t[i] = k;
                    take(t, &mut s);
                }
            }
        }
        for i in 0..s.len() {
            for j in i + 1..s.len() {
                if s[i] != s[j] {
                    let mut t = s.clone();
                    t.swap(i, j);
                    take(t, &mut s);
                }
            }
        }
        if !better {
            break;
        }
    }
    s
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
    let costs = costs();
    let mine: Vec<&PathBuf> = dirs
        .iter()
        .zip(shards(&dirs, &costs, n))
        .filter(|&(_, s)| s == k)
        .map(|(d, _)| d)
        .collect();
    // The shard's cases run side by side, a thread each (Dec 12: one after the other, shard 0's
    // two cases took 31 minutes while the other shards took 3 to 10): each case is its own sim
    // and shares nothing but the goals table, and the results are printed in the list's order.
    let ran: Vec<(Vec<String>, Option<String>)> = std::thread::scope(|scope| {
        let handles: Vec<_> = mine
            .iter()
            .map(|&dir| {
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
    println!("{} of {} cases (shard {k}/{n})", mine.len(), dirs.len());
    assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
}

/// Every case runs on exactly one shard, and `cases/costs.toml` names no case that is gone.
#[test]
fn every_case_has_one_shard_and_every_cost_a_case() {
    let dirs = case::dirs(&root());
    let costs = costs();
    for n in 1..=4 {
        let s = shards(&dirs, &costs, n);
        assert_eq!(s.len(), dirs.len());
        assert!(s.iter().all(|&k| k < n));
    }
    let names: Vec<String> = dirs
        .iter()
        .map(|d| d.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    let stale: Vec<&String> = costs.keys().filter(|&c| !names.contains(c)).collect();
    assert!(
        stale.is_empty(),
        "cases/costs.toml names cases that are gone: {stale:?}"
    );
}
