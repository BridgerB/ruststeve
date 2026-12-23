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

## Wall 6 (kept): no wood climb on cast first's descent

Sprint race 49131515250 (main b363550c, cast first merged; director/sprint-49131515250.md): of the 62 kit holders that missed the Nether, 11 ended in "stairs up toward the log at ... (a log over the feet with no walk to it)". Read from the lane evidence (ledgers to about tick 64,800; the cap is 72,000), the last such episode of each bot and what began it:

| bot | cast first | began by | pickaxe uses held / wanted | feet y |
|---|---|---|---|---|
| rs-l00-b02 | 36,200 | climb reserve, 54,020 | 201 / 390 | -54 |
| rs-l02-b01 | 28,740 | climb reserve, 57,240 (its table left at y -15) | 149 / 276 | -16 |
| rs-l07-b02 | 54,060 | climb reserve, 47,720 (before cast first; 1 stick) | 195 / 207 | 7 |
| rs-l03-b04 | 51,920 | climb reserve and the lava hunt's wood step, 58,320 | 212 / 234 | -2 |
| rs-l05-b01 | 28,520 | climb reserve, 44,780 (its table out of reach) | 259 / 390 | -54 |
| rs-l05-b11 | 27,000 | climb reserve 55,740, then the hunt's wood step (walks 13 to 16 of 16) | 383 / 390 | -54 |
| rs-l05-b10 | 56,800 (logs before the descent, 0 of 4 at y 20) | cast first's own log step | - | 20 |
| rs-l03-b07, rs-l03-b09 | never | the climb reserve and the wood gather before the kit was whole | 0 / 36 to 60 | 56 to 65 |
| rs-l02-b12, rs-l07-b03 | 26,040; 28,380 | no log stairs at the end of the evidence (b03 was casting at 64,800) | | |

Why a bot with the kit wants a log at all: not for the cast. The climb reserve (ready-wood.md wall 3, #258) holds a digging task once the pickaxes' uses are fewer than a climb back to y 64 costs, 3 a rise plus 36: at the lava sea's feet (y -54) that is 390, more than two stone pickaxes' 262. A cast-first bot does not come back up: it casts where it finds lava and goes in. So every cast-first bot that wore its pickaxes down at depth turned round for wood, with 149 to 383 uses held, more than a cast's 131. The lava hunt's wood step (ready-wood.md, `HUNT_DIGS` 786, set for a hunt begun at the surface) did the same from under rock.

Why that log: the wood choice takes the nearest log remembered within reach on the plane, which for a bot down a shaft is one of the trees seen from the top, 20 to 120 blocks over the feet; with no walk to it, `stairs_to_log` cuts stairs up toward it, and the climb itself costs more uses than the bot holds (rs-l00-b02: 201 uses for 122 rises, about 366 digs).

Done in world terms: a cast-first bot below the surface with a cast's digs in hand goes on down and along for lava; it turns back for wood only when it cannot dig a cast.

Fix (crates/plan/src/reserve.rs, hunt_wood.rs; config/goals.toml `[tool_reserve] cast_digs = 131`): on cast first's descent (`Plan::cast_descent`: the race aim, `readied` with cast first on the lean route, the overworld, no portal lit), the climb reserve does not begin a climb while the uses held are `cast_digs` or more (note "cast first: no climb out for wood"), and the lava hunt's wood step makes no trip from under rock (note "cast first: no wood trip from below"); each note once a `retry_ticks`, with a count. Under a cast's uses the climb stands as before. Cast first's own log step (rs-l05-b10) and the bots before the kit are not changed here.

Tests: crates/plan/tests/descent_reserve.rs. Case: 167-descent-climb, cut from rs-l00-b02 at 53,800 (220 ticks before its climb), run on this branch and on main's plan code (probe 874).

### Judged (one AFTER arm against wall 5's BEFORE): kept

The same snapshot and inputs as wall 5 (lean `iron_kit` of race 48720736143 lane 0, typecraft, exact, 8x1, cap 72,000, revive off). The AFTER is main b363550c + this (race-fxready-descent-after 0231abe5, wall 5 not in it); the BEFORE is race 49118135773 (ac4a18e9; the plan crate and route.toml unchanged to b363550c).

| arm | Nether | median | "tool reserve: climb out for wood" before a lit portal (bots) | portals lit |
|---|---|---|---|---|
| before, race 49118135773 | 2 of 8 (41,180; 45,380) | 45,380 | 5 | 3 |
| after, race 49154108809 | **5 of 8** (41,960; 47,560; 49,720; 50,140; 74,260) | 49,720 | 1 (l06) | 7 |

Firings: "cast first: no wood trip from below" in 6 of 7 cast-first bots (1 to 4 notes each, once a retry), "cast first: no climb out for wood" in 2 (l02, l04; 1 to 3 holds each). l03 died to a creeper at 18,580, before cast first. Of the 7 that lit, 2 did not enter: l04 lit at 48,160 and turned to the nether kit's wood 220 ticks later (the lit-portal case: the descent rule ends once a portal is lit; fx-gear's castwood item), l06 lit at 76,400 and was at the cap in its stash before the Nether. The median is later than the before's because three more bots enter, two of them late (l01 74,260 after a 28,000-tick log step, below).

