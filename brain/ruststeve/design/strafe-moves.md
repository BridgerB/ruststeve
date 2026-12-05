---
title: Moving while looking elsewhere
description: The planner's side of strafe (issue 70) - plan::moves turns a wanted way and a threat's bearing into a look and the four move keys, the walk's held look, the End's dodges and pace that keep their eyes on the dragon or its fireball, and the checks that read the way of travel, not the look.
type: reference
tags: [plan, walk, strafe, dodge, dragon, sprint, movement]
aliases: [strafe, moves, plan::moves, relative, hold, watching, heading, Walk look, look held, back key, left key, right key, Pace::Dodge]
status: verified
lastUpdated: 2026-12-04
verifiedAgainst: ruststeve@b3dba176
sourceRefs:
  - "ruststeve:crates/plan/src/moves.rs#pub fn relative(look_yaw: f64, want_yaw: f64) -> Keys {"
  - "ruststeve:crates/plan/src/moves.rs#pub fn hold(threat_yaw: f64, want_yaw: f64) -> Hold {"
  - "ruststeve:crates/plan/src/moves.rs#pub fn heading(c: &Controls) -> Option<f64> {"
  - "ruststeve:crates/plan/src/moves.rs#pub fn retreat_facing(&mut self, w: &world::World, c: Controls) -> Controls {"
  - "ruststeve:crates/plan/src/walk.rs#pub fn look_at(&mut self, point: Option<[f64; 3]>) {"
  - "ruststeve:crates/plan/src/sprint.rs#Pace::Dodge => \"dodge\","
  - "ruststeve:crates/plan/src/dragon.rs#pub fn dodge_threat(w: &World, id: Option<i32>) -> Option<([f64; 3], &'static str)> {"
related:
  - "[[ruststeve/design/_moc|Design]]"
  - "[[walk-and-watchdog]]"
  - "[[sprint]]"
  - "[[physics]]"
  - "[[planner]]"
---

# Moving while looking elsewhere

Issue 70 (docs/problems/strafe.md): `physics::Controls` gained `back`, `left` and `right` beside `forward`, so a move is a way relative to the look, not a turn. This note is the planner's side; the body's input vector is in [[strafe]] and [[physics]].

## Key files
- `crates/plan/src/moves.rs` - `Keys`, `relative`, `apply`, `heading`, `hold`, `watching`. Pure.
- `crates/plan/src/walk.rs` - `Walk::look_at`, `More::look`, `More::held`: a walk that holds its eyes on a point.
- `crates/plan/src/dragon.rs` - the fireball, charge and knock dodges (`fireball_dodge_step`) and the pace in sight (`pace_step`) walk with the look held; `breath_ahead` reads the way of travel.
- `crates/plan/src/sprint.rs` - the gate's ground look-ahead and wall check read the way of travel; a dodge's move is `Pace::Dodge` (no food budget, the floor and the ground rules kept; [[sprint]]).
- `crates/plan/tests/strafe.rs` - the dodge sideways with the look held, the retreat backing off facing the foe (and over a one-block step), a walk with no look unchanged.

## How it works
- **Eight ways.** The keys make vanilla's input vector (strafe = left - right, forward = forward - back), turned by the yaw: left goes toward yaw - 90 (facing south, +z, left is east, +x), right toward yaw + 90, a diagonal exactly 45 between. `Keys::offset` is the way's angle off the look; `heading(c)` the yaw the body goes along (a forward-only move's heading is its yaw, bit for bit).
- **`relative(look, want)`**: the nearest of the eight to the wanted way; a tie (exactly half way) goes toward forward, so the sprint can run.
- **`hold(threat, want)`**: the body goes exactly along `want` (the look is the way turned a whole number of 45s, so a walk never drifts off its line). The threat within 90 of the way: the look the way itself, or 45 off it toward the threat (F, F+L or F+R, the sprint asked, the threat at most 45 off the look, inside a 16:9 screen's half width at the default field of view). Past 90 (a retreat, a dodge back toward it): the look the turned way nearest the threat (L, R, B+L, B+R or B), no sprint (vanilla sprints only with a forward impulse).
- **`apply` / `watching`** put the keys and the look on a move; the sprint wish is kept only with forward held. A tick with no key held keeps still with its eyes on the threat.
- **The walk** (`Walk::look_at(Some(point))`): each running tick the walk's own move (`step_facing`, unchanged) is turned by `watching` with the point's bearing; `More::held` is the hold made, for the caller's note. `None` is the walk it always was.
- **The End.** The dodge's walk and its straight press (from water, after a failed walk) hold the look on the fireball while it is seen, else the dragon (`dodge_threat`); the pace leg in a strafe on the dragon. Yaw only: the pitch is left to `end_gaze`'s enderman-safe look (eyes down unless an act asks).
- **The retreat** (`Plan::retreat_facing`, after the pace gate): a Defend retreat from a `never_fight` kind (the creeper) whose move goes on with no sprint (the gate refused it or the body cannot) backs off with its eyes on the foe, the way unchanged: straight away, the back key, no speed given up. With the sprint had it faces the way and sprints; each facing begun again after that is a flip. Not in water. "strafe: retreat backs off facing the creeper (keys B, no sprint)" each time a facing begins, with the task's ticks and flips; `Plan::facing` (`RetreatFacing`) counts them.
- **Ledger.** "strafe: fireball dodge to [12, 64, 6], look held on the fireball (keys F+L, sprint asked)" once a dodge (fireball, charge or knock); "strafe: paced in sight to …, look held on the dragon (…)" once a strafe. `DragonState::strafe_ticks` and `strafe_sprint_ticks` count the ticks moved with the look held and those with the sprint asked.

## Gotchas
- **A check that reads the yaw as the way walks blind.** With a look held the yaw is not where the body goes. `sprint::judge_fed`'s ground look-ahead, the gate's step-up test and `breath_ahead` read `moves::heading`; `breath_ahead`'s hold lets go of every move key, not just forward (`a_strafe_reads_the_ground_along_its_way_not_its_look`).
- **`shield::controls` clears only forward.** Harmless while only End moves hold a look (its threats are the Nether's); a walk with a look near a blaze would keep its side key.

## Limits
- A dragon knock or charge dodge keyed B, L or R walks (no sprint without forward). A dodge that gives up the look to face its way and sprint was tried (wall L5, 3f750c24) and reverted: over 8 paired lanes an arm in one End world it showed no benefit, and dragon blows within 40 ticks of such a dodge were 44 against main's 25 (docs/problems/strafe.md, L5).
- From the crystals frontier, knock and charge deaths with the look held were 3 of 16 against 6 of 22 on 9e1cfa0 (issue 70's third done condition), lower but within noise; most dragon blows still fall at the perch walks and the takeoff, not in a dodge (docs/problems/strafe.md, "Bar 3 judged").
- Only a `never_fight` retreat with no sprint faces its foe; other retreats and a fight's back-off do not hold a look.
- A fight does not circle its target yet.

## See also
- [[walk-and-watchdog]] - the walk the look rides on.
- [[sprint]] - the pace gate.
- [[physics]] - the input vector, the 0.98, the diagonal and the sprint rule.
