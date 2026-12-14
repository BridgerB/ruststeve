---
title: From incident to regression test
description: The lifecycle of a bot-failure issue (capture, reproduce, exact case, fix, prove, close) and the exact case built for it - replay case cuts a bot's recording into cases/<name>/, run in the lockstep sim on every CI run - with the original FUNCTIONAL.md design it came from.
type: how-to
tags: [incident, regression, flight-recorder, debugging]
aliases: [flight recorder, INCIDENT.md, regression recording, diagnosis, exact case, cases directory, replay case, PlanCheckpoint, expected-fail case]
status: verified
lastUpdated: 2026-12-14
verifiedAgainst: ruststeve@8b90dbf5
sourceRefs:
  - "ruststeve:crates/bot/src/case.rs#pub fn cut(header: &record::Header, records: &[Record], c: &Cut) -> Result<Case, String> {"
  - "ruststeve:crates/bot/src/case.rs#pub fn run(case: &Case, table: &Arc<plan::make::Table>, goal_items: BTreeMap<String, i32>) -> Ran {"
  - "ruststeve:crates/bot/tests/cases.rs#fn every_case_stops_or_passes_as_it_says() {"
  - "ruststeve:crates/record/src/lib.rs#    PlanCheckpoint {"
  - "ruststeve:FUNCTIONAL.md#Every stuck point goes through the same pipeline, so every bug ends up permanently guarded:"
  - "ruststeve:FUNCTIONAL.md#It keeps the last N ticks of snapshots in a VecDeque (start with 600 ticks, 30 seconds of game time)."
  - "ruststeve:FUNCTIONAL.md#Cut the window into recordings/regressions/<name>.jsonl and assert a property of the decision at the incident tick, not an exact output."
related:
  - "[[ruststeve/design/_moc|Design]]"
  - "[[expectations-and-watchdog]]"
  - "[[blaze-debugging-method]]"
---

# From incident to regression test

Every stuck point takes the same path, so every bug ends up permanently guarded. A failure is a value: the exact starting point just before the bot went wrong, kept so the bot gets stuck there again, then fixed, then shown to get past it.

