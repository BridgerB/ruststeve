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
