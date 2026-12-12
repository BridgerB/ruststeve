---
title: The pearl hunt
description: How the bot gets ender pearls in the warped forest (plan::burrow and plan::pearls, issue 18e and 18f) - a level burrow two high built of filler that an enderman cannot reach into, and a nine-row table that provokes from the mouth, fights from the back cell, collects from the mouth and moves on, each row with its progress invariant.
type: reference
tags: [plan, pearls, endermen, burrow, combat, rules]
aliases: [burrow, pearls hunt, provoke, pearls_task, pearls_step, keep_off_except, B M O]
status: draft
lastUpdated: 2026-12-12
verifiedAgainst: ruststeve@2d920ebd
sourceRefs:
  - "ruststeve:crates/plan/src/burrow.rs#pub fn site_avoiding("
  - "ruststeve:crates/plan/src/burrow.rs#pub fn missing(w: &World, b: &Burrow) -> Vec<[i32; 3]> {"
  - "ruststeve:crates/plan/src/pearls.rs#pub fn pearls_task(&mut self, w: &World, tick: u64) -> Option<Task> {"
  - "ruststeve:crates/plan/src/pearls.rs#pub fn angry_endermen(w: &World) -> Vec<Sighting> {"
  - "ruststeve:crates/plan/src/look.rs#pub fn keep_off_except("
  - "ruststeve:crates/plan/src/defend.rs#pub fn box_distance_of(eye: [f64; 3], pos: [f64; 3], kind: EntityKind) -> f64 {"
  - "ruststeve:config/goals.toml#provoke_ticks = 60"
related:
  - "[[ruststeve/design/_moc|Design]]"
  - "[[combat-and-pacing]]"
  - "[[mc-endermen]]"
  - "[[cc-pearls-rule-table]]"
---

# The pearl hunt

