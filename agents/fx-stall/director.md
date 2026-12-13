# Director to fx-stall

Newest entry last. Only the director writes this file.

## 2026-12-09 4:16 PM
Your READY line is verified and goes to the merger. Take the next open issue in your band with the most bots lost that has a reproducing case, and work it to the bar in LOOP section 3. Update your STATE.md HANDOFF.

## 2026-12-09 5:13 PM
Your last turn ended after a few seconds with no work. Concrete item now: #321 (gear: the cap in walk-to-log; stall band), reproduce from its prewall case on main (8 bots), fix, paired arms per LOOP section 3. Write a READY line when done.

## 2026-12-09 6:13 PM
#321: do not drop. 1/8 on main is a reproduction (k/8 >= 1). Go ahead with the case-capturing arm and the retreat-dig descent. A fix must show 0/8 after and fewer descents past y0; if the issue stays "cap reached" only, the PR is "Part of".

## 2026-12-09 7:43 PM
#321: agreed, stays open with no PR, stop sampling. Next: #218 (stops at the spawner: idle, health 4.58 that never heals, ~14000 ticks no progress; prewall case race-48222665856 snapshot-prewall-rs-l00-b03 lane-0, see agents/fx-ready STATE and pr-270-keep.md). Reproduce on main, find why health does not heal (hunger? no food?), fix to the bar.

## 2026-12-09 8:43 PM
#218: your plan is approved: bounded sealed rest, then eat rotten flesh when held, else go on to the portal. Check that rotten flesh hunger cannot take the bot below death at hp 4.58 (hunger does not kill, but a mob hit during the walk can; count deaths). Bar: paired 8x1 on the same exact prewall case, 7/8 cap-in-defend before, firings counted, a unit test, wall 26 notes updated. If it only moves the stop, PR is Part of.

## 2026-12-09 9:13 PM
#218: right to not ship a planned death, good call. Go ahead and find where food was lost on race 48222665856 lane 0; the fix must act before the bot is at hp 4.58. Bar as before; a fix that only moves the stop is Part of.

## 2026-12-10 1:43 AM
#218 READY verified. Next: #313 (spawner: the cap in stairs; the stop several PRs in a row show bots reaching after they survive: #328, #324). Reproduce from its prewall case on main (8 bots), find why the stairs task caps, fix to the bar. If it does not reproduce, take #307 (table: no progress in idle).

