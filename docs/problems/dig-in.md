# The dig-in that does not hold (#171, band:combat)

## Need
A bot pressed by a melee swarm, or under the danger line with a melee foe in its face, digs a shaft one wide and three deep, seals it over the head and holds there (`plan::dig_in`, issue 75). The pocket must actually close: no melee mob reaches the bot while it holds, or it leaves the pocket.

## The wall (wide race 47819125662, main 7dc5f343, 84 bots)
Zombies killed 14 of the 84 bots, the race's largest single ending (#171: 34 bots lost across its races). 18 dig-ins began in the race:

- **14 failed in their first ticks: "the feet left the shaft"**. The dig-in's column is the feet's cell when it begins; a zombie's blow (or the retreat's momentum) carried the bot one cell over before the first block was dug, and `DigIn::step` gave the dig-in up. The defend then went back to a retreat or a fight it was losing. 9 of the 14 bots died to zombies (rs-l01-b09, -b10, -b11, rs-l02-b05 twice, rs-l02-b07, rs-l03-b07, rs-l04-b10, rs-l05-b08 capped). rs-l01-b11 (tick 23680): begun and failed in one 20-tick row, knocked from (85, 10, 241) to (85, 10, 240).
- **3 of the 5 that reached depth were open at the sides.** rs-l01-b05 (tick 19280, beside a zombie dungeon: `particles_mobblock_spawn`): one cell dug, then the bot fell three down into a cave (the cell under the dug one was never seen, and the house rule takes a never-seen cell for rock). It sealed over the head at (83, 10, 236) and sat with the cave open beside the feet and the head: struck every 20 ticks from 11 to 0 health while it ate. rs-l04-b10 sealed in at 4.4 health with "0 cells dug" (it dropped into an open hole) and died two blows later; rs-l03-b10 held open after its seal would not place and died.

## Cause
The dig-in has no answer for two things the world does to it: a knock before the first dig, and a shaft that opens into a cave. And its hold has no progress invariant: a bot struck while it holds keeps holding.

## Fix
- A knock out of the column before the first cell is dug (the feet on the ground again) begins the shaft, or the pillar, again where the feet landed, at most 3 times (`KNOCKS`); noted `dig in knocked to <cell> from <cell>: begun again there (knock N)`.
- At depth, the sides of the feet's and the head's cell seen open are walled with a held block each, the feet's level first, clicked on a solid neighbour (`Phase::Wall`; `dug in open: N sides seen open at ...`, `walled a side: N open left`). A side the block will not go into ends the dig-in.
- The hold's progress invariant: a `mob_attack` hit after the hold began (sealed, open, or on the pillar) ends it: `dig in failed: struck while held (...) by <kind> at <tick>, sides open [...]`.

Tests: `crates/bot/tests/footwork.rs` `a_knock_before_the_first_dig_begins_the_shaft_again`, `a_shaft_into_a_cave_is_walled_before_the_seal`, `a_hold_struck_by_a_melee_blow_ends`.

## Done
On #171's snapshot (race-47819125662 lane-0, stone_pickaxe), 8+ bots an arm, main vs the fix: fewer zombie deaths, the new notes counted, no stage lost.

## Judged (Dec 7, not shipped yet)
Before (main c152ddb2, and main with #178's creeper turn, which never fired): 24 bots on #171's snapshots, 47893158044 (lane-0) 1 zombie death; 47898035428 (lane-1) 1 creeper; 47898044740 (lane-1) 1 zombie, 1 cave spider, and 5 dig-ins in two bots, every one failed on the knock ("the feet left the shaft", rs-l00-b00 24340/24520, rs-l00-b01 6140/6500/10080). After (7d23248f): 32 bots, 47898028861 (lane-0) 1 zombie death; 47900831432, 47914544184, 47914528675 (lane-1) 1 skeleton, 0 zombie. No dig-in began in any fix bot, so the new paths fired 0 times: the arms cannot attribute anything to the fix. Replan probes (47910387846) cannot judge it either: replan is open loop, no mob strikes the body, so no knock happens. The mechanism is proven only by the unit tests.
