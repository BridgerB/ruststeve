Adds a route switch in data (`config/route.toml`, `[switch] lean`, read at compile time like climb.toml's) and a lean gate: with `lean = true` the gear gate (`plan::geared`, `Stage::Gear`) is an iron pickaxe held and the planner uses a new `gear-lean` row (8 raw iron, 6 coal) instead of the armour and sword row (22 iron). **Lean is the default** (`lean = true`, Bridger Dec 11, on both pairs below); the current route is the switch's other value (`lean = false`). The planner writes a ledger note "lean route: gear-lean row" once when the lean row is first chosen.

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

Lean gets 2.5x the bots into the Nether, but the Nether step is still where they are lost: 98 of 112 lean bots hold the kit and 88 end short of the Nether (50 at the cap in stairs, 22 dead, 16 no-progress). Deaths before the Nether rose by 4 and two lean bots died after entering, so the "no more deaths" half of the bar is not shown by one pair (small counts). Not run: a second pair, a lean arm with armour made when iron is in hand. Both pairs together decided it (below).

Second pair (the other 8 seeds: near-village, near-portal, near-wreck, mountain-portal, wreck-treasure, beached-wreck, shore-wreck, near-ruin; same two commits): current = run 48752272112, lean = run 48752283833 (lane 2 near-wreck failed on one bot's "writer thread stopped" infra error; its data still published, 112 bots counted).

| bots of 112 | current | lean |
|---|---|---|
| gear | 79 | 98 |
| ready | 11 | 96 |
| nether | 6 | 14 |
| fortress | 2 | 4 |
| deaths before the Nether | 26 | 30 |
| deaths after the Nether | 0 | 5 |

Both pairs (224 bots each): nether 10 -> 24, fortress 3 -> 5, deaths before the Nether 50 -> 58, deaths after 0 -> 7. Lean puts about 2.4x the bots in the Nether in both pairs; the deaths after are 7 of the 24 who got there (none of the 10 current ones died after), so the bar "without more deaths after it" is not met as worded, and the larger Nether arrivals are the exposed ones.

Lean + armour arm (armour made once 26 iron ingots are held; pair-1 seeds, run 48763726275 on f3c38c9): gear 90, ready 87, nether 8, fortress 1 of 112 (pair-1 lean: nether 10, fortress 1; current: 4, 1). The armour path fired in 2 bots only (iron_chestplate made at ticks 58000 and 62700; 8 "gear" tasks after the pickaxe): bots rarely hold 26 ingots, so the arm is the lean route in practice, and it shows no gain from armour.

Turning main green (head 1245949f, CI 48962071269 green; main was red from the first lean-default merge at e8ea059f, which merged while its CI was still running). This head adds, on top of the lean default: the route test's assert as a const block (clippy) and two related links on the route-switch note (brain-check); three tests whose worlds held the armour gear and no iron pickaxe now hold the lean gear (`plan::bow_kit` the clean flow test, `plan::night` kit world, `world::stages` ready test, which now expects the iron kit stage); repro-case's judge fix `issue-case-window` 1dc1545c (a plan that met its aim has passed), which turns `342-stairs-underground` green; and `cases/342-stairs-lane7` marked "fails" with its reason (regressed on main between 4f3b89be and 040c643e, fx-ready owns the fix). `cases/188-table-dig` stays "fails". Checked before the full CI: every plan test with no fail-fast (probe 48952099415, 104 of 104 binaries) and the world and xtask tests (probe 48958266461, 14 of 14). Unverified: nothing was raced for these test and case changes; they change no bot behaviour.