Issue 18 (#23): twelve pearls from a bot that cannot heal (food 17, nothing to eat), so the hunt is built never to be hit. Rebuilt from a written problem statement (`docs/problems/pearls.md`, `docs/problems/pearls-hunt.md`), not ported from clojurecraft's 70 rows ([[cc-pearls-rule-table]]).

In the way home (issue 19d, [[way-home]]) the hunt runs on as the top-up: `pearl_rules` gives `[home] pearls_wanted` (14) in `EnderPhase::Home`, and `hunting` is false once the top-up ends (14 held or `top_up_ticks`), so the pearls-done row never ends the race there.

## Key files
- `crates/plan/src/burrow.rs` (pure): `Burrow { b, m, o, dir }`, `site`/`site_avoiding` (chosen by cell, nearest the feet within 24), `refuse` (why a site is not one), `missing` (the shell's blocks not there, read from the world each time).
- `crates/plan/src/pearls.rs`: `PearlRules` (`config/goals.toml [pearls]`), `PearlState` (`Plan::pearls`), the rows (`Plan::pearls_step`, one fenced call in `step_inner` after the always-rows) and the tasks (`Plan::pearls_task`: a walk to B, a dig to reopen the mouth, a walk on for a site; the base row calls agent P5's `base_task`).
- `crates/plan/src/look.rs`: `keep_off_except` and `stares_except`, the provoke row's one exemption (every other enderman kept outside `look::GUARD`, issue 20; only a clutch's water pour while falling is sent unbent, `look::pouring` and `keep_off_act`); `crates/plan/src/defend.rs`: `box_distance_of`, the enderman's 2.9-high box.
- `crates/plan/tests/pearls.rs`: the site, the shell, the roof's cut, the strike, the hold, the provoke, the breach, the collect, on hand-built Nether worlds.

## How it works
- **The burrow**: B (the bot), M (the mouth), O (the enderman's cell), level, one wide, two high; the tunnel inside a solid block 4 long and 5 wide (walls two out on each side and behind the back wall, so O is the one standing cell 2 from B: P4's real parity run 45535279839 saw an enderman walk round to the cells beside B), the roof over B and M (38 blocks at most) from held cobblestone, cobbled deepslate, blackstone or netherrack, none `#enderman_holdable`. O and its five outward neighbours three clear, four walkable cells beyond O, no lava within 4, no drop over 2 within 3, no nether brick within 8. The enderman's reach stops 0.37 short of B; the bot's 3.0 reaches its box; the roof cuts the eye-to-eye line from B (the plan's section 3).
- **The rows**, in order, the first that holds acts, its id noted as `pearls row <id>` when it changes: `pearls-done`, `breach` (hurt by an enderman, or out of B with an angry one within 4: M sealed from B, eyes down, until none ticks within 16), `strike` (in reach, a full charge, the torso checked not a stare, attack then swing), `hold`, `collect` (a pearl within 6 of O, none angry, from M, never farther than 4 from B), `base`, `build` (find, walk, build, mend, reopen), `provoke` (from M, a calm ticking enderman 6 to 36 off in sight, its eye until the creepy flag, at most 60 server ticks; with none in sight from M, from O at one 12 or more off, then straight back to B), `wait` (in M, eyes level).
- **Invariants**, each a note: 3 provokes per enderman then skipped 2,400; no health fall in 200 ticks in reach; parked (out of reach 600: noted, held in B; never a look from M with one angry), "enderman N on the roof"; a fight over 2,400 given up with the mouth sealed; a kill per 12,000 else the burrow moves 32+, two moves without a kill end the hunt sealed in; hits, weapon uses, filler and pickaxe uses per pearl in each kill's note; a weapon at 10 uses or fewer switched; one step out of B a 1,200 ticks without a kill or pickup between (clojurecraft bounced 119 to 1,241 times a run).
- **In B** between strikes the bot presses back against the back wall (`press_back`, 0.1 or more behind B's middle): on a real server it drifted 0.14 toward M and the gap to the enderman's reach fell from 0.37 to 0.23 (P4's parity row e04). The weapon is held from the fight's start: a switch resets the attack strength.
- **Outside the burrow** an angry enderman still gets issue 17's sealed pocket (`Plan::ender_threat` yields only to a bot in its built burrow); in the hunt the eyes-down hold is the rows'.
- **The barter first** (issue 82, [[barter]]): `Plan::barter_step` runs just ahead of `pearls_step`; while a barter is on (`barter_on`), the hunt's rows, and their piglin pocket, wait, since they would fight the barter. The hunt is the barter's fallback: with the barter off or ended, the hunt runs as before.

## Since the first races (issue 18, races 45534591345 to 45551462309)
- **Start**: a bot resumed in the warped forest with its rods goes straight to `EnderPhase::Hunt` ("resumed in the forest: on to the hunt"), no issue-17 pocket; the hunt runs in `EnderPhase::Hunt` alone (`Plan::hunting`); `ender_threat` always yields in the hunt: angry with no burrow built, the build goes on at B, else a pocket for `threat_hold_ticks` at most.
- **Sites**: taken only with a route to B; the cheapest of the nearest 12 by blocks to place plus half the distance; never on delta ground (basalt, blackstone, magma) or a fungus cap, nylium under one of B, M, O; the mouth faces the endermen seen lately; refused sites skipped by the search itself.
- **Waiting at O**, the yaw sweeping, in B whenever any enderman is within 8 of O or an angry one within 128 (ticking or frozen); provokes from M, else from O out to 40; none at an enderman hurt by no one or by magma, lava or fire.
- **Filler**: under 60 burrow blocks the floor beside the feet and exposed netherrack are dug (a wooden pickaxe first); a move digs the old shell back with a wooden pickaxe ("reclaimed N blocks"); a move only with no enderman within 40 of B for 2,400 ticks.
- **The base** (P5's `base_task`) is row 6, resumed after each kill; a wait over 600 ticks lets the hunt go on. Down off fungus caps first.
- **Moves and safety** (races 45578610032 to 45588764709): the hunt point first: with `hunt_point_seen` (gen-g4, docs/problems/seeds.md wall 3) the known forest column with the most warped signs less basalt signs (`seen_hunt_point`), else the config's typecraft [490, 5]; a site that has had a kill moves after 4,800 quiet ticks (9,600 with none), `burrow_move` blocks (24; twice it for the second move without a kill, three times from the third, `pearls::move_dist`, #225: race 48498567653 lane 0 built five burrows within 40 blocks of each other and provoked once in 87,000 ticks; the note `burrow moved` says `a new site 48+ off`/`72+ off`) (new ticking chunks, new spawns) (new ticking chunks, new spawns) to the place with the most endermen seen, no delta ground within 16, within 96 of the hunt point, no piglin in sight within 24; three failed walks drop a place. Out of the burrow, a magma cube within 3 or a piglin within 12 seals a pocket where the bot stands (held until none within 8 or 16); a magma cube is never a foe in the hunt, hit or not (`defend::foe_except`). Race 45588764709 lane 1 lost 10.2 health to two piglins at a restock: the reason.
- **Provoke distances and the run home**: from O no target nearer than 20, from the near look-out none nearer than 30, none past 36 anywhere; the run home from off the line goes to O at a run (no sneak) and turns for B within 0.8 of O (race 45615781100 lane 3 sneaked to within 0.2 of O and M, over 40 ticks, and was hit at M).

- **The weapon on a tie and the stale click** (#213, race 47953082320 lane 0): `weapon_slot` keeps the one in hand when another slot holds a weapon of like damage and uses (noted "weapon tie: the one in hand kept"); a number-key swap of two stone pickaxes of 131 uses drew no reply, `w.click` stayed pending, and no strike, hold or seal block went out for 23,000 ticks with an angry enderman at the mouth. `Plan::click_watch` resyncs window 0 after a click is unanswered `CLICK_STALE_TICKS` (200), noted "resync an unanswered click".
- **The mouth reopened before the fight** (#213, race 48115458398 lane 3; [docs/problems/pearls-standoff.md](../../../docs/problems/pearls-standoff.md)): in B with the mouth shut after a seal is over, the fight row and the angry hold wait and `pearls_task`'s reopen digs first (`mouth_shut`, noted "fight: the mouth reopened first"); the fight had cut the reopen every tick, and park, seal and "calm" went round ten times with an enderman at O behind the seal.
- **The junk drop in the hunt** (fx-late, #239): `pearls_step` is a held step that calls `pearls_task` (and through it the base's crafts) itself, so `Plan::equip`, which `nether_task` runs first, never ran in the hunt. The pearls_6 relay snapshot's full pack (clay balls and moss) stayed full to the cap, and every plank craft of the wood picks failed StaleWindow. The step now runs `equip` before the hunt's task and stands that tick when it acted; the ledger counts it: `hunt: equip acted (<n> in the run)` at the first and every tenth.
- **The active hunt** (fx-late, Dec 12, `active_hunt` in `[pearls]`; [docs/problems/pearls-hunt.md](../../../docs/problems/pearls-hunt.md) wall 6): in `EnderPhase::Hunt` no burrow is built. 16 lanes on main made 0.58 kills per 10,000 hunt ticks, 65% of them waiting with a calm enderman near that the mouth could not see or reach and 19% moving the burrow. `stalk_task` walks toward the nearest calm enderman known; `perch_here` takes a perch where one is in line from its top (`perch_spot`: open floor, the 8 cells round open); `row_perch` pillars up `perch_height` 3 burrow blocks, provokes by gaze from the top, strikes when its box is within 3.0 of the eye (the torso, or the feet where the torso look would stare), and steps off for a pearl or after `perch_idle_ticks` 600 with none in line. An enderman's melee box is not grown upward (2.9 high), so feet 3 over the floor are out of it; a roofed two-high cell was hit on the real server (e08-near). The way home's top-up keeps the burrow. Not yet judged on a real server.

## Limits
- Real kills from B with no damage (races 45537373222, 45548022681); 12 pearls in P4's model closed loop on one seed; not yet on a real server.
