# The portal gate: food before the Nether

The bot goes into the Nether holding almost no food. Of the 38 bots of race 50796535952 (main 0b1159cc) that entered, the mean was 4.9 pieces of food on entry and 22 held 3 or fewer; 26 never hunted after the opening stocking; 35 stood at y 60 or higher when the cast's kit came whole. The lean route's "cast first" takes the bot from the whole kit straight down with "no meat or bow", and the fortress then starves it.

## Needs

- The bot enters the Nether holding at least `want` cooked pieces (`config/portal_gate.toml`, food row: 32).
- The gate is a table of rows read in order, so a second row (armour, in the table and not read) fits without new control flow.
- Food is taken all along the overworld road, so the gate only tops up: with the switch on, any food animal seen within the row's `reach` is hunted while under the stock, and raw meat is cooked after every smelt (the cook chain).
- Everything is behind `config/route.toml` `portal_gate` (off by default).

## Risks

- Time: the row holds the bot above ground. Its clock (`clock_ticks`) ends it, a night is waited once with the clock stopped, and `cook_ticks` lets it cook what it holds past the clock.
- A walk for animals is a walk in the open: at or under `danger_health` the row takes no walk and ends.
- A world with no animal in sight leaves the row to its clock; those bots are counted before a second source (hay, bread, fish) is designed.
- The bow kit stays open while the row runs (it closes at "cast first: no second stocking", after the gate). Probe 50898735777's rs-l00-b05 made arrows during its row. Left as it is: the bow kit is issue 76's and a bow is wanted below; if the pair shows the row's time going to it, close it at the row's begin.

## Done, in world terms

One real bot from a real snapshot enters the Nether with 32 or more cooked pieces and goes on to `rods_7`. The pair (stone_pickaxe snapshots of race 50796535952 lanes 3, 4, 5; 12 lone bots an arm; on against off) reports, per bot: animals seen and not hunted before the kit, food when the kit comes whole, food on entry, ticks from the kit to the Nether, bots lost before the portal, and rods. The bar is rods, not the Nether rate.

## Recorded so far

- Probe 50890782682 (8e734f92, gate at the kit only, blind 48-block legs, from iron_kit): 6 rows begun, 0 hunts, 5 ended at dusk with 0 of 32; rs-l00-b00 walked out at health 6 and was shot. Fixes: the hunt all along the road, the look toward covers, the one night's wait, no walk out hurt.
- Probe 50898735777 (df8d0915, reach 48, from stone_pickaxe, 8 bots in one world): 2 of 8 into the Nether with 31 and 6 pieces; rs-l00-b05's clock ran out at 24 cooked and 8 raw (fix: cook past the clock); rs-l00-b03 began its row at y -10 at health 6.6 and died to a cave spider.
- Baseline, gate off (race 50897572485, main, from iron_kit, same world): 3 of 4 into the Nether with 2, 3 and 3 pieces, no hunt; 14,580, 19,900 and 35,520 ticks from the kit to the Nether.
- Pair, ON race 50904511014 (96d05b4e), interim: both bots that reached the kit met the 32 (6 pieces at the kit, 32 cooked 11,080 ticks later; 35 pieces at the kit, 34 cooked 5,778 ticks later).

## Last recorded failure

Probe 50898735777's rs-l00-b03: "portal gate: food begun" at (17, -10, 110), not under the open sky, health 6.6, then "explore: no leg ahead under rock at the danger line"; killed by a cave spider. The row begins wherever the kit comes whole, the surface or not.
