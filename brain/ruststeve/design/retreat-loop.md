---
title: The retreat loop
description: How the planner stops going back to a work site whose foe it keeps retreating from (issue 70, wall L1) - the gate in front of both batch collects, the returns counted per furnace and foe, the hold with its dangers entry and its walk out past flee_clear, the lift, and the ledger notes each firing writes.
type: reference
tags: [plan, survival, retreat, progress-invariants, smelt, defend]
aliases: [retreat path, retreat loop, wall L1, collect gate, collect_gate, collect held, retreat_returns, RetreatLoop]
status: verified
lastUpdated: 2026-12-06
verifiedAgainst: ruststeve@b34b7fa
sourceRefs:
  - "ruststeve:crates/plan/src/retreat_loop.rs#pub fn collect_gate(&mut self, w: &World, furnace: Cell, tick: u64) -> Gate {"
  - "ruststeve:config/goals.toml#retreat_returns = 1"
  - "ruststeve:config/goals.toml#standoff_ticks = 1200"
  - "ruststeve:crates/plan/src/standoff.rs#pub fn standoff_held(&mut self, w: &World, rules: &SurvivalRules, tick: u64) -> Vec<i32> {"
  - "ruststeve:crates/plan/tests/retreat_loop.rs#fn a_second_return_to_the_zombies_furnace_is_held_and_walks_out() {"
  - "ruststeve:crates/plan/tests/retreat_path.rs#fn a_creeper_retreat_notes_its_route_then_its_away_steps() {"
  - "ruststeve:crates/plan/tests/retreat_path.rs#fn a_creeper_about_six_off_never_flips_the_route() {"
  - "ruststeve:crates/plan/tests/retreat_path.rs#fn the_defends_flee_takes_the_open_tunnel_not_the_pocket() {"
  - "ruststeve:crates/plan/tests/retreat_path.rs#fn a_held_route_that_closes_on_the_creeper_is_dropped_for_away_steps() {"
  - "ruststeve:config/goals.toml#route_held_within = 4.5"
  - "ruststeve:crates/plan/src/retreat_out.rs#pub struct WayOut {"
  - "ruststeve:config/goals.toml#way_out_tries = 4"
related:
  - "[[ruststeve/design/_moc|Design]]"
  - "[[combat-and-pacing]]"
  - "[[progress-invariants]]"
---

# The retreat loop

A retreat from a foe and the work it cut shared no progress invariant. Each retreat ended "defended" (back to the goal) and each return to the same furnace was fresh work, so nothing ended the loop (`docs/problems/sprint.md` wall L1, the class of iron-kit walls 21, 28 and 29).
- Race 46142641530 rs-l00-b00: "collect 3 IronIngot at (67, 20, 3) (a batch was left cooking)", then "defend Zombie 713 (Retreat)", four times, then death to the zombie.
- Race 46121815604 rs-l06-b00: the same six times with a creeper, then its blast.

Both collect paths (`Plan::decide`'s "a batch was left cooking" and `Plan::base_task`'s) returned the collect before anything asked `refused_now`, so even a creeper's `dangers` entry (wall 29) never held the furnace.

