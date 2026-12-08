---
title: The goal table and the needs planner
description: How ruststeve decides what to make - config/goals.toml's goal and producer rows, one generated row per 2x2 recipe, plan::make (a port of clojurecraft's make.clj item needs) re-derived from the inventory every time the planner is idle, and the differential test against clojurecraft's own answers.
type: reference
tags: [plan, goals, needs, make, crafting]
aliases: [block needs, holds, place-table, mine-stone, stone-tools, goals.toml, goal table, needs planner, plan::make, make, producer rows, craft rows, kit, wood, Aim::Table, --goal table, producer order, craft-now, make differential]
status: verified
lastUpdated: 2026-12-08
verifiedAgainst: ruststeve@3c13a297 clojurecraft@be85a92
sourceRefs:
  - "ruststeve:crates/plan/src/make.rs#pub fn make<'a>("
  - "ruststeve:crates/plan/src/make.rs#fn producer_order(counts: &Counts, row: &Row) -> (i32, i32) {"
  - "ruststeve:crates/plan/src/make.rs#fn craft_now("
  - "ruststeve:config/goals.toml#id = \"kit\""
  - "ruststeve:crates/plan/tests/make_differential.rs#fn the_needs_planner_chooses_what_clojurecraft_chooses() {"
  - "clojurecraft:src/clojurecraft/make.clj#(defn resolve-item-need"
  - "clojurecraft:src/clojurecraft/make.clj#(defn producer-order"
  - "clojurecraft:resources/clojurecraft/goals.edn#:goal/doc \"four sticks, then a crafting table, from logs\""
related:
  - "[[ruststeve/design/_moc|Design]]"
  - "[[planner]]"
  - "[[crafting-window]]"
  - "[[digging]]"
  - "[[mc-recipes]]"
---

# The goal table and the needs planner

Issue 10c. Goals are data; planning is a function. A goal row says what it provides, a producer row how a need is met, and `plan::make` walks back from the goal to the first act whose needs are held.

## Key files
- `config/goals.toml`: the rows, read by the shell (`bot::goals_table`) into `plan::make::Table`.
- `crates/plan/src/make.rs`: `Need`, `Row`, `Table`, `make`.
- `crates/plan/tests/make_differential.rs` and `tests/fixtures/make-expected.txt`.

