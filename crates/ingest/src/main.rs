//! ingest: the insight store (brain/ruststeve/design/insight-store.md). Folds race batch and case
//! files into an embedded SurrealDB 4 (SurrealKV, versioned) whose schema is
//! `schema/insight-v1.surql`, the whole contract with steve. Files stay the truth; the store is
//! rebuilt from them and never written back (brain/ruststeve/decisions/data-out.md).
//!
//! ```text
//! cargo run --release --manifest-path crates/ingest/Cargo.toml -- add <store dir> <batch dirs or batch.rsb>...
//! cargo run --release --manifest-path crates/ingest/Cargo.toml -- query <store dir> kn|deaths|endings|batches|runs|seeds|stalls
//! cargo run --release --manifest-path crates/ingest/Cargo.toml -- case <store dir> <race run id> <bot>
//! ```
//!
//! `add` is idempotent: a batch already in the store (same race run and lane) is skipped, so
//! each publish adds only the new race to the downloaded store, and SurrealKV's versions keep
//! what the store said before it. A batch an older ingest wrote (`batch.ingest` below
//! `INGEST`) is added again, and `add --force` adds every batch again. `add --main <file>`
//! (a sha a line, `git rev-list origin/main`) marks the runs whose commit is on main.
//!
//! ```text
//! ingest add [--force] [--main <file>] <store dir> <paths>...
//! ingest query <store dir> road [--since 1d] [--seed <s>] [--race <run id>] [--main] [--real] [--wide]
//! ingest export <store dir> <out.json> <stamp>
//! ```
//!
//! `export` writes the dashboard export (export.rs): the rows steve's tracker pages read, a few MB
//! beside the 2.2 GB store, so hal downloads only that.

mod export;
mod issues;
mod road;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use results::{Batch, Case, Source};
use serde::Deserialize;
use serde_json::{Value, json};
use surrealdb::Surreal;
use surrealdb::engine::local::{Db, SurrealKv};
use surrealdb::types::RecordId;
use world::Stage;

/// The schema this build writes: the contract file itself, compiled in.
const SCHEMA: &str = include_str!("../../../schema/insight-v1.surql");
const SCHEMA_VERSION: u32 = 1;
/// The accretion this build writes into each batch (`batch.ingest`): 2 added the tracker's
/// fields and `leg_try` rows (brain/ruststeve/design/tracker.md); 3 the start held at the first
/// ticks (a `spawn` run on a played world is a snapshot start), the task at the end as `doing`,
/// the stop signature and `wide` (brain/ruststeve/design/triage.md); 4 the same with a re-added
/// run's old legs deleted first (3 left them beside the new); 5 the end task's own reason as
/// `why`. A batch written by an older ingest is added again.
const INGEST: i64 = 5;
const NS: &str = "ruststeve";
const DB: &str = "insight";

type Res<T> = Result<T, String>;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

async fn open(dir: &Path) -> Res<Surreal<Db>> {
    let db = Surreal::new::<SurrealKv>(dir.to_string_lossy().as_ref())
        .versioned()
        .await
        .map_err(|e| format!("open {}: {e}", dir.display()))?;
    db.use_ns(NS).use_db(DB).await.map_err(err)?;
    Ok(db)
}

/// Run statements and fail on the first error any of them returned.
async fn run(
    db: &Surreal<Db>,
    q: surrealdb::method::Query<'_, Db>,
) -> Res<surrealdb::IndexedResults> {
    let _ = db;
    let mut r = q.await.map_err(err)?;
    let errors = r.take_errors();
    if let Some((i, e)) = errors.into_iter().min_by_key(|(i, _)| *i) {
        return Err(format!("statement {i}: {e}"));
    }
    Ok(r)
}

fn source_name(s: Source) -> &'static str {
    match s {
        Source::Real => "real",
        Source::Sim => "sim",
    }
}

fn rank(s: Stage) -> i64 {
    Stage::ALL
        .iter()
        .position(|x| *x == s)
        .and_then(|i| i64::try_from(i).ok())
        .unwrap_or(-1)
}

/// Every file under the paths whose name `keep` accepts, sorted.
fn files_under(paths: &[String], keep: fn(&str) -> bool) -> Vec<PathBuf> {
    fn walk(p: &Path, keep: fn(&str) -> bool, out: &mut Vec<PathBuf>) {
        if p.is_dir() {
            if let Ok(rd) = std::fs::read_dir(p) {
                for e in rd.flatten() {
                    walk(&e.path(), keep, out);
                }
            }
        } else if p.file_name().and_then(|n| n.to_str()).is_some_and(keep) {
            out.push(p.to_path_buf());
        }
    }
    let mut out = Vec::new();
    for p in paths {
        walk(Path::new(p), keep, &mut out);
    }
    out.sort();
    out
}

/// Every `batch.rsb` under the paths, sorted.
fn batches_under(paths: &[String]) -> Vec<PathBuf> {
    files_under(paths, |n| n == "batch.rsb")
}

/// Every seed-rows file (`results seeds --rows`, issue 69) under the paths, sorted.
fn seed_rows_under(paths: &[String]) -> Vec<PathBuf> {
    files_under(paths, |n| {
        n.starts_with("seed-rows") && n.ends_with(".toml")
    })
}

