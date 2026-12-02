---
title: Moving while looking elsewhere
description: The planner's side of strafe (issue 70) - plan::moves turns a wanted way and a threat's bearing into a look and the four move keys, the walk's held look, the End's dodges and pace that keep their eyes on the dragon or its fireball, and the checks that read the way of travel, not the look.
type: reference
tags: [plan, walk, strafe, dodge, dragon, sprint, movement]
aliases: [strafe, moves, plan::moves, relative, hold, watching, heading, Walk look, look held, back key, left key, right key, Pace::Dodge, dodge_hold, dodge_watching, look_at_sprinting, faced, sprinting dodge]
status: verified
lastUpdated: 2026-12-02
verifiedAgainst: ruststeve@3f750c24
sourceRefs:
  - "ruststeve:crates/plan/src/moves.rs#pub fn relative(look_yaw: f64, want_yaw: f64) -> Keys {"
  - "ruststeve:crates/plan/src/moves.rs#pub fn hold(threat_yaw: f64, want_yaw: f64) -> Hold {"
  - "ruststeve:crates/plan/src/moves.rs#pub fn heading(c: &Controls) -> Option<f64> {"
  - "ruststeve:crates/plan/src/moves.rs#pub fn dodge_hold(threat_yaw: f64, want_yaw: f64) -> Hold {"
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
- `crates/plan/tests/dodge_sprint.rs` - wall L5: a charge dodge square to the dragon watched and sprinting, a takeoff knock dodge away from it faced and sprinting, a walk whose look yields.

## How it works
- **Eight ways.** The keys make vanilla's input vector (strafe = left - right, forward = forward - back), turned by the yaw: left goes toward yaw - 90 (facing south, +z, left is east, +x), right toward yaw + 90, a diagonal exactly 45 between. `Keys::offset` is the way's angle off the look; `heading(c)` the yaw the body goes along (a forward-only move's heading is its yaw, bit for bit).
- **`relative(look, want)`**: the nearest of the eight to the wanted way; a tie (exactly half way) goes toward forward, so the sprint can run.
- **`hold(threat, want)`**: the body goes exactly along `want` (the look is the way turned a whole number of 45s, so a walk never drifts off its line). The threat within 90 of the way: the look the way itself, or 45 off it toward the threat (F, F+L or F+R, the sprint asked, the threat at most 45 off the look, inside a 16:9 screen's half width at the default field of view). Past 90 (a retreat, a dodge back toward it): the look the turned way nearest the threat (L, R, B+L, B+R or B), no sprint (vanilla sprints only with a forward impulse).
- **`dodge_hold(threat, want)`** (wall L5, a dragon knock or charge dodge): the sprint first. The threat within 90 of the way: `hold`, watched and sprinting. Past 90 the look is given up for the way: forward alone, the sprint asked, `Hold::faced` set. A back or side key cannot sprint and vanilla's back and strafe speed is the walk's (parity p03), so a watched dodge from a dragon behind it walked: races 46871105397 and 46878662213 (be5e691, 16 bots) had 87 of 125 dragon blows within 40 ticks of a knock or charge dodge, the sprint on at 6 of them. `dodge_watching` asks the sprint whatever the move wished (a straight dodge's `toward` wished none).
- **`apply` / `watching`** put the keys and the look on a move; the sprint wish is kept only with forward held. A tick with no key held keeps still with its eyes on the threat.
- **The walk** (`Walk::look_at(Some(point))`): each running tick the walk's own move (`step_facing`, unchanged) is turned by `watching` with the point's bearing; `More::held` is the hold made, for the caller's note. `None` is the walk it always was.
- **The End.** The dodge's walk and its straight press (from water, after a failed walk) hold the look on the fireball while it is seen, else the dragon (`dodge_threat`); the pace leg in a strafe on the dragon. A knock or charge dodge holds it by `dodge_hold` (`Walk::look_at_sprinting`, `More::sprint_first`; `dodge_toward` for the straight press); a fireball dodge keeps `hold`. The pace gate lets a knock or charge dodge's sprint past a hold an earlier stop left (`DragonState::sprint_first_tick`; [[sprint]]). Yaw only: the pitch is left to `end_gaze`'s enderman-safe look (eyes down unless an act asks).
- **The retreat** (`Plan::retreat_facing`, after the pace gate): a Defend retreat from a `never_fight` kind (the creeper) whose move goes on with no sprint (the gate refused it or the body cannot) backs off with its eyes on the foe, the way unchanged: straight away, the back key, no speed given up. With the sprint had it faces the way and sprints; each facing begun again after that is a flip. Not in water. "strafe: retreat backs off facing the creeper (keys B, no sprint)" each time a facing begins, with the task's ticks and flips; `Plan::facing` (`RetreatFacing`) counts them.
- **Ledger.** "strafe: fireball dodge to [12, 64, 6], look held on the fireball (keys F+L, sprint asked)" once a dodge (fireball, charge or knock); "strafe: paced in sight to …, look held on the dragon (…)" once a strafe. `DragonState::strafe_ticks` and `strafe_sprint_ticks` count the ticks moved with the look held and those with the sprint asked. A faced knock or charge dodge reads "strafe: knock dodge to …, faced its way to sprint, the dragon behind (keys F, sprint asked)", and every knock or charge dodge's note ends "; knock and charge dodges: N ticks, N faced, N sprinted" (the run's `sprint_first_ticks`, `dodge_faced_ticks` and the gate's `dodge_sprinted_ticks`). "sprint hold passed, dodge" once a dodge whose sprint the gate let past a hold.

## Gotchas
- **A check that reads the yaw as the way walks blind.** With a look held the yaw is not where the body goes. `sprint::judge_fed`'s ground look-ahead, the gate's step-up test and `breath_ahead` read `moves::heading`; `breath_ahead`'s hold lets go of every move key, not just forward (`a_strafe_reads_the_ground_along_its_way_not_its_look`).
- **`shield::controls` clears only forward.** Harmless while only End moves hold a look (its threats are the Nether's); a walk with a look near a blaze would keep its side key.

## Limits
- A faced dodge does not see the dragon until it ends; the dragon task's own look comes back after it.
- Only a `never_fight` retreat with no sprint faces its foe; other retreats and a fight's back-off do not hold a look.
- A fight does not circle its target yet.

## See also
- [[walk-and-watchdog]] - the walk the look rides on.
- [[sprint]] - the pace gate.
- [[physics]] - the input vector, the 0.98, the diagonal and the sprint rule.
