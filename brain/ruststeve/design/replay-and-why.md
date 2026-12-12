---
title: Replay and why
description: How to record a run, verify it replays exactly (one fold checked at every checkpoint), export it as text, ask why for the world at any moment, print a slice of its blocks and ask the planner again there (replan); what each tool is for.
type: how-to
tags: [replay, why, recording, debugging]
aliases: [seen binary, replay verify, replay export, why binary, replan, replan binary, --route, --steps, --blocks, --radius, block slice, --force, debug a run, fold a recording]
status: verified
lastUpdated: 2026-12-12
verifiedAgainst: ruststeve@75a62118
sourceRefs:
  - "ruststeve:crates/replay/src/bin/replay.rs#fn verify(path: &Path, force: bool) -> Result<(), String> {"
  - "ruststeve:crates/replay/src/bin/why.rs#fn print_world(w: &World, events: u64) {"
  - "ruststeve:crates/record/src/lib.rs#pub fn check_commit(header: &Header, own: &str, force: bool) -> Result<(), String> {"
  - "ruststeve:crates/replay/src/bin/memkinds.rs#fn kinds(w: &World) -> BTreeMap<(String, String), u64> {"
  - "ruststeve:crates/replay/src/plan_check.rs#pub fn verify_plan("
  - "ruststeve:crates/replay/src/bin/view.rs#fn feet(w: &World) -> Option<[f64; 3]> {"
related:
  - "[[ruststeve/design/_moc|Design]]"
  - "[[recordings]]"
  - "[[incident-to-regression]]"
---

# Replay and why

## Steps (in `nix develop`)
1. Record: `cargo run -p bot -- --seconds 120 --record target/recordings/<name>.rsr` against `xtask server` ([[connection]]).
2. Verify: `cargo run -p replay -- verify <file>` folds every event and compares effects and checkpoints; it prints one line for the fold from the start and one for each of two refolds, and fails on any mismatch (`replay::verify`, below).
3. Look: `cargo run -p replay -- export <file>` prints one record per line (packets as hex, controls as their fields, checkpoints as a summary) for grep and diff.
4. Ask: `cargo run -p replay --bin why -- <file> --at <server ticks>` (or `--event <n>`) folds to that moment, starting from the last checkpoint before it, and prints the dimension, the player's position, health and footing, the ten nearest entities with their health and position (issue 76: a hunt's NoPath is read against the prey's cell), the inventory and nearby sightings. The planner's branches print here once there is a planner (issue 09). `--seen cobweb,rail,spawner` (issue 76) lists every block of those kinds in the world the bot held within `--radius` (64 when not given) at every height, nearest first, each with its distance, "seen" or "unseen" by the seen rule at that moment (`plan::seen::source`), and memory's first sighting tick for the kinds memory watches (a spawner; "-" for a cobweb or a rail, which memory does not watch).

## Verify is linear (issue 16, `docs/problems/race-tooling.md` wall 2)
- One fold from the start compares every step's effects and every checkpoint's world. A checkpoint that matches proves a fold from it would go as the running one does, so only the middle checkpoint and the last are folded again (they prove `Folder::from_checkpoint`). The first version folded again from every checkpoint: a three-hour recording has 180, and the lane's replay took most of an hour.
- A run resumed from a snapshot starts with the snapshot's memory, which no event carries: the bot writes that world as a checkpoint before the first event and `Folder::take_start` begins the fold from it. An older resumed recording, whose first checkpoint differs from the fold in the memory alone, is taken as the truth and said so, not counted a mismatch.
- A checkpoint that differs is counted once: the fold goes on from the recorded world.
- The binary reads a record at a time (`replay::verify_stream`): it holds the records from one checkpoint to the next and one world, and folds again from the last checkpoint only, so a five-hour recording (250 worlds) needs the memory of one. `replay::verify` over a whole slice (two refolds) is kept for tests.

