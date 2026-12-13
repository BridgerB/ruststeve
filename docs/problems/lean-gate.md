# Entering the Nether on the lean route (fx-ready): where the ticks go after the kit

The wall: on the lean route (config/route.toml) the bots make the kit and do not get in. Lean races 48720736143 and 48752283833 (16 scoreboard seeds x 14 bots, spawn, cap 72,000): 194 of 224 bots reach `iron_kit` (an iron pickaxe and a bucket), at a median of tick 16,920; 24 enter the Nether, a median of 46,020 ticks after the kit.

## Needs

Once the iron pickaxe and the bucket are made, the bot wants a water bucket, a second bucket, flint and steel, any pickaxe, and lava. Nothing else is owed before the cast.

## Where the 7.87M bot-ticks between the kit and the Nether (or the run's end) go

Counted from the two runs' ledgers, every task between `stage iron_kit` and `stage nether` (or the last tick), by the task's label and reason.

By phase:

| phase | bots in it | bots that end the run in it | bot-ticks | share |
|---|---|---|---|---|
| A: kit to the cast kit whole (iron pickaxe, water bucket, bucket, flint and steel all held) | 194 | 37 | 2,779,080 | 35.3% |
| B: kit whole to readied (surface climb, second stocking) | 157 | 50 | 2,334,500 | 29.6% |
| C: readied to the first cast task (descent, lava hunt) | 107 | 68 | 2,466,300 | 31.3% |
| D: first cast task to the Nether | 39 | 15 | 294,980 | 3.7% |

By what the bot is doing (all phases):

| sink | bot-ticks | share | bots |
|---|---|---|---|
| iron searches and smelting after the kit | 1,248,340 | 15.9% | 180 |
| descent, including the lava hunt's own stairs (429,740) and its level tunnel (297,320) | 748,660 | 9.5% | 106 |
| stairs kept dry (stairs toward a target cut into water) | 571,160 | 7.3% | 96 |
| cast tasks and gravel for flint | 559,560 | 7.1% | 171 |
| explore (animals for provisions 122,520, wading, relocate) | 489,720 | 6.2% | 184 |
| wood trips (stairs up toward a log, table carried along) | 483,580 | 6.1% | 177 |
| surface climb (the kit made: up under the open sky; no surface water on record) | 403,860 | 5.1% | 158 |
| stocking: meat, cooking, the bow | 401,240 | 5.1% | 168 |
| water for the bucket (stairs up toward the bank 247,200, scoops 145,200) | 283,140 | 3.6% | 161 |
| water escapes | 289,900 | 3.7% | 167 |
| mobs and the night | 247,020 | 3.1% | 136 |

## Wall 1: the gate's iron pickaxe wears out and the bot mines iron again

`plan::geared` on the lean route was "an iron pickaxe is held now". The iron pickaxe is the bot's digging tool from the moment it is made (250 uses), so it is gone within a few thousand ticks of stairs. Then `geared` is false again, the planner's row goes back to `gear-lean`, and the bot searches for three more raw iron, smelts, and makes another, while `kit_made` reads false so the cast never begins.

- 162 of the 194 kit holders hold no iron pickaxe again before the Nether.
- "want IronPickaxe 1 for goal gear-lean" is noted 487 times after the kit, in those 162 bots.
- 2,739,780 bot-ticks (34.8% of all ticks after the kit) are spent with no iron pickaxe; 1,001,700 of them in iron searches and smelting, 250,900 on wood trips.
- One bot's ledger (48720736143 rs-l00-b02): iron pickaxe and bucket at 49,120; the iron pickaxe worn 125, 62, 25 uses left at 52,140, 53,260, 53,780; broke at 55,560; "want IronPickaxe 1 for goal gear-lean" at 55,620; iron search strips to the cap at 72,000, a stone pickaxe with 38 uses held at the end.

The cast does not need an iron pickaxe: the portal is cast by bucket and the `portal` row holds any pickaxe.

