# Water escape: the lift that never fires, and the dig that comes too late (issues 170, 172, 176)

Phase B bot-failure issues: #172 "Bot stops at gear: no progress in escape", #170 "Bot stops at gear: killed by drown", #176 "Bot stops at ready: killed by drown". All first seen in race 47626280828 (main `d0f47a39`, 8 lanes, 16 bots a lane, from spawn).

## The count

In race 47626280828, 28 of 128 bots ended in an escape-water task: 10 `no-progress` (24,000 ticks in escape), 11 drowned with the note "the cell over the head shut", 2 to drowned mobs, 3 at the cap, and 2 others. Water is the most common general wall.

## Needs

A bot in water under a low roof, or in water one cell deep beside a bank one cell up, gets onto the bank. A bot whose eyes are under water under a shut cell reaches air before its air runs out.

## Risks

- Digging a lid that holds water back floods the shaft (blaze wall 11): never dig one with water over it.
- Jump held at the wrong time bobs the body over a notch's lift window (issue 71).
- The drown guard runs ahead of every task: firing it earlier must not fight a task that walks a flooded route on purpose.

## Done, in world terms

The issue's own snapshots stop no more at this wall: before (main) against after (this branch), 8 or more bots an arm, the new paths counted in the ledger.

## Cause 1: the lift's two needs (issue 172, no progress)

The physics' only lift out of water (`OUT_OF_LIQUID_IMPULSE`, vanilla `travelInFluid`) fires when the body presses into a wall and its box moved 0.6 up (`BANK_PROBE`) is free of solids and of any cell holding fluid (vanilla's `containsAnyLiquid` takes whole cells, not the fluid's height). Two shapes break it. I read them from the stuck snapshots' region files:

- **Lane 0 bot 5** (typecraft, snapshot `stuck-rs-l00-b05`): feet at 37.0 to 37.2 in flowing water at (22, 37, -99), air at y 38, stone at (22, 39, -99). Banks at y 38 one cell west, floor at y 37, two cells of air over it. The lift needs feet at 37.4 or more (box clear of the water's cell 37) and at most 36.6 (box under the stone at 39). No height does both. The escape refused the banks in turn from tick 16,900 to 42,280: `no nearer in 40; refused (21, 38, -101)` and so on.
- **Lane 5 bot 2** (jungle, snapshot `stuck-rs-l05-b06`): feet at 11.04 in water at (-9, 11, 106), open air at y 12 and 13 over it, the bank at (-10, 12, 106). The roof is not the problem here. Issue 71 lets go of jump when the body presses into a wall off the ground with its eyes out. In water one cell deep the feet rest on the floor, 0.4 under the lift's height: jump held on the ground lifts the body one tick off the floor, then it is let go, and the body bobs between 37.0 and 37.2 for good.
- **Lane 4 bot 11** (cold, snapshot `stuck-rs-l04-b11`): a two-high tunnel at (-86, 14, -137), a trickle of flowing water on its floor, stone at (-86, 16, -137), the ledge a cell up. A step up needs a third cell of room over the feet's column.

Lane 0 bot 2 (a drown, #170) spent 1,300 ticks in the first shape at (-132, 16, 175) (water at y 16 and 17, andesite at y 19) before it moved into the aquifer next to it.

**Fix** (`plan::escape`):
- `under_lift`: pressing into the bank off the ground, eyes out, with the feet under the water's top less 0.6, jump stays held. Noted once an escape ("escape: swim up to the lift's height"); the report counts "rise ticks".
- `lift_lid`: stuck, with nothing else in the way, dig the lowest full cell over the feet's own column up to the target's head height. Never one with water over it. Noted "escape: lid over the lift dug at …"; the report counts "lift lids".

## Cause 2: the air rule waits, then digs at a 25-fold slowdown (issues 170, 176)

Ten of the 11 drowned bots began their last escape as "its stairs cut into water" or "trapped in water; cut stairs". The air guard (`end::Plan::drown_guard`, issue 71) fired at 99 air each time: 180 to 260 ticks after the escape began, for most of them. It then dug the cell over the eye with jump held, under water and off the ground: 25 times the dry break time. Stone with a stone pickaxe is about 300 ticks that way, against 100 ticks of air and 200 of drown hits.

**Lane 4 bot 6** (cold, read from lane 4's snapshot): its stairs at (117, 47..52, 28..30) broke into a sealed aquifer with no air over it. The guard dug (117, 49, 28) at 99 air. Air stood at (117, 49, 29), a cell south of its eye, over a water cell its body fits through.

**Fix** (`end::Plan::drown_guard`):
- Outside the End, the eyes in water under a shut cell fires the guard at once, at any air.
- Before any dig, it swims a cell sideways to a side its body fits through with air over it. Noted "air: swim to the air beside at …".
- The End's rule is unchanged: low air only (race 46103123144).

## Cause 3: after the first fix, the dig up is still afloat and still blind to the way back (issues 170, 176)

With cause 2's fix on (race 47653656184, cold, stone_pickaxe snapshot of lane 4), **bot 2** still drowned at gear. Its strip at (4, 14..15, 14 → 10) broke into an aquifer (x 1..5, y 14..19, z 4..10) with stone over all of it at y 20; read with `why` at ticks 20180, 20380 and 20680 (probe 47679703297). The guard fired early at 300 air as cause 2's fix meant it to. With no air on a side one cell up, it dug up: (4, 16, 9), then (4, 18, 9) from 20380 to 20700, 320 ticks for one stone. Then it began (4, 19, 9) and drowned. Two things were wrong:

1. **The jump held through the dig.** The body stayed afloat, so every break was 25 times slower (5 for the water, 5 off the ground). It had a floor a cell under its feet. On the floor the factor is 5: about 60 ticks for stone with a stone pickaxe.
2. **Up was the wrong way.** The pool was sealed, so no dig upward could reach air within a breath. Its own tunnel, with water on the floor and air at head height (4, 15, 10), was one cell down and one cell south. The side rule looks only one cell up beside the eye, so it never saw the tunnel.

**Fix** (`end::Plan::drown_guard`):
- Once the guard fires, with no air straight up (a shut cell over the eye, or water that ends at rock), its first move is `end::nearest_air`: a breadth-first search for the feet through water and air cells joined to the body's own, to a cell with air over it. The search reaches at most 15 cells, and no further than the air left at 20 ticks a cell. It swims there, sinking, rising or going forward. Noted "air: swim back to the air at …". Only cells joined to the body are walked, so each one shows a face: no X-ray.
- A dig up with a floor within two cells lets go of the jump, so the body lands first. Noted "air: dig from the floor, not afloat, at …".
- The swim back runs when the air is short, after a drown hit, under a sealed pool, or once a route has begun. Its reach counts 100 ticks of drown hits past the end of the air: 10 health. Fired early under a shut cell at high air, the guard digs that cell as before. Swimming back at full air undid the escape's own notch in the sim (`water_far_from_any_bank_is_notched_beside_the_body`); a hold-off at high air was also tried, and without the early dig the bot left by the top and walked off west.
- **The after arm on the #176 snapshot** (race 47690306120, e3eec2ff) still drowned 3 of 8, each in a dig the guard held. Bot 1 broke (-65, 63, 156) from the floor, then walked its drop in on the floor with the jump let go until it drowned. Bots 3 and 7 began digs afloat, with no floor in reach, at 266 and 222 air. At 25 times the dry time the digs outlasted the air, and a dig in hand ran before any swim back. Now a dig in hand is let go once its cell is open, or for a way back once the air is short or a hit lands. Afloat with no floor in reach, the swim back goes first at any air. Noted "air: dig over the head let go at …"; test `the_dig_over_the_head_is_let_go_once_its_cell_is_open`. Once a route or a dig is in hand, the guard holds until the eye is out: sinking to the floor leaves the roof two cells up, and dropping the guard there let the walker swim the body back up under it.

## Cause 4: a deep sealed pool, the route dropped halfway and the escape's rise (issue 176)

With cause 3's fix on (race 47701700122, the #176 gear snapshot, 482d0c70), bots 2 and 7 still drowned in one aquifer: water y 31 to 45 over x -66 to -61, z 145 to 153, stone over it at y 46, a cave with air at its floor (y 32 to 33), and a dry cave two blocks of rock west (read with `why`, probe 47707209191). Bot 7's ledger: at 16600 an escape began "trapped in water" on the cave's flooded floor at (-64, 33, 149) and rose 12 cells up the pool. At 16660 the guard fired under the roof at 219 air and began a swim back of 13 cells to (-63, 32, 149), budget 15. Within 100 ticks the route was gone. The budget, (air + 100) / 20 cells, fell a cell every 20 ticks, faster than a body only let sink drifts down. With no route and no roof right over the eye, the guard jumped and let go, and the escape swam the body back up. At 16780, with 102 air, the guard was under the roof again with no route in its budget and dug afloat. The bot drowned at 17180.

**Fix:**
- A route once begun keeps the search's whole reach (15 cells) until the guard lets go. Noted once a route: "air: swim back held past its budget to …".
- A route's step straight down holds the sneak: in water it takes 0.04 a tick off the fall (`LivingEntity.goDownInWater`). Only once centred: a sneak on a floor stops at its edge.
- The water escape, with the eyes under water, no air straight up and a route to air in reach, swims that route and does not rise. Noted "escape: water shut overhead, no rise"; the escape's report counts "shut-overhead ticks". With no air in reach the rise is kept: a shaft under a lid has no other way.

**Bot 2** drowned in the same pool by another door. Its stairs cut into water at the pool's floor; its escape sealed (-64, 34, 150) against a pour from above at 3568. At 3780 the guard, roofed at 278 air, dug that seal out from the floor. The pool came in over the head, the escape rose up it, and at 3940, with 121 air, the guard dug the roof afloat. **Fix:** the guard never digs a shut cell with water over it. The escape's digs already keep this rule (`holds_back_water`). The swim back goes first, then the press to a side. Noted "air: no dig up, water over …"; test `a_shut_cell_holding_a_pool_back_is_not_dug_up_into`.

**After those fixes** (race 47718759350, 214ce38a, the same snapshot): no bot drowned (main 3 of 8). But bot 0 ran escape for 24,000 ticks to `no-progress`. It was under a roof that held a swamp back, and the guard fired early at full air. It swam one cell to air ("air: swim back to the air at …" 1,493 times, "head out of the water" 2,260 times) and let go. Then the escape took the body back under the roof. **Fix (79bed9e8):** the early trigger skips a roof holding water back. Short air or a drown hit still fire the guard, with the swim back first. The seal test checks both. Bot 2 lived but stayed on the flooded floor of bot 7's cave, with banks refused, to `no-progress`. That is a cause-1 wall (no bank in reach), not a drowning.

## Cause 5: boxed under a river bed, no bank, notch or swim to air (issue 172, prewall case)

The reproducing case: race 48169953347's `snapshot-prewall-rs-l00-b00` (seed fresh-127632163573961027), resumed exactly, 1 bot a lane, cap 6,000. It stops 8 of 8 (races 48183115369 and 48188180475, every lane the same). Stairs up from y 12 met the sand bed of a river at y 50 to 53 and were boxed by falling sand (33700 to 33840). The escape dug the sand out of the wall four times (33920 to 34000) and cut (191, 53, 36), and the river's water came down the cut. The escape sealed the cell over the head, (191, 54, 36), with cobblestone, and fallen sand filled the feet's own cell. From 34120 the bot stood in that sand at (191.3, 52.0, 36.5), the head in water. The sunk-to bank (190, 50, 36) is under a sand floor. It was refused, then the trail reads "no bank or notch from (191, 52, 36)" every 20 ticks to the cap, and the body never moved. The `why` grid (probe 48208203176, tick 34400): dirt west, north and south of the feet; sand west, north and south of the head; cobblestone at (192, 52, 36) beside the feet; water from (192, 53, 36) up to the river. Every way out holds water back, so the escape's rule against digging such a cell refused them all. No bank is in reach. A notch needs a dry cell, and the air search walks only water and air, so it found nothing.

**Fix:** with no target after the search, and no swim to air from the feet, the water escape digs a full cell beside the feet if the cell over it is water open straight up to the air (`escape::water_door`), turns to it, and swims up that column (the shut-overhead route or the rise). Holding water back is no bar here: the body is in the water already. At most `MAX_WATER_DOORS` (4) per escape. Each firing is noted "escape: water door dug at …" (the escape's `water_doors` counts them).

## Cause 6: the swim back pressed into a side too low for the box, on a ladder (issue 172, the exact case)

`cases/172-water-ladder`: in a flooded ladder shaft at (96, 10..11, 69), the air guard's route to air was one cell across, to (96, 10, 70) (air over it at (96, 11, 70)), with stone at (96, 12, 70). The body's box is 1.8 high. From feet at 10.97 its top met that stone, and `route_controls` pressed forward into the side. On a ladder a press climbs, so the feet rose to 11.19 into the ladder's cell (96, 11, 69). The route search walks only water and air, so from there it found no route, and the guard dug up at (96, 13, 69) (cobblestone). The body sank, found the route again, and the dig was let go. This flipped every 20 ticks from 31,360, air about 100, to the cap: "no progress for 4800 ticks" in escape (main, probe 48241532007).

**Fix:** a route step across into a cell whose cell two over is shut, with the feet more than `LOW_SIDE_SLACK` (0.15) over its floor (`end::low_side`), is taken from the floor. The jump and the press are let go and the body sinks, then steps across. Noted once a route, "air: sink to the floor before the step to …" (`drown_sinks` counts them). Unit test `low_side_tests::a_side_shut_over_its_head_is_stepped_into_from_the_floor`.

**On the exact case** (probe 48247250702; the case's ledger now carries the planner's notes): it passes ("alive and moving 6000 ticks past the stop", at 41,980), and its status is now `passes`. The sink fired 6 times at (96, 10, 70) from 31,637 to 31,753. After the sixth, the body stepped across at 18 air, swam the tunnel to (96, 10, 75), and the escape ended "out of the water" at 31,860. The air ran low (18) before the step took; no drown hit landed.

## Cause 7: the drown guard dug up into rock with air in reach (issue 176)

Race 48433277383 lane 3 bot 6 (gear, drowned at 40,940; `why` at 40540 to 40700, probe 49057258584): its stairs up toward the surface cut into a flooded cave again and again; at 40,460 the escape found air 15 cells off through the water ("water shut overhead, no rise ... swum to (-67, 33, 414)"), and at 40,498 the body was at (-68.68, 39.19, 415.12) under the cave's roof. The drown guard fired early (the cell over the eye shut, 216 air) and, the air not yet short, searched no route: it dug the stone at (-69, 42, 415), which opened onto more stone at (-69, 43, 415) and filled with water; by 40,650 that cell held cobblestone again (the escape's seal of the cell over the head), the guard dug it again with 115 air, and the bot drowned digging. The same shape on the live arm of #186 (race 49036479786 lane 7): swum up a sea column under ice and drowned digging it.

Fix (`drown_guard`, `EndState::drown_rocks`): a shut cell over the eye with no air over it is a dig that opens on nothing; fired early there, the swim to air is searched first and taken when found (note "air: swim to air, not a dig into rock at", counted). Test `under_rock_with_no_air_over_the_lid_the_guard_swims_to_air_and_digs_nothing` (`crates/plan/tests/drown_rock.rs`). Exact case `cases/176-drown-lift` (rs-l03-b06 cut at 38,400 with today's cutter).

## Tests

- `plan/tests/swim.rs`: `roofed_in_a_flooded_shaft_the_dig_over_the_head_is_done_from_the_floor`, `in_a_sealed_pool_the_tunnel_dug_into_it_is_swum_back_to` (bot 2's layout, scaled down), `the_air_search_walks_only_water_and_air_joined_to_the_feet`, `under_the_roof_of_a_deep_sealed_pool_the_swim_back_is_held_to_the_cave` (the air falling a point a tick under water), `on_the_floor_of_a_deep_sealed_pool_the_escape_swims_to_the_cave_not_up`.
- `plan::escape` unit tests: `a_roof_two_over_the_water_is_the_lifts_lid`, `feet_on_the_floor_of_water_a_cell_deep_are_under_the_lift`.
- `bot/tests/escape.rs`, in the sim: `water_a_cell_deep_under_a_roof_is_climbed_out_of`, `shut_over_the_eye_the_air_beside_is_swum_to`. The ordinary walker climbs out of still source water a cell deep before any trap fires, so the rise is tested on the escape itself: `plan/tests/water_escape.rs`, `flowing_water_a_cell_deep_is_risen_out_of_onto_the_bank` (water at level 3, as lane 5 bot 2 had).

- `plan/tests/water_escape.rs`: `boxed_under_a_river_digs_a_door_into_its_column_and_swims_up` (cause 5, the case's shape), `a_water_door_needs_water_open_to_the_air_over_it`.

## Evidence

**Tests on runners.** Probe 47645768731 ran the new sim tests on main: all three fail (drowned, still trapped, never escaped). Probe 47647302991 ran them on the fix: all pass, with the plan and bot suites. The level-3 test (`flowing_water_a_cell_deep_is_risen_out_of_onto_the_bank`) also passes on main (probe 47647305641). It proves the rise path fires and gets the bot out. It does not reproduce lane 5 bot 2's stall.

**The stuck snapshot.** Race 47648004705 (main) and race 47648007458 (fix) started 8 bots each from `stuck-rs-l00-b05`, cap 6,000. On both arms all 8 leave the water, and no escape fires. A restart clears the escape that held the bot, and the bots walk out downstream. So this snapshot does not stop on main either: it is no reproduction.

**Paired races on the issue race's own lanes.** I raced from `snapshot-stone_pickaxe` of race 47626280828's lanes 0, 5 and 4, just before the iron search that cut into water. Each arm had 8 bots a world, cap 36,000, goal race.

| world | main run | fix run | drowned (main / fix) | "escape still trapped" reports | gear |
|---|---|---|---|---|---|
| typecraft | 47649297392 | 47649300142 | 1 / 0 | 1 / 0 | 3 / 3 |
| jungle | 47649302868 | 47653639244 | 1 / 0 | 8 / 0 | 5 / 2 |
| cold | 47653647616 | 47653656184 | 0 / 1 | 1 / 0 | 2 / 2 |
| **pooled, 24 a side** | | | **2 / 1** | **10 / 0** | **10 / 7** |

- **The new paths fired** on the fix arm: "swim up to the lift's height" 41 times, "lid over the lift dug" 4, "swim to the air beside" 23.
- **No escape ran 2,400 ticks** on the fix arm, against 10 such reports on main. Neither arm had a no-progress ending in escape.
- **The jungle gear drop (5 to 2)** is in bots where no new path fired. Jungle bots 2, 3, 6 and 7 never ran the guard and never noted a rise or a lid. Their code paths are main's, so the drop is the world's chance (two mob deaths and a skeleton among them), not this change.

**The next wall** (cold, fix arm, bot 2): the guard, early at full air, dug up through a column of water, at (4, 16, 9), then (4, 18, 9), then (4, 19, 9). Each dig opened onto more water, and the bot drowned digging under water off the ground. Main's guard digs the same way, only at 99 air. The fix for this belongs in the guard: a way back down the stairs the bot came by, or a seal, instead of a dig into water. It is not done here.

**Cause 5, the #172 prewall case** (race 48169953347's `snapshot-prewall-rs-l00-b00`, seed fresh-127632163573961027, exact resume, 1 bot a lane). Before: `race-fx172-before` (f79a88af, main with the repro-snap race tools). After: `wip-fx172-a` (ac775096, the same tree plus this fix).

| arm | runs | cap | stopped in escape at (191, 52, 36) | escape stalls | water doors dug | at the cap |
|---|---|---|---|---|---|---|
| before | 48214740192, 48222594921 | 6,000 | **8 / 8** | 13 | 0 | all 8 still in the hole |
| after | 48212643631 | 6,000 | 0 / 4 | 0 | 4 | 4 alive: surface y 60 to 69, stairs y 32 |
| after | 48219999988, 48225833935 | 9,000 | **0 / 8** | 0 | 7 | 7 alive and moving at 40,160 to 40,180 (6,000 past the stop at 34,120); 1 dead |

- The new path fired in 11 of the 12 after lanes ("escape: water door dug at (192, 52, 36)", once a lane). The twelfth (48219999988 lane 2) turned its stairs at z 31, never met the box, and swam out on main's paths.
- The dead bot (48225833935 lane 1) dug the door at 34,600, swam up the column to the river at y 63 at night, and was killed there by two zombies at 35,620. That is past this wall: a fight in water at night, not an escape stall. It falls short of "6,000 ticks past the stop alive", so this change is Part of #172.
- Tests: probe 48212639735 on wip-fx172-a, plan suite 1306 of 1306, both new tests pass.
- The issue's exact case `cases/172-water-ladder` (race 48148969598 rs-l01-b01) did not flip with the water door alone (probe 48238904587: stopped at 36,160 in escape). It is cause 6, below.
