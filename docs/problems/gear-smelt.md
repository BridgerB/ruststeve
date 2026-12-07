# The gear leg's smelt wait (fx-gear)

The stone pickaxe to gear leg (iron helmet, chestplate, leggings and sword: 22 ingots) converts 50 of 79 bots in wide race 47722087854 (main 5e97f667), with a leg median of 27,420 ticks (23 minutes). A speedrunner takes minutes.

## Where the time goes

From the 79 ledgers of race 47722087854, the leg's 2,308,340 bot ticks by task (fx-gear-scripts/sink.ts on the race's batches):

| task | share |
|---|---|
| stairs (down, iron search, up to the surface or a log) | 37.3% |
| smelt | 16.8% (iron 13.1%, food 3.7%) |
| dig | 11.2% |
| walk-to-log | 7.7% |
| explore | 5.1% |
| defend | 3.9% |

The smelt is the one sink with a structural cause and no game reason. A furnace cooks one item every 200 ticks, and the smelt task stood at one furnace until the whole batch was out. Every bot that geared spent 4,400 to 5,500 ticks so (22 x 200 = 4,400 is the floor): 288 iron smelts before gear, batches of 3 to 15. At those smelts most bots held 4 to 64 furnaces pressed from junk stone (46 of 288 held none) and 4 to 7 coal.

## Needs

- The batch cooks in several furnaces at once: the wait is the largest share's, not the batch's.
- Never a refuel mid-cook in a furnace the bot is not at: every share's fuel goes in with it.
- A cut (a defend, an escape) leaves every loaded furnace to be collected, not only the one in hand.

## Risks

- Fuel: a coal is 8 items, and a share burns a whole coal. Three shares of a batch of 8 burn 3 coal where one furnace burns 1. Coal short for the next batch means planks, or a coal walk.
- Furnaces worked by other bots of the lane lose their results (smelting.md: 811 of 1,311 `Slow` at furnaces 6 or more bots worked). The fan places its own beside the bot.
- A placed furnace is left behind: furnaces are junk stone pressed, not a cost.

## The fix

`plan::fan` and `smelt::Smelt::fanned`, numbers in `config/smelt.toml` `[fan]`. At the needs planner's smelt step (not a cook of food), with the furnace in hand within reach: the batch is worth `count / min_share` furnaces, at most `max` (3); the widest that the held fuel loads without a refuel (`smelt::fuel_covers`, each share taking the first fuel still held, as the smelt's own fuel step does). Fewer furnaces at hand and one in the pack: one is placed (at most `width - 1` tries a smelt). Then each furnace is loaded in turn and each one's results taken in turn. A cut keeps every loaded part (`Plan::batch`, then `FanState::left`).

Ledger notes: "fan: place a furnace (n at hand, k wanted)", "fan: smelt N for R in k furnaces [shares]", "fan: G R taken from k furnaces".

## Done, in world terms

The same stone_pickaxe snapshots of the wide race, before (main) and after (this branch), 8 or more bots an arm: the fan fires (its notes counted), the iron smelt ticks a gearing bot drop, and the leg's median and its conversion do not get worse.

## Last recorded failure

None yet: the judge follows.