## The gate (`plan::retreat_loop`, `Plan::collect_gate`)
Both collect paths ask it first, in `// >>> strafe (70)` blocks. It answers `Collect`, `Held` (plan other work, the batch kept) or `Out(task)` (held, and this walk first).
- **A refused furnace is held**: `refused_now` covers it (a creeper's danger, a refusal). Note: "collect held: <furnace> refused, the batch kept".
- **Returns are counted**: a collect with a seen live hostile within `flee_radius` (8) of the furnace counts a return to that foe at that furnace. Note: "retreat loop: return k of N to <furnace>". A collect with no foe by the furnace resets the count.
- **The hold**: the return past `retreat_returns` (1, config/goals.toml) holds the furnace. A `dangers` entry (the furnace, `flee_clear` 20, `FAILURE_MEMORY_TICKS` 600) refuses all other work by it through `refused_now`. Note: "retreat loop: <furnace> refused 600 ticks, the batch kept".
- **Never idle by the foe**: while held, a bot within `flee_clear` of the foe (or of the furnace, when no foe is known) walks out past it: a `Goal::AwayOpen` route from the foe (its end runs on `away_run` steps, never a pocket), or `explore_walk` when no route is found. Note: "retreat loop: out past 20 while <furnace> is held"; "retreat loop: no way out past 20" when neither walks. Out past it, the bot does other work.
- **The lift**: when the foe is gone, dead or past `flee_clear` from the furnace, when the hold's time runs out, or when a refusal-only hold's refusal ends. The hold's danger is taken out. Note: "retreat loop: <furnace> free again" with the reason.

So a race counts returns, holds, walks out and lifts from the ledger's notes by kind.

## The retreat's path, noted (wall L3's coverage)
Race 46157448809's five creeper deaths in a retreat could not be read for which path moved the bot: the defend noted only its first away step. Its `Stance::Retreat` arm (crates/plan/src/defend.rs, in `// >>> strafe (70)` blocks) now notes each change of path through the defend's notes:
- "retreat path: routed (route n steps, open run 3), <kind> <id> at <d>": when a flee route is taken up, but not for a replan of a route already in use. "no open run: plain away" in place of "open run 3" says the fallback below was taken.
- "retreat path: away steps, …": at the first away step, or when away steps replace a route.
- "retreat path: straight, …" and "retreat path: held back, …":
  - when a route ends or is dropped;
  - at the defend's first search when it finds none;
  - after away steps, at each search that finds none, so these repeat every `FLEE_RETRY_TICKS` (20) there;
  - and "held back" at the first hold too.
- "retreat path: route held n ticks inside 6.0, then away steps, …" (or "then the route ended"): once when a held route ends (below).
- Test: `crates/plan/tests/retreat_path.rs`. A creeper 7 off gives one routed note, and its replans give none. At 4 off, the away steps are noted.

## The defend's own flee (wall L3)
Granted by the director for issue 70, in `// >>> strafe (70)` blocks of the `Stance::Retreat` arm and the `route_held` field:
- **Ground that runs on.** The flee route asks for `Goal::AwayOpen` (range `flee_clear` less `CLEAR_MARGIN`, plus 5: 21 for a creeper; run `away_run` 3). Found none, it asks for the plain `Goal::Away` as before. Race 46157448809 rs-l00-b12 was cut from a smelt, so the retreat loop's walk-out never ran for it.
- **A route in use is held.** With a never-fought foe, a route in use is left for away steps only within `route_held_within` (4.5, config/goals.toml); with no route the line stays `NEVER_CLOSE` (6). In rs-l00-b13 at tick 5600, one line at 6 swapped the route for away steps and back 8 times in 82 ticks, the creeper at 5.9 to 8.0, and each swap dropped the route. `route_held` counts the held ticks inside 6; the note fires once when the hold ends.
- **The hold never walks at the foe.** Inside `NEVER_CLOSE`, a route whose next waypoint is nearer the foe on the plane than the body is dropped for the away steps: "retreat path: route closes on <kind> <id> (<d> -> <d'>), away steps". Replan probe 46207973042 (b13 at 5600, on c3eca0f2) showed a held route closing from 8.0 to 4.4 while the bot faced the creeper.
- **Away steps onto ground that runs on.** `defend::away_step_open` takes only a step with `away_run` steps farther from the foe past it (`path::open_run`), so never a step into a dead end.
- **The only route.** A route dropped for closing with no such step, or one found any of whose waypoints passes nearer the foe than the bot stands or inside `NEVER_CLOSE` (the whole route, probe 46216447540), is the only route. The way out (below) is judged at once, with the note "retreat way out: the only route closes on <kind> <id> at <d>" (once a retreat). While the foe's way in is shut (`retreat_out::shut`: no open way of seen cells two high, read each tick), the closing checks stand down: "route closing ignored: way in shut by (x, y, z)" when that begins, "route closing checked again: way in open" the tick it ends.
- **A dead end with nothing carried.** With no tool, a soft block is dug by hand ("dig (x, y, z) by hand, …") when `dig::break_ticks` beats the foe's coming. With nothing at all, "retreat way out: no way out: <reasons>" is written once a retreat, as a wall (docs/problems/strafe.md), never as a plan.
- Tests: a creeper at 5.9 to 6.1 for five ticks keeps the route and writes nothing, and at 4 one hold note (4 ticks) and the away steps. In a stone block with a dead-end tunnel east and an open one north, the flee goes north ("open run 3"); with only the dead end it takes the plain route ("no open run: plain away").
- Not a fix for rs-l00-b12's death: there the pocket was closed to the walk (the replan's `--route` from (61, 19, -55) expands 7 nodes; the stairs down start at (62, 19, -56) under stone at the head). The way out below is.

## The way out of a pocket (wall L3, `retreat_out`)
The flee search finds no route from a never-fought foe, or only a partial one that ends no more than `ROOM_BLOCKS` (2) farther from it than the bot stands. Then `Defend.way_out` (`retreat_out::WayOut`) tries, at once:
- **Dig early:** the one seen block that opens a step out of the pocket away from the foe. The pocket is the cells the body stands in within 3, on the level. The block is a step's head cell over an open feet cell with a floor within 3, or its feet cell under an open head. Within reach (4.0), the cheapest by `dig::break_ticks` with the tool the dig takes, then the most gained.
  - Never inside `fuse_range` (3), and never while the foe's open way in stands and `d − fuse_range ≤ ticks × creeper_pace`.
  - The way in is a six-connected search of two-high open seen cells from the foe's cell to the feet.
  - The dig is `dig::Dig` with no drop collected, looking at the cell. It is given up inside the fuse range.