/// Upsert one file's seed rows (seed_stage:⟨run/bot/stage⟩: the same snapshot twice is one row).
/// A row whose stage is not on the ladder is said and left out.
async fn add_seed_rows(db: &Surreal<Db>, path: &Path) -> Res<u32> {
    let rows = results::seeds::read_rows(path)?;
    let mut n = 0;
    for r in &rows.rows {
        let Some(stage) = Stage::from_name(&r.stage) else {
            eprintln!("ingest: {}: {} is not a stage", path.display(), r.stage);
            continue;
        };
        let key = format!("{}/{}/{}", r.run, r.bot, r.stage);
        let _: Option<Value> = db
            .upsert(("seed_stage", key.as_str()))
            .content(json!({
                "seed": r.seed, "stage": r.stage, "rank": rank(stage), "ticks": r.ticks,
                "commit": r.commit, "race_run": r.run, "lane": r.lane, "bot": r.bot,
            }))
            .await
            .map_err(err)?;
        n += 1;
    }
    for st in &rows.stall {
        let Some(stage) = Stage::from_name(&st.stage) else {
            eprintln!("ingest: {}: {} is not a stage", path.display(), st.stage);
            continue;
        };
        let key = format!("{}/{}", st.seed, st.run);
        let reasons: Vec<String> = st
            .reasons
            .iter()
            .map(|r| format!("{} x{}", r.signature, r.n))
            .collect();
        let _: Option<Value> = db
            .upsert(("seed_stall", key.as_str()))
            .content(json!({
                "seed": st.seed, "stage": st.stage, "rank": rank(stage), "k": st.k, "n": st.n,
                "reasons": reasons, "bot": st.bot, "race_run": st.run, "lane": st.lane,
                "last_task": st.last_task,
            }))
            .await
            .map_err(err)?;
    }
    Ok(n)
}

async fn schema(db: &Surreal<Db>) -> Res<()> {
    run(db, db.query(SCHEMA)).await?;
    run(
        db,
        db.query("UPSERT meta:schema CONTENT { version: $v, surrealdb: '4.0.1' }")
            .bind(("v", SCHEMA_VERSION)),
    )
    .await?;
    for s in Stage::ALL {
        let _: Option<Value> = db
            .upsert(("stage", s.name()))
            .content(json!({ "name": s.name(), "rank": rank(s) }))
            .await
            .map_err(err)?;
    }
    Ok(())
}

/// race.yml's `race-inputs-<id>.toml` (the publish job writes it from the dispatch's inputs):
/// every value a string, as the inputs are.
#[derive(Debug, Default, Deserialize)]
struct RaceInputs {
    #[serde(default)]
    at: Option<String>,
    #[serde(default)]
    goal: Option<String>,
    #[serde(default)]
    cap: Option<String>,
    #[serde(default)]
    scoreboard: Option<String>,
    #[serde(default)]
    wide: Option<String>,
    #[serde(default)]
    frontier: Option<String>,
}

/// The keys of `lanes.toml` read here: each lane's seed and snapshot.
#[derive(Debug, Default, Deserialize)]
struct LanesToml {
    #[serde(default)]
    lane: Vec<LaneRow>,
}

#[derive(Debug, Deserialize)]
struct LaneRow {
    lane: u32,
    #[serde(default)]
    seed: String,
    #[serde(default)]
    snapshot: String,
}

/// `release.toml`, written beside a race's files by ingest.yml from the release listing: when
/// the release was made, the race's time when it has no race-inputs (every race before them).
#[derive(Debug, Default, Deserialize)]
struct ReleaseToml {
    #[serde(default)]
    created_at: Option<String>,
}

/// What a batch's race says about it, from the files at or above its directory.
#[derive(Debug, Default)]
struct RaceFiles {
    inputs: RaceInputs,
    lanes: LanesToml,
    release: ReleaseToml,
    /// The race's triage (Phase B), when published: each stopped bot's snapshot from before
    /// its wall.
    triage: Option<results::triage::TriageFile>,
}

fn read_toml<T: for<'de> Deserialize<'de> + Default>(path: &Path) -> T {
    match std::fs::read_to_string(path).map(|t| toml::from_str(&t)) {
        Ok(Ok(v)) => v,
        Ok(Err(e)) => {
            eprintln!("ingest: {}: {e}", path.display());
            T::default()
        }
        Err(_) => T::default(),
    }
}

/// The nearest file at or above the batch's directory that `keep` accepts.
fn nearest(batch_path: &Path, keep: impl Fn(&str) -> bool) -> Option<PathBuf> {
    batch_path.ancestors().skip(1).find_map(|d| {
        let mut names: Vec<PathBuf> = std::fs::read_dir(d)
            .ok()?
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_file())
            .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(&keep))
            .collect();
        names.sort();
        names.into_iter().next()
    })
}

fn race_files(batch_path: &Path) -> RaceFiles {
    let read = |keep: fn(&str) -> bool| nearest(batch_path, keep);
    RaceFiles {
        inputs: read(|n| n.starts_with("race-inputs") && n.ends_with(".toml"))
            .map(|p| read_toml(&p))
            .unwrap_or_default(),
        lanes: read(|n| n == "lanes.toml")
            .map(|p| read_toml(&p))
            .unwrap_or_default(),
        release: read(|n| n == "release.toml")
            .map(|p| read_toml(&p))
            .unwrap_or_default(),
        triage: read(|n| n.starts_with("triage-") && n.ends_with(".toml"))
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|t| toml::from_str(&t).ok()),
    }
}

/// The commits on main the `--main` file lists, if given.
type MainSet = Option<BTreeSet<String>>;

