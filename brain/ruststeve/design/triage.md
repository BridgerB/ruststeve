---
title: Triage, auto-issues and the fixer loop
description: Phase B's general loop - wide runs from spawn on every seed, a signature for every bot that stops short of the win (results triage, triage-<id>.toml with the snapshot from before the wall), one bot-failure GitHub issue per signature kept by hal with no per-occurrence comments, a verify race that writes "Reproduces k/8" into each issue, and the lifecycle by which an issue closes only on a merged fix proven on its own case, never on non-reproduction.
type: design
tags: [triage, phase-b, wide-runs, auto-issues, signatures, fixer, tracker, hal]
aliases: [triage, results triage, triage file, bot-failure, auto-issues, wide runs, wide race, fixer loop, stop signature, pre-wall snapshot, fresh seed, verify race, repro:pending, Reproduces]
status: verified
lastUpdated: 2026-12-08
verifiedAgainst: ruststeve@249909d
sourceRefs:
  - "ruststeve:crates/results/src/triage.rs#pub fn signature(stage_reached: Option<Stage>, ending: &Ending, task: &str) -> Option<Signature> {"
  - "ruststeve:crates/results/src/triage.rs#pub fn task_at_end(l: &Ledger) -> Option<String> {"
  - "ruststeve:crates/results/src/triage.rs#pub fn normal(text: &str) -> String {"
  - "ruststeve:crates/results/src/triage.rs#pub fn triage("
  - "ruststeve:crates/ingest/src/issues.rs#pub const FILE_AT: u64 = 3;"
  - "ruststeve:crates/ingest/src/issues.rs#pub fn failures(runs: &[Value]) -> Value {"
  - "ruststeve:crates/ingest/src/issues.rs#pub fn command(seed: &str, snapshot: &str, stop_ticks: u64) -> String {"
  - "ruststeve:crates/ingest/src/issues.rs#pub const REPRO_LINE: &str = \"**Reproduces:**\";"
  - "ruststeve:crates/results/src/config.rs#pub fn fresh_value(name: &str) -> Option<i64> {"
  - "ruststeve:.github/workflows/race.yml#triage=(\"triage-${{ github.run_id }}.toml\")"
related:
  - "[[ruststeve/design/_moc|Design]]"
  - "[[tracker]]"
  - "[[race-and-results]]"
  - "[[insight-store]]"
  - "[[measurement-rules]]"
---

# Triage, auto-issues and the fixer loop

Phase B (from Dec 6, 2026) runs the bot wide and lets the failures file themselves: clojurecraft's auto-issue idea without its flaw (its one auto-issue, #537, grew 2,500 comments). The Road ([[tracker]]) ranks the leaks; each leak is an issue with its own snapshots; a fixer proves a fix on those snapshots.

## Signatures

`results::triage::signature`: every counted bot that did not win gets

- **toward**: the stage after the one it reached (in_world with none);
- **ending**: `death`, `cap`, `no-progress`, `kicked`, `lost`, `error` (a cut run is not counted);
- **reason**, from closed sets only: a death's key and killer as the server names them (`death.attack.arrow skeleton`), else the task running at the end (`Task::name`: `explore`, `defend`). `normal` keeps `[a-z0-9_.-]` words, drops any word holding a digit (cells, ids, counts) and keeps three.

The task at the end is the last task the ledger saw begin (`task_at_end`), or a no-progress ending's own task. Not the newest note: that was a count note ("iron search: run total: ore seen …") in every End death of Dec 2 to 4. The key is `<toward>|<ending>|<reason>`; the title is "Bot stops at <toward>: <reason>", a death in words ("killed by skeleton (arrow)", "drowned"). The export rebuilds each title from its key (`Signature::from_key`), so rewording a title needs no re-walk, and hal's edits carry the new title.

## The triage file

