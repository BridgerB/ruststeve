# fix(plan): no wood climb on cast first's descent while a cast is held

Part of #167 (lean-gate.md wall 6).

## What changed
- `Plan::cast_descent` (reserve.rs): the race aim, `readied` with cast first on the lean route, the overworld, no portal lit.
- `climb_reserve`: on the descent the climb for wood is not begun while the pickaxes' uses held are `[tool_reserve] cast_digs` (131, a cast's digs) or more. The rule it relaxes budgeted a climb back to y 64 (390 uses at y -54) that a cast-first bot never makes. Note "cast first: no climb out for wood". Under a cast's uses the climb stands.
- `hunt_wood`: on the descent under rock, no walk or stairs back up to wood. Note "cast first: no wood trip from below".
- Tests: crates/plan/tests/descent_reserve.rs (5). Case: cases/167-descent-climb (rs-l00-b02 of race 49131515250, cut at 53,800; status passes on both, the fix read from the ledger). Docs: lean-gate.md wall 6; brain tools-and-held-slot.md.

## Evidence
- Why (director's sprint 49131515250): of 11 kit holders that ended in "stairs up toward the log", the cast-first ones at depth began it from the climb reserve with 149 to 383 uses held (table in lean-gate.md wall 6).
- Case 167-descent-climb (probe 49140923681): main's plan turns back for wood at 60,052 and lights no portal; this branch holds the climb 21 times, tunnels on, finds lava at 71,810 and lights its portal at 74,680.
- One AFTER arm, iron_kit snapshot of race 48720736143 lane 0, typecraft, exact, 8x1, cap 72,000, revive off:

| arm | ref | Nether | median | reserve climbs before a lit portal (bots) | portals lit |
|---|---|---|---|---|---|
| before | ac4a18e9, race 49118135773 | 2 of 8 | 45,380 | 5 | 3 |
| after | 0231abe5 (main b363550c + this), race 49154108809 | 5 of 8 | 49,720 | 1 | 7 |

Firings: "no wood trip from below" in 6 of 7 cast-first bots, "no climb out for wood" in 2. CI: 49162611140 green on 6d84d2c1 (lint, tests, cases incl. 167-descent-climb, worlds, walk).

## Not verified / caveats
- One arm of 8 on one world; the BEFORE is reused (plan code unchanged from its base to b363550c). The arm ran without wall 5 (#473), which is now in main; the branch head holds both.
- The median is later because three more bots enter, two of them late.
- Two lit portals were not entered: one turned to the nether kit's wood after lighting (the descent rule ends at a lit portal; fx-gear's castwood item), one was at the cap stashing before the Nether.
- Not touched: cast first's own "logs before the descent" from under ground (the next wall: every pre-lit log stairs in the arm).