Left for the next wall: every "stairs up toward the log" before a lit portal in this arm (l01 26, l02 11, l04 20 starts) is cast first's own "logs before the descent": the kit was made whole under ground (y 0, 15, 14) with 0 logs, and the stock row climbed for its 4 (rs-l05-b10 of the sprint did the same). The run (race 49154108809) ended "cancelled" only by its insight job; every lane and the release published.

## Wall 7 (not proven, not merged): no log trip while the wood held covers the digs

Branch issue-cast-wood (62736ac9), not in main: cast first's log check skipped when the sticks and logs held cover `cast_wood_digs` (1,310). From spawn, six worlds, 84 bots an arm, the gate on in both: main 8993fc3a (race 51146229552) 16 in the Nether, 51 kit holders, kit to Nether median 40,500; the branch (race 51165712131) 12 in the Nether, 49 kit holders, median 19,360. The new note in 15 bots: 4 entered, 5 climbed out for wood later, one ran dry. Climbs out for wood 12 bots against 4. Skipping the trip leaves the bot with less wood than main's bot has after it; the wood has to be in the pack, not waived.

## Wall 8: the first stocking's logs are all sticks by the time the kit is whole

Counted on race 51138046838 (main with the portal gate off, from spawn, six worlds, 84 bots, cap 288,000; tools `wood-sinks.ts`, `portal-pair.ts` on its ledgers): 64 kit holders, 46 in the Nether, kit to Nether median 37,500 ticks. 60 of the 64 noted "cast first: logs before the descent"; 38 cut stairs up toward a log (351 starts). At "stocked" the bots held a median 12 logs; between it and the kit they spent a median 12 (688 in all) and gathered 33 in all; at the kit the medians are 0 logs, 0 planks, 21 sticks. Crafts between the stocking and the kit (bots, median a bot, sum): stick 63, 15, 914; planks 63, 10, 602; stone pickaxe 63, 4, 306; ladder 60, 2, 172; crafting table 38, 1, 60.

Cause: the goal rows keep `spares = [["item:stick", 24]]` (config/goals.toml), and a spare whose producer is a craft is always worth it (`make::Planner::keep`), so each log is turned to planks and then to sticks as soon as fewer than 24 sticks are held (ledger: "want Stick 23 for goal gear-lean"). The cast's check counts logs (`READY_LOGS`, 4), finds none, and the bot, by then under rock (median feet y 21 over three sprints), climbs out for four logs it gathered and crafted away an hour earlier.

Done in world terms: a bot whose kit is whole holds its four logs where it stands and goes down for lava without a trip up.

Fix (a kept reserve; `[survival] spare_log_reserve = 4`, 0 is off): until the race is readied no spare runs a craft from logs while the logs held are at or under the reserve (`make::spare_keeps_logs`, a pure rule in `Planner::keep`; a need, a pickaxe's handle with no stick held, still takes them), and the first stocking gathers the reserve on top of `stock_logs` (16 in all; the `stock` row's bound is 16), so the wood for sticks is what it was. Note, once a bot, the first time the reserve changes the planner's choice: "log reserve: logs kept from the spares". Test: crates/plan/tests/wear.rs `a_spare_does_not_craft_the_reserves_logs_away`.

### Judged (one from-spawn pair): kept

From spawn, six worlds (badlands, cold, jungle, fresh-773443030044130896, fresh-102617652405553598, fresh-901558442519010849), 14 bots a world, until the Nether, cap 100,000. Main b2b0f1eb (race 51187710987, the gate off) against this branch 32a71d53 (race 51204588125).

| arm | kit holders | Nether | kit tick, median | kit to Nether: quartile, median, third quartile | "logs before the descent" (bots) | stairs up toward a log after the kit (bots / starts) | climb out for wood (bots) |
|---|---|---|---|---|---|---|---|
| main, race 51187710987 | 67 | 39 of 84 | 30,300 | 22,280; 33,600; 42,720 | 63 | 40 / 303 | 7 |
| reserve, race 51204588125 | 65 | **48 of 84** | 26,900 | 16,840; 22,720; 34,880 | 12 | 10 / 67 | 2 |

