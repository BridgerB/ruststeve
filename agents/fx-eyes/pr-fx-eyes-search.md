DRAFT: not READY. The race numbers and the CI run are not in yet (marked PENDING below).

# The stronghold is found by its start stairs and walked to its room; the End kit climbs the bot's own way

Part of the 24-hour push's walls "finding the stronghold" (6% step success) and "entering the End" (2%). Branch `issue-fx-eyes-search`.

## Cause (race 47824376629, Dec 7, c234d257, typecraft's overworld snapshot, 6 lanes of 1 bot, cap 60,000: 6/6 overland, 0/6 stronghold)

Since gen-xray a frame is on record only once a ray from the eye reaches it, so the room is never found from the surface any more and the search at the eyes' fix is the only way in. The fix was right in the four lanes that reached it ((1648, -16), err 2 to 3). Three bots went down to y 28 to 31, 18 to 34 blocks off the fix, a quarter turn each leg, then tunnelled 4 to 11 spiral legs in rock for 18,800 to 22,800 ticks each, every leg noted "0 stone bricks seen exposed". The only bricks this world has shown near the fix are at (1650, 27, -10), the corner of the start stairs' well, under the old `search_y` of 30. Separately, the baseline throw stood 600 ticks at each canopy-blocked spot: lane 0 lost 19,900 ticks to one throw.

## What changed