/// Add one lane's batch and its cases; `false` when it was already in the store and written by
/// this accretion (and not forced).
async fn add_batch(
    db: &Surreal<Db>,
    path: &Path,
    b: &Batch,
    force: bool,
    main: &MainSet,
) -> Res<bool> {
    let batch_key = format!("{}/{}", b.run, b.lane);
    let existing: Option<Value> = db
        .select(("batch", batch_key.as_str()))
        .await
        .map_err(err)?;
    if let Some(old) = &existing {
        let version = old.get("ingest").and_then(Value::as_i64).unwrap_or(1);
        if !force && version >= INGEST {
            return Ok(false);
        }
        // Again: the edges are made fresh below, so the old ones go first.
        for row in &b.rows {
            let run_id = RecordId::new("run", format!("{}/{}", b.run, row.bot).as_str());
            run(
                db,
                db.query(
                    "DELETE $run->played; DELETE $run->in_batch; DELETE $run->reached; DELETE $run<-ran;",
                )
                .bind(("run", run_id)),
            )
            .await?;
        }
        let _: Option<Value> = db
            .delete(("batch", batch_key.as_str()))
            .await
            .map_err(err)?;
    }
    let mut b = b.clone();
    let dir = path.parent().unwrap_or(Path::new("."));
    // Rows from before issue 56 kept no ticks; their ledgers beside the batch have them.
    results::fill_stage_ticks(&mut b, dir);
    let b = &b;
    let files = race_files(path);
    let lane = files.lanes.lane.iter().find(|l| l.lane == b.lane);
    let seed = lane
        .map(|l| l.seed.clone())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| results::seeds::batch_seed(path, b.lane));
    let snapshot = lane.map_or(String::new(), |l| l.snapshot.clone());
    let at = files
        .inputs
        .at
        .clone()
        .or_else(|| files.release.created_at.clone());
    let goal = files.inputs.goal.clone();
    let cap: Option<i64> = files.inputs.cap.as_deref().and_then(|c| c.parse().ok());
    let scoreboard = files.inputs.scoreboard.as_deref() == Some("true");
    // Phase B's wide runs (hal's loop dispatches them): the Road's default view with the
    // scoreboard.
    let wide = files.inputs.wide.as_deref() == Some("true");
    // Phase B's frontier relays (hal's loop dispatches them from each seed's furthest snapshot):
    // they file the late-game issues, apart from the wide runs from spawn.
    let frontier = files.inputs.frontier.as_deref() == Some("true");
    let stored_main: Option<Value> = db
        .select(("commit", b.commit.as_str()))
        .await
        .map_err(err)?;
    let on_main = match main {
        Some(m) => m.contains(&b.commit),
        None => stored_main
            .as_ref()
            .and_then(|c| c.get("on_main"))
            .and_then(Value::as_bool)
            .unwrap_or(false),
    };
    // Real: the real server, from spawn or a real snapshot, never a made-up start or a
    // development snapshot (bot::devstart's REAL_STARTS and `dev-` prefix).
    let real = b.source == Source::Real
        && matches!(b.start.as_str(), "spawn" | "fresh" | "snapshot")
        && !snapshot
            .rsplit('/')
            .next()
            .unwrap_or("")
            .starts_with("dev-");
    let short = b.commit.get(..7).unwrap_or(&b.commit).to_owned();
    let _: Option<Value> = db
        .upsert(("commit", b.commit.as_str()))
        .content(json!({ "sha": b.commit, "short": short, "on_main": on_main }))
        .await
        .map_err(err)?;
    let _: Option<Value> = db
        .upsert(("start", b.start.as_str()))
        .content(json!({ "name": b.start }))
        .await
        .map_err(err)?;
    let c = &b.coverage;
    let _: Option<Value> = db
        .create(("batch", batch_key.as_str()))
        .content(json!({
            "race_run": b.run, "commit": b.commit, "lane": b.lane, "start": b.start,
            "source": source_name(b.source), "config_hash": b.config_hash, "bots": b.bots,
            "server": b.server, "server_tick_rate": b.server_tick_rate,
            "runs": c.runs, "cases": c.cases, "recordings": c.recordings,
            "coverage": c.cases_ratio(), "events_dropped": c.events_dropped,
            "unknown_packets": c.unknown_packets,
            "artifact": format!("race-{}-lane-{}", b.run, b.lane),
            "ingest": INGEST,
        }))
        .await
        .map_err(err)?;
    for row in &b.rows {
        let case: Option<Case> = match &row.case {
            Some(f) => Some(results::read_case(&dir.join(f))?),
            None => None,
        };
        let key = format!("{}/{}", b.run, row.bot);
        let signature = &row.signature;
        // What it was doing at the end: the task its ledger saw begin last (Phase B), not the
        // newest note, which was a count note in every End death of Dec 2 to 4.
        let task = results::triage::row_task(row, dir);
        let sig = results::triage::signature(row.stage_reached, &row.ending, &task);
        let (doing, why) = if task == "unknown" {
            (signature[2].clone(), signature[3].clone())
        } else {
            (
                task.clone(),
                results::triage::row_why(row, dir).unwrap_or_default(),
            )
        };
        let triaged = files.triage.as_ref().and_then(|t| {
            t.signature
                .iter()
                .flat_map(|s| &s.cases)
                .find(|c| c.bot == row.bot && c.lane == b.lane)
        });
        let from = road::from_stage(&b.start, &row.stage_ticks, &snapshot);
        let case_json = case
            .as_ref()
            .map(|c| serde_json::to_value(c).map_err(err))
            .transpose()?
            .unwrap_or(Value::Object(Default::default()));
        let _: Option<Value> = db
            .upsert(("run", key.as_str()))
            .content(absent_nulls(json!({
                "race_run": b.run, "bot": row.bot, "commit": b.commit, "lane": b.lane,
                "start": b.start, "source": source_name(b.source),
                "stage_reached": row.stage_reached.map(Stage::name),
                "stage_rank": row.stage_reached.map_or(-1, rank),
                "ending": row.ending.name(), "counted": row.ending.counted(),
                "killer": signature[1], "doing": doing, "why": why,
                "task_end": task, "sig": sig.as_ref().map(results::triage::Signature::key),
                "sig_title": sig.as_ref().map(results::triage::Signature::title),
                "pre_wall": triaged.map(|c| c.snapshot.clone()),
                "stuck_snap": triaged.map(|c| c.stuck.clone()),
                // repro-case: the exact case cut at the prewall (`race-<id>/case-<bot>-<id>.tar.zst`).
                "exact_case": triaged.map(|c| c.exact_case.clone()).filter(|c| !c.is_empty()),
                "server_ticks": row.server_ticks, "wall_ms": row.wall_ms,
                "recording": row.recording,
                "replay": case.as_ref().map_or("-".to_owned(), |c| c.replay.clone()),
                "case": case_json,
                "seed": seed, "snapshot": snapshot, "goal": goal, "cap": cap, "at": at,
                "on_main": on_main, "scoreboard": scoreboard, "real": real, "wide": wide,
                "frontier": frontier,
                "from_stage": from.map(|f| f.map_or("spawn", Stage::name)),
                "from_rank": from.map(|f| f.map_or(-1, rank)),
            })))
            .await
            .map_err(err)?;
        let run_id = RecordId::new("run", key.as_str());
        let mut rel = String::from(
            "RELATE $commit->ran->$run; RELATE $run->played->$start; RELATE $run->in_batch->$batch;",
        );
        if row.stage_reached.is_some() {
            rel.push_str(" RELATE $run->reached->$stage;");
        }
        run(
            db,
            db.query(rel)
                .bind(("commit", RecordId::new("commit", b.commit.as_str())))
                .bind(("run", run_id))
                .bind(("start", RecordId::new("start", b.start.as_str())))
                .bind(("batch", RecordId::new("batch", batch_key.as_str())))
                .bind((
                    "stage",
                    RecordId::new("stage", row.stage_reached.map_or("none", Stage::name)),
                )),
        )
        .await?;
        // Again: the legs are written fresh. An upsert alone kept every leg the run entered
        // under an older ingest and no longer does (ingest 3's re-walk left 2,698 runs with
        // their ingest-2 legs from spawn beside their new ones from the snapshot).
        if existing.is_some() {
            let ids: Vec<RecordId> = Stage::ALL
                .iter()
                .map(|s| RecordId::new("leg_try", format!("{key}/{}", s.name()).as_str()))
                .collect();
            run(db, db.query("DELETE $ids").bind(("ids", ids))).await?;
        }
        if !row.ending.counted() {
            continue;
        }
        let tick_of = |s: Stage| row.stage_ticks.iter().find(|t| t.0 == s).map(|t| t.1);
        let from_name = from.map(|f| f.map_or("spawn", Stage::name));
        for s in Stage::ALL {
            let reached = i64::from(row.stage_reached.is_some_and(|r| r >= s));
            let _: Option<Value> = db
                .upsert(("attempt", format!("{key}/{}", s.name()).as_str()))
                .content(absent_nulls(json!({
                    "commit": b.commit, "start": b.start, "source": source_name(b.source),
                    "stage": s.name(), "rank": rank(s), "reached": reached,
                    "tick": tick_of(s), "from_stage": from_name,
                })))
                .await
                .map_err(err)?;
        }
        // The legs it entered (road.rs); none when its start stage cannot be told.
        let Some(from) = from else {
            continue;
        };
        for leg in road::legs(from, row.stage_reached, &row.stage_ticks) {
            let _: Option<Value> = db
                .upsert(("leg_try", format!("{key}/{}", leg.stage.name()).as_str()))
                .content(absent_nulls(json!({
                    "race_run": b.run, "bot": row.bot, "commit": b.commit, "lane": b.lane,
                    "seed": seed, "start": b.start, "source": source_name(b.source),
                    "real": real, "on_main": on_main, "scoreboard": scoreboard, "at": at,
                    "wide": wide, "frontier": frontier, "goal": goal,
                    "from_stage": from.map_or("spawn", Stage::name),
                    "from_rank": from.map_or(-1, rank),
                    "prev": leg.prev.map_or("spawn", Stage::name),
                    "stage": leg.stage.name(), "rank": rank(leg.stage),
                    "reached": i64::from(leg.reached), "stopped": i64::from(!leg.reached),
                    "tick": leg.tick, "leg_ticks": leg.leg_ticks,
                    "ending": row.ending.name(), "killer": signature[1],
                    "doing": doing, "why": why,
                })))
                .await
                .map_err(err)?;
        }
    }
    Ok(true)
}