Nether by world: main 2, 8, 6, 8, 7, 8; reserve 2, 7, 11, 11, 7, 10. The bar was 6 more of 84 in the Nether and the kit to Nether median down: 9 more, and 10,880 ticks down.

Firings: "log reserve: logs kept from the spares" in 14 bots (the note is written only when the reserve changes the planner's choice on a 20th tick; a bot whose sticks were whole with four logs left writes none). The 12 bots that still noted "logs before the descent" spent the reserve on a need (a table or a pickaxe's handle with no stick held); 8 of them entered. One bot's lava hunt ran dry.

Left for the next wall: the lava search's level tunnels at y -54, 58 bots and 2,729 tunnels in this arm (median 32 a bot), main's arm 51 bots and 2,222.

## Wall 9 (not proven, not merged): the lava hunt's tunnel walks past lava it never sees

Counted on race 51187710987 (main b2b0f1eb, from spawn, six worlds, 84 bots; the portal gate off, before the log reserve). 51 bots cut level tunnels at the lava sea's feet height, y -54 ("tunnel (no exposed None in sight, at its depth)"): 2,222 tunnels in all, six steps and about 340 ticks each, a median 29 a bot and at most 165 (rs-l03-b09, which never cast).

Three fixes with no room, each counted before it was built:

- The iron pickaxe for the tunnels: 0 of the 51 held one at the first tunnel. It is the pickaxe in hand from its craft and breaks in the iron mining (rs-l03-b09: crafted 17,220, broke 21,880, first tunnel 40,340).
- Lava seen on the way down: 1 of the 51 had a "cast-site seen" note before its first tunnel; every "cast-site descend" note on the own stairs reads 0 lava sources seen. The stairs go down in rock.
- A steer toward mobs (the one sign of open air through rock): in five recordings no mob at y -40 or under ever stood within 16 blocks of the lava the tunnels found (nearest 16 to 71), and at the first tunnel the nearest deep mob was none or 68 to 77 blocks off (probe 51221263705, `replay --bin mobs`).

What the tunnels pass (probes 51224779317 and 51242549526, `replay --bin lavanear`: a look through the recorded columns, for counting only). The tunnel's cells are y -54 and -53 and its floor y -55. Over 18 searches (the 28 recordings of lanes 2 and 3, a look every 120 ticks; 319,800 ticks of search, 4 with no find), the first look at which a probing cut would have met lava, and the search ticks left after it:

| probe | searches it met lava in | more than 2,000 ticks early | search ticks left after it |
|---|---|---|---|
| the floor cut 1 deep under the feet | 3 | 2 | 45,560 (14%) |
| 2 deep | 4 | 3 | 61,560 (19%) |
| 3 deep | 4 | 3 | 61,680 (19%) |
| lava at the floor's level or over it within 3 on the plane | 8 | 4 | 50,560 (16%) |
| within 5 | 13 | 7 | 116,340 (36%) |
| within 7 | 16 | 9 | 164,360 (51%) |

The longest finding search, rs-l03-b00, stood two blocks over 175 lava cells 1,840 ticks into its 43,760.

Tried: a sounding cut (branch issue-hunt-steer, 4dc8d92c, reverted there): once a stand, before the next level tunnel, the floor block behind the feet dug one deep, no collect. From spawn on the same six worlds against the baseline:

| arm | kit holders | Nether | kit to Nether, entrants: quartile, median, third quartile | tunnels (bots / tunnels / median a bot) | climb out for wood (bots) | nether kit given up | lit and not entered |
|---|---|---|---|---|---|---|---|
| baseline, race 51187710987 | 67 | 39 of 84 | 22,280; 33,600; 42,720 | 51 / 2,222 / 29 | 7 | 1 | 3 |
| sounding, race 51230949685 | 64 | **27 of 84** | 20,020; 28,580; 37,260 | 57 / 3,070 / 43 | 12 | 5 | 7 |

The cut fired 2,983 times in 56 bots and 2,981 ended "dug"; the task after it was the next tunnel 2,898 times and a dig toward a cast's landing twice. Each cut spends a pickaxe use and 40 ticks on a 340-tick tunnel, for at most the 14% the count above gives it. Worse, not merged.

Side bores, counted and not built (probe 51247849667, the same 18 searches): lava beside the line at its own level is common (within 5 blocks in 13 searches), but with air over it, where a bore at the feet's height would open it, the best case is 19,200 search ticks (6%) within 3 blocks, 79,800 (25%) within 5 and 94,780 (30%) within 7. Two bores of four blocks a stand are 8 digs on a tunnel's 12, about 200 ticks on its 340: more than they can win.