Fix: the lean gate stays passed once `Stage::Gear` was reached (`world::stage::gear_passed`: held now, or `World::stage_reached` at gear or above, which a snapshot keeps). `plan::geared` and `Stage::Ready` read it. The planner notes "lean route: gate kept, the iron pickaxe gone" once when it first chooses a row with the gate passed and no iron pickaxe held. Tests: crates/plan/tests/lean_gate.rs.

Done when: on one lean `iron_kit` snapshot, paired 8 x 1, the bots with the note do not write "want IronPickaxe 1 for goal gear-lean" again, the ticks in iron searches after the kit fall, and bots in the Nether do not fall.

## Next, by size (not started)

- The second stocking (phase B): 30 pieces of meat, logs and a bow under the open sky before the cast, 50 bots end the run in it.
- The descent (phase C): blind own stairs to y -54 and a level tunnel; the stairs do not read a cave or ravine seen on the way down.
- Stairs kept dry: 571,160 ticks in stairs that were cut into water.
- Smaller pools by bucket (cast.rs ten-source rule), ruined portals (cast.rs `ruin_choice`).

## Wall 2 tried: cast first (skip the second stocking) — DROPPED, worse

### What was tried
`config/route.toml [switch] cast_first` (branch issue-167-cast-first 4d846f44): on the lean route, once the kit was whole, `clean_flow` marked the bot readied and went straight to the descent and the cast from where it stood: no climb to the open sky, no meat, logs or bow, no waited night. Noted "cast first: no second stocking". The switch is left `false` on that branch; the code is not merged.

### Judged (one AFTER race, the BEFORE stands)
Same snapshot and inputs (lean `iron_kit` of race 48720736143 lane 0, typecraft, exact, 8x1, cap 72,000):

| arm | ref | Nether | casts begun | portals lit | endings |
|---|---|---|---|---|---|
| before | race-fxpool-before dc5854f8, race 48998613657 | 5 of 8 (median 48,094) | 7 | - | - |
| after | 4d846f44 (main 09a986f9 + the switch), race 49029754961 | 0 of 8 | 5 | 3 | 2 cap in escape, 2 cap in stairs, 2 no progress in idle, 1 in escape, 1 in stairs |

"cast first: no second stocking" fired in 8 of 8. Worse on its own target: dropped, not raced again (FLEET-RULES).

### Cause, from the AFTER ledgers: no wood
The second stocking is where the lean bot gets its logs. At "cast first" 7 of 8 bots held **0 logs** (one held 2), most of them under rock (rs-l00-b00 at (76, 15, -167), "under the open sky false"), so the hunt's wood step (`hunt_wood`, logs seen within 48 blocks) had none to walk to. Then:
- **The descent ran dry.** "tool reserve: climb out for wood" fired in 8 of 8 and "lava hunt: dry" in 4 of 8. rs-l00-b00: the climb out began at y -49 with 236 pickaxe uses left and 5 sticks' worth of wood (29,860); dry at 49,520; under the sky only at 74,300; a stone pickaxe made at 74,900. Its run ended no progress in stairs at 81,040 with no cast.
- **A lit portal was not entered.** 3 bots lit a portal (rs-l01-b00 at 36,620, rs-l03-b00, rs-l06-b00) and then worked the `nether-kit` row instead of going through: "want StonePickaxe / Stick / planks / logs for goal nether-kit", "tool reserve: climb out for wood", "night: mining (mine-iron)", rises out of the cast room. The row wants a spare pickaxe's makings before the Nether, and with no wood held it sent each of them back up for a log; "nether kit given up" came in all three, none entered.

So the stocking's logs, not its meat, are what the descent and the Nether kit live on. A next try that skips the surface trip must keep the logs: a cast-first that first holds `READY_LOGS` logs (or the `hunt_wood` mark), or stocks only logs on the surface (no meat, no bow, no night). That is a proposal, not tried.

