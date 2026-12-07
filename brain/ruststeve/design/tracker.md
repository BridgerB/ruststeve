---
title: The tracker
description: How far runs get, how long each leg takes and where they stop - the leg math ingest writes into the insight store (leg_try rows, the leg and leg_stop views, `ingest query road`), how snapshot-started runs count, the race-inputs file race.yml publishes, the dashboard export ingest writes beside the store, the hal loop that keeps a local copy of it, and steve's Road and Trends pages that read it.
type: reference
tags: [insight, tracker, road, trends, ingest, steve, hal, scoreboard, export]
aliases: [tracker, road, trends, leg_try, leg view, leg_stop, query road, race-inputs, tracker-loop, scoreboard race, nightly race, funnel, leg conversion, wall, dashboard export, dashboard.json]
status: verified
lastUpdated: 2026-12-06
verifiedAgainst: ruststeve@5e97f66
sourceRefs:
  - "ruststeve:crates/ingest/src/road.rs#pub fn legs(from: Option<Stage>, reached: Option<Stage>, ticks: &[(Stage, u64)]) -> Vec<Leg> {"
  - "ruststeve:crates/ingest/src/road.rs#pub fn from_stage(start: &str, ticks: &[(Stage, u64)], snapshot: &str) -> Option<Option<Stage>> {"
  - "ruststeve:crates/ingest/src/road.rs#pub fn road(rows: &[LegRow]) -> Vec<(Stage, StageRow)> {"
  - "ruststeve:crates/ingest/src/road.rs#pub fn wall(road: &[(Stage, StageRow)]) -> Option<(Stage, u64)> {"
  - "ruststeve:crates/ingest/src/main.rs#async fn mark_main(db: &Surreal<Db>, main: &BTreeSet<String>) -> Res<usize> {"
  - "ruststeve:crates/ingest/src/main.rs#const INGEST: i64 = 5;"
  - "ruststeve:crates/ingest/src/road.rs#pub const SETTLE_TICKS: u64 = 20;"
  - "ruststeve:crates/ingest/src/road.rs#pub same_tick: u64,"
  - "ruststeve:schema/insight-v1.surql#DEFINE TABLE IF NOT EXISTS leg_try SCHEMAFULL;"
  - "ruststeve:schema/insight-v1.surql#DEFINE TABLE IF NOT EXISTS leg AS"
  - "ruststeve:schema/insight-v1.surql#DEFINE TABLE IF NOT EXISTS leg_stop AS"
  - "ruststeve:.github/workflows/race.yml#} > \"race-inputs-${{ github.run_id }}.toml\""
  - "ruststeve:.github/workflows/ingest.yml#- name: Every race's batches not yet added, added"
  - "ruststeve:.github/workflows/ingest.yml#- name: Replace the dashboard export on insight-latest"
  - "ruststeve:crates/ingest/src/export.rs#pub fn export(store: &str, legs: &[Value], runs: &[Value]) -> Value {"
  - "ruststeve:crates/ingest/src/export.rs#pub const RUN_FILTER: &str = \" WHERE counted = true AND from_rank != NONE\";"
related:
  - "[[ruststeve/design/_moc|Design]]"
  - "[[insight-store]]"
  - "[[data-out]]"
  - "[[race-and-results]]"
  - "[[measurement-rules]]"
  - "[[triage]]"
---

# The tracker

Bridger's view of how the bot is doing, from the [[insight-store]]: how far runs get, how long each leg takes (fastest and median), how many get past each step, and where and why they stop. clojurecraft answered the same questions from medians of medians, with no per-run rows and everything measured from setting off; here every number is a fold of per-run rows, and runs started from a snapshot count.

## The leg math

A **leg** is the climb from one stage of the ladder (`world::Stage`, in_world to win) to the next. Each counted run (every ending but `cut`) becomes a `leg_try` row for each leg it entered:

- It **enters** the leg to stage *s* once it holds the stage before *s*: from spawn it enters the first leg (to in_world) at once; from a snapshot, the leg after the snapshot's stage.
- It **reaches** *s* (`reached 1`), or it **stops** on the leg (`stopped 1`): a death, the cap, no-progress, a kick or an error alike. A cap is a stop: the bot did not get through in the time it had.
- `tick` is the session tick *s* was first reached (`Row::stage_ticks`, filled from the ledger for rows from before issue 56), and `leg_ticks` is that tick minus the stage before's.

**Leg conversion** is reached / entered: of the runs that held the stage before, the share that got this one. This is the leak meter clojurecraft lacked. **From spawn k/n** counts only runs from spawn (start `spawn` or `fresh`): k reached *s*, n is every run from spawn. **Time from spawn** (median, fastest) is the tick itself, so only runs from spawn give it. Quartiles are nearest rank (`results::quartiles`), the same as `results summary`'s per-stage ticks table, so the two agree on a race.

