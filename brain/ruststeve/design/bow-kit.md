---
title: The pre-Nether bow kit
description: How the race makes a bow and arrows before the Nether (plan::bow_kit, issue 76 walls 1 and 4) - when it runs (the clean flow's second surface phase, before ready), what it makes and hunts, what ends it, and the notes it writes.
type: reference
tags: [plan, bow, arrow, kit, ready, hunting, cobweb, string, night]
aliases: [bow_kit, bow_kit_task, bow_kit_string_step, BowKitRules, BowKitState, "[bow_kit]", pre-Nether bow]
status: verified
lastUpdated: 2026-11-28
verifiedAgainst: ruststeve@503c6c2
sourceRefs:
  - "ruststeve:crates/plan/src/bow_kit.rs#pub fn bow_kit_task(&mut self, w: &World, tick: u64) -> Option<Task> {"
  - "ruststeve:crates/plan/src/bow_kit.rs#pub struct BowKitRules {"
  - "ruststeve:crates/plan/src/bow_kit.rs#pub fn wants("
  - "ruststeve:crates/plan/src/bow_kit.rs#pub fn bow_kit_string_step(&mut self, w: &World, tick: u64) -> Option<Task> {"
  - "ruststeve:crates/plan/src/bow_kit.rs#pub fn night_guard("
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
- `crates/plan/src/lib.rs` `clean_flow`: the kit's call, just before the `Stage::Ready` test. `nether_task`: the string pickup's call (`bow_kit_string_step`), after the Nether block, when the race chooses its next task.
- `crates/plan/tests/bow_kit.rs`: hand-built `ready` worlds.

## How it works
- **When**: in the race's second surface phase. The kit is held (iron armour and sword, both buckets, flint and steel), the bot is under the open sky, and the `ready` test is next. Under a roof it does nothing, so the flow climbs first. A bot resumed from a `ready` snapshot runs it too, because the planner's state is not kept.
- **Make first**: the end kit's `bow_row` through `kit_row_step`, with this kit's arrows (16) and no pickaxes or spare sticks. The bow comes from 3 string, and 4 arrows from each feather, stick and flint (flint redug from the gravel held).
- **String from anywhere before the Nether** (wall 4: in races 46185738159 and 46185740825 no bot made a bow, 8 ended after 12 walks with 0 string): `bow_kit_string_step` walks to string lying within 24 (a spider the defend, a hunt or the kit killed) whenever the race picks a task in the overworld, below the Nether stage, with no bow and under 3 string. Only on a found route, with the health over `danger_health` and no hostile within defend or flee range (`cast::SightHold::near`). Each walk is noted "bow kit: string pickup" and counted (`pickups`).
- **Then, by day, in order** (out of the kit's night hut first, by a dug wall cell):
  1. String, feathers or flint lying within 24 are walked to.
  2. A chicken (feathers) or spider or cave spider (string) seen within 48 is hunted (`Task::Hunt`), only above `danger_health`.
  3. A cobweb seen with a face to the air (`exposed_near`) is cut for string, up to `webs`.
  4. Gravel is cut the same way when flint is wanted and none is held.
  5. With nothing in sight, `explore_walk` looks further, up to `walks`.
- **By night** (`night_hunt`; wall 4: 4 of 4 far-fortress bots had ended at dusk): string lying is picked up and a spider within 48 is hunted only while `night_guard` holds: iron helmet, chestplate and leggings worn (slots 5 to 7), health over `danger_health`, no never-fought kind (a creeper) within `flee_radius`. Failing a guard, or with no spider in reach, a hut is built (`Plan::hut_step`, the cook's and E8's hut, up to `huts` a kit) and the night waited out in it. A spider seen from the hut with the guards good again opens a wall cell, and the hunt runs on the next look. With no block for a hut the kit ends.
- **Give-up clock** (`string_wait` 3,000): while string is wanted, no spider, string lying or exposed cobweb in sight (refused ones not counted) for that long ends the kit.
- **String by source**: each rise in string held is credited to the source of the last kit task begun (pickup, cobweb, day hunt, night hunt; `other` when none), `BowKitState::credit`.
- **Ends** (one note, "bow kit: <why>, bow N, N string of 3, N feathers, arrows N of 16", its why giving the ticks spent, the tries, the huts, night hunts and pickups, and "string by source: ..."):
  - `held`: the bow and 16 arrows.
  - `as far as it goes`: a bow and nothing more to make (ready with fewer arrows).
  - `no bow`.
  - `night`: dusk, only with `night_hunt` off and `night_wait` 0.
  - `night, no hut` and `night, no more huts`.
  - `no string in sight for N ticks`: the give-up clock.
  - `clock out`: `ticks` 12,000.
  - `no more walks`.
- **Notes**: "bow kit: begun", "bow kit: make", "bow kit: row over (...)", "bow kit: pick up <item> at", "bow kit: string pickup", "bow kit: night hunt <kind> <id> for string", "bow kit: a hut for the night (N of 3)" (its why the guard that failed), "bow kit: out of the hut, dig", "bow kit: hunt <kind> <id> for <item>", "bow kit: cut <block> at", "bow kit: <block> at ... refused", the explore walk's own note (its why begins "bow kit: nothing in sight"), and the end.

## Gotchas
- `kit_row_step`'s own notes say "end kit: craft ...". They follow a "bow kit: make" note, so the ledger shows which kit asked.
- The loot is uncertain: a spider drops 0 to 2 string and a chicken 0 to 2 feathers (the jar's loot tables, probe 46174518379), so one kill can give nothing.
- A cobweb drops string to anything but shears or silk touch.
- `BowKitState::spent` is the kit's overworld cost in ticks, the number the snapshot run judges.

## See also
- [[end-portal]] - the end kit's bow phase this reuses.
- [[archery]] - what a bow does to mobs, from the jar.