## Wall 3 (kept, merged #455): cast first that keeps the logs
Wall 2's cause was the logs. On branch issue-167-cast-first, with the switch on, the kit whole and fewer than `READY_LOGS` (4) logs held, the clean flow works the stock row's wood first ("cast first: logs before the descent", once); with the logs held, "cast first: no second stocking" and the descent as wall 2 had it. No meat and no bow; with the logs held, no waited night. In the judged after arm (race 49079393471) 7 of 8 held 0 logs at the kit with dusk near: the wood gather built a night hut and waited for dawn (about 4,000 to 5,500 ticks), then walked to the surface for the logs; their 5 of 8 includes that wait. A night is waited only so, for the logs. The switch is `true` on the branch for its pair (director, Dec 12 10:20 PM: pick (b)).

### Judged (one pair, the same snapshot and inputs as wall 2: lean `iron_kit` of race 48720736143 lane 0, typecraft, exact, 8x1, cap 72,000)
| arm | ref | Nether | median to the Nether | casts begun | climbs to the sky after the kit | "tool reserve: climb out for wood" | deaths |
|---|---|---|---|---|---|---|---|
| before | main 9d36cb05, race 49074648531 | 1 of 8 | 52,420 | 4 | 6 of 8 | 5 of 8 | 1 (wolf, 33,900, overworld) |
| after | 291b7108 (main + this, switch on), race 49079393471 | **5 of 8** | **40,880** (39,220 to 49,220) | 7 | 0 | 4 of 8 | 4, all in the Nether (fire 48,660; wither skeletons 45,580 and 80,520; piglin 52,860) |

Firings: "cast first: logs before the descent" 8 of 8, "cast first: no second stocking" 8 of 8, "lava hunt: dry" 1 of 8 (wall 2's arm: 4). The five that entered held 20 food points at entry (each had just eaten); their last log went into the kit's makings shortly before. The same snapshot gave 5 of 8 (median 48,094) on fx-gear's dc5854f8 (race 48998613657): this arm matches that count about 7,200 ticks sooner, and beats the before on its own base by four. The Nether deaths are after entry (fx-nether's and fx-combat's walls); no Nether provisions were stocked (no meat hunt), by design. Tests: crates/plan/tests/cast_first.rs. Cases (CI 49098991233, probe 49100804908): 168-arrow-jungle now gets past (straight down at 33,011, 500 ticks before the recorded arrow death on the surface); 172-water-ladder stopped on its 4,800-tick idle limit in such a night hut at y 5 (3 of 4 logs, dusk near): it stays `passes` with the race's idle limit, 24,000 (director, Dec 13 4:20 AM). Reasons in each case.toml.

## Wall 4 tried: cast first carries the nether kit's wood — DROPPED, not proven (branch issue-167-cast-wood, not merged)

Read by fx-gear from wall 3's AFTER arm (race 49079393471, agents/fx-gear/ask.txt Dec 13): of the three that did not get in, l0 and l3 lit a portal at y -54 (39,120 and 41,680) and then left it: the nether-kit row (config/goals.toml `nether-kit`: 4 stone pickaxes and a crafting table) wanted planks, sticks and a log for the spare pickaxes, there is no wood at depth, and "tool reserve: climb out for wood" and iron-search rises took them up; they never came back (l3: 20,960 ticks of stairs up toward a log). l5 never cast: its own stairs down were broken by the same wood climbs. The 4 logs (`READY_LOGS`) carried down were spent before the portal.

Done in world terms: the bot lights its portal with the nether kit's wood in the pack, so no wood trip starts below the surface between the kit and the step into the Nether.

Fix: cast first's log target is `READY_LOGS` plus the logs the nether-kit row still wants from the pack (`plan::nether_kit_logs`: two sticks for each stone pickaxe short of the row's count with `spare_uses` left, four planks for a table when none is held, less the sticks and planks held; two planks make four sticks, a log is four planks). At most 2 logs more. Both cast-first notes carry the count ("(N for the nether kit's spares)"). fx-gear's lit-portal waiver (issue-fx-gear-litportal) is a separate fix and not merged here. Tests: crates/plan/tests/cast_first.rs (`the_nether_kits_logs_are_counted_from_the_pack`, `the_nether_kits_wood_comes_before_the_descent`).

