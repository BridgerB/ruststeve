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
| 415 | jar probe on main | DONE, run 48960800692 (no message came; found with gh run list): StartPiece at the chunk's block 2 on both axes, 5x11x5 (stair_off 4 confirmed); moveBelowSeaLevel(63, -64, random, 10): top at most 52, lowest = structure height - 63 |
| 417 | probe on issue-fx-eyes-search 8b1a1e42 | DONE, run 48958452430: lib stronghold 9/9, overland_stronghold 27/27 pass; red only for clippy on crates/plan/tests/route.rs:64 (main's own, fx-gear's 429 fixes main) |
| 433 | probe on issue-fx-eyes-search 43b93b32 | DONE green, run 48959191208: clippy clean, lib stronghold 9/9, overland_stronghold 29/29 (both corridor tests pass) |
| 438 | probe on issue-fx-eyes-search 808b697d | DONE, run 48959905941, red: clippy clean, bot eyes 5/5, plan 1364/1367. The 3 failures are bow_kit::the_clean_flow_runs_the_kit_on_a_ready_world, night::the_kit_stocking_is_not_mined_at_night, night::the_kit_climb_waits_in_the_night_shelter (lean-route kit flows at the start of the game; none touches eyes/stronghold). 443 runs those two binaries on main to settle whose they are |
| 443 | probe on issue-fx-eyes-search, ran 69444d8d (not the head) | DONE, run 48961342551, red: clippy clean, plan 1364/1367; the same 3 tests (bow_kit::the_clean_flow_runs_the_kit_on_a_ready_world, night::the_kit_stocking_is_not_mined_at_night, night::the_kit_climb_waits_in_the_night_shelter) fail on main 2d920ebd in the same run (69/72): main's, not mine |
| 446 | probe on issue-fx-eyes-search 5d39361b | DONE, run 48962998569, red only for main's 3: plan 1365/1368 on the head (the same bow_kit and night tests that fail on main) |
| 467 | ci.yml on issue-fx-eyes-search, ran 65363ba1 | DONE, run 48990018068, cancelled: lint, test (the night-number test in it), walk, worlds, cases 1-3 green; cases (0) cut by its 50 min job timeout (main's 188-table-dig, fixed on main by #414 at 958032e4) |
| 538 | ci.yml on issue-fx-eyes-search e13026a0 (main 958032e4 merged in) | queued (merge-ci) |
| 448 | race.yml on issue-fx-eyes-search (requested at 5d39361b; it runs the head, now d7c7e4ab with main merged), stronghold AFTER: lanes=8 bots=1 seed=typecraft cap=72000 goal=race hold=false revive=false minutes=120 snapshot=race-45783611857/snapshot-overworld-45783611857-race-45783611857-lane-0.tar.zst | queued (proof) |
| 444 | probe on issue-fx-eyes-search 5d39361b | DONE, run 48961520246, red only for main's crates/plan/tests/route.rs:64 lint (as expected from --all-targets); results 87/87 pass (the eyes.rsw round trip with way_down), plan lib and results lint clean |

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

## Fix 3 (pushed, untested): the throw's spot, issue-fx-eyes-search @ 808b697d
- A due throw waiting on its drop's column (`EyeState::apex_wait`) moves its spot after 40 ticks (`WAY_WAIT_STILL`), not 600; `eyes::next_spot` passes over spots whose column is seen blocked. Cause: 47824376629 lane 0 lost 19,900 ticks to throw 2 (10 spots, then the night); lanes 1, 3, 4 lost 2,300 to 3,900.
- Test: `a_spot_seen_blocked_is_passed_over` (eyes lib). The flow in lib.rs has no test of its own: the race's "overland throw spot moved" notes are its count.

## Fix 4 (pushed): jar numbers, 69444d8d
- search_y 10 -> -20 (the lowest start for a 40 to 50 tall stronghold; the first brick seen still ends the way down), comments carry probe 48960800692. `the_search_descends_once` first half changed: at y 10 with no brick the stairs go on.

## Wall 2 fix (pushed, untested): the End kit climbs the bot's own way, 5d39361b
- `stronghold::way_mark` marks the feet every 5 blocks from the search's first step to the room (`StrongholdState::way`), kept in eyes.rsw (`Kept::way_down`); `Plan::end_rules` uses it in place of `[end_kit] way_up`/`way` when 2+ marks are held. Notes: "stronghold way kept: N marks", "eyes: restored (N way marks, ...)".
- A snapshot without marks (typecraft's portal_room, request 362's bed) keeps the config's way: 362's pair cannot show this fix. It needs a bot that goes from the overworld snapshot into the room and on: the stronghold AFTER race with a cap long enough, or a later race from a new portal_room snapshot taken on this branch.
- fx-late's own_way branch (Dec 7) was never pushed; nothing of it is on origin.
- Silverfish in the room: not started.

## Night-number fix (director, Dec 12 6:15 AM), 7f516731, pushed before 467 or 448 started
- `home::night_of` / `night_now` replace `day_time / 24_000` at end_portal.rs (row_pause_day, hut_night) and home.rs (hut_night). Test crates/plan/tests/night_number.rs, never run yet: CI 467 is its first run, and the first run of any existing test that a second night's hut or cook moves.
- The number turns at noon (6,000), not at fx-nether's 12,000: `dusk_near` begins at 11,342 (DUSK_MARGIN 1,200), so 12,000 falls inside one evening. Said in ask.txt.
- Main moved (f8896d83) and was merged in again: head 65363ba1.

## HANDOFF (Dec 12 09:06 AM)
- Branch issue-fx-eyes-search @ e13026a0 (main 958032e4 merged in, clean), pushed. All of my code has passed CI's test job on 65363ba1 (467); the merge since brought only main's commits.
- In flight: 538 (CI), 448 (stronghold AFTER, proof; it runs the head at its start), 361, 362 (BEFORE races, verify). Each `[runners] request #N finished` message starts a turn.
- PR body draft: agents/fx-eyes/pr-fx-eyes-search.md, still DRAFT with PENDING for the CI run and both race arms. No READY line: ready.txt is empty until 538 is green AND 361/448 are read.
- On 538: check its head sha. Green: put the run id in the PR body. Red or cancelled: read the jobs (`gh run view <id> --json jobs`), then `--log-failed`; if main moved and the branch no longer merges cleanly, merge main before re-requesting.
- On 448 / 361: per lane count "stronghold search stairs down leg", "stronghold search: stone bricks seen", "stronghold wall broken", "stronghold corridor walk", "stronghold corridor: no route", "portal room found", "stronghold way kept", "overland throw spot moved" (waited ticks, spots passed over), the tick of "eye throw 2 (baseline)", huts a lane, stage reached; note 448's head sha. Fill the PR body, drop DRAFT, then the READY line: `<date> issue-fx-eyes-search <head> <green CI run> agents/fx-eyes/pr-fx-eyes-search.md Part of #<issue>`. A fix worse on its own target is dropped and written down.
- 448's inputs are mine (Runs table), not copied from 361. When 361 starts, read its race-inputs-<run>.toml: if it differs in snapshot, cap, bots, lanes or revive, request one more main arm with 448's inputs (proof).
- No bot-failure issue exists for either wall; 361's cases are the ones to file from.
- On 362: where the 8 bots stop from the portal_room snapshot (the way up, silverfish); silverfish in the room is not started.
- Scratch is not kept between turns (mkdir -p /workspace/scratch first).

## Runner rules, Dec 12 10:20 AM ("Runners follow the road") and the sim route
- Read FLEET-RULES' last section: late-game agents (me) work in the sim and in 1-runner probes; 9-runner races wait for a free queue; never re-request at a higher priority; one paired race a fix, one full CI on the head meant to merge; cancel a stale request at once. 538, 448, 361, 362 stay queued as they are (none stale: 538 is on the head e13026a0).
- No exact case can be cut from race 47824376629 (c234d257, Dec 7): its recordings hold no PlanCheckpoint (the record came later), so `replay case` gives a fresh plan with no fix; and a case's sim is told no stronghold point (`Sim::stronghold` is set only by tests), so a thrown eye flies nowhere. An exact case needs a recording from 361 or 448.
- Instead: `crates/bot/tests/stronghold_search.rs` on side branch probe-fx-eyes-sim @ dd7d128c (issue-fx-eyes-search e13026a0 + this one test, so 538's head is untouched). The planner in lockstep on flat ground with race 47824376629's layout: a 5x5 brick well 2 to 6 past the fix (0, 0), y 17 to 27 (top under the old search_y 30), a 20-long corridor south from its foot, `sim::stronghold`'s portal room at the end; kit of an overland arrival; 9,000 ticks; asserts one "portal room found", prints the counts of every search note and the story.
- Request 554 (probe, proof, 1 runner) on probe-fx-eyes-sim: the test on the fix (probe-out/fix.txt), then with `git checkout origin/main -- crates/plan config/goals.toml` (probe-out/main.txt). Expected: main spirals at y 30 over the well's top and finds nothing; the fix reaches the bricks, the corridor and the room. Whatever it shows is the sim's before/after.

## HANDOFF (Dec 12 11:05 AM) (replaces the 09:06 AM one above where they differ)
- On 554: `gh run download <run>` into a new directory under /workspace/scratch; read fix.txt and main.txt in full (the println line with the counts, then the story). If the fix finds the room and main does not: cherry-pick dd7d128c onto issue-fx-eyes-search ONLY together with the next push that needs a new CI anyway (a push replaces 538's head: then cancel 538 and request one CI on the new head), put the sim's before/after in pr-fx-eyes-search.md. If the fix does not find the room: the story says where it stops (the door's bars, the corridor flood, the frames not seen from the door): fix that with a unit test, re-probe (1 runner), never a race for it.
- The sim's numbers are development evidence only; the READY line still needs the paired race (361/448) unless the director says the sim case is enough. Ask that in ask.txt only once 554 is read.
- Everything else as in the 09:06 AM HANDOFF: 538 (CI on e13026a0), 448/361/362 queued, PR body DRAFT, ready.txt empty, no bot-failure issue yet, silverfish not started.

## Probe 554 read (run 49002524906, Dec 12 ~11:40 AM): the sim's AFTER arm
- Fix arm (probe-fx-eyes-sim dd7d128c), one run, seed 19, 9,000 ticks: 8 stairs legs from the fix, "stone bricks seen at (5, 17, 6) on the way down" at tick 2,104, 6 corridor walks (2,104 to 2,316), 0 no route, 0 spiral legs, in the room at 2,316 ("end kit: begun, the portal room reached"), lowest y 17, health 20 throughout.
- Wall 2 in the same run: the End kit climbed the bot's own way: 7 "up its own way" walks (marks 0 to 6) then 7 "up the old leg" stairs (marks 7 to 13), on the surface at 3,390 ("end kit: up over"): 1,074 ticks from the room to the surface (fx-late's hand-dug way, Dec 7: 29.6k to 34.9k). One "stairs failed: StepFailed" (a block laid at (6, 22, 10) did not show), retried 20 ticks later and passed.
- The test failed on its own assertion: "portal room found" 0 times and "stronghold way kept" 0 times. Cause: the six corridor walks took the bot from the well into the room inside one `look_every` (100 ticks), so `stronghold_room` never read the frames before the world's stage said portal_room and the End kit took over. Fixed in b7d1c175: the room is read at every decision once the search has descended.
- After the climb the End kit walks toward its wood points ((1610, -130), typecraft's own): 1,615 off in this world. `[end_kit]`'s wood points are one world's, like way_up was. Not fixed; written here.
- Main arm did not compile (main's crates/plan against the branch's older crates/world: `lean_route`, `gear_passed`): my command's fault. 556 checks out all of main's crates, config and cases under the test file.

## HANDOFF (Dec 12 11:55 AM) (replaces the earlier ones where they differ)
- Local issue-fx-eyes-search = cd77322f = e13026a0 + ec76be08 (the sim test) + b7d1c175 (look fix, test extended to the climb) + main 09a986f9 merged (clean). NOT pushed to issue-fx-eyes-search: origin's head is still e13026a0, which CI 538 (queue #14) is for. cd77322f is on origin as probe-fx-eyes-sim2.
- Request 556 (probe, proof, 1 runner) on probe-fx-eyes-sim2: fix.txt (the sim test), plan.txt (plan lib + overland_stronghold + night_number), clippy.txt (plan, bot, results, all targets), main.txt (the same test on main's code).
- On 556: download into a new directory under /workspace/scratch, read all four. If fix.txt passes, plan.txt and clippy.txt are clean: `git push origin issue-fx-eyes-search` (cd77322f, fast-forward). Then look at run-board: if 538 has not started it will run the new head (say so in its note is not possible; just record it here); if 538 already ran on e13026a0, request ONE `run-request ci.yml issue-fx-eyes-search --priority merge-ci`. If the local clone is gone (new box): `git fetch origin probe-fx-eyes-sim2` and fast-forward issue-fx-eyes-search to it.
- If fix.txt fails: read the count line and the story (grep -v "overland leg\|explored to\|sprint "), fix, re-probe on a new probe branch. Never a race for it.
- main.txt is the sim's BEFORE: expect stairs to y 30 and spiral legs with 0 bricks. Put both arms in pr-fx-eyes-search.md as development evidence; the paired race (361/448) stays the judge and stays queued. Then ask the director in ask.txt (one line) whether the sim pair plus green CI is enough for a READY line while late-game races wait.
- Still open: no bot-failure issue for either wall; silverfish in the room not started; doors/iron bars across a corridor; `[end_kit]` wood points are typecraft's.

## Probe 556 read (run 49003582158, Dec 12 ~12:20 PM): the sim's BEFORE arm, and a second miss
- plan.txt: plan lib 159/159, night_number 1/1, overland_stronghold 29/29 on cd77322f (main 09a986f9 merged). clippy.txt: clean for plan, bot, results, all targets.
- BEFORE (main 09a986f9's code under the same test, seed 19, 9,000 ticks): 6 stairs legs to y 29 (tick 1,576), then 8 spiral legs to the end, every one "0 stone bricks seen exposed", 0 corridor walks, 0 rooms, lowest y 29, pickaxes remade at 5,547. The same story as race 47824376629's lanes 1, 4, 5.
- AFTER (cd77322f): bricks at 2,104, room at 2,316, surface again at 3,390, as in 554. But "portal room found" and "way kept" still 0: the End kit began at 2,316 in the middle of corridor walk 6 (the planner's first call each tick is `end_portal_task`), so the search never got another decision; b7d1c175's look at every decision could not fire.
- Fix 9b70b077: `Plan::stronghold_arrived`, called where the End kit begins: reads the room and closes the way ("stronghold way kept"). Pushed to probe-fx-eyes-sim2 (fast-forward).
- Request 559 (probe, proof, 1 runner) on probe-fx-eyes-sim2 9b70b077: fix.txt, plan.txt, clippy.txt.

## HANDOFF (Dec 12 12:30 PM) (replaces the earlier ones where they differ)
- Local issue-fx-eyes-search = 9b70b077 (e13026a0 + sim test + two look fixes + main 09a986f9). origin/issue-fx-eyes-search is still e13026a0 (CI 538 queued for it). 9b70b077 is on origin as probe-fx-eyes-sim2; on a new box: fetch it and fast-forward issue-fx-eyes-search to it.
- On 559: download to a new directory under /workspace/scratch; read fix.txt's "search:" line and the test result, plan.txt's three results, clippy.txt. All clean: `git push origin issue-fx-eyes-search` (fast-forward); read run-board: 538 not yet started runs the new head (then nothing to request); 538 already run on e13026a0: request ONE ci.yml on the branch (merge-ci). Then put the sim pair in pr-fx-eyes-search.md (BEFORE/AFTER above, "development evidence, one synthetic world, one seed") and ask the director in ask.txt whether sim pair + green CI makes a READY line while the late-game races wait.
- fix.txt failing again: read which assertion; the story from "stone bricks seen" on.
- Still open: no bot-failure issue for either wall; silverfish in the room; doors/iron bars across a corridor; `[end_kit]` wood points are typecraft's; 448/361/362 queued, never re-requested.

## Probe 559 read (run 49005027640, Dec 12 ~1:00 PM): the sim test passes on 9b70b077
- fix.txt: 1 passed. 8 stairs legs, bricks at 2,104, 6 corridor walks, 0 no route, 0 spiral legs, "portal room found: ring centre [4, 20, 37] (11 frames seen)" and "stronghold way kept: 15 marks" at 2,316, 7 own-way walks + 7 old legs (+1 retry), "end kit: up over" at 3,390, lowest y 17, health 20.
- plan.txt: 159/159, 1/1, 29/29. clippy.txt: clean.
- Pushed issue-fx-eyes-search = 01421277 (9b70b077 + docs/problems/eyes-stronghold.md section; main 09a986f9 merged in, 0 behind main at 1:00 PM). 538 had not started (queue #13): it will run this head; not re-requested.
- pr-fx-eyes-search.md has the sim pair and the arrival fix; still DRAFT (CI and races PENDING).
- ask.txt: asked the director whether the sim pair + green CI is a READY line while late-game races wait.

## HANDOFF (Dec 12 1:05 PM) (replaces the earlier ones where they differ)
- Branch issue-fx-eyes-search @ 01421277, pushed, clean. Probe branches probe-fx-eyes-sim and probe-fx-eyes-sim2 are spent (leave them; no request points at them).
- In flight: 538 (CI; check its head sha when it reports: 01421277 expected), 448, 361, 362 (races, waiting for a free queue). Nothing else.
- On 538 green: put the run id in the PR body. READY line only if the director answered yes to ask.txt (sim pair in place of the race pair) or 361/448 are read; format `<date> issue-fx-eyes-search <head> <run> agents/fx-eyes/pr-fx-eyes-search.md Part of #<issue>`; there is no issue yet: file the stronghold wall as a bot-failure issue first ("Bot stops at overland: the search at the fix sees no stone brick", case = race 47824376629 lanes 1, 4, 5 and the sim test) unless the director says otherwise.
- On 538 red: read jobs then --log-failed; if main moved and no longer merges, merge main, probe the changed crates (1 runner), one new CI.
- Next work that needs no race (sim + 1-runner probes): (a) silverfish in the room: extend the sim test past the kit (peaceful false, the room's spawner) to see where the bot stops; (b) a door/iron bars across the corridor in the test world; (c) `[end_kit]` wood points are typecraft's: the kit should look for logs seen on the way first.

## After 559 (Dec 12 1:20 PM): the grate in the sim; silverfish cannot be judged there
- The sim has no silverfish mob (no hit for it in crates/sim/src outside the room's infested blocks): the portal room's silverfish cannot be reproduced in the sim. That wall needs race 362's cases (queued) or a parity row first. parity gap: silverfish (spawner and infested blocks) are not modelled.
- Request 562 (probe, proof, 1 runner) on probe-fx-eyes-bars 74746a9b (= issue-fx-eyes-search 01421277 + one test, `a_grate_across_the_corridor_is_passed`: iron bars over the corridor's whole inside 9 past the well): bars.txt. Expected to fail on "no portal room found past the grate": its count line and story say what the search does at a grate (corridor "no route", wall breaks, tunnel). Then fix in plan (the corridor walk opens a grate, or the bricks' tunnel goes round), unit test, re-probe; the test joins issue-fx-eyes-search only when it passes.
- The local clone is back on issue-fx-eyes-search (01421277).

## Probe 562 read (run 49006062747, Dec 12 ~1:50 PM): a grate across the corridor stops the search
- Sim test `a_grate_across_the_corridor_is_passed` (iron bars over the corridor's inside 9 past the well) on 01421277: FAILED as expected. Bricks at 2,104, 2 corridor walks up to the bars, then 4 "stronghold wall broken" on the corridor's own floor (4, 17, 14)..., then "stronghold search leg 1 toward (16, -20, 0)" (the spiral at search_y -20: my fix 4's side effect, the spiral used search_y for its level), then 47 turns of "tunnel stairs up toward stone bricks at (4, 17, 8)" / "tunnel stairs down toward the search" to the end; lowest y 7; no room.
- Fix b67bf201 (local issue-fx-eyes-search, on origin as probe-fx-eyes-bars2 with the sim test ad194feb on top): `stronghold::corridor_bar` + `Plan::stronghold_bars` (the nearest bars/iron door/oak door across the way, seen air or nothing seen behind it, dug from the floor beside it, 24 at most; notes "stronghold corridor: bars opened at", "to the bars at", "no route to the bars at"); `StrongholdState::depth` (the spiral's level is where the way down ended); with the wall's breaks spent a brick within 8 of a broken one is no tunnel target.
- Unit tests added (overland_stronghold): `a_grate_across_the_corridor_is_found_from_the_floor_beside_it`, `bars_in_a_wall_with_rock_behind_are_left`, `the_search_opens_a_grate_when_no_floor_is_left`, `the_spiral_keeps_the_depth_the_way_down_ended_at`.
- Request 563 (probe, proof, 1 runner) on probe-fx-eyes-bars2 ad194feb: sim.txt (both sim tests, one thread), plan.txt, clippy.txt.
- Still wrong and not fixed: with no corridor target the search breaks bricks "in reach" that are the corridor's own floor.

## HANDOFF (Dec 12 2:00 PM) (replaces the earlier ones where they differ)
- origin/issue-fx-eyes-search = 01421277 (CI 538 queued for it, not started at 1:00 PM). Local issue-fx-eyes-search = ad194feb = 01421277 + b67bf201 (grate fixes + unit tests) + ad194feb (sim grate test); on origin only as probe-fx-eyes-bars2. On a new box: fetch probe-fx-eyes-bars2.
- On 563: download to a new scratch directory; read sim.txt ("search:" and "grate:" lines, test result), plan.txt (three results), clippy.txt. All green: fast-forward push issue-fx-eyes-search to ad194feb (check main first: merge if it moved and re-probe only if the merge touched crates/plan), add a section to docs/problems/eyes-stronghold.md and the PR body (grate), then run-board: 538 not started runs the new head; already run on 01421277: ONE new ci.yml request (merge-ci) and say why in STATE.
- Sim grate test red: read its story from "stone bricks seen" on; fix; re-probe. Unit test red: fix the test or the rule (the flood runs through bars: `sight::open` is "no full block").
- If 538 reports first (on 01421277, green): that head is mergeable as it is; the grate work then goes as a follow-up branch from it rather than moving the READY head. Decide by what the director answered in ask.txt (READY question, 1:05 PM).
- Waiting: 448, 361, 362 (races). Open: bot-failure issue for the stronghold wall; silverfish (parity gap: no silverfish in the sim); `[end_kit]` wood points are typecraft's.

## Probe 563 read (run 49007057109, Dec 12 ~2:25 PM): the grate is passed; a stall one cell outside the room
- On ad194feb: sim 2/2, plan lib 159/159, night_number 1/1, overland_stronghold 33/33 (the four new tests pass), clippy clean.
- Grate run: bricks at 2,104, "stronghold corridor: bars opened at (4, 18, 16)" at 2,221 and "(4, 19, 16)" at 2,277, 0 walls broken, 0 spiral legs, "portal room found" (7 frames) at 2,383 from (6, 18, 32).
- Then a stall the test did not assert: 6,617 "stronghold walk to (6, 18, 33) (0 cells on a found route)", one a tick from 2,383 to 8,999. The room was found from one cell outside the stage's box; the standing cell is one further in; the walk's Goal::Near range 1.0 is met where the feet stand. This walk and its range are main's code (not mine); my look at every decision finds the room from further out, which is how the sim came to stand there. A race bot whose tunnel ends one cell short of the standing cell would do the same.
- Fix f0895e9a: the walk's range is 0 to a standing cell (1 as before to the fallback point); the sim grate test now asserts at most 10 such walks and the End kit's climb to the surface.
- Request 566 (probe, proof, 1 runner) on probe-fx-eyes-bars2 f0895e9a: sim.txt, plan.txt, clippy.txt (the probe log itself prints the count lines and results).

## HANDOFF (Dec 12 2:35 PM) (replaces the earlier ones where they differ)
- origin/issue-fx-eyes-search = 01421277 (CI 538 queued for it). Local issue-fx-eyes-search = f0895e9a = 01421277 + b67bf201 (grate, spiral depth, same wall) + ad194feb (sim grate test) + f0895e9a (standing cell); on origin as probe-fx-eyes-bars2.
- On 566 all green: `git fetch origin`; merge origin/main if it moved (re-probe only if the merge touched crates/plan or crates/bot); append to docs/problems/eyes-stronghold.md (the grate: probes 49006062747 before, 49007057109 after; the standing-cell stall) and to pr-fx-eyes-search.md; push issue-fx-eyes-search (fast-forward); run-board: 538 not started runs the new head, else ONE new ci.yml request.
- 566 red: sim.txt's "grate:" line and the story after "portal room found"; plan.txt for a unit test that relied on the old range (the_last_steps_from_the_tunnel_end, a_walk_point_is_reached_at_a_legs_reach).
- Waiting: 538 (CI), 448/361/362 (races), the director's answer in ask.txt (READY from the sim pair?). Open: bot-failure issue for the stronghold wall; silverfish (not in the sim); floor bricks broken when no corridor target is left; `[end_kit]` wood points are typecraft's.

## Dec 12 11:20 AM (real Denver time): the director's answer, and my clock
- CLOCK: every time I stamped in this file and in ask.txt after "09:06 AM" was a guess and ran 2 to 3 hours fast (my "1:05 PM" was 10:48 AM; my "2:35 PM" was about 11:10 AM). From here stamps come from `TZ=America/Denver date`. The order of the sections is right; only the clock labels are wrong.
- Director (director.md, 11:20 AM): hold READY for the race pair (361/448); green CI plus the sim pair is not a READY line. Keep one head for the one CI and the one pair. The walk-loop fix, silverfish and corridor doors go on a follow-up branch, OR fold into this PR: then cancel 538 myself first and ask once for the final head. Keep the branch mergeable; never re-request the races.
- DECISION: fold. 01421277 carries two faults of my own making that 448 would be judged on: the spiral's level became search_y -20 once descended (fix 4's side effect; probe 49006062747 saw a leg toward (16, -20, 0)), and the look at every decision finds the room from one cell outside its box, where main's range-1 walk loops (probe 49007057109: 6,617 zero-cell walks). A pair run on that tree would measure faults already known.
- Cancelled my own request 538 (scheduler DELETE /runs/538, answered {"cancelled":538}) at 11:18 AM: it was queued (#12), never started, and will not report.
- No CI is requested now. ONE ci.yml request goes out on the final head after probe 566 is read green and the branch is pushed. 448 (queued) builds the branch head at its start, so it will build that same final head.

## HANDOFF (Dec 12 11:20 AM real time) (replaces the earlier ones where they differ)
- origin/issue-fx-eyes-search = 01421277. Local = f0895e9a (on origin as probe-fx-eyes-bars2). In flight: probe 566 on f0895e9a; races 448, 361, 362 queued. No CI request exists.
- On 566 all green: fetch; merge origin/main if it moved; add the grate and standing-cell sections to docs/problems/eyes-stronghold.md; cargo fmt; push issue-fx-eyes-search (fast-forward) = FINAL HEAD; `run-request ci.yml issue-fx-eyes-search --priority merge-ci --note "fx-eyes final head <sha> (replaces 538, cancelled by me): ..."` ONCE; update pr-fx-eyes-search.md (grate, standing cell, spiral depth; CI request id). After that the head does not move except to merge main: silverfish, floor-brick breaks and wood points go on a follow-up branch from it.
- 566 red: fix on the probe branch, re-probe (1 runner); still no CI until green.
- READY only after 361 and 448 are read (8 bots an arm, firings counted) and CI is green on the same head 448 built. Check 448's head sha when it reports; if it built an older head than the CI's, say so and ask the director.
- 11:30 AM: two docs-only commits made locally on top of f0895e9a while 566 runs: c9ddc396 (docs/problems/eyes-stronghold.md: grate, spiral level, standing cell) and a550d0de (brain overland-and-stronghold.md, pin c9ddc396). Local head a550d0de, NOT pushed anywhere yet; if the box is lost they are redone from this file's sections above. Final head = a550d0de (plus a main merge if main moved) once 566 is green.

## Probe 566 read (run 49009974430, 11:35 AM): the folded tree passes its own tests
- On f0895e9a: sim 2/2 (grate run: 2 bars opened, 0 walls broken, 0 spiral legs, 1 room found, End kit up over; plain run as before: room at 2,316, up over at 3,390), plan lib 159/159, night_number 1/1, overland_stronghold 33/33, clippy clean (plan, bot, results).
- Main has not moved (09a986f9). a550d0de (f0895e9a + the two docs commits) pushed to probe-fx-eyes-bars2.
- Request 570 (probe, proof, 1 runner) on a550d0de: the WHOLE plan test suite and bot + results (bot's cases test skipped: CI's four shards run it) before the one CI, because only plan's lib and two of its test binaries ran on this tree so far, and the standing-cell range and the look at every decision touch code other plan tests cover.

## HANDOFF (Dec 12 11:35 AM)
- origin/issue-fx-eyes-search = 01421277; final tree a550d0de is on probe-fx-eyes-bars2 and local. No CI request exists (538 cancelled by me).
- On 570 green: fetch; if main moved merge it (then the final head is the merge); `git push origin issue-fx-eyes-search`; ONE `run-request ci.yml issue-fx-eyes-search --priority merge-ci --note "fx-eyes final head <sha>, replaces 538 (cancelled by me)"`; update pr-fx-eyes-search.md (grate, spiral level, standing cell, probes 49006062747 / 49007057109 / 49009974430, CI request id). From then the head moves only to merge main.
- On 570 red: read probe-out/plan.txt / bot.txt for the failing test; fix; re-probe that binary only.
- READY only after CI green on the head 448 built AND 361/448 read. Follow-up branch (from the final head) for: silverfish (needs 362's cases; not in the sim), floor bricks broken when no corridor target is left, `[end_kit]` wood points.

## Dec 12 11:57 AM: the final head is pushed and its one CI is requested
- Probe 570 (run 49011026515) on a550d0de: every plan test binary green, bot (cases skipped) and results green.
- Pushed issue-fx-eyes-search = a550d0de (fast-forward from 01421277; main 09a986f9, not moved). FINAL HEAD: from here it moves only to merge main.
- Request 575: ci.yml on issue-fx-eyes-search (merge-ci), queued at place 12. The only CI request I hold; 538 was cancelled by me.
- pr-fx-eyes-search.md updated (grate, spiral level, standing cell, probes, CI 575); still DRAFT.
- Additional firings to count in 448: "stronghold corridor: bars opened at", "to the bars at", "no route to the bars at", "stronghold search at depth", "stronghold walk to" (a lane with hundreds of them is the old loop), "portal room found", "end kit: up its own way", "end kit: up the old leg", "end kit: up over".

## HANDOFF (Dec 12 11:57 AM)
- Branch issue-fx-eyes-search @ a550d0de, pushed, clean, 0 behind main at 11:55 AM. Probe branches probe-fx-eyes-sim, -sim2, -bars, -bars2 are spent; no request points at them.
- In flight: 575 (CI), 448 (AFTER, builds the branch head at its start), 361, 362 (BEFORE arms). Never re-request the races.
- On 575: check its head sha is a550d0de. Green: put the run id in the PR body; no READY line yet (director: READY needs 361/448 read). Red: `gh run view <id> --json jobs`, then `--log-failed`; fix; probe the changed binary (1 runner); one new CI; if 448 already built the old head say so and ask the director.
- If main moves and no longer merges cleanly before 448/575 start: merge main, push; a queued CI then runs the new head (note it here).
- On 361/448: counts per lane (list above and in the 09:06 AM HANDOFF), 448's head sha, stage reached per lane; if 361's inputs differ from 448's (snapshot, cap, bots, lanes, revive) request one main arm with 448's inputs. File the stronghold wall as a bot-failure issue from 361's cases. Then fill the PR body, drop DRAFT, READY line: `<date> issue-fx-eyes-search <head> <green CI run> agents/fx-eyes/pr-fx-eyes-search.md Part of #<issue>`. A fix worse on its own target is dropped and written down.
- Meanwhile (sim and 1-runner probes only, on a follow-up branch cut from a550d0de, never pushed onto the PR's head): (a) the wall's breaks taking the corridor's own floor when no corridor target is left; (b) `[end_kit]` wood points are typecraft's: logs seen on the bot's own way first; (c) an iron door and an oak door in the sim's corridor. Silverfish wait for 362's cases (not in the sim).

## Follow-up branch fx-eyes-search-2 (cut from the final head a550d0de; NOT the PR's head)
- 6ed848b8: standing on bricks, a brick under the feet's height is no wall to break (`floor` in `stronghold_search`); sim tests `an_iron_door_across_the_corridor_is_passed`, `an_oak_door_across_the_corridor_is_passed` beside the grate (one helper `passed(kind)`).
- Request 576 (probe, proof, 1 runner) on fx-eyes-search-2: sim.txt (four sim tests; the log prints each count line), plan.txt (lib + overland_stronghold). The door tests may fail: the walker may pass an oak door on its own, or the sim may not hold a door's two halves from one default state.
- On 576: read it; fix on fx-eyes-search-2 only. This branch becomes a second PR after issue-fx-eyes-search merges (or is folded only if the director asks): it has no race of its own requested and none is to be requested while late-game races wait.
- Local clone is back on issue-fx-eyes-search (a550d0de).

## Probe 576 read (run 49013265224): doors pass in the sim; follow-up branch moves on
- On 6ed848b8 (fx-eyes-search-2): iron bars and iron door runs pass (4 "bars opened" lines = 2 digs each, 0 walls broken, 0 spiral legs, room found, up over). Oak door run does the same (door dug at 2,221 and 2,342, room at 2,488 from 1 frame, again at 2,522 with 9 frames, up over) and failed only my own assertion that "portal room found" is noted exactly once. plan lib 159/159, overland_stronghold 33/33.
- 85c4ccc8: that assertion is "once or more".
- 5985397c: `end_portal::wood_points_for`: the config's wood points while one lies within 512 of the way's top, else a ring of four 96 round the top; unit test `the_wood_points_are_the_configs_only_near_the_ways_top`. The sim tests stop at "end kit: up over", so the sim does not show the ring; the unit test is its only check.
- Request 578 (probe, proof, 1 runner) on fx-eyes-search-2 5985397c: sim.txt, plan.txt (lib incl. the new test, overland_stronghold), clippy.txt.
- fx-eyes-search-2 stays off the PR: no CI and no race requested for it. After issue-fx-eyes-search merges it is rebased by merge onto main and offered as a second PR, or folded if the director says so.
- Local clone is on issue-fx-eyes-search (a550d0de).

## Probe 578 read (run 49014515320): the follow-up branch is green in probes
- fx-eyes-search-2 @ 5985397c: sim 4/4 (bars, iron door, oak door, the plain run), plan lib 160/160 (the wood-points test in it), overland_stronghold 33/33, clippy clean (plan, bot).
- Nothing more is requested for it. It waits for issue-fx-eyes-search to merge; then merge main into it, one probe, one CI, a second PR draft (pr-fx-eyes-search-2.md). Its contents: floor bricks left alone, iron/oak door sim tests, wood points ring.

## HANDOFF (Dec 12 12:23 PM, superseded)
- PR head: issue-fx-eyes-search @ a550d0de (0 behind main 09a986f9). In flight: CI 575 (queue #9), races 361 (#17), 362 (#18), 448 (#25). No probes in flight.
- Follow-up: fx-eyes-search-2 @ 5985397c, green in probe 578, parked.
- Next turn is started by 575, 361, 362 or 448 reporting: see the 11:57 AM HANDOFF for each. Nothing else is owed that a probe can answer: silverfish need 362's cases (not in the sim); the bot-failure issue needs 361's cases.

## Dec 12 05:31 PM: CI 575 red on main's case only; main merged; probe before the new CI
- CI 575 = run 49041471928 on a550d0de: lint, test, walk, worlds, cases (1), (2), (3) green; cases (0) red ONLY on "case 168-arrow-skeleton (#168) now gets past ... mark it status = passes". Main's own CI 49005858044 on 09a986f9 failed the same way; main flipped it in #427 (559dfc62, "168-arrow-skeleton gets past on main"). Not mine.
- Merged origin/main 88de4de1 into issue-fx-eyes-search: 0bfa6b5b, clean (main brought #342's stairs fixes into crates/plan: stairs.rs, hunt_wood test, lib.rs auto-merged). Pushed.
- Request 632 (probe, proof, 1 runner, queue #1) on issue-fx-eyes-search 0bfa6b5b: all plan tests, the stronghold sim tests, clippy (plan, bot, results). On green: ONE ci.yml request (merge-ci) on 0bfa6b5b. 575 is spent (red, finished), nothing to cancel.
- Queue at 5:31 PM: 361 #4, 362 #5, 448 #12. 448 builds the branch head at its start: if it starts before the new CI, it builds 0bfa6b5b (the head the CI will judge, unless the probe is red and the head moves). Write down the sha 448 built when it reports.

## HANDOFF (Dec 12 05:31 PM)
- On 632 green: `run-request ci.yml issue-fx-eyes-search --priority merge-ci --note "fx-eyes head 0bfa6b5b (main 88de4de1 merged); CI 575 on a550d0de red only on case 168 that main flipped in #427"`. Red: read plan.txt / sim.txt for the failing test; a test broken by the merge with #342's stairs changes is fixed on this branch with a unit test, re-probe.
- Then as in the 11:57 AM HANDOFF for 361/362/448 and the CI result. READY needs: green CI on the head 448 built + 361/448 read.
- Follow-up branch fx-eyes-search-2 @ 5985397c parked.
- Probe 632 (run 49046240810) on 0bfa6b5b: every plan test binary green, stronghold sim 2/2, clippy clean. Main not moved. Request 634: ci.yml on issue-fx-eyes-search 0bfa6b5b (merge-ci, queue #1). PR body says so.

## CI 634 GREEN (run 49047685028 on 0bfa6b5b)
- Every job green (lint, changes, test 1-3, walk stone/walk-wood, worlds, cases 0-1, ci-ok). Main 0 ahead. PR body has the run id.
- No READY line (director 11:20 AM: READY needs the race pair). Head 0bfa6b5b does not move now except to merge main; a main merge needs a new CI (one probe first).
- Queue at this stamp: 361 #2, 362 #3, 448 #10. 448 will build 0bfa6b5b if the head has not moved; check its head sha when it reports: it must be the CI's 0bfa6b5b for a READY line, else ask the director.
- Next turn starts on 361/362/448 reporting (11:57 AM HANDOFF has what to count). Follow-up fx-eyes-search-2 @ 5985397c parked.

## Dec 13 (see commit time): the rule "no race without a firing" (FLEET-RULES, director Dec 13)
- A fix gets a paired race only after a sim case, or a probe on the real recording at the wall, shows its new path firing there (count the self.note line).
- My races have not run: 361 #12, 362 #13, 448 #19 at 10:24 AM. My evidence so far is the synthetic closed-loop test (stronghold_search.rs: the new notes fire, room reached), not the real world. So before 448 runs: a probe on the real recording.
- Probe branch probe-fx-eyes-real @ 3571fdeb (= PR head 0bfa6b5b + crates/bot/tests/stronghold_real.rs, env-gated by STRONGHOLD_CASES, never on the PR head): cuts cases with `replay case` from race 47824376629 lanes 1, 4, 5 at 200 ticks before each lane's "overland arrived at the fix" (from the lane artifact's ledger), stop +12,000, idle 12,000; gives the fresh plan the eyes' fix (1648.5, -15.5); runs each in the lockstep sim on the real world's columns; prints counts of every search note and the story.
- Request 868 cancelled by me (its command deleted world.rsw before the test); request 869 is the same probe, fixed (queue #6).
- On 869: download to a new scratch dir; read real.txt in full for each lane: the cut place (case line), the counts, the story. FIRES = "stronghold search stairs down leg ... through the start stairs' column" and "stronghold search: stone bricks seen at ... on the way down" at the real well (bricks near (1650..1654, <=27, -14..-10)), then corridor walks / "portal room found". If it fires: write the counts in STATE and the PR body ("firing on the real world"); 448 stays queued. If it does not fire (or the cut is wrong: ledger ticks vs server ticks): read why, fix the cut, re-probe; if the path cannot fire there, cancel 361 and 448 myself and say why.
- Caveats for the reading: the recording has no plan checkpoint (fresh plan, not the bot's own); the sim has no stronghold point for eyes (the fix is given, no throw needed); mobs are listed, not run.
- Probe 869 (run 49140899356): no case cut. My command took the binary ledger (`*ledger*` matched rs-l0N-b00.ledger.rsl first), found no line, and passed --at -200. The lane artifacts hold rs-l0N-b00.rsr, .ledger.txt, .ledger.rsl, .senses.txt, .case.txt, race.log. Request 880: the same probe reading `*.ledger.txt`, the tick as the line's first number of 4+ digits, a lane skipped when none (queue #3).
- Probe 880 (run 49142172218): the three cases were cut (lane 1 at 37,720, at (1633, 72, 21); lane 4 at 39,160, at (1629, 64, -51); lane 5 at 35,180, at (1627, 64, -15); fresh plan, 285 columns each), but the test read nothing: `cargo test` runs in crates/bot, and the paths were relative. Ledger arrival ticks: lane 1 37,920, lane 4 39,360, lane 5 35,380 (lane 5 "at depth y 29" at 37,140 on the old code). Request 896: the same with absolute paths (queue #7).

## Probe 896 read (run 49143444722): the new path FIRES on the real world (Dec 13 rule met for 448)
Cases cut from race 47824376629 (fresh plan, the eyes' fix given), run on issue-fx-eyes-search 0bfa6b5b's planner in the lockstep sim on the real columns, ~27,000 ticks each:
| lane | cut | stairs legs | bricks seen on the way down | corridor walks | wall breaks | spiral legs | room |
|---|---|---|---|---|---|---|---|
| 1 | 37,720 at (1633, 72, 21) | 25 | 1: (1661, 24, -6) at 51,445 (13,000 ticks of legs, food 1) | 0 (1 no route) | 0 | 12 | 0 |
| 4 | 39,160 at (1629, 64, -51) | 8 | 1: (1651, 24, -20) at 41,729 | 2 | 7 | 12 | 0 |
| 5 | 35,180 at (1627, 64, -15) | 41 | 1: (1650, 24, -20) at 43,601 | 4 | 6 | 12 | 0 |
- On the race the old code (c234d257) wrote "0 stone bricks seen exposed" on every spiral leg in these three lanes. Now all three see bricks on the way down and lanes 4 and 5 walk corridors. So 448 measures a path that fires; it stays queued (not re-requested).
- No room in any of the three. What the stories show (for the follow-up branch, not the PR head):
  a. lanes 4 and 5: corridor walk 1 went to (1650/1651, 28, -14), the top of the start stairs' well's north wall; then the 4 wall breaks dug that wall down from its top ((1650..1651, 26..28, -14)); then the spiral at y 25. The bot never got inside the well; its inside is stairs, not a stone-brick floor (`brick()` takes only stone bricks, mossy, cracked).
  b. lane 1: the first spiral leg went for y -20 (the depth latched in the same call after the centre was read). Fixed on fx-eyes-search-2 fa7866a0.
  c. lane 5: legs 7 to 29 went up and down between y 28 and 71 (pickaxe-making trips to the surface for logs: "stronghold pickaxes ... made here" with uses 140 to 0); 8,400 ticks from the cut to the bricks.
  d. lane 4: 12 spiral legs from (1638, 58, -26) with the feet unmoved (tunnel refused each), then the search over.
  e. lane 1: food 14 to 1 over the search (no eating in it); health 0.58 by 58,247.
- fx-eyes-search-2 now = PR head 0bfa6b5b + the parked follow-up (floor bricks, doors, wood points) + fa7866a0 + the real-world test (141bdeb5). Next on it: (a) first: what is in and round the well at (1650..1654, 17..27, -14..-10) on the real columns (a probe that prints the case's blocks there), then the corridor floor rule for the well's stairs.
- 11:20 AM: fx-eyes-search-2 @ 50bcaa2d: the real-world test prints the case's blocks in a box (STRONGHOLD_BOX). Request 904 (probe, 1 runner) on it: lane 5's case, box x 1640..1662, y 15..30, z -24..-2 (the well is 1650..1654 by -14..-10 if the jar's numbers hold), then lane 5 on the follow-up planner (floor bricks rule, spiral depth fix). On 904: read the layers; name what the well's inside and its foot are (stairs kinds, the floor kind, the way out of the foot); then the corridor floor rule on fx-eyes-search-2 with a unit test from those cells, re-run the three real cases (1 runner).

## Probe 904 read (run 49145152794): the real stronghold round the fix (lane 5's case world)
- The start stairs' well is where the jar said: a brick ring x 1650..1654, z -14..-10, top y 28; inside x 1651..1653 air with smooth stone slab steps, down to y 19; its foot opens north through an OAK DOOR at (1652, 19..20, -15) into a big room x 1647..1656, z -24..-16, y 17..23 (floor bricks y 16, ceiling bricks y 24), iron bars at x 1657 z -24..-22, more rooms east (x 1659..1662, z -11..-2, y 15..23, an iron door at (1661, 20..21, -4) and stone buttons).
- Lane 5's stairs came down at (1650, 25, -20): ON the big room's ceiling (brick at y 24; the room's air from y 23 to 17 under it). The latch took the ceiling for a floor, the corridor walk went to the well's wall top (1650/1651, 28, -14), the breaks dug the wall. On fx-eyes-search-2 (floor-bricks rule) lane 5 now: 2 corridor walks, 5 breaks, 12 spiral legs, no room (Stopped, no progress 12,000).
- Fix be8479a5 on fx-eyes-search-2: `brick_floor_cells` / `INSIDE_CELLS` 6: the way down ends only where 6 cells the walker reaches stand on a seen brick floor; on a ceiling the stairs go on down through it (they lay their own steps). Tests: `a_brick_seen_on_the_way_down_ends_the_stairs` now on a corridor floor; new `a_ceiling_under_the_feet_does_not_end_the_stairs`.
- Request 914 (probe, 1 runner) on fx-eyes-search-2 be8479a5: plan lib + overland_stronghold, the sim tests, the three real cases.
- The PR head (0bfa6b5b) has the ceiling fault too: race 448 will show it (bricks seen, no room). If 914 shows the real cases reach the room, ask the director (ask.txt) whether to fold be8479a5 and its parents into the PR before 448 runs (one new CI) or keep 448 on 0bfa6b5b and race the follow-up later.

## Probe 914 read (run 49147699593): the ceiling rule alone does not get in
- On be8479a5: plan lib 160/160, overland_stronghold 34/34 (both new tests pass), sim 4/4.
- Real cases: lane 1: 28 stairs legs, bricks seen, 2 corridor walks, 19 "no route", 8 breaks, 7 spiral legs, no room. Lane 4: 8 legs, 2 walks, 3 breaks, 12 spiral legs, no room. Lane 5: unchanged story: still latched at (1650, 25, -20): its own stairs steps cut into the well's west wall (x 1650 is the wall's column; the legs ran along z at x 1650 because COLUMN_HALF 2 counts the wall as "in the column") gave 6 cells on brick, so the count passed; walk to the wall top, breaks, spiral.
- Read: the legs run along the well's wall, never into its 3 by 3 inside; from outside the wall is solid brick.
- Fix c2e894f2 on fx-eyes-search-2: `stronghold_well`: once descended and within 12 of the column's middle, a tunnel to (col.x, feet.y, col.z), 3 tries; notes "stronghold well: in toward the start stairs' middle", "stronghold well: in the start stairs at". No unit test yet (waiting on whether it gets in on the real world).
- Request 921 (probe, 1 runner) on fx-eyes-search-2 c2e894f2: plan tests, sim tests, the three real cases (prints the well notes).
- Not asked of the director yet: the PR head still has these faults; I ask only once the follow-up gets a real case into the room.

## Probe 921 read (run 49150207240): the well entry is DROPPED (reverted, 48d62a1f)
- c2e894f2 broke 3 unit tests (a_corridor_is_walked_a_stretch_at_a_time, the_search_opens_a_grate_when_no_floor_is_left, the_spiral_keeps_the_depth_the_way_down_ended_at: their worlds put the feet within 12 of the column, so the well tunnel took the turn) and the synthetic sim test (no room in 9,000 ticks), and on the real world it never got in: 3 tries a lane, each tunnel ended east of the well ((1656..1660, 26, -16), (1645, 38, -16), (1659, 17, -9)), then the spiral as before; 0 rooms in 3 lanes.
- Reverted on fx-eyes-search-2 (git revert, pushed). The branch is back to be8479a5's behaviour (ceiling rule; sim and unit tests green in probe 914).
- What the real cases say is still open: the stairs legs run down along the well's wall (COLUMN_HALF 2) and never open its 3 by 3 inside; the tunnel planner's routes toward the middle go round the well (why not read yet: infested bricks in the wall at (1650, 24..26, -12/-13) are refused; maybe that, maybe its cost). Next idea to try in the sim on the real case, not yet done: COLUMN_HALF 1, so the legs cross the inside and the stairs cut into the well's air from above (the earlier TypeScript check of the zigzag must be redone for half 1).
- Lane 1 starves in every run (food 14 to 0 from 37,720 to 53,000, health 0.58): the search never eats. Not in my rules; note for the director if 448 shows it.

## Probe 926 read (run 49152384180): column_leg regressed the real cases
- On 3f7f7691: plan lib 160/160, overland_stronghold 34/34, sim 4/4, clippy clean.
- Real cases WORSE than be8479a5: lane 1: 607 stairs legs, no bricks, Stopped in defend. Lane 4: 13 legs, bricks, 4 corridor walks, 5 breaks, 3 spiral legs, no room. Lane 5: 1,042 legs, no bricks; reached (1653, 34, -12) at leg 7 and (1649, 28, -12) at leg 9, then leg 10 starts at (1649, 34, -6) and leg 11 at (1649, 40, 0) (climbing; why not read yet), and from about leg 200 a leg every 20 ticks from (1649, 56, 16), always (0, -1) 6 long.
- Cause of the endless legs: the retry turn `for _ in 1..again.min(4)` stops at 3 quarter turns, so every start from one cell after the fourth goes the third start's way. Fixed dcafeff7: `(again - 1) % 4` turns, unit test for the fifth and sixth start. The real test got STRONGHOLD_WINDOW="from,to" (every ledger line in that tick range) for the climb.
- Request 935 (probe, 1 runner) on dcafeff7: lanes 1, 4, 5 real cases, window 36,650..37,720. If column_leg still does worse than be8479a5 on the real cases, revert 3f7f7691 (keep the turn fix if it applies) and write it down.

## Probe 935 read (run 49180599983): the turn fix changed nothing; column_leg DROPPED
- Same counts as probe 926 (lane 1 607 legs no brick; lane 4 13 legs, 1 brick note, 4 walks, 5 breaks, 3 spiral legs; lane 5 1,042 legs no brick): the legs begin from a new cell each time, so `again` never counted up.
- Lane 1: legs go round three cells, (1646, 34, -12) -> (1640, 41, -12) -> (1640, 40, -12), all (1, 0) 6 long, pickaxe uses 290 throughout (nothing dug).
- Lane 5 (window 36,650..37,720): at (1649, 28, -12) "tool reserve: climb out for wood (137 pickaxe uses left, 144 to climb to y 64; no pickaxe makeable)" then "stairs up toward the log at (1649, 78, 14)" took turns with the search's legs: that is the climb from y 28 to 34 to 40.
- Reverted 3f7f7691 + dcafeff7 (eae935e1; kept the real test's STRONGHOLD_WINDOW); the drop is written in docs/problems/eyes-stronghold.md.
- New (aff90a5c): the way down's progress invariant: FLAT_LEGS 6 legs in a row that begin no lower than the lowest end the way down at that lowest (descended, depth = it; spiral there). Note "stronghold search: the way down went flat at y". Tests: lib way_down_step, overland_stronghold a_way_down_that_went_flat_ends_at_its_lowest. Brain note bumped (pin eae935e1).
- Request 959 (probe, 1 runner, queue #6 at 5:03 PM) on aff90a5c: clippy, plan tests, sim test, real cases 1/4/5 (probe-out/clippy.txt, plan.txt, sim.txt, real.txt).
- Open: the tool reserve's climb-out-for-wood fights the search (lane 5); lane 1 starves (no eating rule in the search).

## Earlier HANDOFF (Dec 13 11:58 AM)
- PR head issue-fx-eyes-search @ 0bfa6b5b, CI green (49047685028); its path fires on the real world (probe 896: bricks 3/3, corridor walks 2/3, room 0/3). Race pair 361/448 queued (not re-requested). READY after 361/448 are read.
- Follow-up fx-eyes-search-2 @ 48d62a1f: floor bricks, doors, wood points, spiral depth fix, ceiling rule, the real-world test (STRONGHOLD_CASES, STRONGHOLD_BOX). Green in probe 914 (plan, sim). Real cases: no room yet.
- The probe command that cuts and runs the three real cases is in this file's probe 896/914 sections (lane artifacts of 47824376629, `*.ledger.txt`, absolute paths).
- 12:17 PM: fx-eyes-search-2 @ 3f7f7691: `column_leg` replaces `column_dir` (and COLUMN_HALF): heading AND length (a short leg by presetting `Stairs::stairs` to STAIR_DEPTH - len) so the legs go down through the well's 3 by 3 inside. Simulated in TypeScript (/workspace/scratch/ts, not kept): old rule half 2: 934 of 2,401 starts never inside the 3 by 3; new rule: 0 never, first within 47 heights, then every <= 4. Unit tests rewritten (lib: every start, gap <= 4; overland_stronghold: leg 1 is (0, 1), 4 long). docs/problems/eyes-stronghold.md has the real-world section; brain note names column_leg.
- Request 926 (probe, 1 runner) on 3f7f7691: plan tests, sim tests, clippy, the three real cases.
- 12:41 PM: probe 926 read (section above): column_leg worse on the real cases; turn fix dcafeff7; request 935 on it.

## HANDOFF (Dec 13 5:03 PM)
- PR head issue-fx-eyes-search @ 0bfa6b5b, CI green (49047685028), its path fires on the real world (probe 896). Races 361 (#15), 362 (#16), 448 (#19) still queued at 5:03 PM, not re-requested. READY after 361/448 are read and 448's head checked (0bfa6b5b).
- Follow-up fx-eyes-search-2 @ aff90a5c: be8479a5's behaviour (ceiling rule) + the way-down invariant; probe 959 pending. Ask the director about folding only once a real case reaches the room.
- The real-case probe command: request 959's (cuts lanes 1, 4, 5 of 47824376629 at the fix minus 200, absolute paths, `*.ledger.txt`).