/// Marks on main every commit the `--main` file lists that the store has not marked yet, with
/// its runs and legs (main only grows, so a mark is never taken back). Returns the commits marked.
async fn mark_main(db: &Surreal<Db>, main: &BTreeSet<String>) -> Res<usize> {
    let commits = select_all(db, "SELECT sha FROM commit WHERE on_main != true").await?;
    let mut marked = 0;
    for c in commits {
        let Some(sha) = c.get("sha").and_then(Value::as_str) else {
            continue;
        };
        if !main.contains(sha) {
            continue;
        }
        run(
            db,
            db.query(
                "UPDATE type::record('commit', $c) SET on_main = true; \
                 UPDATE run SET on_main = true WHERE commit = $c; \
                 UPDATE leg_try SET on_main = true WHERE commit = $c;",
            )
            .bind(("c", sha.to_owned())),
        )
        .await?;
        marked += 1;
    }
    Ok(marked)
}

async fn select_all(db: &Surreal<Db>, q: &str) -> Res<Vec<Value>> {
    let mut r = run(db, db.query(q)).await?;
    r.take::<Vec<Value>>(0).map_err(err)
}

/// One query by name, as text lines.
async fn query(db: &Surreal<Db>, what: &str) -> Res<Vec<String>> {
    let rows = match what {
        "kn" => {
            select_all(
                db,
                "SELECT commit, start, source, stage, rank, k, n FROM kn ORDER BY commit, start, source, rank",
            )
            .await?
        }
        "deaths" => select_all(db, "SELECT commit, stage_reached, killer, n FROM deaths ORDER BY n DESC").await?,
        "endings" => select_all(db, "SELECT commit, start, ending, killer, doing, why, n FROM endings ORDER BY n DESC").await?,
        "batches" => {
            select_all(
                db,
                "SELECT race_run, lane, commit, start, source, bots, runs, cases, coverage, server_tick_rate FROM batch ORDER BY race_run, lane",
            )
            .await?
        }
        "seeds" => {
            select_all(
                db,
                "SELECT seed, stage, rank, commit, ticks, n FROM seed_best ORDER BY seed, rank, commit",
            )
            .await?
        }
        "stalls" => {
            select_all(
                db,
                "SELECT seed, race_run, stage, k, n, reasons, bot, last_task FROM seed_stall ORDER BY seed, race_run",
            )
            .await?
        }
        "runs" => {
            select_all(
                db,
                "SELECT race_run, bot, commit, start, stage_reached, ending, killer, server_ticks FROM run ORDER BY race_run, bot",
            )
            .await?
        }
        other => return Err(format!("no query {other}: kn, deaths, endings, batches, runs, seeds, stalls")),
    };
    Ok(rows.iter().map(|r| strip_id(r).to_string()).collect())
}

