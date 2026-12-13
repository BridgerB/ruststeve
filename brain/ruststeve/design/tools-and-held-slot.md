---
title: Tools and the dig rule
description: Where a tool's speed, harvest and durability come from (the reports' default item components, the tool rules evaluated per block in datagen), every item's max stack size, and the one dig rule the bot and the server model share (data::dig).
type: reference
tags: [data, tools, dig, items, components]
aliases: [item_props, MAX_STACK, MAX_DAMAGE, TOOLS, Tool, tool_of, max_stack, data::dig, progress, harvests, best_tool, break_ticks, tool component, default components]
status: verified
lastUpdated: 2026-12-13
verifiedAgainst: ruststeve@946da450 clojurecraft@be85a92
sourceRefs:
  - "ruststeve:crates/datagen/src/model.rs#fn read_item_props("
  - "ruststeve:crates/data/src/dig.rs#pub fn progress("
  - "ruststeve:crates/data/src/dig.rs#pub fn best_tool("
  - "ruststeve:crates/data/src/types.rs#pub struct Tool {"
  - "ruststeve:crates/plan/src/lib.rs#fn pick_watch(&mut self, w: &World) {"
  - "ruststeve:crates/plan/src/reserve.rs#pub fn reserve_gate(&mut self, w: &World, chosen: Task, tick: u64) -> Task {"
  - "ruststeve:crates/plan/src/reserve.rs#pub fn cast_descent(&self, w: &World) -> bool {"
  - "ruststeve:crates/plan/tests/descent_reserve.rs#fn on_the_descent_no_climb_out_for_wood() {"
  - "clojurecraft:src/clojurecraft/dig.clj#(defn best-tool"
related:
  - "[[ruststeve/design/_moc|Design]]"
  - "[[datagen]]"
  - "[[mc-dig-timing]]"
  - "[[digging]]"
---

# Tools and the dig rule

Issue 11a. A tool's speed and drops, and every item's stack size, come from the game's own data; one rule turns them into a dig time for both the bot and the model.

## Key files
- `crates/datagen/src/model.rs` (`read_item_props`) → `crates/data/src/generated/item_props.rs` (`MAX_STACK`, `MAX_DAMAGE`, `TOOLS`).
- `crates/data/src/dig.rs`: `speed`, `harvests`, `progress`, `break_ticks`, `best_tool`.

## How it works
- **The source**: the server's `--reports` write every item's default components to `reports/minecraft/components/item/<item>.json`: `max_stack_size`, `max_damage` and the `tool` component's rules (a block tag, one block or a list; a speed and/or `correct_for_drops`), `default_mining_speed`. A JNI probe was tried first and dropped: in 26.1.2 item components are bound lazily, and binding them needs the data-driven registries (`Components not bound yet`, then a missing damage-type tag).
- **Evaluated as vanilla's `Tool` does**, per block, in datagen: the speed is the first rule with a speed whose blocks hold the block (else the default); the drops are got when the first rule with `correct_for_drops` holding it says so. 38 tools; a sword's `Float.MAX_VALUE` on bamboo is emitted as `f32::MAX`.
- **`data::dig`** (`Player.getDestroySpeed`, `getDestroyProgress`): the held tool's speed (1.0 for anything else), × 0.2 with the eyes in water, ÷ 5 off the ground, over the hardness, over 30 when the hand or the tool harvests the block (`!requiresCorrectToolForDrops || isCorrectForDrops`), else 100. `break_ticks` is the fewest n with `progress × n ≥ 1` in `float`, the server's own comparison (`ceil(1/p)` in doubles came out a tick high).
- Numbers: stone by hand 150 ticks and no drop; a wooden pickaxe 23 ticks, cobblestone; a stone pickaxe 12; a log by hand 60. An iron pickaxe 8 on stone and 15 on deepslate (stone 12 and 23). A wooden pickaxe stacks to 1 and lasts 59 blocks; a stone one 131, an iron one 250; an ender pearl stacks to 16.