race.yml's `publish` runs `results triage` over the lanes (no new job) and uploads `triage-<id>.toml`: the race's counted runs and wins, and per signature (most bots first) its bots, seeds and cases. Each case names its **snapshot from before the wall**: the bot's own **prewall** snapshot (repro-snap, Dec 8: `snapshot-prewall-<bot>-...`, below), else the lane's snapshot of the stage the bot reached (taken by the lane's first bot to reach it, the same world), else the snapshot the lane started from when the bot got no further, else `spawn` for a spawn bot that got nowhere; and the bot's own `stuck` snapshot when no-progress ended it. The table goes into the race summary too.

**Prewall snapshots** (repro-snap, `bot::SnapKind::Rolling` and `Ended`): every `bot::ROLL_EVERY_TICKS` (1,200; 2,400 until Dec 9) played ticks, the lane's first bot past the mark raises a capture number its bots share, and every bot sends its whole state on its next turn; the race keeps one world copy and each bot's parts (memory, eyes, `plan.rsw`, `progress.rsw`, `world.rsw`, `snap.toml`) in `rolling/<n>/`, the newest three plus each bot's anchor (the capture its prewall would be if it stalled now: `anchors`). A bot ending `NoProgress`, in a death, or at the cap stalled (`PREWALL_LEAD_TICKS` or more without progress) leaves `snapshots/prewall-<bot>/`: the newest capture holding it `bot::PREWALL_LEAD_TICKS` (1,200) or more before its stop, where the stop is the stall's onset for a stalled bot (`prewall_stop`) and the end for a death, so 1,200 to 2,400 ticks back (1,200 to 3,600 until Dec 9), the world hard-linked, `snap.toml` marked `kind = "prewall"` with `stop_ticks`. A bot still progressing at the cap leaves none (no wall; most bots of a wide race end at it: a world upload each), nor does a death the marathon revives. Race 48169953347 (2 × 4 from #172's snapshot): five prewalls, every death and both stalled caps, 1,700 to 2,780 ticks before the stop; the escape stall's prewall, resumed exactly 1 bot a lane, stalled again in escape-wall at 33,880 to 34,040 (the bot: 33,940) in 8 of 8 lanes (races 48183115369, 48188180475). Resume it with `-f start=snapshot -f snapshot=race-<id>/<asset> -f exact=true -f bots=1` ([[one-bot-first]]'s exact resume). ingest reads the file beside the batches and stores `pre_wall` and `stuck_snap` on the run.

## Auto-issues

`ingest export` adds `failures` to the dashboard export (`issues::failures`): the runs of **wide, scoreboard and frontier-relay races** only, real, grouped by signature, kept from `FILE_AT` (3) bots up. Each entry has the bots, races, first and last seen, the last commit, the occurrences (time and commit) and the issue body: counts, seeds, tasks at the end, the top three cases (a snapshot first) with release links, a `**Reproduces:**` line hal fills from the verify race (below), an `**Exact case:**` line linking the newest run's exact case (`exact_case` in the triage, repro-case: `race-<id>/case-<bot>-<id>.tar.zst`, the bot's recording cut at its prewall, run in the sim by `cargo test -p bot --test cases` once unpacked into `cases/<issue>/`) or saying none yet, and the exact `gh workflow run race.yml ... -f snapshot=...` to reproduce: **8 lanes of 1 bot** (one bot a lane, FLEET-RULES Dec 8: bots resumed at one cell crowd it and fake or hide the wall), capped at the bot's ticks to the stop plus 12,000, with a line saying which snapshot it resumes and how it was found (`issues::case_snapshot`). The `verify` list carries the top cases' seed, snapshot, cap and minutes for hal; minutes are the cap at 20 ticks a second, rounded up, plus the 20 that race.yml's pre-flight keeps, or the race fails before any lane runs. It resumes the bot's own **prewall** snapshot when the race kept one (`snapshot-prewall-<bot>-...`, its full state 1,200 to 3,600 ticks before the stop, resumed with `exact=true`), else its **last stage snapshot**, never the stuck one: a snapshot of the stuck moment drops the planner and does not stop again (the water fixer, Dec 6); the body no longer names it. For a race published before triage the run has no `pre_wall`, so the same pick is named from the lane (race.yml's `snapshot-<stage>-<run>-race-<run>-lane-<n>`, or the lane's own start snapshot when it is of that stage); spawn only for a bot that stopped before its first stage, and "none kept" said plainly otherwise.

hal's tracker loop (`/storage/Developer/rs-agents/tracker-loop.sh`, no LLM, no runners, no builds) keeps one issue per signature, label `bot-failure`, found by the body's first line `<!-- bot-failure <key> -->`. Once an hour: one listing of the label's issues, then creates and body edits only where the body changed, a dozen calls at most. No comments, ever. A closed issue is reopened when its signature recurs on a main commit made after the close. hal never closes an issue.

## Verify races

hal's loop (`tracker-verify.sh`, sourced by the loop after the fixers' proofs and before the relays, past the same fleet gate) keeps **one verify race in flight**: an open issue's lead **prewall** case (the bot's own `snapshot-prewall-<bot>-...`, resumed `exact=true`), 8 lanes of 1 bot on main, the issue's reproduce command. Only prewall cases are verified (from #298, Dec 8): a stage snapshot drops the bot's plan and world state, and the first three verified that way (#279, #278, #293) all gave 0/8. An issue with no prewall case gets `pending: no prewall case yet` and `repro:pending` until a recurrence on a race with prewall snapshots brings one. #172 first, then the most bots lost, then the newest. When it ends, its `triage-<run>.toml` (public URL) gives k, the bots that stopped with the issue's signature, of n. k ≥ 1: the body reads `Reproduces: k/8 on <commit> (race <id>)`. k = 0: the next case, up to 3; then `pending` and the `repro:pending` label, and the issue **stays open**: non-reproduction is a capture problem, and the next occurrence brings a new lead case, verified again. While one runs the line says `verifying`. State in `$T/verify/<n>.tsv`, one line a try.

## The lifecycle

An issue never closes because a case did not reproduce, and never expires (Dec 8; the Dec 6 rule "no repro at 8 bots, close" closed #172 and #178 with no fix, and is void):

1. **Reproduce**: a case from just before the stop that stops there again on current main, k/8 with k ≥ 1 (the verify race, or the fixer's own).
2. **Exact case**: the bot's recording cut at the prewall tick into `cases/<issue>/` with a sim test that fails on main as the bot did ([[incident-to-regression]]), once that tool lands.
3. **Fix and prove on the same case**: before (main) k/8 stops, after (the fix) 0/8 and the bots past the stop (the next stage, or 6,000 ticks beyond it alive and moving); the new path's ledger firings counted.
4. **Close** only with that evidence, by the merged PR ("Closes #N"). Without 1 and 3 the PR is "Part of" and the issue stays open.

## Wide runs

hal's loop dispatches one race at a time on main from the Phase A deadline (Dec 6, 2026, 4 PM Denver): four lanes, one seed each, 14 bots, from spawn, `goal=race`, the full job (cap 288,000 ticks, 350 minutes), `revive=false`, `wide=true` (recorded in race-inputs and on every run and leg). Seeds rotate through `config/seeds.toml`; the first race of each Denver day takes two **fresh** worlds, `fresh-<n>` (`results::config::fresh_value`: n is the level seed, recorded in race-inputs and lanes.toml). Four runners, continuously.

## Frontier relays

The wide runs start at spawn and rarely get past the Nether, so the late game would file no issues. hal's loop (section 7) also keeps each seed's **frontier**: the furthest stage any real run reached on it since gen-xray (Nov 29 on; earlier snapshots carry X-ray memory), with that lane's stage snapshot (or the lane's own start snapshot when the run held that stage from its start), read from the dashboard export and checked to exist on its release. Four seeds at a time, rotating, each race from its seed's frontier: one lane, 14 bots, `start=snapshot`, `goal=race`, the full job, `relay=true` (each leg resumes the furthest snapshot of the last until the seed wins or stalls, [[relay]]) and `frontier=true`, recorded in race-inputs and on every run and leg so the Road tells them apart from the runs from spawn. Their stops count for the auto-issues. A seed whose frontier is `win` is left out. hal skips a dispatch while more than 16 runs are in progress.

## Bands

hal labels each bot-failure issue with one band (`band:water`, `band:combat`, `band:ready`, `band:stall`, `band:nether`, `band:late`) from its key, the first rule that holds: drowned or the escape task, water; toward `forest` or later, late; toward `nether` to `endermen`, nether; any other death, combat (lava, fire and falls are stalls); toward `ready` or `iron_kit`, ready; the rest, stall. Each fixer takes its band's issues.

## The fixer loop

A fixer takes the top leak on the Road (the most bots lost, wide and scoreboard view) and its `bot-failure` issue:

1. Read the issue's cases: each case text in the release's batches, the ledger and senses ([[race-and-results]]).
2. Replay the recording with `why` at the tick that matters; name the structural cause in `docs/problems/`.
3. Fix it, with a unit test on a hand-built world and a ledger note on the new path.
4. Race the issue's own case before against after (the reproduce command, the same snapshot both arms, 8 lanes of 1 bot), from a case that reproduces (k ≥ 1); count the new path's firings.
5. Close the issue only by the lifecycle above. The loop reopens it if the signature comes back on a later commit.

## Gotchas

- A signature splits by killer, never by task, for deaths: the tasks at the end are in the body instead.
- A race before triage has no `pre_wall`: its cases say "none kept".
- A verify race with the short cap ends a slow bot with `cap`, a different signature: k counts only the issue's own key, so a cap issue verifies as "still in that task toward that stage at the cap".
- An agent's race on an older branch runs that branch's ingest, whose export has no `failures`; hal skips a pass with none.
