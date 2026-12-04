---
title: Escapes
description: How the bot gets out of water, lava and fire (plan::escape, issue 12b, a port of the core of clojurecraft's trap.clj and swim.clj) - always-rows checked every tick ahead of every goal, the trap re-derived with hysteresis, one bank chosen and held, digging a lid or a wall when stuck, a notch when there is no bank, fleeing lava at once, and the parity rows that run the planner.
type: reference
tags: [plan, escape, survival, water, lava, fire, always-rows]
aliases: [always-rows, escape-water, escape-lava, escape-fire, Escape, Traps, TrapKind, swim-out, flee, bank, notch, lid, Aim::Hold, plan:hold, dry land]
status: verified
lastUpdated: 2026-12-03
verifiedAgainst: ruststeve@12a6098c clojurecraft@be85a92
sourceRefs:
  - "ruststeve:crates/plan/src/escape.rs#pub fn tick(&mut self, w: &World, body: &physics::Body, door: bool) -> Option<TrapKind> {"
  - "ruststeve:crates/plan/src/escape.rs#pub fn step(&mut self, w: &World, tick: u64) -> (Controls, Option<Act>) {"
  - "ruststeve:crates/plan/src/lib.rs#fn always(&mut self, w: &World, body: &physics::Body, tick: u64) -> Option<Controls> {"
  - "ruststeve:config/goals.toml#id = \"escape-water\""
  - "ruststeve:crates/bot/tests/escape.rs#fn a_pit_with_no_bank_is_notched() {"
  - "clojurecraft:src/clojurecraft/trap.clj#(defn trapped-tick"
  - "clojurecraft:src/clojurecraft/swim.clj#(def bank-radius 16)"
related:
  - "[[ruststeve/design/_moc|Design]]"
  - "[[planner]]"
  - "[[goal-table-and-needs]]"
  - "[[mc-water]]"
  - "[[digging]]"
  - "[[parity-table]]"
---

# Escapes

Issue 12b. clojurecraft's first three always-rows, as data and a small state machine: nothing is stored about the task they cut, since the needs planner re-derives it from what is held once the trap clears.

## Key files
- `config/goals.toml`: the `[[always]]` rows (`escape-water`, `escape-lava`, `escape-wall`, `escape-fire`, priority 0), read into `plan::make::Table::always`.
- **Lava at the door** (blaze wall 22): `Traps::tick(w, body, door)` also answers lava over the head or beside the head or feet (`escape::lava_door`) as the lava trap, unless the task is a cast or a scoop, or the body is over the lit end portal (`end_portal::over_portal`, issue 20d wall 11: the room's lava under the portal's cells). The escape seals that cell with a held block (`MAX_LAVA_SEALS` 16, clicked on a full block beside or under it) before it flees. Nether lava ran down three bots' own stairs and killed each in 80 ticks.
- `crates/plan/src/escape.rs`: `Traps`, `Escape`.
- `crates/plan/src/lib.rs`: `Plan::always`, called every tick before the task and before the "finished" check, so it runs after the aim is met too.
- `crates/bot/tests/escape.rs`: a pond, a shaft under a dirt lid, a pit with no bank (with a wooden pickaxe and by hand), lava and fire, each closed-loop against the model.

## How it works
- **The trap** (`Traps::tick`, `trapped-tick`): lava on any contact; water once the eyes have been under for 20 ticks or the body afloat for 60 (since issue 71 the count holds, never clearing, while it swims on with the eyes out at `SWIM_PACE`, 0.05 a tick or more on the plane: a route may swim; noted "escape: afloat but swimming on, no trap" as each such swim starts; and 600 ticks in water without dry land, `SOAK_AFTER_TICKS`, is a trap however it swims, noted "escape: soaked, in water too long"); a fire block the body's box touches. Water and lava hold until dry land (on the ground, no water in the box or at the eyes, a full block under the feet) has been held 6 ticks. Only the kinds the table's always-rows name are answered.
- **Preemption**: a trap of a kind not already escaping cuts the task in hand (a plan event `escape-<kind>` with what was cut), starts an `Escape`; the trap clearing ends it (`out of the <kind>`) and the planner chooses again at once.
- **Water**: one bank, chosen once and held: the nearest standable cell (a full floor, two clear cells, no lava beside) within 16 on the plane, from 3 below the water's surface cell to 1 above. Forward and jump into it; the physics' out-of-liquid impulse is the only lift. No progress (0.05 blocks) for 40 ticks → dig what is in the way (a lid over the head with the eyes under, then the wall at head height toward the bank, never the bank's floor), else refuse the bank and choose again. No bank → a notch: a cell at the surface beside the water with a full floor and something to dig in it and over it; since issue 71, pressing into it with the eyes out, jump is let go (the bank's lift, the only one under the jar's rules, asks the box free 0.6 up, which under a notch two high holds only once the feet sink 0.4 under its floor), the quickest to break with what is held (dirt before stone by hand), then the nearest; its cells are dug only with the eyes out of the water (under it the break time is five times longer). **The water it came for** (blaze wall 10): afloat with an empty bucket and no water bucket, the escape first fills the bucket from the nearest remembered source the eye has a clear use on (`Scoop::from_here`), once, then swims out. **A pour from above** (blaze wall 11): with the eyes under and water in the cell over the head, a held block (cobblestone first) is put into that cell, clicking the stone round it (`escape::against`), up to 6 tries; a lid or wall with water over or behind it is never dug (`holds_back_water`). A diagonal bank is steered at through the open cardinal cell first (`escape::waypoint`, blaze wall 14: straight at it a stone corner held a bot 25,000 ticks); the escape keeps a trail of its last 12 choices, printed when it stalls. **A bank refused** (no nearer, nothing on the way it may dig) is past a swim's reach: the next search takes a notch beside the body before another bank, and a notch is never cut in a cell with water over it or beside it on the level (race 45343519424 lane 2: nine banks behind stone holding an aquifer back, refused in turn for 21,000 ticks; `water_far_from_any_bank_is_notched_beside_the_body`).
- **Lava**: the nearest standable cell within 6 (dy −1 to +2), at once; jump is held in lava.
- **Fire**: the nearest standable cell within 2 (a fire cell is never standable).
- An escape dig collects nothing, and a block water flows into counts as gone ([[digging]]).
- **`Aim::Hold`** (`--goal hold`, `plan:hold` in a moment): no goal, only the always-rows.

## Evidence
- Model tests: all six pass; the lidded shaft takes 619 ticks and costs 8 health; the pit by hand fits in 4000 ticks.
- **Parity** (issue 12b rows, the planner run by `plan:hold`): a stone-walled pond, a lava cup and a fire block on landings 0, 1 and 2: **9 of 9** real against the model locally, down to the final cell.
- The lava rows carry fire resistance: in real the lava is laid under a bot already standing there, which sits in it through the start and the settle before the planner runs and dies in about 80 ticks; the rows check the flee, and 12a's lava rows the damage.

## Limits
- On fire with water near, the bot does not yet walk into it: burning runs out (8 s from a fire block, 15 s from lava).
- An escaped trap leaves no fact for later routes; walks and stairs already refuse water and lava.
- An escape has no timeout; its progress invariant changes the bank or digs, it never gives up while trapped.

## Issue 13b
- **A wall** (`TrapKind::Wall`): the eyes in a full block (gravel fallen into a tunnel, `in_wall` damage): the eye and feet cells are dug with the best tool held.
- **A swim off an island** (`Escape::swim`, `Task::Swim`): the water escape's machinery with its bank preset to dry footing 10 to 32 blocks away, started by the planner when it gives up beside water ([[planner]]); the water row does not cut it (it is in water on purpose), lava, fire and a wall do. Model test: an island 3 wide in a lake 41 wide.

## Issue 16: what an escape says (docs/problems/nether-walk.md)
- An escape's end is written with what it did (`Escape::report`: seals, digs, refusals, the trail): on "out of the lava" and when the run ends with the escape running ("escape-lava ended with the run"). Its start says whether the lava was at the door, and where.
- `lava_door` also sees lava one cell over the head's height beside its column (the ring at y + 2), last in its order.
- Soul sand is dry land for a trap to clear on.
- **No X-ray at the door** (`lava_door_at`): only lava with an open face counts (`escape::exposed`); lava shut in round a one-wide tunnel is never seen (test `lava_shut_in_over_a_tunnel_is_not_at_the_door`).
- **A notch before another bank**: once a bank is refused, a notch beside the body is tried before the next bank ("notch before another bank at …"), and a notch never opens a cell with water over or beside it (race 45343519424 lane 2 floated 21,000 ticks in an aquifer; test `water_far_from_any_bank_is_notched_beside_the_body`).


## Issue 56: the escape's pace
- The escape's move asks to sprint; the pace gate ([[sprint]]) refuses it in water and lava and toward either, so a swim or a lava escape walks and a fire escape on land runs.

## G3: lakes, streams and far banks
- **No seal under a source.** The seal over the head is laid only when that water pours (flowing or falling, `level != 0`). A source over the head is a lake or a pool the bot is under; main 47090131067 jungle rs-l00-b00 sealed (27, 50, -48) under a lake, the only way east a dig into the lake, and stayed 21,600 ticks. Counted as "ticks under a source unsealed" in `Escape::report`.
- **The stream's feeder.** Once a bank has been refused and the next gets no nearer for `STUCK_TICKS` / 2, a flowing water cell through the head (`stream_feed`: over the head, then beside it, a flowing or falling cell holding at least as much, never a source) is sealed. main 47081707809 rs-l00-b12 sat 23,500 ticks in the stream down its own stairs cut into a pond's bank, the cell over the head dry (why probe 47140401104). Counted as "stream seals".
- **Far banks.** No bank within `BANK_RADIUS` and no wall to notch: a bank within `FAR_BANK_RADIUS` (32). 61c9ec8a pale-garden rs-l01-b13 held still with "no bank or notch" until no-progress. Counted as "far banks".
- **Partial shapes in the way.** `in_the_way` digs any block the body bumps (`bumps`: a full cube or a partial shape such as bamboo or a fence), not only full cubes. 96390967 jungle rs-l01-b01 refused every bank for 3,000 ticks behind bamboo at (34, 60, -50) (why probe 47153644655). Counted as "partial digs".
- Unit tests: `escape::fill_tests::a_stream_through_the_head_is_fed_from_upstream`, `tests/escape_far.rs`. Judged in the G3 judge (749d63ec, 140 bots): stream seals fired in 15 bots, far banks 1, no seal under a source 2, partial digs 2.
- **Open: the one-block step out of a pool.** On the final head two bots held one feet cell for 23,880 and 24,000 ticks, banks one block up and over refused "no nearer in 40" in turn and chosen again, nothing in the way to dig and no notch: typecraft 47218397312 rs-l00-b11 at (-65, 41, 62) on gravel in one deep water (why probe 47226483697), cold 47214300618 rs-l00-b04 at (-67, 60, -82). Whether the body gets the out-of-water lift at that wall is not read yet.

## Issue 84: work in water on purpose
A sunk wreck's deck dig, and the fetch from the chest under it, stand in water on purpose: while `StructuresState::in_deck_work` holds, a water trap waits for them (other traps do not), noted once a deck "structure chest: ... stays in the water". Smoke 47151088280: escape-water cut every deck dig within 40 ticks and the hole never opened. Swims and boats were already exempt the same way.

## See also
- [[mc-water]] - the water physics the escape relies on.
- [[server-model]] - the damage the trap costs.
- [[food-and-hunting]] - the eat and hunt rows after these.
