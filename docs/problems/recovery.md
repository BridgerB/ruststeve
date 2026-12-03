# Death recovery (issue 81)

## Needs
After an unplanned death and the respawn, the bot walks back for what fell, when it is worth the walk and safe enough, and more runs reach the next stage than with `revive=false` (the issue's done condition).

## Risks
- A trip back into the place that killed the bot dies again (rounds 3 and 4: three deaths on trips, each into a cave).
- A rule strict enough to stop those deaths refuses every trip (round 5).

## Done, in world terms
In `revive=true` races from spawn on three or more worlds of `config/seeds.toml`, 8 or more bots per arm per world: trips run and bring items back (counted in the ledger), and more bots reach the next stage than in the same races with `revive=false`.

## Approaches
1. **The cave rule** (PR #122, 74b2ef88): a hostile killer under no open sky, at a night not yet over, or a place more than 16 under sea level refused the trip unless the bot held more armour than at the death. Round 5 (races 46947567011, 46947575587; main 46946520734, 46946526437; 56 bots an arm): 32 deaths, 0 taken; the rule refused 26 (17 deep, 7 no open sky, 2 night), 19 of them worth more than cost times risk. Deaths 32 against main's 40, gear 33 against 33: no trip ran, so neither number is recovery's. Kept: the night rule. Replaced: the cave and deep refusals.
2. **The guarded trip** (this branch): a cave or deep death is taken, but the trip's first hit by an entity since it began ends it, and health at or under 12 ends any trip. First race (47056463014, eb5b272d, typecraft, cold and pale-garden, 14 bots each, revive=true): 23 deaths, 12 trips taken (all guarded), 11 refused (3 drown, 2 warden, 1 night, 5 not worth or nothing), 0 deaths on a trip, 2 ended by a hit, 2 by the reserve; 3 of 11 finished trips brought items back (463 of 2,570). Of 13 "no nearer" strikes, 5 followed a walk cut by a defence (rs-l00-b06: three retreats from a creeper), 8 were walks over unknown ground on partial routes (rs-l01-b02: 112 to 151 blocks off after a 2,500-tick wait).
3. **A cut walk is not a strike** (this branch, after approach 2): an always-row cutting the recovery walk clears its walked mark (`Plan::recover_cut`, noted "recovery walk cut").