## How it works
- **Rows**: `wood` (`tag:logs 1`, `--goal log`'s row in the table), `kit` (`item:stick 4`, then `item:crafting_table 1`; sticks first, clojurecraft's issue #104), and the producer `gather` (`tag:logs 1`, act `gather`). `Table::new` adds one producer per recipe that fits the 2x2 grid (`craft:<recipe id>`), its needs the recipe's ingredient sets counted, its provide the result; a need is named as clojurecraft names it (the shortest item tag with exactly that set, else the item).
- **`make(table, counts, goal)`** → `Done`, `Act(row)` or `Stuck`, from what is held (window 0 from slot 1 and the cursor, `plan::held`): each provide in order is resolved against one netted working inventory (`consume` takes items in name order, as `recipe/consume`); a need not held is resolved through its producers, tried in clojurecraft's `producer-order` (most of their own needs already covered, then larger yield; ties keep table then recipe order) for as many runs as the rest needs, recursively, to depth 12 with cycles cut. `craft-now`: a craft asked for several runs that would first send the bot out, but one run of which is held, is crafted first.
- **Nothing stored**: the planner calls `make` each time it is idle; a log consumed or lost is simply planned for again.
- **`Aim::Table`** (`--goal table`): the planner's idle choice is `make` toward the row whose `until` is `table`. `Act(gather)` chooses the nearest walkable log in view (or explores), dug from beside it ([[digging]]); `Act(craft:…)` runs one craft ([[crafting-window]]); `Done` sets `met`.

## Issue 11b: block needs and holds
- **Rows**: `pickaxe`, `cobblestone`, `stone-pickaxe` (clojurecraft's) and `stone-tools` (a stone pickaxe, then a sword: issue 11's scope); producers `place-table` (needs a held table, provides `block:crafting_table`) and `mine-stone` (holds a wooden pickaxe, provides cobblestone; act `mine`, [[stairs-down]]).
- **Block needs** (`resolve-block-need`): `block:<name>` is met when one is remembered near (a table within 24 of the eye, 64 since issue 13b, from memory, refused only by its own failures), else by the first producer that provides it, once. A recipe that does not fit the 2x2 grid needs `block:crafting_table`, after its ingredients.
- **Holds** (`resolve-holds`): what a row keeps (a tool) is resolved once and handed back unconsumed, so three cobblestone need one pickaxe.
- The planner turns a 3x3 craft into a craft at the remembered table ([[crafting-window]]), `place` into the place task ([[placing]]), and before a fetching act (mine, gather) digs a table in reach that is not held, to carry it on (`take-table`). So do the leaves that went without it (fx-stall, `Plan::carry_table_out`, noted "table carried before a leave"): the scoop, the race's climb under the open sky before the cast, and the cast once the kit is made; a table left placed by them left five bots of race 47626280828 with sticks and no table when their last pickaxe broke (`docs/problems/pickaxe-reserve.md`).

## Always-rows (issue 12b)
`[[always]]` rows (`id`, `priority`, `doc`, `trap`: water, lava or fire) are kept apart from goals and producers in `Table::always`, by priority: they are not planned for, they preempt ([[escapes]]). Issue 12c's rows name an `act` (`eat`, `hunt`) instead of a `trap`, and `[survival]` holds their numbers ([[food-and-hunting]]).

## Issue 13b: fuel, smelting and spares
Smelt rows, the `fuel:ticks` need and `spares` are in [[fuel-and-smelt-needs]], with their own differential (12,288 of 12,288).

## Issue 14b: water and the portal kit
- Rows `water-bucket` (a bucket filled at surface water), `portal-kit` (a water bucket and a bucket, sparing 24 sticks) and the producer `fill-bucket` (needs a bucket, holds and spares a pickaxe, act `scoop`: [[buckets-and-fluids]]). Ids are clojurecraft's.
- `make-expected-water.txt`: clojurecraft's `make/next-row` toward both, with its gather-log, place-table and fill-bucket rows, for 2,592 inventories of buckets, water buckets, ingots, planks, sticks, tables and stone pickaxes, with and without a remembered table: **2,592 of 2,592** equal.

## Issues 14c to 16: the portal, gear, stock and the Nether kit
- Rows `portal` (a water bucket, a bucket, flint and steel; holds a pickaxe, spares 24 sticks), `gear` (an iron helmet, chestplate, leggings and sword; holds a pickaxe; worn armour counts as held), `stock` (`tag:logs 12`, held before going underground) and `nether-kit` (4 stone pickaxes and a crafting table, held before the portal is entered: the Nether has no wood, blaze wall 18).
- The race does not plan toward one `until`: `Plan::decide` picks the row each time it is idle (`nether-kit` with a portal standing, `stock` while the clean flow stocks, `gear` until geared, else `portal`).
- `[survival]` also carries the planner's numbers that are not always-rows': `spare_uses` and `travel_reserve_digs` ([[fuel-and-smelt-needs]]), `stock_logs`, `provision_ticks`, and `junk` (item and how many to keep; an unknown item name fails `Table::new`). Since issue 77 the drop rule reads `config/keep.toml` instead ([[keep-rule]]), whose rows hold the same counts (a test keeps the two in step); the lists stay for `junk_place` and the stone pressing. `make::make_traced` also returns the needs its chosen path meets from a producer (`Short`), which the ledger's want lines name ([[keep-rule]]). Issue 17 adds `travel_health` (14: rest in cover before travel when a ticking blaze or ghast sees the bot), `pickaxe_reserve` (40 uses no leg of travel spends below; the heading reads it too) `forest_wait_ticks` and `valley_wait_ticks` (12,000: the soul sand valley wait) ([[planner]]).
- Issue 18: `[pearls]` (`Goals::pearls`, `Table::pearls`, `pearls::PearlRules`, every field defaulted) holds the hunt's numbers: provoke ticks and range, the fight's windows, the kill window, the burrow's idle and move, the bounce counter ([[pearl-hunt]]).

## Issue 18d: the forest base
Rows `base-table` (four sticks and a table near) and `base-iron-sword`, `base-stone-sword`, `base-iron-pickaxe`, `base-stone-pickaxe`, `base-shield`, each run for one more of its first provide than is held; `[base]` holds their numbers (`make::Table::base`). `plan::base` orders, bounds and acts on them where the bot stands ([[forest-base]]).

## Issue 19c: the eyes
The `eyes` row provides `item:ender_eye`; `plan::eyes::eyes_row` sets its count to what the held pearls, powder and rods make, up to `[eyes] eyes_max` (14), so the planner chains powder from rods a rod at a time and keeps a rod it does not need ([[eyes-of-ender]]).

## 72b: ladders
- The `ladders` row (six ladders) is worked like the spare pickaxes (`Plan::ladders_wanted`, `plan::ladders::due`): the iron-kit or race aim in the overworld, a stone or iron pickaxe held, a table at hand, under `path::LADDER_MIN` ladders held and a craft's 7 sticks over `ladders::STICKS_KEPT` (12, six stone pickaxes) makeable from the pack; it ends held, at the first step that is not a craft (never a trip for wood), or (fx-stall) before any craft of the row that would leave fewer than the kept sticks (`ladders::craft_fits`, asked at every step, not only the first: the row's two crafts took 14 sticks past a gate on its start, and race 47626280828's bots ran out of pickaxes after it, `docs/problems/pickaxe-reserve.md`), and is not asked again for 2,400 ticks when under `LADDER_MIN` held. Notes: "ladders: made ahead", "ladders held", "ladders not makeable", "ladders: the pickaxe reserve kept".
- The `stone-sword` row (#171, docs/problems/defend-switch.md wall 2) is worked the same way (`Plan::sword_wanted`, `plan::sword_makeable`): the race aim in the overworld, not yet geared, a pickaxe held and no sword with uses left, a table at hand or held, three sticks' wood and two stone in the pack. It is noted `stone sword: made ahead` when it begins and `stone sword held` (or `stone sword not makeable`, asked again after `ladders::RETRY_TICKS`) when it ends; its next step must be a craft or a place, never a trip. The race's rows made no sword before the gear's iron one: 6 of the 7 swordless bots of race 48044024988 lane 4 and arm 48125760539 died to zombies, against 1 of the 15 that made a sword.

## Issues 19 and 20: the way home and the End kit
- Rows `home-eyes`, `home-sticks` and `home-table` are the way home's steps ([[forest-base]], [[way-home]]); `end-kit` (priority 17) provides three stone pickaxes, an iron sword and iron boots, made where the bot stands over the portal room ([[end-portal]]).
- Each later subsystem reads its own section into `Goals` and `Table`, every one `#[serde(default)]`: `[overland]`, `[stronghold]`, `[home]`, `[portal_way]`, `[fortress_way]`, `[eyes]`, `[end_kit]` (the kit's targets, the stairs' top and the bow line's numbers), `[barter]` (issue 82: the barter's numbers, [[barter]]). `[survival]` gains `travel_way` (issue 18c: the heading's points to the warped forest).

## Checked against clojurecraft
`make-expected.txt` is clojurecraft's own `make/next-row` (at be85a92, a one-off oracle in its flake shell, outside this repo) toward the kit with a table of the kit and gather-log rows, for all 480 inventories of oak logs 0-3, planks 0-4, sticks 0-5 and tables 0-1: **480 of 480** choices equal. `make-expected-stone.txt` (issue 11b): toward `stone-pickaxe` with the stone-pickaxe, gather-log, place-table and mine-stone rows, 1,920 inventories of logs, planks, sticks, tables, cobblestone and wooden pickaxes, with and without a remembered table: **1,920 of 1,920** equal.

## Limits
- Ties among producers follow the generated recipe order, where clojurecraft follows its set order; the differential covers the inventories the kit meets.

## See also
- [[planner]] - where `make` is called.
- [[mc-recipes]] - the recipes it generates rows from.