A second iron pickaxe for the tunnels (15 ticks a deepslate block against a stone pickaxe's 23), counted and not built: 18 of the 51 tunnellers held three or more raw iron and ingots at the first tunnel (median 1); one pickaxe's 250 uses save about 2,000 ticks, on searches of a median 10,000.

Left: nothing cheap in the search's geometry. A level tunnel finds lava only by cutting into it, a blind bore of any shape finds it at the same rate a block, and the hunt's cost is the distance to the nearest lava on its line. What is not counted yet is the choice before the descent: the 5 of 34 casts of sprint 50887023969 whose first site was at y 40 or over cast within 1,000 ticks of the kit, against a median 15,920 for those that went down.

The choice before the descent, counted (baseline 51187710987, lanes 2, 3 and 4, 36 kit holders; `lavanear --below 320 --top 320 --floor 40`, probes 51253652781, 51261158499, 51266116524, 51272827990). Lava at y 40 or over lay in the loaded columns within 64 blocks of the kit's place for 16 and within 96 for 25. The bot had looked at none of it: over every look before the kit (27 to 88 looks a bot, one every 600 ticks) a ray from the eye reached a lava source with an air neighbour in 0 of 36 bots, and memory held 0 such sources in every look and at every kit, so the cast-site choice ("0 lava sources seen past 48") was right about what had been seen. The column works: a bot with no kit (rs-l03-b07) had a ray on a source 29 to 69 blocks off in three looks. An earlier reading of the same lanes, "lava in sight for 19 of 36", was wrong as sight: `plan::seen` admitted those cells by its flood (joined to the eye through open air at any range, 57 of 76 looks) or by the trail (19, one bot), never by a ray. The world gives the flood only within 24 blocks (`FLOOD_NEAR`), so the two tests differ; nothing shows memory missing a source a ray reaches.

Found on the way: the world's waiting list of sources (`sight_pending_sources`) held a median 43,981 cells, of which 23,861 were ones memory could keep once seen; the rest are the insides of rivers and lava lakes, which wait for ever. The fix (a source waits only when memory could keep it) is on `issue-source-wait`, judged by its own from-spawn arm.

Left: surface lava is near more than half the kits and never looked at. Using it needs a look the bot does not take now (a walk to it is a search, not a choice), and what that costs against the stairs is not counted.

## Wall 11: back from a lava refill, the cast cannot step up to its pour's stand

Every failed cast of three from-spawn arms on the same six worlds (51204588125, 51278289723, and 51293060261 as far as it had run; 252 ledgers, 252 casts begun in 155 bots, 102 lit, 52 failed in 30 bots), by the op it failed at and the first reason:

| op | kind | reason | casts | bots | ops done (median) |
|---|---|---|---|---|---|
| pour lava | Op | walk to the stand failed NoProgress | 13 | 7 | 56 |
| pour water | Exposed | no failed try | 11 | 10 | 0 |
| dig room | Exposed | no failed try | 6 | 6 | 8 |
| pour lava | Op | no walk to the stand and no block of a way to dig | 4 | 3 | 0 |
| dig room | Op | walk to the stand failed NoProgress | 3 | 3 | 6 |
| pour lava | Op | walk to the stand failed NoPath | 3 | 3 | 76 |
| place floor | Churned | no failed try | 2 | 2 | 174 |
| others (8 rows of 1) | | | 8 | | |

A lava pour whose stand no walk reaches is 20 of the 52, in 11 bots. In 15 of the 20 the cast's refill trail ends with a lava refill just before (a scoop routed, a station missed, a tunnel down toward the lava); the other 5 are the same cast resumed and failing again at once.

One by place (race 51293060261, rs-l02-b13, its senses rows): the pour's stand is (189, -53, -85); the scoop before it was at (188, -55, -89); from tick 44,960 to the failure at 45,580 the feet stay at (188, -54, -87) with a full lava bucket, one block under the stand and two off, in the cut the scoop made. Four walks to the stand end NoProgress.

The frame is not at fault and no check before the cast could refuse it: the stand was walked to and poured from for the earlier cells. It is the way back. The cast's approach (`Cast::way_block`, lava-portal wall 22) dug the first block of the straight way at the FEET's height toward the stand's column; for a stand one higher that way ends in the stand's own floor, and the jump up needs the cell over the head open, which nothing cut.

The fix: for a stand one over the feet the way is taken at the stand's height (`station::step_up_block`): the headroom over the feet first, then the body and head cells of each column to the stand, never the frame's rock or a cell the plan places, within the approach's own 12 digs an op. Its ledger count: "step ups N" beside the bucket uses in the cast's end notes, lit or failed.

Not judged yet: its from-spawn arm.