Judged by: one pair on wall 3's snapshot (lean `iron_kit` of race 48720736143 lane 0, typecraft, exact, 8x1, cap 72,000, revive off). BEFORE is a fresh arm on cast first's head ac4a18e9 (main has route merges since 49079393471's base: #439, #448, #450), AFTER is ac4a18e9 + this. Counted in both: Nether k/8 and median, "tool reserve: climb out for wood", climbs after a lit portal.

### Judged (one pair): not proven, not merged

| arm | ref | Nether | median | portals lit | "tool reserve: climb out for wood" (bots / notes) | climbs after a lit portal |
|---|---|---|---|---|---|---|
| before | ac4a18e9, race 49118135773 | 2 of 8 (41,180; 45,380) | 45,380 | 3 (l01, l02, l03) | 5 / 8 | 1 (l03, 180 ticks after it lit; did not enter) |
| after | cdc96cd1 (ac4a18e9 + this), race 49122502309 | 3 of 8 (39,840; 46,200; 50,400) | 46,200 | 4 (l01, l02, l06, l07) | 3 / 20 | 0 |

Firings: the kit's logs counted above 0 in 4 of 7 cast-first bots (l00, l01, l04, l05; 1 log each, so 5 logs held); 0 in l02, l06, l07 (a table or sticks held). Of the 4 it fired in, 1 entered (l01); l00, l04 and l05 never lit a portal and made all 20 of the arm's climbs (6 or 7 each, most of them a loop near the surface: down a few blocks, out of uses, up, a pickaxe made, again). Of the 3 it did not fire in, 2 entered. 3 vs 2 is the spread of 8 bots, not this fix.

Why the extra log does not reach the portal, from the after ledgers: the descent spends the wood. Per bot (lanes 0..7, l03 died before cast first): crafting tables crafted 4, 3, 2, -, 4, 4, 2, 2 (a log each; the table is placed and left); ladders 2 crafts in every bot (14 sticks, about 2 logs, the 72b ladder row); stone pickaxes crafted toward the nether-kit row 11, 9, 6, -, 11, 10, 6, 6 (the spare row remakes the spares as the descent wears them, 2 sticks each). Some 5 to 9 logs' worth against 4 or 5 carried. l00 at its first deep climb (41,480): 2 sticks and 3 planks left; l04 at y -54 (48,280): 0 sticks, 1 plank.

So the wall is not the count carried but the wood spent between the surface and the portal: tables made again where one was left, the ladder row, and spare pickaxes remade on the way. Next candidates (director's call): pick the table back up after a craft (or none remade while one is remembered within reach), no ladder row on cast first, or the nether-kit spares made only at the lit portal (fx-gear's waiver covers the case with a pickaxe held).

The director's call (Dec 13 9:15 AM): accepted as judged, not proven; the branch is dropped and this write-up kept. Next lever: wall 5.

## Wall 5 (kept): no remakes on the descent

Wall 4's cause, counted again on its BEFORE arm (race 49118135773, cast first on ac4a18e9), between "cast first: no second stocking" and a lit portal (or the run's end), per bot (lanes 0..7; l04 and l07 never reached cast first):

| lane | tables crafted | stone pickaxes crafted toward nether-kit | of them in a spare row begun with one fresh pickaxe held | portal lit | logs at the lit portal |
|---|---|---|---|---|---|
| l00 | 3 | 5 | 2 | no | - |
| l01 | 1 | 3 | 3 | 44,960 | 0 |
| l02 | 2 | 5 | 2 | 40,660 | 1 |
| l03 | 1 | 5 | 5 | 42,260 | 1 |
| l05 | 1 | 2 | 0 | no | - |
| l06 | 2 | 4 | 4 | no | - |
| total | 10 | 24 | 16 | 3 | |