`why` prints, under the player line, the window open, the click in flight (clicks sent and answered), the cursor and the held slot (fx-stall #195): every hand-swap waits while a window is open, and a place that stalls with no note is read from that line.

## The bot's own decisions again: verify --plan (repro-case, Dec 2026)
- Since Dec 2026 a recording holds the planner whole: a `PlanCheckpoint` record (the plan before its step, and the controls last sent) on the first planner step at or past each 1,200 ticks. Older recordings have none.
- `replay verify <file> --plan [--at <ticks>] [--steps <n>] [--goals config/goals.toml]` begins at the first plan checkpoint at or past `--at`, steps that plan on the folded world where the bot stepped it (after the tick's packets, before its own notes, controls and acts), and compares what it makes with what was recorded; the fold goes on with the recorded events. Each later plan checkpoint is compared with the plan stepped here, then taken as the truth. It prints the steps, the differing ones, the first difference's tick and up to 12 differences in full.
- On an unmodified recording of its own commit it finds 0 (`replay/tests/plan_and_case.rs`); on an older one with `--force`, the first difference is where today's planner decides otherwise: the wrong decision found again, or where a fix changes it.
- A checkpoint is compared with the stepped plan as a recording carries both (`record::as_recorded`: `serde(skip)` caches and per-tick fields reset), and a difference names its fields (`plan_check::differing_fields`) and shows both values the first time.
- `replay case <file> --at <ticks> --out cases/<name> --stop <ticks> ...` cuts an exact case, and `replay parity <file> --case <dir> --at <ticks> [--decide <tick>]` finds where a case's run leaves the recording and why ([[incident-to-regression]]).

## Asking the planner again: replan (issue 16, wall 6)
- `cargo run -q --release -p replay --bin replan -- <file.rsr> --at <ticks> --route x,y,z [--range 2] [--nodes 6000] [--force]`: `plan::path::plan` from the bot's feet to within `--range` of the cell (0 is the cell itself): how it ended, waypoints, cost, nodes; whether the feet's cell is a start and why not; when it did not arrive, the moves the route's end has and each cell beside it nearer the goal that no move enters, with the reason (no floor and what is under, the block and class in the feet or head cell, lava beside and where).
- `... --bin replan -- <file.rsr> --at <ticks> --steps N [--goal race] [--force]`: a new planner (a recording does not hold one; a `.rsm` moment does) stepped N times on that world, its notes and acts printed. Open loop ([[replay-limits]]): the body moves by the client's physics, no server answers a dig.
- `... --bin why -- <file.rsr> --at <ticks> --blocks x,y,z --radius 15 --ys lo,hi [--force]`: a 31 by 31 slice a layer; short codes in the grid, every block's full name and count in the legend, `*` the centre, `@` the bot's feet. Without `--radius` and `--ys`: 3 each way, 2 under to 3 over.
- `... --bin seen -- <file.rsr> [--kinds pumpkin,carved_pumpkin] [--every 200] [--chunks 6] [--at x,y,z] [--force]` (issue 80): every cell of the kinds seen with an exposed face (`plan::cast::seen`) in the loaded overworld columns near the feet, looked at every `--every` ticks; each cell at its first sight (tick, the bot's distance, the distance from `--at` or from the feet at the first look) and a summary (counts within 32, 64, 96). Sections whose palette cannot hold the kind are skipped.
- These print blocks the bot had loaded, seen or not: tools for reading a run, never an input to the bot.

## Memory under today's rule: memkinds (issue 82)
`memkinds <file.rsr> ...` folds the world from the start, taking a resumed run's recorded start state and never a later checkpoint. So every sighting is the current watched rule applied to the recorded packets. It prints the sightings and cells on record at the start and at the end, and the cells on record by dimension and block kind. Issue 82 used it to count the gold that `memory::BARTER_WATCHED` adds to a Nether run ([[memory-sightings]]).

## For a person to watch: view (the site's replay page, Dec 12, 2026)
`view <file.rsr> --out view.json [--every 100] [--radius 8]` folds a recording from its start and writes a rendering for the browser: the bot's place, yaw, health and food every second, and every `--every` ticks the cube of blocks round it as it knew them (run-length coded against a palette of names; 0 is air, 1 is a cell not loaded), the entities within 16 blocks and the inventory when it changed. A game hour is about 2 MB of JSON, 120 KB as zstd (probe 49022691056, `rs-l00-b01` of race 48983295016).
- The race's publish step writes one for every bot with a prewall snapshot, as `view-<bot>-<run>.json.zst` on the race's release, beside its exact case.
- The Pages build (`site/scripts/fetch-replays.ts`) takes, for each open bot-failure issue, the first of its cases that has one, into `static/data/replay/`; the page is `/replay?run=<run>&bot=<bot>` and the issue's chip on the front page links to it. A race from before the view has none, so its issue has no link.
- The page draws the bot's own knowledge of the world, never the server's: a map from above cut at its head (walls, steps, drops), a section through its row, the last minute's path, mobs and items, what it held, its health over the run and the stages it reached.
- It is a rendering, never a recording: recordings stay MessagePack ([[recordings]]), and nothing reads a view back.

## Rules
- Run a recording at its own commit: check out the header's `commit` first. `replay` and `why` refuse another commit's file unless `--force`, because a fold with newer code drifts.
- A mismatch on a commit that should not have changed behaviour is nondeterminism or an unintended change; both are bugs ([[determinism-rules]]).

## Example
The first `why` asked of a 75 s recording showed a zombie 0.4 blocks from the idle bot at tick 600, health 13: the reason earlier idle sessions ended at health 0. Survival is issue 12.

## The planner's decisions
Since issue 09a every planner decision (a task started, ended or failed, with why) is written into the recording as a note; `why` prints the last ones up to the moment ([[planner]]).

## See also
- [[recordings]] - the format.
- [[replay-limits]] - open loop versus closed loop.