## What is built (repro-case, Dec 2026)
- **The plan is in the recording.** A `PlanCheckpoint` record (the planner whole before its step, every 1,200 ticks) beside each world checkpoint ([[replay-and-why]]). With it a fold reproduces the bot's own decisions: `replay verify --plan` steps the planner on the folded world and diffs controls, acts and notes against the record, 0 on an unmodified recording of its commit.
- **An exact case.** `replay case <rsr> --at <ticks> --out cases/<name> --stop <ticks> [--issue N] [--signature s] [--idle ticks] [--radius columns]` takes the last plan checkpoint at or before `--at` and writes:
  - `case.toml`: source (recording, run, bot, commit, seed), the cut's tick, body place and look, health, food, held slot, stage, time of day, the inventory by slot, the entities in view, and `[expect]` (issue, signature, stop tick, `idle_limit`, `pass_ticks` 6,000, `status`);
  - `world.rsw`: the chunk columns round the body (`--radius`, 4 by default: the first case runs true at 4, about 390 KB, and the hooks refuse a file over 500 KB) as the server sent them, the block changes over them, and `later`: the blocks others changed after the cut up to the stop (each block update the bot's own digs and uses did not make and no fluid ran), with the world tick each came at;
  - `memory.rsw`, `plan.rsw`: the bot's memory (never distrusted: its own of that moment) and plan;
  - `bot.rsw`: what else the bot knew and the planner reads: the entities it had seen, its tools' wear, its player state (attributes, saturation, air).
  The drops of blocks broken after the cut keep the spawn packet's velocity as well as its place (Dec 13): a drop cut before that launches 0.2 up with no sideways draw, and case `186-escape-noprogress` passed on main only through it (its flint sat still in the dug cell); re-cut, it stops as the bot did.
  `case.toml` also keeps the world's own tick count (`world_ticks`: the planner times its tasks by it) and the tick seed at the cut (`tick_seed`: the planner draws on it). It keeps the clock's day count too (`day`, `World::day_count` at the cut, #176): the sim's clock starts at day × 24,000 + the time of day, since the plan keys a night's choices by the day (a bed given up "tonight"); a case cut before it runs at day 0.
  A recording from before Dec 2026 has no plan: the case gets a fresh one and says `plan_recorded = false`.
- **The runner.** `crates/bot/tests/cases.rs` runs every `cases/*/` in the lockstep sim on every CI run (`bot::case::run`): the model world from the columns with a view that reaches all of them, the kit put into its slots, the bot's memory and stage put back after the join, and as the script begins its world tick, server tick, tick seed (the seeds run on as the recording's did), entities, wear and player state (`lockstep::run_prepared`'s `begin`); each tick, before the planner's step, the `later` blocks due are set in the model and sent (`between`); the plan stepped every tick. No `wake_fluids`: the columns are the server's settled state, and waking every fluid ran flows the server never ran. `CASE=<name>` prints the run's ledger, with the bot's place, task and air every minute. It passes past the stop (a stage above the case's, or alive `pass_ticks` past the stop tick) and stops on a death or `idle_limit` ticks with no progress (the race's `Progress`). `idle_limit` is the race's 24,000, or the stretch from the cut to the stop when the cut is inside the bot's idle stretch.
- **Status.** `status = "fails"` is a case not yet fixed: the test asserts it still stops, so CI stays green and the case stays honest; when a change gets the bot past it, the test fails and says to flip it. The fixing PR sets `"passes"`; from then a regression fails CI. `status = "diverges"` is a case the sim leaves before the stop for a parity gap its comment names (`342-stairs-lane7` under the falling-gravel model, Dec 13): printed, not asserted, not the stop's replay and not counted in k of n.
- **Parity.** `replay parity <rsr> --case <dir> --at t1,t2 [--show] [--decide <tick>]` runs the case and sets the bot's world there beside the recording's at each tick: the fields that differ, and every block that differs in the columns both hold, nearest first. `--decide` takes the first step at or past the tick at which a task starts on each side, steps the recording's plan once on each world, and swaps the recording's fields into the run's one at a time, then its blocks one cell at a time, naming what turns the choice. The first case was made exact with it: the planner's clock (`world_ticks`, without which a restored task never timed out), the tick seed, saturation and air, the woken fluids (lava run into a cell the recording held as air), and an ore another bot in the lane dug 90 ticks after the cut (the choice that laid the ladder into the trap turned on it) were each found this way.
- **The first case.** `cases/172-water-ladder` (race 48148969598 lane 1, rs-l01-b01, #172's escape-in-water): cut at 31,200, the run does what the bot did tick for tick (scoop fails at 31,280; walk to the iron at 31,300 laying a ladder; NoPath at 31,340; `escape-water (trapped in water; cut idle)` at 31,360) and stops in escape, no progress for 4,800 ticks. `status = "fails"`.
- **Limits.** The sim counts only where the parity table covers the mechanic ([[measurement-rules]]): mobs are listed in `case.toml` and summoned only with `summon = true` (no AI unless the model gives one); the entities the bot knew are put back but do not move; tools carry the cut's wear but the model does not wear them; other players are not played, only the blocks they changed. The live case (a prewall snapshot raced 1 bot a lane, k/8) stays the judge where the sim does not reach.

## The original design (FUNCTIONAL.md)

## Key files
- `FUNCTIONAL.md`, sections 8.5, 9.5 and 16.5.

## Steps
1. **Capture.** A trigger ([[expectations-and-watchdog]]) makes the flight recorder, a `VecDeque` of the last 600 ticks of full snapshots, write `incidents/<tick>-<reason>/`: a case file (trigger, task stack and its why, the last 20 `BrainEvent`s, a ready `replay` command), the moment at the start of the window, and the recording path and tick range ([[observability]]).
2. **Reproduce exactly.** `replay run --from-checkpoint <tick> --until <tick>` must produce the same commands and events. If not, fix determinism first.
3. **Diagnose in writing** in `docs/diagnoses/`, naming the misconception: a belief was wrong, a rule was wrong given correct beliefs, or the action was not carried out as intended (template in [[blaze-debugging-method]]).
4. **Write the open-loop test.** Cut the window into `recordings/regressions/<name>` (a cut of the binary recording) and assert a *property* of the decision at the incident tick (e.g. "while burning, some command moves"), not an exact output.
5. **Fix, then prove it closed-loop**: a scenario's success rate before and after.
6. **Keep the recording** in the suite; upcast it if the schema grows.

## Gotchas
- An exact-output assertion would break on every unrelated improvement; the property is what the bug violated.

## See also
- [[replay-limits]] - why step 5 cannot be skipped.
- [[recordings]] - the format being cut.