Two leaks, both in the spare row (overworld-leg wall 2: fewer than `spare_pickaxes` (2) stone pickaxes with `spare_uses` (40) left and the row is worked up to the nether-kit row's 4 pickaxes and a table):
- The table. The row makes its pickaxes at a table it places, then makes the row's "held" table new (4 planks, a log) beside it; `carry_table` digs a placed table only when none is held, so the placed one is left. l00 at 28,660 (37, 68, -139) and 34,340 (57, -15, -137).
- The pickaxes. With one fresh pickaxe in hand the row begins and makes up to four (two sticks each); they wear out on the descent and the row begins again.

Done in world terms: on the way down the bot crafts a table only when none stands at hand, and a stone pickaxe only when none it holds has uses to spare; the nether kit's four and its table are made once, at the lit portal, from the wood carried.

Fix (crates/plan/src/lib.rs, on cast first's descent only: the race aim, `readied`, cast first on the lean route; the switch off or before the kit, nothing changes):
- `Plan::table_remake_refused`: the needs planner's next step is a new crafting table, none is held and one placed stands within `TABLE_AT_HAND`: that one is dug (`carry_table`), or walked back to when beyond a dig's reach. Also at the lit portal's nether-kit row. Note "remake refused: crafting table, one at hand".
- `DESCENT_SPARES` (1): the spare row begins with no stone pickaxe with spare uses held, and stops at the first one made (`Plan::spares_need`); the nether-kit row makes the rest at the lit portal. Note "remake refused: stone pickaxe, one with spare uses held", once a bout where the old count would have begun the row, and at the row's early end.

Tests: crates/plan/tests/remake.rs (the refusals first: a table at hand taken up or walked to, not crafted; one fresh pickaxe begins no row; none fresh, one made and the row ends with its table taken up; the switch off, the old count).

Judged by: one AFTER arm on the same snapshot (lean `iron_kit` of race 48720736143 lane 0, typecraft, exact, 8x1, cap 72,000, revive off) against race 49118135773 as BEFORE (main's route code unchanged since its ac4a18e9: crates/plan and config/route.toml have no change to b363550c). Counted in both: tables crafted, stone pickaxes crafted, logs held at the lit portal, climbs after a lit portal, the refusal notes, Nether k/8 and median.

### Judged (one AFTER arm against the BEFORE above): kept

| arm | ref | Nether | median | tables crafted on the descent | "tool reserve: climb out for wood" | logs held at the lit portal | climbs after a lit portal | ended in "stairs up toward the log" |
|---|---|---|---|---|---|---|---|---|
| before | ac4a18e9, race 49118135773 | 2 of 8 (41,180; 45,380) | 45,380 | 10 in 6 bots | 5 of 8 | 0, 1, 1 | 1 | 2 |
| after | 8d0e927a (main b363550c + this), race 49146005840 | **7 of 8** (38,900; 39,360; 43,800; 44,360; l04 by 52,240; 65,680; 69,300) | **44,360** | 2 (l02) | 0 of 8 | 1, 2, 0, 1, 2, 2, 2 | 0 | 0 |

Firings: "remake refused: stone pickaxe, one with spare uses held" in 8 of 8 (7 to 20 notes a bot), "remake refused: crafting table, one at hand" in 2 (l06, l07, once each). Stone pickaxes crafted toward the nether kit on the descent: 32 (3, 10, 4, 3, 3, 3, 2, 4) against 24: each is made one at a time when none fresh is held, so more of them, but no climb out for wood in any bot. The one bot that did not enter (l02) lit its portal at 44,480 and then stood at a table "press stone past a stack of furnaces" to no-progress (the press loop, director's sprint note; not this wall). Endings after entry: wither skeleton (l00), blaze (l03), lava (l04, l07), the cap in the fortress search (l01, l05, l06): fx-nether's and fx-combat's walls. Lane 4 entered after the evidence's last upload (49,760): its case (race asset) stops at 52,240 with the stage `nether`; the summary says "stops at fortress: died in lava".
