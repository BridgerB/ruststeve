refactor: delete the always-a-task ladder

Part of #535

## What changed

The always-a-task ladder is gone: `crates/plan/src/always.rs` (the rules, the rungs, their unit tests), `config/always.toml`, the gate's call in the planner's tick and the rung counts on `Plan`. Nothing else called into the module.

The night dig's `dig_with_tools` switch in `config/food.toml` (built in the same item) stays, off as before; its comment now says why.

## Why

The director's entry of Dec 22 5:35 PM. From spawn on six worlds, 84 bots an arm, until the Nether, cap 100,000: the ladder on (issue-always-on, run 51187324489) put 28 in the Nether with 59 holding the kit; main (b2b0f1eb, run 51187710987) 39 with 70. It loses at every stage from the stone pickaxe on. Flat or worse code does not stay.

## Evidence

- Full CI on the head 753c05ba: run 51214316159, success.
- Probe 51211271838 on the same head (workspace clippy, the plan tests, brain-check): success.

## Not verified

- No race on this branch: the ladder was off in main (`config/always.toml` shipped off), so the deletion changes no behaviour main had.