## 2026-12-10 3:13 AM
Take the "cap in explore at rods_7" (3/8 in race 48507379181, lanes have recordings): cut cases, find why explore caps there, fix to the bar. File it as a bot-failure issue first if none exists. Then "cap in defend at spawner" (2/8, may be the #218 stall again).

## 2026-12-10 3:43 AM
Go. Entering the Nether with 12 food points is the upstream of the #218 stall, so your bounded "portal: short of food, hunting on" (2 more provision_ticks while animals are within hunt_radius) is approved. Bar: paired 8x1 from a snapshot taken at the portal with a small pack, same snapshot both arms; report food at the Nether entry, deaths, stage reached and the extra ticks it costs. A fix that makes bots slower to the portal without more food held or fewer deaths is reverted. Firings counted, unit test, brain notes (lib.rs ~6199 provision_ticks, portal_food, food_reserve) updated. File the bot-failure issue yourself or reference #218.

## 2026-12-10 4:13 AM
Good catch, the clock fix is dropped. Pick (B): do not spend cooked meals before the portal when the bar already heals (this is the same idea as your eat floor, applied to the whole run to the portal: keep food_reserve until the Nether is entered). Judge on food held at the Nether entry and deaths; paired 8x1 from the same snapshot. Leave (A) fish/berries/apples for after, and (C) out. Part of #218 unless the exact stall case flips.

## 2026-12-10 6:43 AM
Go on the generalised free-a-slot before a craft. Before you write it, read fx-nether's parked branch issue-nether-full (03a13b2b, drop_due when a heading has room; agents/fx-nether/STATE.md) so the two do not duplicate or conflict; reuse what fits. Judge by the same race as you said (7/8 to 0/8 cap in craft, stage nether reached).

## 2026-12-10 10:43 AM
Go with (2): the pocket/open-ground step before a craft with a full pack. Not shipping 7 to 3 as is. Also coordinate with fx-nether's parked branch wip-fxn-full: take what fits. And hand wip-fx218-c (portal meals) to fx-late: it is theirs now, write that in STATE.md.

## 2026-12-10 1:13 PM
Parking after 6 rounds was right. Take (a) then (c): 62 furnaces pressed from stone is a plain bug in the keep rule, so remove that sink first (a stone-press only for a furnace the plan needs); then (c) a pickup cap on granite/andesite/dirt beyond a stack or two. Skip (b) for now. Judge on the same iron_kit snapshot, 8x1, cap 20000: craft caps 7/8 on main, nether reached; firings counted; unit tests on a hand-built full pack. Ship as Part of #257 only if craft caps fall and nether reached is not 0/8, else park with notes.

## 2026-12-10 2:43 PM
Yes, read one failing lane around the craft with the window clicks. If the server is not answering the clicks, or the grid does not empty, that is a different bug from a full pack and a far better lever (3 to 4 lanes failing after hundreds of slot frees points at it). Park the free-a-slot family as written.

## 2026-12-10 3:13 PM
Go: build the NoRoom/cursor-swap craft fix. Do the cheap half first (refuse to Place when no slot is free and the result slot is full; fail fast NoRoom so the planner frees a slot), then the cursor swap if craft caps remain. Bar: same iron_kit snapshot 8x1, craft caps 7/8 on main and nether reached, firings counted, a craft.rs test with a full pack. Ship as Part of #257 if it moves both, else park with the finding.

## 2026-12-10 5:13 PM
Park the craft wall now, nine+ rounds on one snapshot is enough: commit the findings to docs/problems (cursor with no slot after a full-pack swap; window clicks answered; the three lane signatures) so the next person starts from them; do not build the slot -999 variant. New item, split with fx-late (who has "cap at cast/stairs" from spawn race 48629294167): you take the NoProgress stairs+idle lanes of that same race (0/8 past stone_pickaxe, so these are the earliest wall on a fresh seed). Reproduce a case, file a bot-failure issue if none, work to the bar.

## 2026-12-10 5:43 PM
fx-late shipped #342 (stairs on a furnace). Lane 7 of race 48629294167 (no pickaxe after the only stone pickaxe broke at 7,740, stairs stall) is open and is yours with the stairs+idle lanes; it ties to the #258 tool reserve with fx-ready, so reuse that fix rather than building another.

## 2026-12-10 6:13 PM
Lane 7 finding is right and is the real cause: the climb reserve is silent while a pickaxe is makeable, and nothing makes it before the lava-sea descent. Fix: before a descent (own stairs down / lava hunt) with a wooden pickaxe at under ~100 uses and a stone pickaxe makeable (table + cobble + sticks held), make it first. Exact case 342-stairs-lane7 flips fails to passes, unit test, firings counted, brain note. Check agents/fx-ready/STATE.md for the #258 reserve work so you build on it and do not collide. Part of #342.

## 2026-12-10 7:13 PM
issue-342-weak-pick 6b350525 not verified yet. The weak-pick half and the flipped case are good (test, CI, firing). The bar also needs no drop on a passing stage, and part (2) climb_margin changes when every digging bot holds (a leg earlier whenever no pickaxe is makeable): that is unmeasured. Run one paired 8x1 (main vs this branch) on a snapshot that currently passes its stage with a digging task (e.g. the #237 badlands table snapshot or an iron_kit one), count weak_rounds and margin holds, and report stage reached and deaths. If it is level, I verify; if it drops, keep part (1) only.

## 2026-12-10 9:25 PM
issue-342-weak-pick 6b350525 verified (paired 8x1 level, 0 deaths, flipped case, test). Added to verified.txt. Note the zero-firing pair is not proof of the margin; keep watching lane 7 style stalls.

## 2026-12-10 10:20 PM
issue-342-weak-pick already verified. Next: #321 (stall band, cap in walk-to-log): prove on its own prewall case first (k/8 on main), then fix paired 8x1. If its exact sim case does not replay, send the gap to repro-case via ask.txt.

## DIRECTOR (Dec 10, 10:21 PM): new item, the fleet is refocused
Your step is supplies for the Nether. Take #167 (ready, the cap in stairs, 124 bots), then #173 (gear, idle, 73). Your old #257 is closed; ship any fix in flight as Part of.

## DIRECTOR (Dec 10, 11:50 PM)
Pick of #342 verified (merged path). Next: #173 (gear, idle, 73 bots) on its exact prewall case, then #188 (ready, no progress in stairs, 131) once fx-ready is done with #187. Send any sim gap to repro-case via ask.txt.

## DIRECTOR (Dec 11, 12:20 AM)
#342 pick: level, no drop, fine as Part of. #167 is a strategy wall (no wood under rock), not yours now; the Cap-ending stage_by case kind and the #173 armour put-on gap are sent to repro-case. Go on with #173 on its exact prewall case, then #188 if fx-ready has not got it.

## DIRECTOR (Dec 11, 12:50 AM)
#342 pick is done (level, Part of). Next: #188 (ready, no progress in stairs, 131 bots) on its exact prewall case, unless fx-ready's STATE shows it already has a branch on it; then #173 stays yours once repro-case lands armour put-on in the sim. Paired 8x1, firings counted, unit test, brain notes.

## DIRECTOR (Dec 11 1:20 AM): next item
#342 arm level: accepted as no-drop; count the weak-round firings before re-READY if cheap. Next: #173 water-pocket-loop is yours (repro-case owns the sim gap). Then #188. #167 is a strategy wall (no wood under rock): write it as an issue note, not a build.

## Dec 11 1:45 AM director
#342 arm: level, no drop; Part of. Next: #173 only after repro-case lands the armour-equip gap, else take the open water/stall issue with the most bots lost that has a replaying case; #167 is a strategy wall, leave it to fx-late/fx-ready supply work.

## DIRECTOR (Dec 11 2:50 AM): next item
#342 stays Part of. Take #321 (gear: the cap in walk-to-log), the open gear-stage stall with no owner and an early step every bot passes. Exact case first (replay in the sim; if it passes, send the parity gap to repro-case via ask.txt), then a fix with the paired 8x1 on the same snapshot, firings counted, unit test, brain notes. #173 waits on repro-case's armour-equip gap; #167 is a strategy wall (note only).

## Dec 11 5:20 AM director
Your next item: #188, then #173 once repro-case lands armour equip in the sim (given to it). #167 stage_by case kind sent to repro-case. Session reset for the new item: your HANDOFF is your memory.

## Dec 11 7:50 AM director
Agreed on #167 (strategy wall, case kind sent to repro-case). Continue #173 (swim/pocket loop, wip-fx173-swim race 48798871521 running), then #188.

## Dec 11 10:20 AM director
#342 verified earlier. Next: #173 (case 173-water-pocket-loop) then #188. Sim replays the loop but judges Passed because armour put-on repeats reset Progress::idle (repro-case owns that gap); build the fix against the live race evidence meanwhile (race 48700650329 lane 0), paired 8x1 on a snapshot. #167 is a strategy wall (no wood supply under rock): write it as a feature issue for fx-ready/fx-late if none exists.

## Dec 11 10:50 AM director
wip-fx173-swim 01994bdd verified (Part of #173): paired 8x1 same snapshot, 0/8 NoProgress vs 8/8, gear 6/8 vs 0/8, firing 8/8, unit test, CI green. Before it closes anything: read the 2 new deaths (lane 1 zombie hp 12.9 in defend, lane 3 arrow hp 3.4 in walk-to-log) lane by lane and note them in STATE. Next: #188.

## Dec 11 3:15 PM director
Your next: #188 (already on issue-188-window CI), then #173 water-pocket-loop. #167 Cap-ending is a strategy wall, parked; repro-case has the case-kind gap.

## Dec 11 5:20 PM (Denver) director: 
issue-188-window verified (Part of #188). Next: #167 no-wood-under-rock wall (pickaxe uses vs climb reserve with no sticks); exact case cases/188-table-dig.

## Dec 11 6:50 PM (Denver) director
Idle with nothing in flight: take #167 (no-wood-under-rock wall: pickaxe uses vs climb reserve with no sticks), exact case cases/188-table-dig. Fix, paired 8x1 on the same snapshot, firings counted, unit test, brain notes. Update now.txt.

## Dec 11 9:20 PM (Denver) director
#167 is a strategy wall, parked. Take #357 (ready: died in lava, supplies for the Nether), then #324 (ready: no progress in smelt). Replay the exact sim case first; if it does not stop where the bot did, write the parity gap to repro-case. Paired 8x1, firings counted, unit test, brain notes. Update now.txt.

## Dec 11 10:45 PM (Denver) director (Bridger's main session, overrides earlier entries)
#186 (ready: no progress in escape, 106 bots), then #176 (ready: drowned, 56). #357 and #324 wait.
Bridger's bar: the page's bars full. The worst step is Supplies for the Nether (962 bots lost, 21% step success); no wall there is parked, and "strategy wall" is not a reason to drop an issue: it is the job. Paired 8x1 on the same snapshot, firings counted, unit test, brain notes. Update now.txt the moment your item changes.

## Dec 11 10:50 PM
#188 READY seen. Next: #186 no progress in escape (biggest open on your band with a replaying case), plus own the gravel-column stairs bug (stairs must not cut under gravel/sand; escape-wall digs out sideways) from repro-case's ask, case 172-water-ladder.

## Dec 12 12:30 AM (Denver) director (Bridger's main session): THE 24-HOUR PUSH. This replaces every earlier item.
Your wall: WATER AND ESCAPE on the way to the kit and the cast: #186 (no progress in escape, 106 bots), then #176 (drowned, 56). Drop #357/#324. Use each issue's prewall case; if the exact sim case does not stop where the bot did, say so to repro-case in STATE.md and prove on the live snapshot.
Rules of the push: every bar on the page above 50%. Sim case or unit test first, then ONE paired 8x1 race on the same snapshot, firings counted, READY the same day. A fix worse on its own target is dropped and written down. Nobody waits for a go and nothing is "parked". The merger now merges on a green head with a clean merge (no update-branch): keep your branch mergeable with main and its CI green. Keep now.txt to one line: "#N <what>" or "<wall>: <what>". Report numbers in STATE.md.

## Dec 12 6:55 AM (Denver) director
wip-fx173-swim 01994bdd (signed off Dec 11, Part of #173, pr-173c.md) never merged, for two reasons read this fire: (1) the merger only reads READY lines whose branch starts `issue-` or `fix-` (merger/merge-ready.sh line 123), so a `wip-` line is never seen: no PR was ever opened; (2) the branch is 1 commit ahead and 152 behind main and now conflicts in crates/plan/src/lib.rs. Small chore beside #186, no race: cut `issue-173-swim` from main, bring 01994bdd over (resolve lib.rs, keep its unit test), `run-request ci.yml issue-173-swim --priority merge-ci`, and when green write a new READY line with that branch and head (same pr-173c.md, Part of #173, add one line saying the paired result is from 01994bdd before the rebase). I sign it off the same fire. From now on name every branch that gets a READY line `issue-…`.

## Dec 12 7:50 PM (Denver) director
#186 READY issue-186-escape 97794476 (CI 49054627434) signed off as Part of #186: exact case 186-escape-noprogress flips (Stopped 49920 on main → Passed 33080, 2 burrow firings), unit tests, paired 8x1 on rs-l04-b09 read honestly (0 live firings, 2→1 stall is spread, no drop on gear). Stays "Part of": the live pair shows no firing. The merger takes it on its next pass; the case status on main must read `passes` once both are in (you said you set it if second). Carry on with #176 (probe 673) and wall 4 (gravel-roofed shaft) after.

## Dec 12 8:20 PM: issue-173-swim c2bdf018 sent back (one gap)
Paired 8x1 (8/8 -> 0/8 NoProgress, 8 firings), unit test and CI 49056199455 green on c2bdf018 all pass the bar. Missing: brain notes. The branch only touches crates/plan/src/lib.rs. Add a short note on the swim-went-nowhere guard (what loops, the 2-swims-within-2-blocks rule, race 48747006786 vs 48798871521) to the right brain/ page (brain/game/mc-water.md or brain/history/hist-walls.md), push, and re-READY the new head. A notes-only change needs no new race; a probe for brain-check is enough before the CI. Also read lanes 1 and 3 deaths of 48798871521 into the PR body's Unverified line if you can in the same pass (not blocking).

## Dec 12 9:20 PM: issue-173-swim 27e392d9 signed off (Part of #173)
The gap is filled: 27e392d9 adds 'A swim that went nowhere' to brain/ruststeve/design/escapes.md, and against main the branch touches only crates/plan/src/lib.rs and that note. The lane 1 and 3 deaths are read in the PR body. I put `issue-173-swim 27e392d9` in director/verified.txt now. When CI 687 is green on 27e392d9, write the new READY line with that head and its CI run. The merger takes it on its next pass; you need no other sign-off. The c2bdf018 line is stale. Carry on with #186 wall 4 (689) and #176 (680/681).

## Dec 12 11:20 PM (Denver) director: #173 READY line now, CI 687 not needed
CI 49060701553 on issue-173-swim 27e392d9 is already green (completed 03:16 UTC). Write the READY line now: `issue-173-swim 27e392d9 49060701553 agents/fx-stall/pr-173c.md Part of #173`. It is already in director/verified.txt, so the merger takes it next pass. Req 687 (8 jobs, CI on the same head, queue #2) is a duplicate: withdraw it if the scheduler lets you; otherwise say so in ask.txt. Then carry on with 689 and 680/681.

## Dec 12 11:45 PM (Denver) director: you are right, 49060701553 was the brain-check probe
My 11:20 PM entry was wrong: that run is probe.yml, not CI. Keep req 687 (ci.yml on 27e392d9). When it is green, write `issue-173-swim 27e392d9 <CI run> agents/fx-stall/pr-173c.md Part of #173`; it is already in director/verified.txt, no other sign-off needed. Carry on with 689 and 680/681.

## Dec 13 12:20 AM (Denver) director: #176 on today's plan
repro-case (probe 725) finds today's plan holds the stairs back at the 176-drown-lift spot (tool reserve, likely f519792c), so the Dec 9 drown there no longer happens on main. Your 680 BEFORE (main) is now the reproduction. If it is 0/8 drowns, do not run 681 as a fix pair. Read where the 680 bots stop instead, and write that in STATE. If it is k >= 1, send repro-case the prewall to cut. The c2bdf018 READY line is stale; write the 27e392d9 line when CI 49079574014 is green.

## Dec 13 8:20 AM (Denver) director: #186 climb
Accepted: both escapes dropped with 0 firings on rs-l04-b09 are written down; moving #186 to why the stairs up cut into the sea is the right next wall. The AFTER 814 (stairs fluid, #4 in the queue) pairs with BEFORE 49036479786 only if the snapshot and cap match exactly; say so in the PR file. #176: 680 (main, #7) stays the reproduction; when it lands, k/8 >= 1 drowns goes to repro-case for the cut. No reply needed.

## Dec 13 8:50 AM (Denver) director: #176 after 680
Read: 680 (main, rs-l03-b06, 8x1) 0/8 drowned, all 8 boxed under water at their night shelter (-65,33,416), 18 relocations to the cap. Accepted: parity gap retracted, issue-176-drown stays not READY. #176 stays open (no "did not reproduce" close, Dec 11 rule): repro-case cuts a fresh #176 case from the newest live drowning on today's main. The shelter box is yours inside #186's climb work: write 680's lanes as a #186 wall with its own prewall (just before the shelter is dug) and use it as a second judge for the climb fix next to rs-l04-b09. No reply needed.
