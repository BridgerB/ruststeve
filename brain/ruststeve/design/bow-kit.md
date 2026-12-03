---
title: The pre-Nether bow kit
description: How the race makes a bow and arrows before the Nether (plan::bow_kit, issue 76 walls 1, 4, 4b and 4c) - when it runs (the clean flow's second surface phase, before ready), what it makes and hunts, what ends it, and the notes it writes.
type: reference
tags: [plan, bow, arrow, kit, ready, hunting, cobweb, string, night]
aliases: [bow_kit, bow_kit_task, bow_kit_string_step, BowKitRules, BowKitState, "[bow_kit]", pre-Nether bow]
status: verified
lastUpdated: 2026-12-03
verifiedAgainst: ruststeve@f8f3cc80
sourceRefs:
  - "ruststeve:crates/plan/src/bow_kit.rs#pub fn bow_kit_task(&mut self, w: &World, tick: u64) -> Option<Task> {"
  - "ruststeve:crates/plan/src/bow_kit.rs#pub struct BowKitRules {"
  - "ruststeve:crates/plan/src/bow_kit.rs#pub fn wants("
  - "ruststeve:crates/plan/src/bow_kit.rs#pub fn bow_kit_string_step(&mut self, w: &World, tick: u64) -> Option<Task> {"
  - "ruststeve:crates/plan/src/bow_kit.rs#pub fn night_guard("
  - "ruststeve:crates/plan/src/bow_kit.rs#pub fn rank_string("
  - "ruststeve:crates/plan/src/bow_kit.rs#pub fn bow_kit_close(&mut self, w: &World, tick: u64, why: &str) {"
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
- **When**: in the race's second surface phase. The kit is held (iron armour and sword, both buckets, flint and steel) and the `ready` test is next. Under the open sky it runs in full. Under ground (wall 4b: race 46200001709 lane 0 never saw the sky, and the kit never began) it begins and runs on what is in sight only, with no night, no hut and no explore walk; with nothing in sight it notes "bow kit: paused under ground" once and the flow climbs; back under the sky it notes "bow kit: resumed under the open sky". A bot resumed from a `ready` snapshot runs it too, because the planner's state is not kept.
- **Make first**: the end kit's `bow_row` through `kit_row_step`, with this kit's arrows (16) and no pickaxes or spare sticks. The bow comes from 3 string, and 4 arrows from each feather, stick and flint (flint redug from the gravel held). The arrows are planned from no more feathers than flint and gravel held (`fed_feathers`, wall 4b: a row with 1 gravel and 6 feathers asked for 3 more gravel mined, "dig-gravel would be a trip").
- **String from anywhere before the Nether** (wall 4: in races 46185738159 and 46185740825 no bot made a bow, 8 ended after 12 walks with 0 string): `bow_kit_string_step` walks to string lying within 24 (a spider the defend, a hunt or the kit killed) whenever the race picks a task in the overworld, below the Nether stage, with no bow and under 3 string. Only on a found route, with the health over `danger_health` and no hostile within defend or flee range (`cast::SightHold::near`). Each walk is noted "bow kit: string pickup" and counted (`pickups`). With a bow held (and the kit not running), `bow_kit_arrow_step` takes its place: arrows and feathers lying in sight are picked up, and arrows made where the bot stands from the feathers, flint and gravel held ("bow kit: arrows on the way", at most `arrow_acts`; wall 7: bows made on the way had no arrows). With no string lying, a seen cobweb is cut, with a sword held only (wall 5, below) ("bow kit: cobweb on the way", up to `webs`; spiders stay with the kit's guards), this after the kit is over too. With 3 string and no bow the bow is made where the bot stands through the win line's room row (`end_portal::BOW_ROOM_ROW`, no trip for wood: "bow kit: bow on the way", or "bow kit: no bow on the way (...)" once).
- **Feathers on the way** (wall 8): a chicken's food hunt picks its feathers up with its meat (`Plan::choose_prey`), so feathers taken on the surface are held through the descent for the arrow step. A feather chance that hunted chickens for feathers alone was tried and reverted (it cost the early funnel ungated and never fired gated on the stone pickaxe). Gravel for flint may be put into a single snow layer (`place`, wall 8).
- **Then, by day, in order** (out of the kit's night hut first, by a dug wall cell):
  1. String, feathers or flint lying within 24 are walked to.
  2. String by expected yield (`rank_string`, wall 4b): every seen source ranked by class, then the larger expected yield, then the nearer. Cobwebs first (`web_yield` 1 each, counted over every web seen; up to `webs`), then cave spiders within `spawner_near` (8) of a spawner seen exposed (`spider_yield` 1 each, counted over the spawner's cave spiders), then any spider or cave spider within 48 (`spider_yield` 1). Spiders only above `danger_health`. Each pick is noted "bow kit: string source <class>" with "expected yield N string for N wanted".
  3. A chicken (feathers) seen within 48 is hunted (`Task::Hunt`), only above `danger_health`.
  4. Gravel is cut when flint is wanted and none is held.
  A seen cobweb or gravel with no walk is dug toward through the rock, as the win line's room does (`Plan::dig_toward`, "bow kit: dig toward the <block> at"); it is refused only when neither is found.
  5. With nothing in sight, `explore_walk` looks further, up to `walks`.
- **By night** (`night_hunt`; wall 4: 4 of 4 far-fortress bots had ended at dusk): string lying is picked up and a spider within 48 is hunted only while `night_guard` holds: iron helmet, chestplate and leggings worn (slots 5 to 7), health over `danger_health`, no never-fought kind (a creeper) within `flee_radius`. With the guards met and no spider seen it holds ground under the sky (4d: a shut hut sees nothing, so race B's three nights in huts hunted none), noted once a stand "bow kit: holding ground for spiders" (`BowKitState::holds`), so a spider that sees the bot comes to it and is hunted once seen. Failing a guard a hut is built (`Plan::hut_step`, the cook's and E8's hut, up to `huts` a kit), which ends the stand; in the hut with the guards met again the bot digs a wall cell out to hold ground ("bow kit: out of the hut, dig", why "the guards met: out to hold ground"; `hut_exits`, each hut left once). With no block for a hut the kit ends.
- **Give-up clock** (`string_wait` 600; 3,000 until the 4d paired races): while string is wanted, no spider, string lying or exposed cobweb in sight (refused ones not counted) for that long ends the kit, except with the day's clock known and `night_hunt` on, under the sky or under ground (wall 4c: in race 46206314545 both kits ended by day about 3,000 ticks in, and 0 night hunts fired; in race 46212315589 a sky-only wait ended both again, the bots being in their gravel digs). Then the kit notes "bow kit: waiting for the night", runs only the make and pickups lying in sight, with no dig, hunt or walk out (a dig held back is noted "bow kit: dig held back by the night wait (<block> at <cell>)", once a cell; its own `ticks` clock no longer ends it), and, under ground by day, climbs early enough to be up before the dusk margin: the eta is the blocks up the bot's own column as seen (`bow_kit::column_up`; a solid block there that no source sees means the longest climb, `SKY_CHECK` 48 blocks) times `climb_block_ticks` 90 (measured), noted once "bow kit: climbing for the night (eta N, dusk at 12542)", the flow's stairs doing the climb. When the eta does not fit, or the dark comes with the bot still down and no hut, it never climbs into the dark and never sits out the night: "bow kit: night up refused (dark, no hut)" and the kit ends at once, `the night gave no string (dark, under ground)` (race 9468f1ec idled 7,400 and 11,800 ticks to dawn before this). Under the sky at dusk it notes "bow kit: night hunt begun" (the guards met, or the failing guard and the hut) and runs the night below. Bounds: `dusk_wait` 12,542 (a day's light, `world::time::DUSK`) for the wait, `night_budget` 10,918 (dusk to dawn) for the hunt. Dawn or the budget with string still wanted: "bow kit: night hunt over (dawn | N ticks spent)" and the end `the night gave no string`; 3 string: "night hunt over (3 string held)" and the bow is made.
- **String is opportunistic** (4d, main's decision 2026-12-02): the run never idles for the kit. When the give-up clock runs out by day the kit is closed, "bow kit: the run goes on by day" (race 46855683980: kits that held the run cost typecraft its iron_kit, 1 of 4 against main's 3 and 4 of 4); run out at night, the night hunt runs as below. After the kit, string comes only off-task. A seen spider in the dark (night, or not under the open sky: spiders are hostile in any dark place) within `string_reach` (16) is hunted during whatever task runs, in the race before the Nether with no bow and under 3 string, the night guards met: the hunt always-row asks `Plan::string_chance` and `Plan::string_hunt` (a sighted hunt, its drops picked up), noted "bow kit: string taken off-task" (why: the spider, how far, by night or under ground, the task cut; counted in `off_task`), or "bow kit: string off-task, no way to <kind> <id>" when no route reaches it. **Before the iron armour** (wall 9, docs/problems/bow-mobs.md: on the Dec 3 races all 31 spiders met in reach came before the armour, and none was taken) the night guards give way to `unarmoured_guard`: health at or over `string_health` (16), a weapon held whose fight leaves the health over `danger_health` (`spider_fight_cost`: swings to take the spider's health with the hardest-hitting item held, at its attack speed, against `spider_hit` every `spider_hit_ticks`; the race bots hold no sword before the iron one), no never-fought kind within `flee_radius`, never a cave spider, and no other hostile seen within `string_crowd` (16); noted "bow kit: string taken off-task, unarmoured (health H)" (`BowKitState::unarmoured`), and a spider in reach refused by that guard is noted once, "bow kit: string chance refused, <kind> <id>" with the failed guard (`BowKitState::string_refused`). A seen spider with no walk to it (wall 10: the wall 9 races' 8 spider hunts all ended with no route) is tunnelled toward a stretch at a time (`Plan::string_tunnel` over `tunnel_toward`, unseen rock only), at most `string_tunnel_tries` a spider and `string_tunnels` a run, noted "bow kit: string tunnel toward <kind> <id>" (`BowKitState::tunnels`, `tunnel_tries`, `tunnel_at`); no new string chance cuts the stretch while it runs.
- **Walks** (4d): an explore walk counts against `walks` (12) only when one is found; an ask with no walk is noted "bow kit: no explore walk found" (`walk_fails`) and tried again 200 ticks on (race 46834676968: twelve failed asks ended three kits "no more walks" about 1,500 ticks in with no walk made). A run of failed asks is bounded by the give-up clock (`string_wait`), which then waits for the night; twelve walks made end the kit "no more walks" as before.
- **String by source**: each rise in string held is credited to the source of the last kit task begun (pickup, cobweb, day hunt, night hunt; `other` when none), `BowKitState::credit`.
- **Ends** (one note, "bow kit: <why>, bow N, N string of 3, N feathers, arrows N of 16", its why giving the ticks spent, the tries, the huts, night hunts and pickups, and "string by source: ..."):
  - `held`: the bow and 16 arrows.
  - `as far as it goes`: a bow and nothing more to make (ready with fewer arrows).
  - `no bow`.
  - `night`: dusk, only with `night_hunt` off and `night_wait` 0.
  - `night, no hut` and `night, no more huts`.
  - `no string in sight for N ticks`: the give-up clock, with no day clock known or under ground.
  - `the night gave no string`, `the night gave no string (dark, under ground)` and `no dusk within 12542 ticks`: after the wait (wall 4c).
  - `clock out`: `ticks` 12,000.
  - `no more walks`.
  - Closed by the flow (`bow_kit_close`, wall 4b: every end writes its reason): `ready before the kit ended`, `no way up to the surface` (the flow's "not ready"), `left the overworld before the kit ended`.
- **Sight** (4d, the sight rule, `seen::entity_seen`): every spider source (`bow_kit_spider_near`, `bow_kit_string_source`, `bow_kit_hunt`) and every item walked to takes only what the bot sees; an unseen spider within the kit's radius is noted once "not in sight, never a target: Spider <id>" (why "a spider for string; N off, N below the feet"). The kit's hunts are sighted (`Hunt::sighted`, [[food-and-hunting]]): the walk goes to a seen standable cell within strike reach of the spider. When a new hunt follows one whose prey was refused (its hunt failed), "bow kit: retarget after <kind> <id>" (`retargets`).
- **Notes**: "bow kit: begun", "bow kit: holding ground for spiders", "bow kit: retarget after", "bow kit: make", "bow kit: row over (...)", "bow kit: pick up <item> at", "bow kit: string pickup", "bow kit: night hunt <kind> <id> for string", "bow kit: a hut for the night (N of 3)" (its why the guard that failed), "bow kit: out of the hut, dig", "bow kit: hunt <kind> <id> for <item>", "bow kit: cut <block> at", "bow kit: <block> at ... refused", the explore walk's own note (its why begins "bow kit: nothing in sight"), and the end.

## Gotchas
- `kit_row_step`'s own notes say "end kit: craft ...". They follow a "bow kit: make" note, so the ledger shows which kit asked.
- The loot is uncertain: a spider drops 0 to 2 string and a chicken 0 to 2 feathers (the jar's loot tables, probe 46174518379), so one kill can give nothing.
- A cobweb drops string only to a sword: the block needs the correct tool, a sword or shears (`data::dig::harvests`), and shears drop the cobweb. By hand it breaks in 400 ticks for nothing (wall 5: 76 of 99 cuts in the Dec 1 to 2 spawn races). With no sword a stone sword is made in place from what is held (`WEB_SWORD_ROW`, at most `web_sword_acts` acts, "bow kit: stone sword for a cobweb"), else the cobweb is left ("bow kit: cobweb at <cell> drops nothing with no sword", "bow kit: no sword for the cobweb (<why>)").
- `BowKitState::spent` is the kit's overworld cost in ticks, the number the snapshot run judges.

## See also
- [[end-portal]] - the end kit's bow phase this reuses.
- [[archery]] - what a bow does to mobs, from the jar.