- **Wall off:** a carried full block (cobblestone first, the seal's list) into the way in. It goes in the farthest cell of the way in within reach, clear of both bodies, clicked on `escape::against`'s face. Once the way in is shut, the next try digs ("…, its way in shut"), so the bot never stands.
- **Pillar:** one block up, placed on the floor's top face under the feet at the top of a jump, with head room over.
- **After it:** a dig broken or a wall placed sets `WayOut.opened`. The away steps then stay off, and the way is walked by route, until the route ends or a try says none: in 70-planner's case v, away steps at 4.9 never took the stairs' drop. A flee route of no steps is the goal already ("arrived"): it is not taken up, not noted, and starts no way out.
- **Bounds:** `way_out_tries` (4) a defend, `way_out_ticks` (60) a try, then "budget spent". `creeper_pace` (0.215859, the player's walk) is a stated upper bound; 0.138 is the derived figure, unconfirmed.
- **Notes:**
  - "retreat way out: dig (x, y, z), <kind> <id> at <d>, dig <t> ticks", and "dig … refused, …" (once);
  - "wall (x, y, z) on (c) face f with <item>, …" and "pillar at (x, y, z) with <item>, …";
  - each result, "<dig|wall|pillar> (x, y, z) broken / placed / budget spent (60 ticks) / given up, inside the fuse range / refused (…), …";
  - "none (<why>; …), …", once for each reason.
- Unverified: 70-planner's tests (`crates/plan/tests/retreat_out.rs`) and a replan of b12 at 28600; whether one block of wall holds a creeper; the pillar's timing on the server.

## A pressing foe never ends a creeper retreat (wall L4)

The defend turns to a pressing foe once its own is farther than `defend_radius`, and a creeper retreat always is. Race 46214395151 rs-l02-b03 switched to a zombie with creepers at 7 and 8 and was blown up. Now `defend::never_fight_near` holds the switch while the defend's foe is a never-fought kind and one stands within `flee_radius` (8): noted once a pressing foe, "defend held on <kind> <id> at <d>: <kind> <id> presses, a never-fought foe (<id>) within 8.0 at <d>". Off the guard the switch is unchanged. Widened (race 46223696211 rs-l00-b13, a fight that switched fighters with a creeper at its fuse): a never-fought foe within `flee_radius` is turned to in Retreat whatever the defend was fighting, "defend turned to …". The zombie is not fled with the creeper: its own wall if the L3 pair shows deaths under the guard.

The standoff (#178, docs/problems/creeper-standoff.md, `plan::standoff`): a retreat from a never-fought foe holds until `flee_clear` (20), which a dead end never reaches. Race 47626280828 rs-l06-b09 "retreated" 6,700 ticks into a nook's wall from an idle creeper 8 to 10 off until it came round and blew. Now `Defend::standoff_ends` ends it when for `standoff_ticks` (1200) the distance never grows `retreat_stall_gain` past its mark and the foe never comes onto new near ground (more than the gain under its nearest), the foe past `standoff_min` (6, its blast reach), or inside it but still (moved no more than the gain: race 47706391904 rs-l00-b09 backed off 23,800 ticks from a creeper standing at 5.2) and past `fuse_range` plus the gain; motion is not progress (race 47689762507 rs-l00-b04 shuttled between two spots 5 apart for 10,000 ticks): "standoff left: <kind> <id> at <d>, never past <d> in <n> ticks (nearest <d>); …". The planner then holds that foe (`Plan::standoff_holds`, `FAILURE_MEMORY_TICKS`): `defend::foe_except_held` does not flee it while it stays past the nearest it came, less the gain, and past 6 (a still one inside 6: past 4, and while it stays put), "standoff hold: …"; closing inside breaks the hold, "standoff hold broken: <kind> <id> at <d>", and it is fled from again. The creeper's `dangers` entry stands as for any creeper retreat.

## What it does not do
- Outside the granted blocks the defend (issue 76's file) is as before: its target, its stance and its away step.
- Only the batch collects are gated. Other work at a site goes back by `dangers` alone, and only after a creeper's retreat or a hold.

## Tests
`crates/plan/tests/retreat_loop.rs`, on a flat stone world:
- A zombie 3 from the furnace: the first collect goes ahead. The second is held, and the bot 7 from the zombie walks out (`Goal::AwayOpen` from its cell, range 20, run 3). Out past it the gate stays `Held`, and the base's collect path holds the batch too. With the zombie gone, the hold lifts and the collect goes ahead.
- A creeper's danger 2 from the furnace holds the collect and walks the bot out, and the hold lifts once the danger's 600 ticks are over.
- With no foe by the furnace, nothing is counted.

`crates/plan/tests/retreat_stall.rs` (#178): an idle creeper 7.07 under a one-wide column ends the retreat at `standoff_ticks` with its note; one inside 6 never does; a shuttle of 6.22 to 7.81 still ends, keeping 6.22; new ground (8.6) marks the clock again; the planner's hold keeps it out of `foe_except_held` and breaks, noted, when it closes to 5.83.

Unverified until a race: how often each note fires, and whether a held bot finds other work or idles out past `flee_clear`.
