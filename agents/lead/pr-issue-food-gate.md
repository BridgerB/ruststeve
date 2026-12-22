# feat(plan): the portal gate, food before the Nether (off by default)

Branch `issue-food-gate`, head 4e10ad25, into `main`. DRAFT: not opened; the pair below does not meet the bar (rods), so this is for the director to decide.

## What changed

- `crates/plan/src/portal_gate.rs` and `config/portal_gate.toml`: a gate before the descent as a table of rows read in order (`food` read, `armour` in the table and not read), each with a want, a clock and a switch; `portal_gate::step` is pure (`Make`, `Over`, `Off`).
- Behind `config/route.toml` `portal_gate` (false): the stocking aims at the food row's want (32 cooked pieces) from the first log on, the hunt's radius is the row's `reach` (96, a bound), and in the cast-first branch the food row runs before "cast first: no second stocking": a walk toward a seen cover or a look for animals by day, a cook of the raw meat held, one night waited with the clock stopped, no walk at or under `danger_health`, a cook past the clock for `cook_ticks`, and a done cook goes on to the next raw meat.
- Both arms note each food animal seen beyond the hunt's radius once ("food animal seen, not hunted").
- `docs/problems/portal-gate.md`; brain `food-and-hunting`.

## Evidence

CI: ci.yml run 50925705404 green on 4e10ad25.

The pair (stone_pickaxe snapshots of race-50796535952 lanes 3, 4, 5; 4 lone bots an arm a world; `until=rods_7`, cap 140000). ON is `issue-food-gate-on` 96d05b4e (the gate as of da1b8119 with the switch on), OFF is `issue-food-gate` da1b8119. The three commits after da1b8119 (cook past the clock, no walk out hurt, the cook chain) are NOT in the pair.

| world | arm | run | Nether | food on entry | fortress | spawner | rods_7 |
|---|---|---|---|---|---|---|---|
| lane 3 | ON | 50904511014 | 2/4 | 32, 33 | 2 | 0 | 0 |
| lane 3 | OFF | 50915732089 | 2/4 | 3, 2 | 2 | 1 | 0 |
| lane 4 | ON | 50908278621 | 1/4 | 33 | 1 | 1 | 0 |
| lane 4 | OFF | 50917180059 | 1/4 | 20 | 1 | 1 | 0 |
| lane 5 | ON | 50910130417 | 1/4 | 32 | 0 | 0 | 0 |
| lane 5 | OFF | 50921073434 | 4/4 | 11, 18, 10, 11 | 2 | 0 | 0 |
| all | ON | | 4/12 | 32 to 33 | 3 | 1 | 0 |
| all | OFF | | 7/12 | 2 to 20 | 5 | 2 | 0 |

- The food measure is met: the row was begun by 7 bots and met by 7 (3,560 to 11,905 ticks); every ON entrant held 32 or 33 pieces. No bot of 24 was without a food animal in sight.
- The bar is not met: rods 0 in both arms.
- The ON arm reached the Nether less (4/12 against 7/12), all of the gap in the lane 5 world (1/4 against 4/4).
- The ON bots that did not enter (8): mob deaths under ground 3, stops on the portal leg after the row 4 (a table across water; the cap in the cast with no lava bucket; a witch while out for water; a walk back to its own lit portal failed `NoProgress` 12 times), one stall a hunt led into. OFF (5): water 2, falls on boxed stairs 2, the cap in the iron search 1. 278 of the ON arm's 279 hunts began on the surface between surface tasks; 13 cut stairs, 1 a smelt.

## Unverified

- The three commits after da1b8119 in a race: their notes ("cooks past the clock", the hurt ending, the cook chain's "cook on the way") are not yet counted (run 50928099230 on 521f763c is running).
- No planner-level test of the gate's branch in `clean_flow`; the pure step and the rules are unit-tested.
- Whether the lane 5 gap is the gate's time above ground or chance at 4 bots an arm.