A leg reached on the **same tick** as the stage before (`leg_ticks` 0) counts in conversion but not in the leg's times: one item or one step often meets several rungs at once (of 1,875 spawn runs that got the iron kit, 1,874 had it on the tick of their gear), and those zeros pulled every leg median from ready on to 0:00. The Road's `same tick` column counts them.

The **wall** is the leg below 50% conversion with the most stops. The **frontier** per seed is the furthest stage any real run from spawn reached, with the first run (lowest race id) to reach it.

## Snapshot starts

A run's start stage (`from_stage`, `from_rank`): `spawn` (rank -1) for the spawn and fresh starts; else the top of the ladder held at its first stage tick (a snapshot's own ladder, what `results summary` calls "held at the start"); else the stage in its snapshot asset's name (`snapshot-<stage>-...`). A run whose start stage cannot be told (a made-up start with no ticks, a `stuck` snapshot) gets no leg rows. So relay and frontier races feed the legs after their snapshot, and never the counts from spawn.

"Held at the start" is every stage reached within `SETTLE_TICKS` (20) of the first stage tick: a snapshot's kit can land a second after its first tick. A run whose start says `spawn` but that held in_world and more in that window began on a played world (before the `snapshot` start, races restored a world under `spawn`: 2,698 bots of 318 races held the ladder to the Nether at tick 20), so it counts from that stage (ingest 3; before it these were runs from spawn with 0-tick legs).

`real` is true for the real server from a real start (spawn, fresh or snapshot) and not a `dev-` snapshot ([[development-starts]]).

## Where the fields come from

- **race-inputs-&lt;id&gt;.toml**: race.yml's existing `publish` job writes the dispatch's inputs (goal, cap, hold, revive, minutes, bots, lanes, start, snapshot, seed, relay, leg, scoreboard), the ref, the commit and the publish time (`at`, UTC), and uploads it beside `lanes.toml`. No new job.
- **lanes.toml**: each lane's seed and snapshot.
- **release.toml**: ingest.yml writes the release's `created_at`, the time of every race from before race-inputs.
- **on_main**: `ingest add --main <file>` (ingest.yml passes `git rev-list origin/main` from a full checkout) marks each commit, run and leg whose commit is on main. Marks only grow, since main does.

ingest 2 (`batch.ingest`) re-adds every batch an older ingest wrote; ingest.yml's seen list is versioned with it (`insight-seen-v5.txt` for ingest 5) for that one re-walk of every race (about 1,200 races, 2 GB packed), done 40 races at a time so the runner's disk holds. `add --force` re-adds any batch. Ingest 3 also stores `doing` as the task the run's ledger saw begin last and `why` its reason there (the newest note was a count note in every End death of Dec 2 to 4: "iron search: run total"), the stop signature and `wide` ([[triage]]).

`ingest query <store> road [--since 7d] [--seed s] [--race id] [--main] [--real] [--wide]` prints the road in about 40 lines: the frontier, the wall and a row per stage. Agents read it instead of heavy race summaries. `--race` holds one race against its `results summary`. `--wide` is the Road's default view: wide and scoreboard races only (Phase B), so an agent's iron-kit race does not read as stops at the Nether.

## hal

`/storage/Developer/rs-agents/tracker-loop.sh` runs on hal every 5 minutes, with no LLM and no runners: one API call for insight-latest's `dashboard.json.zst` asset (download by public URL, unpack with zstd, rename into place as `/storage/Developer/rs-tracker/dashboard.json`), main's first-parent merges from a bare clone (for Trends' merge axis), one API call for the race runs in progress (their `progress-lane-N.txt` by public URL, the Road's running-now strip), and once a Denver day from 1:07 AM the **scoreboard race**: `race.yml` on main, the first eight seeds, one lane each, 14 bots from spawn, cap 72,000, `scoreboard=true`. Eight runners a night; Trends draws it as its own like-for-like line.

steve (`BridgerB/steve`) serves `/road` and `/trends` on hal from an adapter-node build (`ADAPTER=node`), reading the local `dashboard.json` with `node:fs` (no SurrealDB on hal); its fold is a hand-kept copy of `road.rs` with the same tests.

## The dashboard export

hal used to download the whole store (2.2 GB) on every change: tens of GB a day. Now the ingest job, right after it uploads the store, runs `ingest export <store> dashboard.json <stamp>` and uploads `dashboard.json.zst` beside it on insight-latest (and once when the asset is missing, even with no new race). It holds only what the pages read: every `leg_try` row's seventeen fields and every counted `run` with a `from_rank`, the same two selects steve made against the store. JSON, because steve reads it with `JSON.parse` and no native addon; columnar (`{fields, rows}`, names once) because the keys were most of its bytes; zstd on the wire. It carries a `version` (steve refuses one it does not know) and the ingest run that made it. From ingest 3 the legs carry `wide` and `goal` (and, since Dec 6, `frontier`: the frontier relays, [[triage]]), the runs their stop signature, and a `failures` list (the auto-issues' entries, [[triage]]); fields are read by name, so the version stays 1. The store stays the truth and the `ingest query` source; the export is a view rebuilt from it on every upload, so the pages' numbers are the store's.
