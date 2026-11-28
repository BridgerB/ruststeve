---
title: The pre-Nether bow kit
description: How the race makes a bow and arrows before the Nether (plan::bow_kit, issue 76 wall 1) - when it runs (the clean flow's second surface phase, before ready), what it makes and hunts, what ends it, and the notes it writes.
type: reference
tags: [plan, bow, arrow, kit, ready, hunting, cobweb]
aliases: [bow_kit, bow_kit_task, BowKitRules, BowKitState, "[bow_kit]", pre-Nether bow]
status: verified
lastUpdated: 2026-11-28
verifiedAgainst: ruststeve@104fc5f
sourceRefs:
  - "ruststeve:crates/plan/src/bow_kit.rs#pub fn bow_kit_task(&mut self, w: &World, tick: u64) -> Option<Task> {"
  - "ruststeve:crates/plan/src/bow_kit.rs#pub struct BowKitRules {"
  - "ruststeve:crates/plan/src/bow_kit.rs#pub fn wants("
  - "ruststeve:config/goals.toml#[bow_kit]"
  - "ruststeve:crates/plan/tests/bow_kit.rs#fn the_clean_flow_runs_the_kit_on_a_ready_world() {"
related:
  - "[[ruststeve/design/_moc|Design]]"
  - "[[end-portal]]"
  - "[[archery]]"
---

# The pre-Nether bow kit

No `fortress` snapshot held a bow, arrows, string or feathers (probe 46171938966, [[archery]]). The bow was made only in the end kit, after the Nether ([[end-portal]], phase Bow). So `plan::bow_kit` makes one before the bot counts as `ready`, for issue 76's shots at blazes.

## Key files
- `crates/plan/src/bow_kit.rs`: the kit (`Plan::bow_kit_task`, `wants`, `BowKitRules`, `BowKitState`).
- `config/goals.toml` `[bow_kit]`: its numbers, each with its source.
- `crates/plan/src/lib.rs` `clean_flow`: the one call, just before the `Stage::Ready` test.
- `crates/plan/tests/bow_kit.rs`: hand-built `ready` worlds.

## How it works
- **When**: in the race's second surface phase. The kit is held (iron armour and sword, both buckets, flint and steel), the bot is under the open sky, and the `ready` test is next. Under a roof it does nothing, so the flow climbs first. A bot resumed from a `ready` snapshot runs it too, because the planner's state is not kept.
- **Make first**: the end kit's `bow_row` through `kit_row_step`, with this kit's arrows (16) and no pickaxes or spare sticks. The bow comes from 3 string, and 4 arrows from each feather, stick and flint (flint redug from the gravel held).
- **Then, by day, in order**:
  1. String, feathers or flint lying within 24 are walked to.
  2. A chicken (feathers) or spider or cave spider (string) seen within 48 is hunted (`Task::Hunt`), only above `danger_health`.
  3. A cobweb seen with a face to the air (`exposed_near`) is cut for string, up to `webs`.
  4. Gravel is cut the same way when flint is wanted and none is held.
  5. With nothing in sight, `explore_walk` looks further, up to `walks`.
- **Ends** (one note, "bow kit: <why>, bow N, N string of 3, N feathers, arrows N of 16", its why giving the ticks spent and the tries):
  - `held`: the bow and 16 arrows.
  - `as far as it goes`: a bow and nothing more to make (ready with fewer arrows).
  - `no bow`.
  - `night`: dusk, with `night_wait` 0, so the night is never walked.
  - `clock out`: `ticks` 12,000.
  - `no more walks`.
- **Notes**: "bow kit: begun", "bow kit: make", "bow kit: row over (...)", "bow kit: pick up at", "bow kit: hunt <kind> <id> for <item>", "bow kit: cut <block> at", "bow kit: <block> at ... refused", the explore walk's own note (its why begins "bow kit: nothing in sight"), and the end.

## Gotchas
- `kit_row_step`'s own notes say "end kit: craft ...". They follow a "bow kit: make" note, so the ledger shows which kit asked.
- The loot is uncertain: a spider drops 0 to 2 string and a chicken 0 to 2 feathers (the jar's loot tables, probe 46174518379), so one kill can give nothing.
- A cobweb drops string to anything but shears or silk touch.
- `BowKitState::spent` is the kit's overworld cost in ticks, the number the snapshot run judges.

## See also
- [[end-portal]] - the end kit's bow phase this reuses.
- [[archery]] - what a bow does to mobs, from the jar.
