Adds a route switch in data (`config/route.toml`, `[switch] lean`, read at compile time like climb.toml's) and a lean gate: with `lean = true` the gear gate (`plan::geared`, `Stage::Gear`) is an iron pickaxe held and the planner uses a new `gear-lean` row (8 raw iron, 6 coal) instead of the armour and sword row (22 iron). The default stays `lean = false`, so this PR changes no behaviour. The planner writes a ledger note "lean route: gear-lean row" once when the lean row is first chosen.

Evidence, one paired scoreboard-seed race per arm on the same commit apart from the switch (8 seeds x 14 bots, spawn, cap 72000): current = run 48720489137 (14faf32c), lean = run 48720736143 (e3b6400b; only its insight job was cancelled, every lane and publish succeeded).

| bots of 112 | current | lean |
|---|---|---|
| gear (current: armour+sword; lean: iron pickaxe) | 81 | 99 |
| ready | 13 | 98 |
| iron_kit | 8 | 98 |
| nether | 4 | 10 |
| fortress | 1 | 1 |
| deaths before the Nether | 24 | 28 |
| deaths after the Nether (ending toward fortress) | 0 | 2 |

Lean gets 2.5x the bots into the Nether, but the Nether step is still where they are lost: 98 of 112 lean bots hold the kit and 88 end short of the Nether (50 at the cap in stairs, 22 dead, 16 no-progress). Deaths before the Nether rose by 4 and two lean bots died after entering, so the "no more deaths" half of the bar is not shown by one pair (small counts). Not run: a second pair, a lean arm with armour made when iron is in hand. Default is left to the director.
