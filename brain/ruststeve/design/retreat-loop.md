---
title: The retreat loop
description: How the planner stops going back to a work site whose foe it keeps retreating from (issue 70, wall L1) - the gate in front of both batch collects, the returns counted per furnace and foe, the hold with its dangers entry and its walk out past flee_clear, the lift, and the ledger notes each firing writes.
type: reference
tags: [plan, survival, retreat, progress-invariants, smelt, defend]
aliases: [retreat path, retreat loop, wall L1, collect gate, collect_gate, collect held, retreat_returns, RetreatLoop]
status: verified
lastUpdated: 2026-11-28
verifiedAgainst: ruststeve@3051e64
sourceRefs:
  - "ruststeve:crates/plan/src/retreat_loop.rs#pub fn collect_gate(&mut self, w: &World, furnace: Cell, tick: u64) -> Gate {"
  - "ruststeve:config/goals.toml#retreat_returns = 1"
  - "ruststeve:crates/plan/tests/retreat_loop.rs#fn a_second_return_to_the_zombies_furnace_is_held_and_walks_out() {"
  - "ruststeve:crates/plan/tests/retreat_path.rs#fn a_creeper_retreat_notes_its_route_then_its_away_steps() {"
  - "ruststeve:crates/plan/tests/retreat_path.rs#fn a_creeper_about_six_off_never_flips_the_route() {"
  - "ruststeve:crates/plan/tests/retreat_path.rs#fn the_defends_flee_takes_the_open_tunnel_not_the_pocket() {"
  - "ruststeve:config/goals.toml#route_held_within = 4.5"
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
- Tests: a creeper at 5.9 to 6.1 for five ticks keeps the route and writes nothing, and at 4 one hold note (4 ticks) and the away steps. In a stone block with a dead-end tunnel east and an open one north, the flee goes north ("open run 3"); with only the dead end it takes the plain route ("no open run: plain away").
- Not a fix for rs-l00-b12's death: there the pocket was closed to the walk (the replan's `--route` from (61, 19, -55) expands 7 nodes; the stairs down start at (62, 19, -56) under stone at the head). See docs/problems/strafe.md.

## What it does not do
- Outside the granted blocks the defend (issue 76's file) is as before: its target, its stance and its away step.
- Only the batch collects are gated. Other work at a site goes back by `dangers` alone, and only after a creeper's retreat or a hold.

## Tests
`crates/plan/tests/retreat_loop.rs`, on a flat stone world:
- A zombie 3 from the furnace: the first collect goes ahead. The second is held, and the bot 7 from the zombie walks out (`Goal::AwayOpen` from its cell, range 20, run 3). Out past it the gate stays `Held`, and the base's collect path holds the batch too. With the zombie gone, the hold lifts and the collect goes ahead.
- A creeper's danger 2 from the furnace holds the collect and walks the bot out, and the hold lifts once the danger's 600 ticks are over.
- With no foe by the furnace, nothing is counted.

Unverified until a race: how often each note fires, and whether a held bot finds other work or idles out past `flee_clear`.
