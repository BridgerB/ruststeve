# fix(plan): no table or spare pickaxe remade on cast first's descent

Part of #167 (lean-gate.md wall 5).

## What changed
- `Plan::table_remake_refused`: on cast first's descent (race aim, `readied`, cast first on the lean route), when the needs planner's next step is a new crafting table, none is held and one placed stands within `TABLE_AT_HAND`, that table is dug and carried (or walked back to when beyond a dig's reach) instead. Note "remake refused: crafting table, one at hand". It also covers the lit portal's nether-kit row.
- `DESCENT_SPARES` (1): on the descent the spare-pickaxe row begins only when no stone pickaxe with spare uses is held, and stops at the first one made; the nether-kit row makes its four at the lit portal. Note "remake refused: stone pickaxe, one with spare uses held".
- Tests: crates/plan/tests/remake.rs (4). Docs: docs/problems/lean-gate.md walls 4 (dropped, kept as written) and 5; brain route-switch.md.

## Evidence (one AFTER arm on the iron_kit snapshot of race 48720736143 lane 0, typecraft, exact, 8x1, cap 72,000, revive off)
| arm | ref | Nether | median | tables crafted on the descent | "tool reserve: climb out for wood" | logs at the lit portal | climbs after a lit portal |
|---|---|---|---|---|---|---|---|
| before | ac4a18e9 (main's plan code unchanged to b363550c), race 49118135773 | 2 of 8 | 45,380 | 10 | 5 of 8 | 0, 1, 1 | 1 |
| after | 8d0e927a, race 49146005840 | 7 of 8 | 44,360 | 2 | 0 of 8 | 1, 2, 0, 1, 2, 2, 2 | 0 |

Firings: the stone-pickaxe refusal in 8 of 8 bots, the table refusal in 2. CI: 49157266215 green on 35c6b6d8 (lint, tests, cases, worlds, walk).

## Not verified / caveats
- One arm of 8 on one world; the BEFORE is reused (the plan crate and config/route.toml did not change between its base and this branch's).
- More stone pickaxes are crafted on the way down (32 against 24), one at a time; the wood they cost no longer sends any bot back up.
- The one bot that did not enter (l02) lit its portal and then looped pressing stone into furnaces at a table (the press loop): not this change. Deaths after entry (wither skeleton, blaze, lava x2) are fx-nether's / fx-combat's walls.
