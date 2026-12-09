---
title: One bot first
description: Bridger's decision (2026-11-19) that ruststeve's goal is one bot from spawn to the dead dragon: each stage is done when one real bot passes it from the previous stage's snapshot, every attempt resumes from the furthest snapshot, and rates and speed wait until the game is won.
type: decision
tags: [decision, roadmap, snapshots, frontier, done-conditions]
aliases: [one bot first, win once, the frontier, snapshot and resume, no rates until the win]
status: verified
lastUpdated: 2026-12-08
verifiedAgainst: ruststeve@249909d6
sourceRefs:
  - "ruststeve:crates/results/src/snapshot.rs#pub fn offline_uuid(name: &str) -> String {"
related:
  - "[[ruststeve/decisions/_moc|Decisions]]"
  - "[[measurement-rules]]"
  - "[[first-twenty-issues]]"
  - "[[race-and-results]]"
  - "[[development-starts]]"
---

# One bot first

## The decision
Bridger, 2026-11-19: "the goal is 1 bot ... 1 full end to end bot that goes from spawn to killing ender dragon ... we can keep taking from its snapshot after the checkpoint and resume all bots from there ... only AFTER we win the game will i go back and generalize to win MORE games and IMPROVE speed."

- **Done for a stage** = one real bot passed it, starting from the previous stage's snapshot, and its snapshot is saved. Rates are reported, never a gate.
- **Every attempt starts at the frontier**: the furthest snapshot a real bot has made (`config/frontier.toml`), never from spawn or a made-up checkpoint.
- **Generalising** (more bots passing, speed) is a phase after the dragon dies.
- **Development runs are a separate kind** (Bridger, 2026-11-23, [[development-starts]]): a made-up start may be raced to develop a stage, but it is never an attempt: it proves nothing, closes nothing and never becomes the frontier. The two lines above stand for every run that counts.

## Why
- Rate targets spent days polishing stages the bot already passes (the portal from 10% to 19%) while the stages after them were never reached; the unknown walls are there. clojurecraft lost four weeks on a late stage it reached late ([[cc-stage18-lessons]]).
- A made-up checkpoint hides real gaps: the teleported `nether` start passed issue 15 while walking into the portal did not exist. A snapshot of a bot that got there carries the real inventory, tools, position, terrain and memory.
- A stage passed one time in twenty is enough when the next attempt starts right before it: the runners work the frontier instead of replaying the opening.

## How
- **Capture**: `race` takes a snapshot the first time any bot in a lane reaches a stage above the lane's floor: `save-all flush` over RCON, the server's `world/` copied, the bot's memory, the planner's eyes-of-ender state (`eyes.rsw`, issue 19c: the lines thrown and the fix) and `snap.toml` (stage, bot, offline UUID, server ticks, run and lane, position, dimension, commit, and the items held by name). Races and the marathon publish each as `snapshot-<stage>-<run>-<lane>.tar.zst`.
- **Resume**: `race.yml` `snapshot=frontier` (or `<tag>/<asset>`) restores that world before the server starts, gives every bot the snapshot bot's player file under its own offline UUID (`results offline-uuid`), and seeds each bot's memory (`--memory`) and eyes state (`eyes.rsw`; a snapshot without one, or one that cannot be read, resumes with none). The `snapshot` start gives nothing more.
- **Exact resume** (repro-snap, Dec 8): every snapshot also holds the bot's whole state of the same tick, cloned on the bot's thread before the `save-all flush`: `plan.rsw` (the planner, `plan::Plan`), `progress.rsw` (`bot::progress::Progress`, the no-progress clock), `world.rsw` (the bot's `World`), and in `snap.toml` `tick_seed` (the tick seeds' state, `World::seed`), `lane_seed`, `loot_seed` and `exact = true`. `race.yml -f exact=true -f bots=1` (`race --exact true`) continues that bot: `Plan::resumed` restores the planner whole with fresh tables, `bot::carry_world` carries the server tick count and the run-long world (stage, death place, spawner mobs, crystals, cooldowns), the progress clock goes on, the seeds go on from `tick_seed`, the seeded memory is trusted (no `distrust_seeded`), and the lane's loot sequences are left as the world copy holds them. The ledger's first note says `exact resume: plan task <t>, progress and world restored at server tick <n>`. A snapshot without `exact = true`, or more than one bot, is refused. Mob spawning and AI are the server's, so a live exact resume reproduces most times, not every time.
- **Reading one** (issue 19a, on a runner): `results memory <memory.rsw> [kind]...` prints what the bot remembers by dimension and kind (every portal and obsidian cell, every sighting of the kinds named); `results region-find` and `results region-strip` read the saved world's region files (a block's cells, column tops and biomes) as development knowledge, never a bot input.
- **The frontier** moves by a commit to `config/frontier.toml` each time a bot first passes a stage.
- **The marathon** stays end to end from spawn on the latest main: the proof the whole chain runs.

## Supersedes
The % done-conditions in [[first-twenty-issues]] for issues 16 to 20, until the dragon is dead; [[measurement-rules]]' pooled pairs are for the generalising phase.
