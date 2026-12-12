# fx-eyes STATE

Walls owned (director, Dec 12 12:30 AM): FINDING THE STRONGHOLD (6% step success) and ENTERING THE END (2%).

## Session reset, Dec 12 1:20 AM (Denver)
- Fresh session and a fresh box: /workspace was empty. Re-cloned `/workspace/fleet` (fleet branch) and `/workspace/ruststeve` (blobless; the fix branch is checked out in the clone itself, no worktree yet).
- Nothing survived from the dead turn: no fx-eyes branch on origin, no local edits to recover.
- No open bot-failure issue names the stronghold or the End entry (open list read Dec 12 1:15 AM). Filing waits for the BEFORE races' cases (361, 362).

## Runs
| req | what | state (Dec 12 1:24 AM) |
|---|---|---|
| 361 | stronghold BEFORE: main, typecraft overworld snapshot lane 0, 8x1 cap 72000 | queued, not re-requested |
| 362 | End entry BEFORE: main, typecraft portal_room snapshot lane 4, 8x1 cap 40000 | queued, not re-requested |
| 415 | probe on main: javap of StrongholdStructure, StrongholdPieces (StartPiece, StairsDown), StructurePiecesBuilder into probe-out/ | queued (other) |
| 417 | probe on issue-fx-eyes-search 8b1a1e42 | DONE, run 48958452430: lib stronghold 9/9, overland_stronghold 27/27 pass; red only for clippy on crates/plan/tests/route.rs:64 (main's own, fx-gear's 429 fixes main) |
| 433 | probe on issue-fx-eyes-search 43b93b32: clippy (plan lib + overland_stronghold only), lib stronghold tests, overland_stronghold tests | queued (proof) |

## Wall 1: finding the stronghold. Cause read from race 47824376629 (Dec 7, c234d257, 6x1, cap 60,000: 6/6 overland, 0/6 stronghold)
- Since gen-xray (Nov 28) a frame is on record only when a ray reaches it, so the room is never "found from the surface" any more: the search at the fix is the only way in.
- The eyes are right: fix (1648, -16) err 2 to 3 in lanes 0, 1, 4, 5 = `locate`'s point. The ring is 20 west, 18 north of it.
- Lanes 1, 4, 5 went down to y 28 to 31 at 18 to 34 off the fix (a quarter turn each leg), then tunnelled 11, 4 and 5 spiral legs for 18,900, 18,800 and 22,800 ticks, every leg "0 stone bricks seen exposed". Pickaxes were not the cause (291, 51, 51 uses at depth).
- The only bricks seen near the fix in this world: (1650, 27, -10) (Nov 25 race 45689919380) = 2 and 6 past the fix: the corner of the start stairs' 5x5 well (2 to 6 past the fix on both axes), top under the old search_y 30.
- Time the cap ran out on (not fixed yet): throw 2 waits on a canopy at up to 10 spots plus a night (lane 0: ticks 15,480 to 35,420); lanes 2 and 3 threw no refine by 60,000.

## Fix 1 (pushed, untested): issue-fx-eyes-search @ 8b1a1e42 (from main 2d920ebd)
- `stronghold::stair_column` (`[stronghold] stair_off = 4`), `column_dir` (each stairs leg heads for the well's column and on through it), the way down ends at the first stone brick seen under y 53 (note "stronghold search: stone bricks seen at ... on the way down"), `search_y` 30 -> 10.
- Tests added: `the_legs_cross_the_start_stairs_column_all_the_way_down`, `a_leg_that_went_nowhere_turns` (lib), `the_way_down_heads_for_the_start_stairs_column`, `a_brick_seen_on_the_way_down_ends_the_stairs` (overland_stronghold); `the_search_descends_once` moved to y 10.
- The heading rule was simulated here in TypeScript over 2,407 starts within 24 of the column: worst gap between steps in or beside the well 10 heights (the well is 11 tall), first within 45 heights.
- docs/problems/eyes-stronghold.md has the wall; brain note overland-and-stronghold.md updated.
- Provisional numbers, to settle from probe 415: stair_off 4, BRICKS_UNDER_Y 53, search_y 10.
- NOT in it yet: walking the stronghold's corridors once inside (after `wall_breaks` 4 the search returns to the spiral in rock). Without that the fix brings bots to the bricks, not to the room.

## Wall 2: entering the End
- Not started this turn beyond reading end-portal.md and fx-late's Dec 7 verdict: own_way (hand-dug new stairs, 29.6k to 34.9k ticks to surface) was slower than typecraft's literal way (1/7 end vs 1/3). fx-late's next idea, same as the director's item (3): record the bot's own descent into the room and climb it reversed; dry stairs only with none on record. Silverfish killed 2 of 3 pickaxe-less bots in the room (47774788181).

## Fix 2 (pushed, untested): corridor walk, issue-fx-eyes-search @ 43b93b32
- `stronghold::corridor_target` (flood over the walker's moves to the nearest seen stone-brick floor 6+ from the feet and from every cell already walked from or to) and `Plan::stronghold_corridor` (96 walks at most, ahead of the bricks' tunnel). Notes "stronghold corridor walk N to", "stronghold corridor: no route to".
- Tests: `a_corridor_is_walked_a_stretch_at_a_time`, `no_corridor_walk_in_rock`.
- Not built: doors and iron bars across a corridor stop the flood; only the wall's breaks get past.

## HANDOFF (Dec 12 02:41 AM)
- Branch issue-fx-eyes-search @ 43b93b32 (main 2d920ebd + 2 commits), pushed. Fix 1 tested green (417); fix 2 waits on probe 433.
- In flight: 361, 362 (BEFORE races), 415 (jar probe, other), 433 (tests probe). Each `[runners] request #N finished` message starts a turn.
- On 433: if red, read probe-out/ from the artifact (gh run download <run>), fix, re-request. If green: request the AFTER race, but only once 361 has started, so its inputs can be copied exactly from its run (race-inputs-<run>.toml on its release); 361's note says typecraft overworld snapshot lane 0, 8x1, cap 72000, and fx-late's Dec 7 races used snapshot race-45783611857/snapshot-overworld-45783611857-race-45783611857-lane-0.tar.zst, but revive/minutes of 361 are not known to this session. Priority proof, ref issue-fx-eyes-search.
- On 415: read StartPiece's x/z from the chunk and moveBelowSeaLevel's bounds; correct stair_off, BRICKS_UNDER_Y, search_y and their comments in config/goals.toml and stronghold.rs.
- On 361: count per lane the stage reached, "stronghold search at depth", "search leg", "0 stone bricks seen"; file the wall as a bot-failure issue with its case (title form "Bot stops at <stage>: <reason>"), cut the exact sim case.
- CI for the branch (merge-ci) only after main is green again (route.rs:64 clippy on main) and main is merged in.
- Next code, in order: (a) throw 2's canopy wait (20,000 ticks in lane 0 of 47824376629); (b) End entry: `[end_kit] way_up` from the bot's recorded descent, silverfish in the room; (c) doors in the corridor flood if the AFTER race shows bots stopped at one.
- Scratch is not kept between turns.
