The "a task is always chosen" ladder (#490) on by default, in the overworld only.

What changed:
- `config/always.toml`: a `dimensions` row (`["minecraft:overworld"]`; empty is everywhere) and `enabled = true`.
- `config/food.toml [night] dig_with_tools = true` (the night's dig-in counts held pickaxes and shovels; judged by the same races).
- `plan::always::in_dimension`, a pure check with a unit test; `Plan::always_gate` asks it before the ladder is due.

Why the overworld only: with the ladder on everywhere (race 50356737363, 84 bots, against sprint 50340631747 on the same 6 worlds) the run to the Nether got better (iron kits 68 against 61, Nether 44 against 40) and the Nether itself worse (fortress 15 against 20, spawner 5 against 9, deaths 57 against 47; seven Nether bots forgot their planner 18 to 50 times each). All 12 stuck cases the ladder was built on are overworld cases.

Evidence:
- Stuck cases (exact replays of sprint 50241337631's stuck snapshots, switch on): 9 of 11 past their wall (requests 1073, 1074, 1076, 1077, 1082, 1084, 1099, 1101, 1109; agents/lead/JOURNAL.md on the fleet branch).
- Paired practice races, the ladder on in the overworld only, from race 50310904416's `iron_kit` snapshots on two fresh worlds, 8 bots a lane, cap 72,000: ON runs 50400253438 + 50400265327, OFF runs 50385057963 + 50385070821. Nether 11/16 against 7/16, fortress 1 against 1, spawner 1 against 1, deaths before the Nether 3 against 4. The ladder fired 0 times after a bot entered the Nether.
- CI: run-request 1161 on this head.

Unverified: a from-spawn race with the overworld-only row (the next sprint is that check; the revert is `enabled = false`). 16 bots an arm is a small pair. Deaths inside the Nether were 7 against 1 in the pair, with the ladder off there: more bots arrived, earlier, and none armoured.