/// A row with its `null` fields dropped: an `option<..>` field is NONE when absent, and a
/// JSON null is not NONE to SurrealDB.
fn absent_nulls(v: Value) -> Value {
    match v {
        Value::Object(m) => Value::Object(m.into_iter().filter(|(_, v)| !v.is_null()).collect()),
        other => other,
    }
}

/// A row without its record id, for printing.
fn strip_id(v: &Value) -> Value {
    match v {
        Value::Object(m) => Value::Object(
            m.iter()
                .filter(|(k, _)| *k != "id")
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// The road's filters (`query road`), all optional.
#[derive(Debug, Default, PartialEq, Eq)]
struct RoadFilter {
    /// A SurrealQL duration: `24h`, `1d`, `7d`, `30d`.
    since: Option<String>,
    seed: Option<String>,
    /// One race's run id, to hold the road against that race's `results summary`.
    race: Option<String>,
    main: bool,
    real: bool,
    /// Phase B's view: wide and scoreboard races only (the Road's default).
    wide: bool,
}

fn road_filter(args: &[String]) -> Res<RoadFilter> {
    let mut f = RoadFilter::default();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--since" => {
                let d = it.next().ok_or("--since needs a duration (24h, 7d)")?;
                let ok = d.len() > 1
                    && d[..d.len() - 1].bytes().all(|c| c.is_ascii_digit())
                    && matches!(d.as_bytes()[d.len() - 1], b'h' | b'd' | b'w');
                if !ok {
                    return Err(format!("--since {d}: a number and h, d or w"));
                }
                f.since = Some(d.clone());
            }
            "--seed" => f.seed = Some(it.next().ok_or("--seed needs a name")?.clone()),
            "--race" => f.race = Some(it.next().ok_or("--race needs a run id")?.clone()),
            "--main" => f.main = true,
            "--real" => f.real = true,
            "--wide" => f.wide = true,
            other => return Err(format!("road: unknown option {other}")),
        }
    }
    Ok(f)
}

/// The road's lines for the filter (road.rs).
async fn road_query(db: &Surreal<Db>, f: &RoadFilter) -> Res<Vec<String>> {
    let mut wheres = Vec::new();
    if let Some(d) = &f.since {
        // `at` is UTC RFC 3339 to the second, so a string compare is a time compare.
        wheres.push(format!(
            "at >= time::format(time::now() - {d}, '%Y-%m-%dT%H:%M:%SZ')"
        ));
    }
    if f.seed.is_some() {
        wheres.push("seed = $seed".to_owned());
    }
    if f.race.is_some() {
        wheres.push("race_run = $race".to_owned());
    }
    if f.main {
        wheres.push("on_main = true".to_owned());
    }
    if f.real {
        wheres.push("real = true".to_owned());
    }
    if f.wide {
        wheres.push("(wide = true OR scoreboard = true)".to_owned());
    }
    let mut q = String::from(
        "SELECT race_run, bot, seed, stage, from_rank, reached, tick, leg_ticks, ending, killer, doing FROM leg_try",
    );
    if !wheres.is_empty() {
        q.push_str(" WHERE ");
        q.push_str(&wheres.join(" AND "));
    }
    let mut r = run(
        db,
        db.query(q)
            .bind(("seed", f.seed.clone()))
            .bind(("race", f.race.clone())),
    )
    .await?;
    let rows: Vec<Value> = r.take(0).map_err(err)?;
    let rows: Vec<road::LegRow> = rows
        .into_iter()
        .map(serde_json::from_value)
        .collect::<Result<_, _>>()
        .map_err(err)?;
    let title = format!(
        "since {}, {}, {}{}{}",
        f.since.as_deref().unwrap_or("the start"),
        f.seed
            .as_deref()
            .map_or("every seed".to_owned(), |s| format!("seed {s}")),
        if f.main { "main" } else { "main and branches" },
        f.race
            .as_deref()
            .map_or(String::new(), |r| format!(", race {r}")),
        if f.real { ", real only" } else { "" },
    ) + if f.wide {
        ", wide and scoreboard races"
    } else {
        ""
    };
    Ok(road::road_lines(&rows, &title))
}