## Holding (issue 11b)
`plan::hold::toward(item)`: `Held` when the selected hotbar slot holds it; else the hotbar slot that does is selected (`Act::Hold`), or the item is swapped into the hotbar's last slot through the cursor (with a stack on the cursor and no empty slot, the item's own slot is clicked so the two swap: blaze wall 13, a full inventory left every scoop `NoBucket`). `Held` is answered only once the cursor is empty or no slot is: what the swap brought back is put down in an empty slot first (blaze wall 17: a pickaxe swapped out for the bucket stayed on the cursor, `plan::holds_pickaxe` read slots only while `plan::held` counted it, and the cast paused once a tick for 20 minutes; `holds_pickaxe` now counts a carried pickaxe). `Wait` while a click is in flight or a window is open. The dig task holds `data::dig::best_tool` (the fastest held tool that gets the block's drops) before START and waits for the world to show it. Every stair, tunnel, room and cast dig is a `plan::dig::Dig`, so an iron pickaxe held is taken over a stone one (issue 83 checked it; only the pearl hunt forces a tool, `Dig::with_tool`). `Plan::pick_watch` notes the pickaxe in the hand once at each change of its kind ("pickaxe in hand: <kind>", its uses left, the kind before and the other pickaxes held), for counting a leg's pickaxes with the "tool broke" facts.

## The tool reserve (wall G4)
`plan::reserve` (`Plan::reserve_gate`, `[tool_reserve]` in config/goals.toml): in any dimension, a digging task (stairs, a dig, a redig) chosen with no pickaxe left waits while a stone pickaxe is made, when the makings are held (three `#stone_tool_materials`, two sticks' worth of wood, a table held or at hand; `pickaxe_makeable`). The table goes down beside the feet, the `stone-pickaxe` row's crafts are made, and the table is dug at the next task that may wait. A round begins at most 8 tasks; one that ends with no pickaxe waits 2,400 ticks. A defence, a meal or an escape never waits. Notes: "tool reserve: no pickaxe, one made from the pack", "tool reserve step N", "tool reserve: stone pickaxe made", "tool reserve: no pickaxe made". Race 46818615337's Nether bots dug netherrack by hand (40 ticks a block) for 62,820 to 67,100 of about 70,000 ticks with a table, 54 cobblestone and 5 sticks held (docs/problems/fortress-search.md).


**The climb reserve** (fx-ready, #167, `docs/problems/ready-wood.md` wall 3): first in `reserve_gate`, `Plan::climb_reserve` holds a digging task in the overworld under rock when no pickaxe is makeable and the pickaxes' uses left (`reserve::pick_uses`) are fewer than `climb_digs` a rise up to `climb_to` (`[tool_reserve]`, 3 and y 64). It takes the wood choice (`Plan::choose`) instead, until the feet are under the open sky or the makings are held. Notes: "tool reserve: climb out for wood" (counted in `reserve.climbs`) and "climb out ended". On #167's snapshot (races 47924060462 before, 47932816346 after), the rows dug with no pickaxe fell from 200 of 1,356 to 18 of 1,257. A wood choice that waits while the climb is on (the night's bare wait returns `Idle` and sets no retry) waits `RETRY_TICKS` before the choice is asked again (#188, `docs/problems/reserve-idle.md`): asked at every tick, the whole choice ran each time (case 188-table-dig: 7,639 choices of the mine-coal tunnel in a row, one a tick, 3,240 s of sim for 14,599 ticks; 93 s with the wait).

**On cast first's descent** (fx-ready, #167, `docs/problems/lean-gate.md` wall 6): a cast-first bot does not come back up, so `Plan::cast_descent` (the race aim, `readied` with cast first on the lean route, the overworld, no portal lit) turns the climb back off: the climb reserve begins no climb while the uses held are `[tool_reserve] cast_digs` (131, a cast's digs) or more (note "cast first: no climb out for wood"), and the lava hunt's wood step (`Plan::hunt_wood`) makes no trip from under rock (note "cast first: no wood trip from below"); each note once a `retry_ticks`, with a count. Under a cast's uses the climb stands. Race 49131515250: the cast-first bots at y -54 held 149 to 383 uses against the climb's 390 and ended in "stairs up toward the log"; case `167-descent-climb` (rs-l00-b02): main's plan turns back at 60,052, this one tunnels on and lights its portal at 74,680.

**The weak-pickaxe round and the climb margin** (fx-stall, #342, race 48629294167 lane 7): the lava hunt's own stairs went from y 19 to y -23 on a wooden pickaxe of 54 uses with a table, 18 sticks and cobblestone held, and ran dry on the way up. `Plan::weak_pick` (`reserve_gate`): in the overworld, with only wooden pickaxes held, fewer than `[tool_reserve] weak_uses` (100) uses on them, a stone pickaxe makeable (`pickaxe_in_reach`) and a digging task chosen, the reserve's round (a table placed, a craft, the table dug) makes the stone pickaxe first. Note "tool reserve: a worn wooden pickaxe, a stone one made first", counted in `reserve.weak_rounds`. The climb reserve's cost gains `climb_margin` (36 uses, two six-step legs), so the hold comes a leg before the uses run short. The exact case `cases/342-stairs-lane7` (main stops at tick 35,020) passes.

- **A click with no answer** (#213): a click that changes nothing (a like-for-like swap) draws no packet, so `w.click` never clears and every gate on it waits; `Plan::click_watch` sends a `Resync` after `CLICK_STALE_TICKS` (200) and notes "resync an unanswered click". The hunt's `weapon_slot` keeps the held weapon on a tie, so the swap is not sent.

## Limits
- Enchantments, haste, mining fatigue and the `mining_efficiency` attribute are not modelled.
- Tool wear is not in the model yet (a wooden pickaxe lasts 59 blocks, past issue 11's digs).

## See also
- [[mc-dig-timing]] - the server's FINISH rule.
- [[digging]] - the bot's dig task that uses it.
