---
title: Design
type: moc
tags: [moc, design]
status: verified
lastUpdated: 2026-11-28
related:
  - "[[ruststeve/_moc|ruststeve]]"
---

# Design

How ruststeve is shaped. Read [[sans-io-core]] first; everything else hangs off it.

## The core
- [[sans-io-core]] - the whole core API (`Brain`, `Input`, `Output`, `step`) and the fixed order inside a step.
- [[world-model-fold]] - the world model is only ever changed by folding observations.
- [[domain-types]] - newtypes, ids not pointers, kinds as enums, context types instead of `Option` soup.
- [[phases-and-task-stack]] - phase, task stack and tactic; how a failed task is recovered.
- [[expectations-and-watchdog]] - how "stuck" is detected mechanically.
- [[progress-invariants]] - loops without progress made impossible: invariants per intent, resources per progress, a CPU budget.
- [[rule-tables]] - tactics as named, prioritised rules; the rule that fires is the reason.
- [[brain-events]] - decisions as data (`BrainEvent`, `CombatFrame`).

## The shell
- [[tick-loop]] - how the shell drives the core; record before step; what runs on which thread.
- [[body-boundary]] - the trait that hides the game; in ruststeve, our own wire layer.
- [[workspace-crates]] - the crates and the one-way dependency rule.
- [[replay-and-why]] - record a run, verify it replays exactly, export it, ask `why` at any moment.
- [[entities-and-inventory]] - how the world folds entities and window 0; what is counted rather than invented.
- [[memory-sightings]] - watched blocks remembered as sightings with time, only when seen with an exposed face.
- [[physics]] - the body moves: a bit-exact port of clojurecraft's physics step, the movement packets, zero server corrections live.
- [[sprint]] - sprinting from the 26.1.2 jars: the speed modifier, the jump boost, the start and stop rules, the command packet, its exhaustion.
- [[strafe-moves]] - moving while looking elsewhere: the four move keys from a wanted way and a threat, the walk's held look, the End's dodges watching the dragon (issue 70).
- [[strafe]] - backward, sideways and diagonal moves from the 26.1.2 client jar: the key vector, the square map, the sprint only with forward.
- [[race-and-results]] - the race on runners, starts as data, the stage ladder, case and batch files, coverage, k/n.
- [[seeds]] - the fixed list of worlds the bot is measured on (config/seeds.toml), `xtask seeds`/`seed`/`server --seed`, and what is fitted to `typecraft` (issue 69).
- [[relay]] - race.yml across seeds: the seed input, lanes per seed, the per-seed frontier, and the relay's legs from each seed's furthest snapshot (issue 69).
- [[insight-store]] - the SurrealDB 4 store built from the race's files, its views, the schema that is steve's contract.
- [[tracker]] - the road: leg conversion, leg times and stops from the store's leg rows, `ingest query road`, the hal loop, the nightly scoreboard race, steve's Road and Trends pages.
- [[triage]] - Phase B: a signature for every stop, the race's triage file with the snapshot before the wall, one bot-failure issue per signature kept by hal, the wide runs and the fixer loop.
- [[snapshot-stream]] - the live view: a bot pushes MessagePack frames to steve's local relay, never in the way of a run.
- [[server-model]] - the vanilla server as a pure reducer, the bot's body without Java, grown per issue.
- [[planner]] - the planner: an aim, tasks held, choices routed first, failure memory, giving up, decisions recorded.
- [[goal-table-and-needs]] - goals as data and the needs planner that walks back from a goal to the next act.
- [[digging]] - the dig task: dig from beside, FINISH with the margin, confirm, collect the drop.
- [[crafting-window]] - the craft task: window 0 in stages, one click per round trip, the missed-click rule.
- [[tools-and-held-slot]] - tools and stack sizes from the game's item components, and the one dig rule bot and model share.
- [[table-window]] - a window besides the inventory: the crafting table's menu in the world and the model.
- [[placing]] - placing and opening blocks with use_item_on, and how the server answers.
- [[stairs-down]] - mining exposed stone, and stairs down that never dig under the feet.
- [[escapes]] - the always-rows: out of water, lava and fire ahead of every goal.
- [[food-and-hunting]] - eating when hungry, and hunting an animal when there is nothing to eat.
- [[beds]] - wool from a seen sheep, the bed crafted, placed and slept in at night ahead of the hut, the respawn point (issue 79).
- [[smelting]] - the furnace window, the model's furnace, the smelt task.
- [[chests]] - a chest known only when placed or seen, its contents only as its window showed; the model's chest; the stash and fetch tasks.
- [[potions]] - water bottles made before the Nether, awkward and fire resistance brewed at a placed stand, fire resistance drunk in lava or fire (issue 85).
- [[structures]] - a village, ruined portal, shipwreck or temple read from markers seen exposed; its loot from the jar; the detour when worth the walk; the plate never stepped on.
- [[death-recovery]] - after an unplanned death and the respawn, the walk back for the drops when worth it inside their 6,000 ticks; never into lava, fire or the void.
- [[keep-rule]] - what a full pack drops first: config/keep.toml's needs by stage, ranked least needed first; the want line.
- [[portal-cast]] - the cast as a build plan, its executor, the site beside lava, refills, the portal row and kit start.
- [[buckets-and-fluids]] - the look's pitch, buckets along the look, the model's fluids, obsidian, portal lighting.
- [[fuel-and-smelt-needs]] - fuel as a need, smelt rows, spares, the batch.
- [[forest-base]] - the hunt's kit made in a warped forest: stems by hand, swords in kills, a shield (issue 18d).
- [[veins-and-flint]] - mining ore to a depth, the vein, flint from gravel.
- [[iron-search]] - iron at its depth with none in sight: rise out of deepslate, caves seen beyond view, strips in fresh rock turned on their progress.
- [[combat-and-pacing]] - answering hostile mobs: paced swings, the danger line, backing away.
- [[retreat-loop]] - a work site the bot keeps going back to with its foe beside it: counted, held, walked out of (wall L1).
- [[critical-hits]] - when a strike is a critical one: the jar's test, the jump timed to land the charged swing on the fall, its refusals, the model's crit and the c01 rows (issue 74).
- [[overland-and-stronghold]] - the overworld walk to the eyes' fix and the dig into the portal room (issue 19e/f).
- [[end-portal]] - from the portal room to the End: the kit made on the surface, the frames filled, the step in (issue 20c/d).
- [[eyes-of-ender]] - the eyes made in the 2x2 grid, thrown and read into lines, crossed into a fix (issue 19c).
- [[pearl-hunt]] - ender pearls from a burrow an enderman cannot reach into: provoke, strike, collect, move on.
- [[barter]] - ender pearls traded from piglins for gold, a top-up to the hunt: gold seen exposed, golden boots, a window stand.
- [[way-home]] - from 12 pearls in the forest back through the entry portal to the overworld surface, fed (issue 19d).
- [[end-island]] - the End from the arrival platform: a pillar to the bridge's height, the bridge west over the void with rails, the bunker in the end stone, the stock (issue 20e).
- [[overworld-arrival]] - the climb from the overworld portal by the lava sea: a sealed shaft straight up in rock, the pickaxe run's table at hand (issue 19).
- [[end-crystals]] - the End's crystals by pillar and strike: an end stone pillar, a guard ring, the stand behind two blocks, the way back down (issue 20f).
- [[end-bow]] - the End's open crystals shot from the ground with a bow: the arrow's flight from the jar, the low arc, the stands, the draw and release (the bow line, issue 20).
- [[archery]] - what the 26.1.2 jar says about shooting mobs: endermen never hurt, health, damage, fireballs, pickup, loot, motion packets (issue 76).
- [[bow-kit]] - the bow and arrows made before the Nether, under the open sky before ready: what it makes and hunts, what ends it, its notes (issue 76 wall 1).
- [[pathfinding]] - clojurecraft's path.clj in Rust, budgeted in expansions, route for route against clojurecraft.
- [[walk-and-watchdog]] - following a route, replanning, and the progress invariant that fails a walk going nowhere.
- [[parity-table]] - captured worlds, 160 moments in real and in the model, outcome classes compared against a stated tolerance; simrace.
- [[world-value]] - what `World` holds, how `step` folds each packet, `block_at`, the chunk decoder checked against clojurecraft.
- [[connection]] - how a bot connects and stays in the world: the pure protocol crate, the net threads, the bot binary, running a server locally.
- [[datagen]] - the game tables: generated from the 26.1.2 server on a runner, committed in `crates/data`, drift and unknown packet ids caught in CI.
- [[ci-on-runners]] - how code runs: the ci jobs, the cache rule, the probe for one-off questions, the boundary check.

## Truth and time
- [[determinism-rules]] - every nondeterminism source and the lint that bans it.
- [[recordings]] - the recording format, checkpoints, `verify`, growth by accretion.
- [[replay-limits]] - why replay cannot test a changed brain; which tool answers which question.
- [[incident-to-regression]] - the six steps from a stuck run to a permanent test.
- [[observability]] - recordings, events with reasons, case files, senses, batch files, the read-only snapshot stream, coverage.

## Quality
- [[error-kinds]] - domain outcomes vs boundary, infrastructure and bug errors.
- [[testing-kinds]] - the seven kinds of test and when each runs.
- [[accents]] - TypeScript, OOP and Clojure habits to catch in review; the PR checklist.
- [[route-switch]] - the lean gear gate (iron pickaxe) and the current armour route, a compile-time switch.

## See also
- [[ruststeve/decisions/_moc|Decisions]]
