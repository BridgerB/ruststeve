Part of #167 (entering the Nether on the lean route). On the lean route the gear gate was "an iron pickaxe is held now". The iron pickaxe is the bot's digging tool, so it wears out (250 uses) long before the cast; the gate then reads false, the planner goes back to the `gear-lean` row and searches for iron to make another, and `kit_made` reads false so the cast flow never runs.

Where it was measured: the two lean scoreboard races 48720736143 and 48752283833 (224 bots from spawn, cap 72,000). 194 bots made the kit, 24 entered the Nether. 162 of the 194 held no iron pickaxe again before the Nether; "want IronPickaxe 1 for goal gear-lean" was noted 487 times after the kit; 2,739,780 of the 7,874,860 bot-ticks between the kit and the Nether (34.8%) were spent with no iron pickaxe, 1,001,700 of them in iron searches and smelting. The whole table of where the ticks between the kit and the cast go is in docs/problems/lean-gate.md.

What changed: `world::stage::gear_passed` — the gate is passed when the gear is held, or, on the lean route, once `Stage::Gear` was reached (`World::stage_reached`, which a snapshot keeps). `plan::geared` and `Stage::Ready` read it. The planner notes "lean route: gate kept, the iron pickaxe gone" once, when it first chooses a row with the gate passed and no iron pickaxe held. Tests: crates/plan/tests/lean_gate.rs (the gate, the kit, the row choice with and without the gate passed). Brain note route-switch.md updated.

Evidence, one paired race on the same snapshot (the lean `iron_kit` snapshot of race 48720736143 lane 0, typecraft; 8 lanes x 1 bot, cap 36,000; a stage snapshot, not exact):

| | before: main 2d920ebd, race 48957340439 | after: 69ab6edb, race 48964631212 |
|---|---|---|
| iron pickaxe gone before the end | 7 of 8 | 7 of 8 |
| "want IronPickaxe 1 for goal gear-lean" after the kit | 14 notes in 7 bots | 0 |
| "lean route: gate kept, the iron pickaxe gone" | not on main | 6 bots |
| ticks in iron search, smelt and gear-lean tasks | 33,740 | 22,500 |
| share of ticks in iron searches after the kit | 12.5% | 8.4% |
| water bucket, bucket and flint and steel all held | 7 of 8 | 6 of 8 |
| readied (second stocking ended) | 7 of 8 | 4 of 8 |
| a cast task begun | 0 of 8 | 0 of 8 |
| Nether | 0 of 8 | 0 of 8 |
| endings | 6 cap, 2 deaths | 6 cap, 2 deaths |

The fix does what it is for: no bot goes back to the iron row and the iron-search ticks fall by a third. It does not by itself put a bot in the Nether inside 36,000 ticks from this snapshot: 0 of 8 in both arms, no cast task in either. Fewer bots are readied in the after arm (4 against 7). Two after-arm deaths came early (4,340 and 9,080, before the kit was whole; the before arm's were at 6,060 and 24,660), and two after-arm bots completed the kit late for reasons upstream of the gate: lane 5 scooped its water only at 11,320, before its iron pickaxe broke (17,660); lane 3's gate was kept at 5,280, then its stone pickaxe broke at 9,720 with no wood and it looked for a log until about 18,660 (the tool and wood reserve, not this change). With one bot a lane on a stage snapshot that is within the spread, but it is not shown that the fix speeds the stocking.

The arms differ by more than the fix: the after arm ran the branch before main was merged in (base e01fdeed), the before arm ran main 2d920ebd, 13 merges later (fx-late #373, weak-pick #350, table-floor #393, the sim and case merges). The lean route's code is the same in both.

Cases: with the gate kept, cases/188-table-dig stops again (its bot holds the old route's armour and no iron pickaxe; on the lean route without this fix it was sent to mine iron and so "passed"). Main already has it as "fails"; CI 48946076614 on this branch's first head showed the four cases shards green with that status.

CI: run 48993889890, green on the head cb2ff7af (main df562a5c merged in; request 470). The lean_gate tests ran there for the first time.

Not verified: Nether arrivals. The remaining time between the kit and the cast is the second stocking (the night wait, 47 of 194 bots), the descent (its restarts), and the tool and wood reserve; those are the next PRs.
