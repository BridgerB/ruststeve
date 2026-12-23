refactor: delete the cast's dry-wall switch

Part of #535

## What changed

The cast's dry-wall switch is gone: `Cast::wet_wall` and the dig it made before a cell's lava pour, `build::water_wall` and `build::takes_water`, `[survival] cast_dry_wall` in `config/goals.toml` with its fields in `make.rs`, and `crates/plan/tests/dry_wall.rs`. Nothing else called them.

## Why

The director's entry of Dec 22 7:35 PM. From spawn on six worlds, 84 bots an arm, until the Nether, cap 100,000: the switch on (issue-dry-wall-on, run 51209537722) put 33 in the Nether, main (b2b0f1eb, run 51187710987) 39, with 67 kit holders in both. Flat or worse code does not stay.

## Evidence

- Probe 51230313507 on the head 521da1b6 (workspace clippy, the plan tests, brain-check): success.
- Full CI on the same head: run 51236974925, success. (Run 51234425116 before it failed in one job, cases (1), where the sccache action's install timed out before any build; nothing was changed between the two.)

## Not verified

- No race on this branch: the switch was off in main, so the deletion changes no behaviour main had.