/// The dashboard export (export.rs) to `out`: (legs, runs).
async fn export_to(db: &Surreal<Db>, out: &Path, stamp: &str) -> Res<(usize, usize)> {
    let legs = select_all(db, &export::select(export::LEG_FIELDS, "leg_try", "")).await?;
    let runs = select_all(
        db,
        &export::select(export::RUN_FIELDS, "run", export::RUN_FILTER),
    )
    .await?;
    let file = std::fs::File::create(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let mut w = std::io::BufWriter::new(file);
    serde_json::to_writer(&mut w, &export::export(stamp, &legs, &runs)).map_err(err)?;
    std::io::Write::flush(&mut w).map_err(|e| format!("{}: {e}", out.display()))?;
    Ok((legs.len(), runs.len()))
}

/// Add every batch under the paths: (added, already in the store). Seed rows under the same
/// paths are upserted beside them (issue 69).
async fn add_all(
    db: &Surreal<Db>,
    paths: &[String],
    force: bool,
    main: &MainSet,
) -> Res<(u32, u32)> {
    let files = batches_under(paths);
    if files.is_empty() {
        // A race whose lanes all failed has none; said, not an error, so the races beside it
        // in the same add go in.
        println!("ingest: no batch.rsb found");
        return Ok((0, 0));
    }
    schema(db).await?;
    let seed_files = seed_rows_under(paths);
    let mut seed_rows = 0;
    for f in &seed_files {
        seed_rows += add_seed_rows(db, f).await?;
    }
    if !seed_files.is_empty() {
        println!(
            "ingest: {seed_rows} seed rows from {} files",
            seed_files.len()
        );
    }
    let (mut added, mut skipped) = (0, 0);
    for f in &files {
        // A batch this build cannot read (another format version) is said and left out: it
        // would read no better on the next add.
        let b = match results::read_batch(f) {
            Ok(b) => b,
            Err(e) => {
                eprintln!("ingest: left out: {e}");
                skipped += 1;
                continue;
            }
        };
        if add_batch(db, f, &b, force, main).await? {
            added += 1;
        } else {
            skipped += 1;
        }
    }
    if let Some(m) = main {
        let marked = mark_main(db, m).await?;
        if marked > 0 {
            println!("ingest: {marked} commits marked on main");
        }
    }
    Ok((added, skipped))
}

/// `add`'s options before the store: `--force`, `--main <file>`.
fn add_options(args: &[String]) -> Res<(bool, MainSet, &[String])> {
    let (mut force, mut main) = (false, None);
    let mut rest = args;
    loop {
        match rest {
            [f, tail @ ..] if f == "--force" => {
                force = true;
                rest = tail;
            }
            [f, file, tail @ ..] if f == "--main" => {
                let text = std::fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?;
                main = Some(
                    text.lines()
                        .map(str::trim)
                        .filter(|l| !l.is_empty())
                        .map(str::to_owned)
                        .collect(),
                );
                rest = tail;
            }
            _ => return Ok((force, main, rest)),
        }
    }
}

async fn main_async(args: &[String]) -> Res<()> {
    match args {
        [cmd, rest @ ..] if cmd == "add" => {
            let (force, main, rest) = add_options(rest)?;
            let [store, paths @ ..] = rest else {
                return Err("usage: ingest add [--force] [--main <file>] <store> <paths>...".to_owned());
            };
            let db = open(Path::new(store)).await?;
            let (added, skipped) = add_all(&db, paths, force, &main).await?;
            println!("ingest: {added} batches added, {skipped} already in the store");
            Ok(())
        }
        [cmd, store, what, opts @ ..] if cmd == "query" && what == "road" => {
            let f = road_filter(opts)?;
            let db = open(Path::new(store)).await?;
            for line in road_query(&db, &f).await? {
                println!("{line}");
            }
            Ok(())
        }
        [cmd, store, what] if cmd == "query" => {
            let db = open(Path::new(store)).await?;
            for line in query(&db, what).await? {
                println!("{line}");
            }
            Ok(())
        }
        [cmd, store, out, stamp] if cmd == "export" => {
            let db = open(Path::new(store)).await?;
            let (legs, runs) = export_to(&db, Path::new(out), stamp).await?;
            println!("ingest: exported {legs} legs and {runs} runs to {out}");
            Ok(())
        }
        [cmd, store, race_run, bot] if cmd == "case" => {
            let db = open(Path::new(store)).await?;
            let key = format!("{race_run}/{bot}");
            let row: Option<Value> = db.select(("run", key.as_str())).await.map_err(err)?;
            let row = row.ok_or_else(|| format!("no run {key}"))?;
            let case: Case = serde_json::from_value(row.get("case").cloned().unwrap_or(Value::Null))
                .map_err(|e| format!("run {key}: the case does not read back: {e}"))?;
            print!("{}", case.render());
            Ok(())
        }
        _ => Err("usage: ingest add [--force] [--main <file>] <store> <paths>... | query <store> <view> | query <store> road [--since 7d] [--seed s] [--race id] [--main] [--real] [--wide] | case <store> <run> <bot> | export <store> <out.json> <stamp>".to_owned()),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let rt = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .thread_stack_size(10 * 1024 * 1024)
        .build()
    {
        Ok(rt) => rt,
        Err(e) => {
            eprintln!("ingest: {e}");
            return ExitCode::FAILURE;
        }
    };
    match rt.block_on(main_async(&args)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("ingest: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use results::{Batch, Case, Coverage, Doing, Ending, FORMAT_VERSION, Row, Source};
    use world::Stage;

    use super::*;

    fn cases_commit() -> String {
        "c0ffee0000000000000000000000000000000000".to_owned()
    }

    fn case(bot: &str, stage: Option<Stage>, ending: Ending) -> Case {
        Case {
            format_version: FORMAT_VERSION,
            run: "r1".to_owned(),
            bot: bot.to_owned(),
            commit: "c0ffee0000000000000000000000000000000000".to_owned(),
            lane: 0,
            start: "spawn".to_owned(),
            source: Source::Real,
            stage_reached: stage,
            ending,
            death_text: None,
            first_hit: None,
            hits: Vec::new(),
            doing: Doing {
                task: "idle".to_owned(),
                why: "test".to_owned(),
            },
            items_gained: BTreeMap::new(),
            items_lost: BTreeMap::new(),
            swings_sent: 0,
            swings_landed: 0,
            volley: None,
            health: None,
            pos: None,
            dimension: None,
            server_ticks: 100,
            wall_ms: 5000,
            recording: None,
            replay: "-".to_owned(),
            stream: None,
            plan: None,
            story: None,
        }
    }

    /// Writes a batch of these cases into `dir`, as the race does.
    fn write_batch(dir: &Path, cases: &[Case]) {
        std::fs::create_dir_all(dir).unwrap();
        let rows = cases
            .iter()
            .map(|c| {
                let f = format!("{}.case.rsc", c.bot);
                results::write(&dir.join(&f), c).unwrap();
                Row {
                    bot: c.bot.clone(),
                    stage_reached: c.stage_reached,
                    ending: c.ending.clone(),
                    signature: c.signature(),
                    server_ticks: c.server_ticks,
                    wall_ms: c.wall_ms,
                    case: Some(f),
                    recording: None,
                    aim: None,
                    pearls: None,
                    eyes: None,
                    end: None,
                    stage_ticks: Vec::new(),
                    aim_tick: None,
                }
            })
            .collect();
        let n = cases.len() as u64;
        let b = Batch {
            format_version: FORMAT_VERSION,
            run: "r1".to_owned(),
            commit: cases[0].commit.clone(),
            lane: 0,
            start: "spawn".to_owned(),
            source: Source::Real,
            config_hash: "0".to_owned(),
            bots: u32::try_from(cases.len()).unwrap(),
            server: "test".to_owned(),
            server_tick_rate: 20.0,
            rows,
            coverage: Coverage {
                runs: n,
                cases: n,
                ..Coverage::default()
            },
        };
        results::write(&dir.join("batch.rsb"), &b).unwrap();
    }

    #[test]
    fn the_store_folds_k_over_n_deaths_and_cases() {
        let root = std::env::temp_dir().join(format!("ingest-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let lane = root.join("lane");
        write_batch(
            &lane,
            &[
                case("a", Some(Stage::Table), Ending::Cap),
                case(
                    "b",
                    Some(Stage::InWorld),
                    Ending::Death {
                        killer: "death.attack.mob zombie".to_owned(),
                    },
                ),
                case("c", Some(Stage::End), Ending::Cut),
            ],
        );
        // Issue 69: two snapshots' seed rows beside the batch, the same win twice by bot.
        let row = |seed: &str, stage: &str, ticks: i64, bot: &str| results::seeds::SnapTime {
            seed: seed.to_owned(),
            stage: stage.to_owned(),
            ticks,
            commit: "c0ffee0".to_owned(),
            run: "r1".to_owned(),
            lane: 0,
            bot: bot.to_owned(),
            kind: None,
        };
        std::fs::write(
            lane.join("seed-rows-r1.toml"),
            results::seeds::rows_toml(
                &[
                    row("typecraft", "win", 466_498, "a"),
                    row("typecraft", "win", 470_000, "b"),
                    row("desert", "log", 900, "a"),
                ],
                &[results::seeds::Stall {
                    seed: "desert".to_owned(),
                    stage: "log".to_owned(),
                    k: 1,
                    n: 3,
                    reasons: vec![results::seeds::Reason {
                        signature: "cap  | walk | wood".to_owned(),
                        n: 1,
                    }],
                    bot: "a".to_owned(),
                    run: "r1".to_owned(),
                    lane: 0,
                    last_task: "walk: to the log (wood) -> open".to_owned(),
                }],
            )
            .unwrap(),
        )
        .unwrap();
        // The tracker's race files (brain/ruststeve/design/tracker.md): the race's inputs and its
        // lanes, at the race's root above the lane.
        std::fs::write(
            root.join("race-inputs-r1.toml"),
            "at = \"2026-12-04T08:00:00Z\"\ngoal = \"race\"\ncap = \"72000\"\nscoreboard = \"true\"\nwide = \"true\"\nfrontier = \"true\"\n",
        )
        .unwrap();
        // Phase B: the race's triage names b's snapshot from before its wall.
        std::fs::write(
            root.join("triage-r1.toml"),
            "format = 1\nrun = \"r1\"\ncommit = \"c\"\nstart = \"spawn\"\nruns = 2\nwins = 0\n\n[[signature]]\nkey = \"log|death|death.attack.mob zombie\"\ntitle = \"t\"\ntoward = \"log\"\nending = \"death\"\nreason = \"death.attack.mob zombie\"\nbots = 1\nseeds = [\"jungle\"]\n\n[[signature.cases]]\nbot = \"b\"\nlane = 0\nseed = \"jungle\"\nreached = \"in_world\"\nserver_ticks = 100\ntask = \"unknown\"\nsnapshot = \"spawn\"\n",
        )
        .unwrap();
        std::fs::write(
            root.join("lanes.toml"),
            "[[lane]]\nlane = 0\nseed = \"jungle\"\nstart = \"spawn\"\nsnapshot = \"\"\n",
        )
        .unwrap();
        let store = root.join("store");
        let lane_s = vec![lane.to_string_lossy().into_owned()];
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let db = open(&store).await.unwrap();
            assert_eq!(add_all(&db, &lane_s, false, &None).await.unwrap(), (1, 0));
            // Idempotent: the same batch again adds nothing.
            assert_eq!(add_all(&db, &lane_s, false, &None).await.unwrap(), (0, 1));
            // A re-add writes a run's legs fresh: a leg an older ingest wrote and this one does
            // not enter goes (ingest 4).
            let _: Option<Value> = db
                .upsert(("leg_try", "r1/a/nether"))
                .content(json!({
                    "race_run": "r1", "bot": "a", "commit": "c", "lane": 0, "seed": "jungle",
                    "start": "spawn", "source": "real", "real": true, "on_main": false,
                    "scoreboard": false, "from_stage": "spawn", "from_rank": -1, "prev": "iron_kit",
                    "stage": "nether", "rank": 7, "reached": 1, "stopped": 0, "ending": "cap",
                    "killer": "", "doing": "", "why": "",
                }))
                .await
                .unwrap();
            assert_eq!(add_all(&db, &lane_s, true, &None).await.unwrap(), (1, 0));
            let stale: Option<Value> = db.select(("leg_try", "r1/a/nether")).await.unwrap();
            assert!(stale.is_none(), "{stale:?}");
            let kept: Option<Value> = db.select(("leg_try", "r1/a/table")).await.unwrap();
            assert!(kept.is_some(), "the legs it enters are written again");
            let kn = query(&db, "kn").await.unwrap();
            let get = |stage: &str| {
                kn.iter()
                    .map(|l| serde_json::from_str::<Value>(l).unwrap())
                    .find(|v| v["stage"] == stage)
                    .map(|v| (v["k"].as_i64().unwrap(), v["n"].as_i64().unwrap()))
                    .unwrap()
            };
            // The cut run is not counted; the death reached in_world.
            assert_eq!(get("in_world"), (2, 2));
            assert_eq!(get("table"), (1, 2));
            assert_eq!(get("end"), (0, 2));
            let seeds: Vec<Value> = query(&db, "seeds")
                .await
                .unwrap()
                .iter()
                .map(|l| serde_json::from_str(l).unwrap())
                .collect();
            assert_eq!(seeds.len(), 2, "{seeds:?}");
            let win = seeds.iter().find(|v| v["stage"] == "win").unwrap();
            // The least ticks, and the re-add upserted rather than doubled.
            assert_eq!(
                (win["ticks"].as_i64(), win["n"].as_i64()),
                (Some(466_498), Some(2))
            );
            let stalls = query(&db, "stalls").await.unwrap();
            assert_eq!(stalls.len(), 1, "{stalls:?}");
            assert!(stalls[0].contains("cap  | walk | wood x1"), "{stalls:?}");
            let deaths = query(&db, "deaths").await.unwrap();
            assert_eq!(deaths.len(), 1);
            assert!(deaths[0].contains("death.attack.mob zombie"), "{deaths:?}");
            // The tracker's fields on the run and its legs.
            let a: Value = db.select(("run", "r1/a")).await.unwrap().unwrap();
            assert_eq!(a["seed"], "jungle");
            assert_eq!(a["cap"], 72000);
            assert_eq!(a["scoreboard"], true);
            assert_eq!(a["from_stage"], "spawn");
            assert_eq!(a["on_main"], false);
            // Phase B: the wide flag, the stop signature, and the triage's snapshot.
            assert_eq!(a["wide"], true);
            assert_eq!(a["frontier"], true);
            assert_eq!(a["sig"], "stone_pickaxe|cap|unknown");
            assert_eq!(a["doing"], "idle", "no ledger: the case's doing");
            let b: Value = db.select(("run", "r1/b")).await.unwrap().unwrap();
            assert_eq!(b["sig"], "log|death|death.attack.mob zombie");
            assert_eq!(b["sig_title"], "Bot stops at log: killed by zombie");
            assert_eq!(b["pre_wall"], "spawn");
            let legs = select_all(
                &db,
                "SELECT bot, stage, reached, stopped, ending, at FROM leg_try ORDER BY bot, rank",
            )
            .await
            .unwrap();
            let legs: Vec<String> = legs
                .iter()
                .map(|v| {
                    format!(
                        "{} {} {}{}",
                        v["bot"].as_str().unwrap(),
                        v["stage"].as_str().unwrap(),
                        v["reached"],
                        v["stopped"]
                    )
                })
                .collect();
            // a reached table and stopped (cap) on the leg after; b died on the leg to log; the
            // cut run c entered none.
            assert_eq!(
                legs,
                [
                    "a in_world 10",
                    "a log 10",
                    "a table 10",
                    "a stone_pickaxe 01",
                    "b in_world 10",
                    "b log 01"
                ]
            );
            let leg: Vec<Value> = select_all(
                &db,
                "SELECT stage, entered, reached FROM leg WHERE stage = 'log'",
            )
            .await
            .unwrap();
            assert_eq!(
                (leg[0]["entered"].as_i64(), leg[0]["reached"].as_i64()),
                (Some(2), Some(1))
            );
            let stops = select_all(&db, "SELECT stage, ending, n FROM leg_stop ORDER BY rank")
                .await
                .unwrap();
            assert_eq!(stops.len(), 2, "{stops:?}");
            let road = road_query(&db, &RoadFilter::default()).await.unwrap();
            assert!(
                road.iter()
                    .any(|l| l.starts_with("| log | 1/2 | 1/2 50% |")),
                "{road:?}"
            );
            assert!(
                road.iter().any(|l| l.contains("frontier jungle: table")),
                "{road:?}"
            );
            // The main filter: nothing is on main until the --main file says so.
            let f = RoadFilter {
                main: true,
                ..RoadFilter::default()
            };
            assert!(road_query(&db, &f).await.unwrap()[0].starts_with("road: 0 runs"));
            // Forced again with main: the same rows, one edge each, and now on main.
            let main: MainSet = Some([cases_commit()].into_iter().collect());
            assert_eq!(add_all(&db, &lane_s, true, &main).await.unwrap(), (1, 0));
            let edges = select_all(&db, "SELECT count() AS n FROM played GROUP ALL")
                .await
                .unwrap();
            assert_eq!(edges[0]["n"], 3, "{edges:?}");
            let ran = select_all(&db, "SELECT count() AS n FROM ran GROUP ALL")
                .await
                .unwrap();
            assert_eq!(ran[0]["n"], 3, "{ran:?}");
            assert!(road_query(&db, &f).await.unwrap()[0].starts_with("road: 2 runs"));
            // The race is dated 2026-12-04 08:00Z; a day from now is only true near that time,
            // so the window is checked from the other side: a hundred years holds it.
            let century = RoadFilter {
                since: Some("36500d".to_owned()),
                ..RoadFilter::default()
            };
            assert!(road_query(&db, &century).await.unwrap()[0].starts_with("road: 2 runs"));
            assert_eq!(
                road_filter(&["--since".to_owned(), "7x".to_owned()]).map_err(|_| ()),
                Err(())
            );
            let row: Option<Value> = db.select(("run", "r1/b")).await.unwrap();
            let back: Case = serde_json::from_value(row.unwrap()["case"].clone()).unwrap();
            assert_eq!(
                back,
                case(
                    "b",
                    Some(Stage::InWorld),
                    Ending::Death {
                        killer: "death.attack.mob zombie".to_owned(),
                    }
                )
            );
        });
        drop(rt);
        let _ = std::fs::remove_dir_all(&root);
    }
}