- **The way down goes through the start stairs' column.** `stronghold::stair_column` is `[stronghold] stair_off` 4 past the fix on both axes; `column_dir` heads each stairs leg for it and on through it. The way down ends at the first stone brick seen under y 53 ("stronghold search: stone bricks seen at ... on the way down"); `search_y` is -20, only the floor under the lowest start.
- **From the jar** (probe 48960800692, javap of the 26.1.2 server jar): `StrongholdStructure.generatePieces` lays `StartPiece` at the chunk's block 2 on both axes, 5 by 11 by 5; `moveBelowSeaLevel(63, -64, random, 10)` puts the structure's top at 52 at the highest.
- **Inside, the corridors are walked.** `corridor_target` floods the walker's own moves from the feet to the nearest seen stone-brick floor 6 or more from every cell already walked from or to; `Plan::stronghold_corridor` walks there, 96 walks at most, ahead of the bricks' tunnel and the wall's breaks. Before, four wall breaks later the search went back to the spiral in rock.
- **A throw's spot moves at once off a canopy or a cliff.** `EyeState::apex_wait` marks a due throw that waits on its drop's column; the spot then moves after 40 ticks, not 600, and `eyes::next_spot` passes over spots whose column is already seen blocked.
- **The hut is now once a night, every night.** `World::day_time` is the time of day, so the `day_time / 24_000` that named the night at three sites (the End kit's `hut_night` and `row_pause_day`, the way home's `hut_night`) was 0 on every night: after a run's first night the hut and the cook were never reset (found by fx-ready). `home::night_of(day_count, day_time)` is the dusk's day, held across midnight until noon the day after. Noon, not fx-nether's 12,000: the dusk's guard begins at 11,342, so a number that turned at 12,000 would turn inside one evening. This changes every run with a second night, the BEFORE arm included: main does not have it.
- **The End kit climbs the bot's own way down.** `stronghold::way_mark` marks the feet every 5 blocks from the search's first step to the room, kept in `eyes.rsw` across a resume; `Plan::end_rules` uses it in place of `[end_kit] way_up` and `way` (one bot's stairs in typecraft) when two or more marks are held. A snapshot without marks keeps the config's way.
- **The room entered on a corridor walk is read.** `Plan::stronghold_arrived`, called where the End kit begins, reads the frames and closes the way ("portal room found", "stronghold way kept"); `stronghold_room` looks at every decision once the search has descended. Found by the closed-loop test below: the kit began in the middle of a corridor walk with no room on record.
- **A grate or a door across a corridor is dug open.** With no corridor floor left to walk to, `corridor_bar` takes the nearest iron bars, iron door or oak door across the way (seen air or nothing seen behind it; a window has seen rock) and `Plan::stronghold_bars` digs it from the floor beside it, 24 at most. Before, the corridor walks ended at the bars, the search broke the corridor's floor and went back to the spiral.
- **The spiral keeps the height the way down ended at** (`StrongholdState::depth`), not `search_y` -20 under the bricks; and once the wall's breaks are spent, a brick within 8 of a broken one is no target again (the sim turned 47 times between that wall and the spiral).
- **The room's standing cell is walked onto.** The last-steps walk went to within 1 of the cell; found from one cell outside the stage's box, the search began that walk of 0 cells every tick (6,617 times in the sim). Its range is 0 to a standing cell.

## Evidence

- **The search in the sim, before and after** (`crates/bot/tests/stronghold_search.rs`: the planner in lockstep on flat ground with the Dec 7 race's layout: a 5 by 5 brick well 2 to 6 past the fix with its top at y 27, a 20-long corridor, the sim's portal room; seed 19, 9,000 ticks). Main 09a986f9's code (probe 49003582158): 6 stairs legs to y 29, then 8 spiral legs, every one "0 stone bricks seen exposed", no room. This branch at 9b70b077 (probe 49005027640): bricks seen at tick 2,104, 6 corridor walks, "portal room found" and "stronghold way kept: 15 marks" at 2,316, the End kit up its own way and on the surface at 3,390, health 20 throughout. One synthetic world and one seed: development evidence, not the race.
- Probe 49005027640 on 9b70b077 (main 09a986f9 merged in): plan lib 159 of 159, overland_stronghold 29 of 29, night_number 1 of 1, clippy clean for plan, bot and results.

- Unit tests on runners: plan 1365 of 1368 on 5d39361b (probe 48962998569); the 3 red were main's own at 2d920ebd (the same 3 failed on main in probe 48961342551) and main has since been fixed (#412). results 87 of 87 (probe 48961520246). bot eyes tests 5 of 5 (probe 48959905941).
- New tests: `the_legs_cross_the_start_stairs_column_all_the_way_down`, `a_leg_that_went_nowhere_turns`, `the_way_down_heads_for_the_start_stairs_column`, `a_brick_seen_on_the_way_down_ends_the_stairs`, `a_corridor_is_walked_a_stretch_at_a_time`, `no_corridor_walk_in_rock`, `a_spot_seen_blocked_is_passed_over`, `the_way_down_is_marked_every_five_blocks_and_never_at_a_jump`, `night_number::two_nights_have_two_numbers_and_each_keeps_its_own_across_midnight`, and the `eyes.rsw` round trip with `way_down`.
- CI 48990018068 on 65363ba1: lint, test, walk, worlds and cases 1 to 3 green; cancelled only by cases (0)'s 50 minute job timeout (main's 188-table-dig case took 37 minutes; #414 has since fixed it on main).
- **A grate in the sim, before and after** (`a_grate_across_the_corridor_is_passed`: the same world with iron bars over the corridor's inside 9 past the well). At 01421277 (probe 49006062747): 2 corridor walks, 4 wall breaks on the corridor's floor, a spiral leg toward y -20, 47 turns at one wall, no room. At f0895e9a (probe 49009974430): "bars opened" twice (ticks 2,221 and 2,277), no wall broken, no spiral leg, the room found, the End kit up over. Development evidence, as above.
- Probe 49011026515 on the final tree a550d0de: every plan test binary, bot (its cases test left to CI) and results green. Probe 49009974430: clippy clean for plan, bot and results.
- CI on the head: green, run 49047685028 on 0bfa6b5b (main 88de4de1 merged in): lint, test 1-3, walk, worlds, cases 0-1, ci-ok. CI 575 (run 49041471928) on a550d0de was green but for cases (0), red only on case 168-arrow-skeleton getting past (main flipped it to passes in #427). 538 was cancelled by me before it started.
- Before (main), request 361, typecraft overworld snapshot lane 0, 8 lanes of 1 bot, cap 72,000: PENDING.
- After (this branch), request 448, the same snapshot, 8 lanes of 1 bot, cap 72,000, revive false: PENDING. Firings to count: "stronghold search: stone bricks seen", "stronghold wall broken", "stronghold corridor walk", "stronghold way kept", "overland throw spot moved".

## What is unverified

- No race has run this code yet; the sim pair above is its only before and after.
- The grate was dug in the sim with iron bars only; an iron door and an oak door are in the rule and have no test. With no corridor floor and no grate left, the wall's breaks can still take the corridor's own floor bricks. The End kit's wood points are typecraft's coordinates (not changed). Silverfish in the room are not in the sim and not addressed here.
- The two race arms differ by the night-number fix too: a second night's hut and cook in the AFTER arm are from that fix, not from the search.
- Doors and iron bars across a corridor stop the corridor flood; only the wall's breaks get past them.
- The own way has no race evidence: typecraft's portal_room snapshot holds no marks, so it needs a bot that goes from the overworld into the room and on.
- The lowest start height (-20) rests on a stronghold being 40 to 50 tall, which is not read from the jar.
- Silverfish in the portal room: not in this PR.
