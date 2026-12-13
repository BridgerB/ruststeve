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

## Wall 3 (built, not raced): cast first that keeps the logs
Wall 2's cause was the logs. On branch issue-167-cast-first, with the switch on, the kit whole and fewer than `READY_LOGS` (4) logs held, the clean flow works the stock row's wood first ("cast first: logs before the descent", once); with the logs held, "cast first: no second stocking" and the descent as wall 2 had it. No meat and no bow; with the logs held, no waited night. In the judged after arm (race 49079393471) 7 of 8 held 0 logs at the kit with dusk near: the wood gather built a night hut and waited for dawn (about 4,000 to 5,500 ticks), then walked to the surface for the logs; their 5 of 8 includes that wait. A night is waited only so, for the logs. The switch is `true` on the branch for its pair (director, Dec 12 10:20 PM: pick (b)).

### Judged (one pair, the same snapshot and inputs as wall 2: lean `iron_kit` of race 48720736143 lane 0, typecraft, exact, 8x1, cap 72,000)
| arm | ref | Nether | median to the Nether | casts begun | climbs to the sky after the kit | "tool reserve: climb out for wood" | deaths |
|---|---|---|---|---|---|---|---|
| before | main 9d36cb05, race 49074648531 | 1 of 8 | 52,420 | 4 | 6 of 8 | 5 of 8 | 1 (wolf, 33,900, overworld) |
| after | 291b7108 (main + this, switch on), race 49079393471 | **5 of 8** | **40,880** (39,220 to 49,220) | 7 | 0 | 4 of 8 | 4, all in the Nether (fire 48,660; wither skeletons 45,580 and 80,520; piglin 52,860) |

Firings: "cast first: logs before the descent" 8 of 8, "cast first: no second stocking" 8 of 8, "lava hunt: dry" 1 of 8 (wall 2's arm: 4). The five that entered held 20 food points at entry (each had just eaten); their last log went into the kit's makings shortly before. The same snapshot gave 5 of 8 (median 48,094) on fx-gear's dc5854f8 (race 48998613657): this arm matches that count about 7,200 ticks sooner, and beats the before on its own base by four. The Nether deaths are after entry (fx-nether's and fx-combat's walls); no Nether provisions were stocked (no meat hunt), by design. Tests: crates/plan/tests/cast_first.rs. Cases (CI 49098991233, probe 49100804908): 168-arrow-jungle now gets past (straight down at 33,011, 500 ticks before the recorded arrow death on the surface); 172-water-ladder stopped on its 4,800-tick idle limit in such a night hut at y 5 (3 of 4 logs, dusk near): it stays `passes` with the race's idle limit, 24,000 (director, Dec 13 4:20 AM). Reasons in each case.toml.

## Wall 6 (built, not raced): no wood climb on cast first's descent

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
