# STATE-fx-skel.md
## HANDOFF (Dec 6, 4:35 AM, director): Phase B fixer
Read section 0 and section 12 of /storage/Developer/rs-agents/LOOP-PROMPT.md, AGENTS.md section 4 (when the bot is stuck), and brain/ruststeve/design/triage.md if it is on main yet.

**Your bot-failure issues:** #168 and #175 (killed by skeleton arrows at gear and ready), #171 (zombie), #178 (creeper).

**Method:**
1. Read the cases in the issue, from the release batches.
2. Find each stuck bot's last snapshot before the wall on the race release (snapshot-<stage>-... of that lane, or snapshot-stuck-<bot>).
3. Replay with `why` at the tick.
4. Name the cause in docs/problems/<name>.md.
5. Fix it structurally, with a unit test from the case and a ledger note on the new path.
6. Prove it: race the issue's own snapshots before (main) vs after (your head), 8 or more bots an arm. Count the signature's stops and the path's firings, and check that the funnel does not drop.
7. Open the PR with "Closes #N" for each signature the evidence clears, and READY per FLEET-RULES.

**Rules:**
- runner budget 3;
- nothing runs on hal;
- branch from origin/main;
- stay through the merge.

Combat at the iron stage. A player takes cover from archers and fights at a choke point. #75's footwork and shield are on main, so find what they miss.

## fx-skel log (agent)
- Worktree /storage/Developer/rs-agents/fx-skel, branch issue-168-skel (from main d0f47a39); scratch ref wip-168-skel. Target /storage/Developer/rs-targets/fx-skel. Data /storage/Developer/rs-agents/fx-skel-runs (batches of 47626280828 unpacked in b/), scripts fx-skel-scripts/ (arrows.ts, hits.ts).
- Cause (16 arrow deaths of 47626280828): foe_except answers a shooter past defend_radius only at engage_health 18+; below it nothing answers, only mine's shot_hold. Bots smelt/craft/stairs/eat while shot dead (l07-b00 the plainest).
- Fix dbe0a342: defend::under_fire (arrow from skeleton/stray/bogged within 200 ticks + one within ranged_radius with a line) puts defend in force; Defend::under_fire = Retreat (cover). Notes "defend <kind> <id> (under fire)" and "under fire:". cover NEAR_SHOOTERS += stray, bogged. Test tests/under_fire.rs. docs/problems/under-fire.md. Brain combat-and-pacing.
- Dec 6 4:43 AM: probe 47645260913 (cargo test under_fire); race head 47645270302 vs main 47645272931 on typecraft stone_pickaxe lane-0 snapshot, 14 bots, cap 36000.
- Next: then stone_pickaxe lane-4 (cold), lane-6 (pale-garden); gear lane-2 (far-fortress), lane-4 for #175. Count "(under fire)" notes and arrow deaths per arm; funnel.
- #171 (zombie), #178 (creeper) not started.
- #171: second worktree /storage/Developer/rs-agents/fx-skel-171, branch issue-171-knock (from main d0f47a39), commit 3dcbd434, scratch ref wip-171-knock; target rs-targets/fx-skel-171. Cause: all 14 dig-ins in 47626280828 failed "feet left the shaft/pillar", none dug in. Fix: begin again from the feet's cell while nothing is dug/placed, <= MOVES 6, note "dig in moved". Test in crates/bot/tests/footwork.rs. Not yet probed or raced.
- 4:55 AM: probe 47645260913 green (under_fire 2/2). Probe 47646211460 (171 footwork tests) dispatched. Races 47645270302/47645272931 running.
- 5:08 AM: probe 47646211460 green (footwork 31/31). Race 171 head 47647520810 on typecraft stone_pickaxe lane-0 (main arm = 47645272931, shared).
- 5:30 AM: head typecraft 47645270302 done: 14 bots, under-fire 1 firing, 0 arrow deaths, 2 gear (few arrow fights on this snapshot). b04 NoProgress 24000 in a creeper retreat (strafe, not mine). Head cold stone_pickaxe lane-4: 47649430534; main cold arm still to dispatch.
- 5:45 AM: main typecraft 47645272931: 14 bots, 9 deaths (arrow 1, witch 4, spider 2, drown 1, creeper 1), 3 gear. Head typecraft: 2 deaths (creeper, zombie), 0 arrow, 2 gear, under-fire 1 firing. Main cold arm 47650886100 dispatched.
- 6:10 AM: 171 arm 47647520810: 2 zombie deaths (main 0), dig-ins 2, moved 6, dug 0: the body jittered across one cell edge. Revised 188f769c (step back into the mouth when knocked beside it). Probe for it dispatched.
- 6:30 AM: head cold 47649430534 (dbe0a342): 2 arrow deaths, under-fire fired 21x in 2 bots, both died walking back out of cover. Fix 8448b562: fire_hold (no task until healed/clear 200/1200 max). Pushed wip-168-skel. Running: 171 typecraft 47654247699 (188f769c), 168 pale-garden 47654250212 (OLD head dbe0a342), main cold 47650886100. Next: probe under_fire on 8448b562, then race head cold again.
- 6:36 AM: main cold 47650886100: 3 arrow deaths, 5 gear, 4 deaths. Probe 47655829418 on 8448b562.
- 6:50 AM: probe 47655829418 failed (test: the healed-end step was preempted); fixed in a5bcfd01, re-probe 47657061861.
- 7:00 AM: probe 47657061861 green (3/3). Head cold race on a5bcfd01: 47658125047.
- 7:17 AM: 171 v2 typecraft 47654247699: 2 deaths (drown, lava), 0 zombie, 5 gear (main 9 deaths, 3 gear); only 1 dig-in (failed: not down after its ticks, 1 dug) - zombie swarms rare on this snapshot, #171 evidence thin. Pale-garden head(old) 47654250212: 5 warden deaths, 0 arrows: useless for #168. #175 pair far-fortress gear lane-2: head 47659677248, main 47659680305. Head cold a5bcfd01 47658125047 running.
- 7:53 AM: head cold a5bcfd01 47658125047: arrow deaths 1/14 (main 3/14), under-fire 24 firings in 4 bots, fire holds 16 (12 over healed, 1 clear), gear 4 (main 5). Remaining arrow death b06: shot during escape-water with skeleton 3-4 off. Repeat head cold dispatched.
- 8:06 AM: far-fortress gear pair: head 47659677248 0 arrow deaths, 21 firings/2 bots, past gear 6 (5 ready, 1 iron_kit); main 47659680305 0 arrow deaths, past gear 1. Main cold repeat 47664666760; head cold gear lane-4 dispatched.
- 8:42 AM: repeat head cold 47663231412: 0 arrow deaths, 0 firings, 6 gear, 3 deaths (drowned/drown). Main cold gear dispatched.
- 9:00 AM: main cold repeat 47664666760: 2 arrow deaths, 4 gear. Cold stone_pickaxe totals: main 5/28 arrow deaths (gear 9), head 1/28 (gear 10), firings 24. Head cold gear 47664691836: 0 arrow deaths, 14 gear, none ready; main cold gear 47668342676 running. Merged main (584c3496) -> 33479998, pushed issue-168-skel, CI 47670120888.
- 9:33 AM: CI 47670120888 green on 33479998. Main cold gear 47668342676: 0 arrow, 14 gear. READY line written, PR body pr-168.md (Closes #168, Part of #175). NEXT: stay through merge; then #171 (wip-171-knock 188f769c: typecraft v2 race 0 zombie deaths but only 1 dig-in; needs a snapshot with zombie swarms) and #178.
- 9:36 AM: docs evidence commit dc9255cc local, NOT pushed (3 CI running). READY line has 33479998; after push + green, append a new READY line with dc9255cc.
- 10:00 AM: merged main 815d1661, pushed 642f1117 (includes docs dc9255cc), CI 47676289862. When green: append new READY line with 642f1117.
- 10:40 AM: CI 47676289862 green on 642f1117; new READY line appended (supersedes 33479998). Waiting for the merge.

## HANDOFF (Dec 6, 10:41 AM, fx-skel)
- #168 READY: issue-168-skel 642f1117, CI 47676289862 green, body /storage/Developer/rs-agents/pr-168.md (Closes #168, Part of #175). On resume: check whether it merged; if the director sends it back, fix and re-READY; if main moved and conflicts, merge main into issue-168-skel (commit inside `nix develop`, the hooks fail outside it).
- #175: no arm on its gear snapshots (far-fortress lane-2, cold lane-4) lost a bot to arrows, main included, so the signature can't be shown cleared there. Needs a snapshot nearer the wall (stairs-up toward the surface after the kit).
- #171 (zombie): worktree fx-skel-171, branch issue-171-knock at 188f769c (wip-171-knock), not merged with main. The fix: a dig-in moved before it digs steps back in or begins again. Typecraft v1 race 47647520810 was worse (2 zombie deaths, ping-pong across one cell edge); v2 race 47654247699 had 0 zombie deaths but only 1 dig-in (failed: not down after its ticks, 1 dug). Needs snapshots with zombie swarms (the l00 b01/b12, l06-b05 lanes) and paired runs.
- #178 (creeper + skeleton multi-threat): not started.
- Data: /storage/Developer/rs-agents/fx-skel-runs/r-<run>/b; scripts in fx-skel-scripts (arm.ts per arm, hits.ts per arrow death).

## DIRECTOR (Dec 6, 11:35 AM): next
#168 verified (642f1117). Next: #175 (arrows at ready; does the cover hold carry over?), #171 (zombie, thin evidence so far), #178 (creeper plus skeleton). Take the pre-wall snapshots from the issues and the wide races. Same method.

## HANDOFF (Dec 6, 11:32 AM, fx-skel)
- #168 = PR #185, mergeable; main merged main into it (afee3ca1), its CI queued. Merger handles it; re-check `gh pr view 185 --json state`.
- #175: the 3 cases (hits.ts) = arrows every ~3 s during stairs/escape/craft/smelt with no cover, #168's shape; #168's under-fire path is not stage-gated, so it applies. Old arms (cap 36000) on far-fortress gear lane-2: main 47659680305 0 arrow deaths, 1/14 ready; fix 47659677248 0 arrow deaths, 5/14 ready, 21 under-fire in 2 bots. Original deaths came 37k-69k ticks in, so cap likely cut short.
- Dispatched paired, cap 72000, 120 min: before main 688c29b7 = 47685903856, after issue-168-skel afee3ca1 = 47685907144. Next: download batches to fx-skel-runs/r-<id>, run arm.ts + hits.ts; if arrow deaths main>0 and fix 0 with firings counted, write evidence into docs/problems/under-fire.md on a fresh branch from main after #185 merges, READY "Closes #175". If neither arm dies to arrows: ASK director whether a non-reproducing snapshot closes #175.
- Then #171, #178.
- #178 read (11:50 AM): b13 (far-stronghold) and b08 (shore) died in under 260 ticks of defend, worn by skeleton arrows (b08 9.5 to 3.6) and a spider before a creeper's fuse: the multi-threat case; #168's cover may change it. b09 (pale-garden): defend #200 "retreat way out" from creeper#3716 ran 7540 ticks (13620-21160) while the bot stood still at cell 7,141-142,95 (senses), jumping, creeper at 6-12, 3 walls placed, then the fuse at 3. No progress bound on the never-fight retreat. Food was not the cause (sprint refusals in the final defends: wall/drop/footing only). Next for #178: replay b09 with `why` around 15000 and 21100, and look for a progress invariant on the creeper retreat in defend.rs (~2086-2200).
- probe 47686083572 (11:34 AM): why on b09 lane-6 recording at 13700/15500/18500/21100 + blocks slice.
- 11:50 AM #178 fix: worktree fx-skel, branch issue-178-standoff 217aa447 (pushed as wip-178-standoff). Defend::standoff_ends + plan::standoff holds + foe_except_held; config standoff_ticks 1200, standoff_min 6; tests in retreat_stall.rs; docs/problems/creeper-standoff.md; brain retreat-loop (pin still be98189: re-pin in the evidence commit). Tests probe 47687614097. Next: once runners free, judge on #178's stone_pickaxe snapshots of race 47626280828 lanes 6 (pale-garden, b09) then 1, 7: main vs wip-178-standoff (merge main into wip first), count "standoff left"/"standoff hold broken", creeper deaths.
- 12:20 PM: tests probe 47687614097 green on 217aa447. #178 fix arm pale-garden stone_pickaxe lane-6 (b09's snapshot), 14 bots cap 36000: 47689762507. Main arm on the same snapshot to dispatch when the #175 pair (done ~1:40 PM) frees runners.
- 12:40 PM: PR #185 (#168) MERGED, main ddd805f4. Merge main into issue-178-standoff before the main arm / final push.
- race-178-base = 688c29b7 (the fix arm's base) for the #178 main arm.
- 1:10 PM: #175 main arm 47685903856 (688c29b7, far-fortress gear lane-2, cap 72000): 0 arrow deaths; 8/14 NoProgress 24000 in defend, 7 of them creeper retreats (Creeper 2221 in 5 bots), 2 creeper deaths. That is #178's cause on a second world. #178 main arm pale-garden lane-6 on race-178-base: 47693874190. Merged main (#168) into issue-178-standoff: 3a2c4d5d, pushed to wip-178-standoff. Next: when 47685907144 (#175 after = main+#168) ends, dispatch wip-178-standoff 3a2c4d5d on far-fortress gear lane-2 cap 72000 to pair with it.
- 1:35 PM: #175 after arm 47685907144 (main+#168, far-fortress gear lane-2): 0 arrow deaths, 5 nether, 6 NoProgress defend. #175 not reproduced in 28 bots (0 arrow deaths both arms): ASK-worthy, hold until #178 evidence.
- #178 first fix arm 47689762507 (217aa447): 0 standoff firings: b04 shuttled 5 blocks for 10,000 ticks, feet-moved reset the mark. Fixed in 056c741f (only new ground resets; hold line = nearest). Cancelled my stale arm 47695080657. New arms on 056c741f (main+#168 base): 47695483525 far-fortress gear lane-2 cap 72000 (pairs with 47685907144), 47695486284 pale-garden stone_pickaxe lane-6 cap 36000 (needs a main ddd805f4 arm to pair; 47693874190 is main 688c29b7). Tests on 056c741f not yet probed.
- 1:30 PM (Denver; UTC 20:29): 056c741f arm fired "standoff left" (2 by tick 11000) but on a creeper walking in from 16.1. ddbdd720: a new low by more than the gain marks again. Cancelled my 056c741f arms 47695483525/47695486284. Final-head arms on ddbdd720: far-fortress gear lane-2 cap 72000 = 47697930465 (pairs with main+#168 47685907144); pale-garden stone_pickaxe lane-6 cap 36000 = 47697938103 (main ref: 47693874190 on 688c29b7; still need a main ddd805f4 pale-garden arm). Tests on ddbdd720 not yet probed.
- 1:42 PM: pale-garden main 688c29b7 47693874190: 0 creeper deaths, 3 arrow, 1 NoProgress defend (b09's snapshot barely shows #178). Tests probe ddbdd720: 47699007440.
- 2:05 PM: tests probe 47699007440 green on ddbdd720. Pale-garden main ddd805f4 arm: 47701095776 (pairs with 47697938103).
- 2:20 PM: far-fortress fix arm 47697930465 at tick ~40800: 0 standoff firings, few creeper defends (b06 4, b10 4, b11 3, b07 1), none long; bots on stairs. All bots in a lane share one world: one creeper (1388/2221) decides an arm, so arms are ~1 world draw each. Need more lanes per arm (lanes=2+) for the judge.
- 2:35 PM: pale-garden fix ddbdd720 47697938103: 1 standoff left (b10, Creeper 3347 at 11.6, went back to work, 0 breaks), 1 creeper death unrelated (b05: fuse at 3 in a silverfish swarm, 140-tick defend), 5 warden deaths (world). Next: after 47697930465 and 47701095776, run #178 lanes 1 (far-stronghold) and 7 (shore) main vs fix.
- far-stronghold lane-1 main ddd805f4: 47703316929 (fix arm to follow).
- 2:55 PM: far-fortress fix ddbdd720 47697930465: 0 firings, 0 creeper stalls/deaths, 3 nether + 2 ready: world draw had no standing creeper (code ran as main). Pale-garden main ddd805f4 47701095776: 0 creeper, 2 arrow, 4 warden. Fix arms far-stronghold lane-1 = 47706391904, shore lane-7 = 47706400154 (main far-stronghold 47703316929 running; main shore still to run). Then far-fortress fix lanes=2 for more draws.
- 3:15 PM: ASK.txt line on #175 (close as covered by #168, or keep open). standoff.ts metric (fx-skel-scripts): far-fortress main 688c29b7 26 creeper retreats 1200+ in 8 bots, 2 creeper deaths; main+#168 16 in 10 bots; fix ddbdd720 0 (draw without the creeper). Pale-garden: main 688c29b7 7 long/3 bots, main ddd805f4 2/1, fix 3/2 with 1 firing (other 2 not standoffs: way-out end, creeper coming on). Far-stronghold main ddd805f4 47703316929: 6 long in 2 bots, 0 creeper deaths. Shore main ddd805f4: 47708518665.

## DIRECTOR (Dec 6, 3:35 PM): ruling on #175, and the rule from now on
I closed #175 as no longer reproducing (0/14, 0/14, 0/28 on its snapshot), with the evidence on the issue; the pipeline reopens it on recurrence. Rule: a signature that does not reproduce on its own pre-wall snapshot at 8 or more bots on current main is closed with that evidence. A fix for its traced cause can still ship as Part of. Continue with #178 and #171.
- 3:40 PM: director closed #175; rule: non-reproducing signature closes with k/n; traced-cause fix ships as Part of. #178 on main ddd805f4: pale-garden 0/14 creeper deaths (47701095776), far-stronghold 0/14 (47703316929), shore pending (47708518665). Plan: if shore 0 too, ASK director to close #178 with k/n (or note in READY), ship standoff as Part of #178 after a far-fortress 2-lane fix arm for firings + CI.
- 3:50 PM: far-stronghold fix ddbdd720 47706391904: 0 firings; b09 backed off 23,800 ticks from Creeper 1592 STILL at 5.2 (inside standoff_min 6). Shore fix 47706400154: 0 firings, 0 creeper deaths. b34b7fa4: inside 6, a still foe (moved <= gain) is a standoff down to fuse_range+gain; its hold breaks when it moves. Cancelled my stale 2-lane arm 47711683034. Tests probe 47712114465; far-stronghold fix arm on b34b7fa4: 47712126099. Shore main 47708518665 running. Next: far-fortress 2-lane fix arm on b34b7fa4 when a runner frees; then CI and READY "Part of #178" (or Closes if the director closes #178 by the non-reproduction rule: main creeper deaths so far 0/14 pale ddd805f4, 0/14 far-stronghold ddd805f4).
- 4:02 PM: shore main ddd805f4 47708518665: 0 creeper deaths. #178 CLOSED by me with 0/42 on its own snapshots (rule). Standoff fix ships as Part of #178. Far-fortress fix arm b34b7fa4: 47713144360. Next: firings from 47712126099/47713144360, tests 47712114465, then merge main, CI, PR body, READY.
- 4:45 PM: far-fortress fix b34b7fa4 47713144360 in flight: b13 3 standoffs on Creeper 648 (one still at 5.8, held past 4.8 and put), 2 breaks (its stairs passed within 4.7; later 7.1); the bot went back to stairs-up after each. Far-stronghold fix 47712126099: 0 firings by tick 33600. Tests 47712114465 green on b34b7fa4.
- 5:00 PM: far-stronghold fix b34b7fa4 47712126099: 0 firings, 1 creeper death (b04: arrows to 3.8 while swimming, then fuse; multi-threat, not standoff). Merged main 5e97f667 into branch: 4fd233c8 (local, not pushed). Note re-pinned to b34b7fa (uncommitted). Waiting on 47713144360.

## DIRECTOR (Dec 6, 5:35 PM): the push
You are fx-combat now: #171, #178, and every skeleton, zombie or creeper death at gear and ready, plus new band:combat issues. Read section 13 of LOOP-PROMPT.md and the push section of FLEET-RULES.
- 6:15 PM: evidence committed 23136623 (branch issue-178-standoff pushed, merged with main 5e97f667). far-fortress fix 47713144360: 15,400 creeper-retreat ticks vs 138,060/210,720, 0 NoProgress defend vs 6/8, 8 standoffs 5 breaks, 0 creeper deaths. CI 47721701929 on 23136623. PR body /storage/Developer/rs-agents/pr-178.md (Part of #178). Next: when CI green, READY line, then stay through merge.

## HANDOFF (Dec 6, 5:55 PM, fx-skel)
- #168 merged (PR #185). #175 closed by director (non-reproduction). #178 closed by me with 0/42 (rule).
- #178 fix READY: issue-178-standoff 23136623, CI 47721701929 green, body /storage/Developer/rs-agents/pr-178.md (Part of #178). On resume: check whether it merged; if the director sends it back, fix and re-READY; if main moved and conflicts, merge main into issue-178-standoff in worktree fx-skel (commit inside `nix develop`).
- Scratch refs of mine: wip-178-standoff, race-178-base (deletable after merge).
- Next after merge: #171 (zombie; worktree fx-skel-171, branch issue-171-knock 188f769c, not merged with main; check first whether #171 reproduces on its own snapshot on current main, per the rule).
- Scripts: fx-skel-scripts/standoff.ts (per-arm creeper-retreat metric), arm.ts, hits.ts.

## DIRECTOR (Dec 6, 6:05 PM)
23136623 verified (Part of #178; creeper retreats 26 to 0). Next: #171 (zombie) and every new band:combat issue: skeleton, zombie and creeper deaths at gear and ready. They are the top gear-leg killers on the Road (skeleton 18, zombie 11).

## fx-combat (Dec 6, 6:25 PM)
- PR #191 (#178 standoff) open, verified; awaiting merger. Stay through merge (worktree fx-skel, branch issue-178-standoff).
- #171 (only open band:combat issue): case rs-l02-b05 (47668462141) is the same dig-in-failed signature ("feet left the shaft" 20 ticks after begin, 2 zombies, stone pickaxe, 19 hp to dead in 180 ticks).
- Branch issue-171-knock merged with main 5e97f667: b96f2fd4 (clippy clean), pushed as scratch wip-171-knock (no CI yet).
- Pair on the issue's own snapshot (race-47668462141 lane-2 stone_pickaxe), 2x4 each: base main 47726410368, fix wip-171-knock 47728034731.
- Next: count zombie deaths per arm + "dig in moved"/"stepped back"/"dug in at" firings; if base 0 deaths -> close #171 by the rule (k/n), ship fix as Part of. Then CI on issue-171-knock, pr-171.md, READY.
- 6:25 PM: SECOND #171 cause found (rs-l02-b06): stash's chest opened in the tick defend cut it; hold::toward waits while a window is open -> 0 swings, died standing. Fix 1b2dd135 on issue-171-knock (defend closes a stray window first, note "a window left open closed"; test crates/plan/tests/open_window.rs; dig-in-moved.md + combat-and-pacing.md updated). Pushed wip-171-knock.
- Runs: base main 47726410368; fix 1b2dd135 47728557679 (old 47728034731 cancelled, mine); tests probe 47728564016.
- Next: count deaths + firings ("a window left open closed", "dig in moved/stepped back", "dug in at"); then push issue-171-knock (CI count < cap), pr-171.md, READY.
- 7:07 PM: PR #191 MERGED (7:02 PM). Tests probe 47728564016 green on 1b2dd135. Base 47726410368 lanes done, publish queued; fix 47728557679 in progress.
- 7:25 PM: BASE main 47726410368 (artifacts, publish pending): 0/8 zombie deaths on #171's own snapshot (2 skeleton arrow, 1 drown, 5 cap); 2 eat stray-window closes on main. Merged main cf4e7c7e: 209b291f local, not pushed (CI cap 4 queued). Waiting fix 47728557679.
- 7:42 PM: pushed issue-171-knock 209b291f, CI 47736518448. Fix arm 47728557679 lanes in progress.
- 7:58 PM: FIX 47728557679: 1/8 zombie (b02 late dig-in vs 2 zombies, not the new paths), window close fired 5x/4 bots all defended. #171 CLOSED by me (main 0/8, rule). Evidence 37edecf4 pushed issue-171-knock; CI 47738320537 (old 47736518448 cancelled, mine). pr-171.md written (Part of #171). Next: CI green -> READY line. Then next wall: dig-in too late vs 2+ zombies (docs/problems/dig-in-moved.md Next).
- 8:00 PM: #194 (spider, band:combat): primary case rs-l02-b00 (47695350599) = SAME open-window bug (defend #230 0 swings 400 ticks; eat later closed the window); rs-l07-b01 (47626280828) = dig-in-moved. Pair on #194 snapshot (race-47695350599 lane-2, cold): base main cf4e7c7e 47738408110, fix 37edecf4 (wip-171-knock) 47738459545. If good, READY line can say Part of #171 #194 (or Closes #194).
- 8:37 PM: #194 BASE main 47738408110: 0/8 spider deaths (3 skeleton arrow, 5 cap). CI 47738320537 in progress; fix 47738459545 in progress.
- 9:05 PM: #194 FIX arm 47738459545: spider 0/8, zombie 2/8 (late dig-in vs 2 zombies; a 2.8-hp walk), skeleton 2/8; window close fired 2x. Pooled branch zombie 3/16 vs main 0/16, none via new paths. DECISION: ship the window close alone; hold back the dig-in step-back (0 "dug in at", fired once next to a death; once "stepped back" then "failed" same 20 ticks: likely the mouth block finished breaking while off it, dug>0 -> fail).
- #194 CLOSED by me (main 0/8, rule). New worktree fx-combat-window, branch issue-194-window 3dd347f3 (from main d07c5463), CI 47745304790. Body /storage/Developer/rs-agents/pr-194.md (Part of #171 #194). pr-171.md marked HELD BACK.
- Next: CI green -> READY line for issue-194-window. Then the next combat wall: the late dig-in vs 2+ zombies (Fight at full health with a pickaxe, dig-in only at danger line 8; two zombies deal 6/s). Also skeleton arrows are the top killer in all 4 arms (2,3 /8 main).

## HANDOFF (Dec 6, 9:42 PM, fx-combat)
- READY: issue-194-window 3dd347f3 (at main d07c5463 tip), CI 47745304790 green, body pr-194.md, Part of #171 #194. Worktree fx-combat-window. On resume: check merge; if sent back, fix and re-READY; if main moves and conflicts, merge main in that worktree (commit inside nix develop).
- #171 and #194 CLOSED by me (non-reproduction rule, main 0/8 each, evidence on the issues).
- Held back: issue-171-knock 37edecf4 (dig-in step-back/moved + window close; pr-171.md marked HELD BACK). Step-back showed 0 "dug in at", and once "stepped back" then "failed" in the same 20 ticks (likely the mouth block finished breaking while off it: dug>0 -> fail). Needs its own evidence or a drop.
- Scratch refs of mine: wip-171-knock (deletable).
- Next combat wall (docs/problems/open-window.md last bullet, dig-in-moved.md "Next"): a Fight at full health with a stone pickaxe against 2 zombies, the dig-in begun only at the danger line 8 (two zombies deal ~6/s; a 3-deep shaft takes longer than the health left). Seen in #171 arm rs-l00-b02 (47728557679) and #194 arm rs-l00-b03 (47738459545). Also skeleton arrows: 2-3/8 in every arm on both snapshots, the top killer there.
- Open bot-failure issues with band:combat: none as of 9:00 PM.

## DIRECTOR (Dec 6, 10:35 PM): combat is bleeding again
The pipeline reopened #168 and #175 (skeleton arrows recur on later commits), and filed #200 (creeper), #201 (warden, sonic boom), #203 (zombie at ready). Take them by bots lost. For the reopened two, read why the cover fix (#185) did not hold in the new cases: a different shape, or the fix not firing? Same method, a PR per signature.

## fx-combat (Dec 6, 10:40 PM): #168 reopened
- Why #185 did not hold (race 47722087854 on 5e97f667, #185 in it): 7 skeleton-arrow deaths (+2 pillager, 1 stray). fire hold ended "healed" in 168 of 179 holds, 100 within 20 ticks (under-fire defend begun at/near full health is healed at once) -> next task walks back into the line (rs-l03-b00 9x, rs-l04-b03 55x). Secondary: 3-skeleton crowds (rs-l03-b00 end), retreat chases cover (rs-l02-b08).
- Fix 3590736a (worktree fx-combat-168, branch issue-168-hold from main b75b1a25; scratch wip-168-hold): Healed only on a tick with no bow shooter near; note "fire hold: healed, kept (a shooter near)". Test, problem file, brain note done.
- Runs: base main on #168 snapshot (near-village, stone_pickaxe lane-2) 47756993593; tests probe 47757608319. Next: fix arm on wip-168-hold same snapshot when base is no longer queued. Then count arrow deaths + "kept" notes; the #175 snapshot (shore gear lane-1) pair next.
- Scripts: fx-skel-scripts/patch168h/i/j.ts; data fx-skel-runs/47722087854.
- 10:55 PM #175 lead (rs-l01-b10, 47722087854 lane-1, shore): NOT the healed exit. At 4.9 hp (starving, explore for food) a skeleton at 11.7: planner under_fire says seen_body; same tick defend "retreat to cover at (133,-18,-14) from (133,-18,-14)" then "in cover at (134,-18,-13)" and ends after 0 ticks; arrows hit at 48880, 48940 -> dead. Cover judged on another feet cell than the planner's / arrow already in flight. Needs `why` at tick 48880 on the recording (probe). Do after #168's pair.
- why probe for #175 rs-l01-b10 @48860-48940: 47757737153 (probe-out/b10-<t>.txt)
- 11:05 PM why 47757737153 (#175 rs-l01-b10 @48880): bot (133.01,-18,-14.82) 4.9 hp, food 11 sat 0, NO food held, in a wide open deepslate cavern; skeleton 10.8 at (125.3,-17.6,-22.3), arrow just loosed. Cover search admits the bot's own cell (judged at cell centre, body off-centre still seen) -> "retreat to cover at X from X", done in 0 ticks. Main cause there: starving at the danger line in the open. Minor structural lead: cover_cells should judge the feet cell at the body's real pos (or arrive centred). Not pursued yet.
- Tests probe 1 failed: test called fire_hold_step with server ticks; plan clock is w.ticks -> Long. Fixed 8014724b (wip-168-hold); probe 47760266805.
- 11:09 PM: tests probe 47760266805 GREEN on 8014724b. FIX arm 47761512164 (wip-168-hold 8014724b, #168 snapshot 2x4). Base 47756993593 in progress.
- 11:35 PM BASE main 47756993593 on #168 snapshot: 3/8 skeleton-arrow deaths (1 creeper, 3 cap, 1 no-progress); only 1 healed exit -> other shape: rs-l01-b01 cover retreats end at the sight edge, seen next tick, 5 defends of 0 ticks in 40, 9 arrows. 65/451 retreats chose the bot's own cell.
- Fix 2: 32687da8 (wip-168-hold): cover walk in hand goes on past the edge (note "cover walk kept past the edge"), feet's own cell never cover. Test a_cover_walk_goes_on_past_the_edge_of_sight. Probe 47764741319.
- Arms: fix1-only 47761512164 (8014724b) running. Next: fix1+2 arm on 32687da8 once probe green and nothing of mine queued. Judge on fix1+2 vs base.
- Script: fx-skel-scripts/arm168.ts <dir> (endings + hold counts). Add "cover walk kept" count.
- 11:51 PM: probe 47764741319 green (11 tests). FIX1+2 arm 47767104105 (32687da8). fix1-only 47761512164 still running.
- 12:01 AM: FIX1-only 47761512164: arrow 2/8 (base 3/8), zombie 2, cap 3, np 1; kept fired 1, arrows taken 16 (base 24). Noise-level. Waiting fix1+2 47767104105.
- 12:50 AM FIX1+2 47767104105 (32687da8): arrow 2/8 (base 3/8), zombie 1, witch 1, cap 4; edge fired 8, ownCell 0 (base 9), arrows taken 16 (base 24). Snapshot still stops there -> not closable yet. Remaining shape (rs-l01-b00): shot at 7.4 hp while stairs dig-in; cover reached each time but the skeleton (4.6 below) moves and re-finds a line; cover chased cell to cell to death. Next idea: block the line / shelter_block when cover keeps being re-seen.
- PR #199 merged (e12b937a). Main now 853d1d15; merged into issue-168-hold eb51c971 (pushed wip-168-hold).
- Second pair for 16/arm: base2 main 853d1d15 47773791637 (queued). fix2 on eb51c971 next, when base2 isn't queued.
- 1:03 AM: base2 47773791637 lanes running; FIX2 arm dispatched on eb51c971 (see next line)
- FIX2 arm 47776909556 (eb51c971).
- 1:58 AM: BASE2 47773791637 (main 853d1d15): arrow 0/8 (6 cap, 2 no-progress); arrows taken 5. Main pooled 3/16. Fix1+2 so far 2/8 (47767104105); fix2 47776909556 running.
- 3:05 AM FIX2 47776909556 (eb51c971): arrow 1/8, zombie 1, spider 1, cap 5. POOLED: main 3/16 arrow (29 arrows taken, 9 own-cell) vs fix 3/16 (20 taken, 0 own-cell; edge 9, kept 1); fix other deaths 4 vs main 1. NO GAIN -> HELD BACK, not READY. Written in docs/problems/under-fire.md (ba8bc5b2 on wip-168-hold / branch issue-168-hold, not pushed as issue-*).
- Fifth wall (the real remaining cause): a moving skeleton re-finds a line into each cover cell; bot chases cell to cell. Next: seal the line under fire (cover::shelter_block, as take_cover does in the Nether) when a cover reached is seen again within a hold/defend chain. Then re-judge on the same snapshot, 16/arm.
- 2:59 AM: SEAL fix cd002848 (wip-168-hold): Plan::fire_seal at 2nd under-fire defend of a hold, block into the line (cover::shelter_block), max 6/hold, note "fire seal N at". Probe 47795461208; SEAL arm 47795491495 (8 bots; then a second arm for 16). Compare vs main 3/16.
- probe 47795461208 green (12 tests, exit 0) on cd002848.
- 3:34 AM: SEAL arm2 47801501773 (cd002848). arm1 47795491495 lane 1 done, lane 0 running.
- 4:35 AM SEAL arm1 47795491495: arrow 1/8 (creeper 1, cap 3, NP 3 (2 idle, 1 dig)). Seal fired 6x, all in the bot that died (rs-l01-b03): only 2 cobblestone used for 6 seals; seals 2-4 same cell (87,5,23), 5-6 at (86,4,24) which the bot then walked into -> placements failing (body-adjacent cell? click pending?). Entered at 11 hp. Main pooled 3/16 (b75b1a25 3/8, 853d1d15 0/8).
- 4:25 AM SEAL arm2 47801501773: arrow 1/8, zombie 2, cap 5; seal 4. SEAL pooled 2/16 arrow vs main 3/16; all deaths 4/16 both. Docs 1f0a1fb5 pushed (wip-168-hold). Draft body pr-168b.md (pr-168.md is #185's). ASK.txt line filed (ship as Part of / close by non-repro on 853d1d15 0/8 / dig on).

## HANDOFF (Dec 7, 4:25 AM, fx-combat)
- #168 (reopened): traced and written in docs/problems/under-fire.md walls 3-5 on branch issue-168-hold @ 1f0a1fb5 (worktree /storage/Developer/rs-agents/fx-combat-168; scratch wip-168-hold; target dir rs-targets/fx-skel). Main merged in at 853d1d15. Not pushed as issue-*, no CI yet. Draft body pr-168b.md.
- Result: arrow deaths main 3/16 vs final head 2/16 on #168's snapshot: not a clearance. Waiting on director's ruling (ASK.txt 04:21).
- If told to ship: check CI count (<4 ci.yml), push branch issue-168-hold, CI, READY line "Part of #168" with pr-168b.md.
- If told to dig on: the seal's placements fail (6 noted, 2 cobblestone spent, rs-l01-b03 47795491495): detect a failed placement (block update absent) and pick another cell, and keep cells adjacent to the body box out.
- Other open combat: #203 zombie (4 bots), #201 warden (5; pale-garden, a deep-dark matter), #200 creeper (5), #175 skeleton at ready (9; primary case is starving at 4.9 hp in an open cavern, see 11:05 PM note).
- Scripts: fx-skel-scripts/arm168.ts <dir> (endings + hold/edge/seal counts), hits.ts, arrows.ts. Runs data in fx-skel-runs/<run>/b.

## DIRECTOR (Dec 7, 4:35 AM): your ASK
Do not ship 1f0a1fb5: 3/16 to 2/16 arrow deaths with all deaths 4/16 both is no measurable gain. #168 stays open, because main reproduces it about 1 in 6 pooled (not a non-repro case); note the finding on the issue. Next, by bots lost on the wall leg: #175 (skeleton at ready, 9 bots; the primary case starves at 4.9 hp in an open cavern, so food and healing may be the real cause), then #200 (creeper, 5), #203 (zombie, 4). #201 (warden, pale-garden deep dark) last: the fix is likely "leave the deep dark", a sight rule.

## fx-combat (Dec 7, 4:45 AM): #175
- #168 finding posted (issuecomment-7480652419); 1f0a1fb5 not shipped (director).
- #175 cause (rs-l03-b04, 47778094173, = the issue's snapshot): health 4.9 from tick 19000 to 35000, food 15-16, nothing edible held, underground mining. food_leg and the hunt row fire only when hungry (<14): a hurt bot at food 14-17 with no food never heals (regen needs 18). Other cases (47744845996 rs-l00-b10 food 8, rs-l03-b12 food 5, 0 food gained) are starving ones the food look already covers but fails.
- Fix plan: worktree fx-combat-175, branch issue-175-heal (from main 59de0553): starved = (hungry || hurt under engage_health with food < HEALS_FROM) && nothing held, in food_leg and the hunt row; note "food: hurt, no healing" when it fires.
- BASE arm main 47811076321 (badlands snapshot lane-3, 2x4). Data dir fx-skel-runs/47778094173, 47744845996.
- 4:55 AM: fix f7a83c8f on issue-175-heal (worktree fx-combat-175), pushed scratch wip-175-heal. Tests probe 47811853240. FIX arm: dispatch on wip-175-heal same snapshot once base 47811076321 is no longer queued (push note: one arm at a time). Script patch175a.ts.
- 5:10 AM #200 (creeper) leads, not worked yet: rs-l02-b02 (47722087854) is on 5e97f667, before #191 standoff fix: discard. rs-l01-b04 (47744845996, d07c5463, health 16.8, iron chest/helm/legs): creeper retreat with a zombie pressing, "retreat way out: none (4 tries spent)", sprint cut every stop ("sprint hold not doubled, never-fight retreat ... held 20 ticks"), backs off facing (keys B) and the creeper closes 5.8 -> 2.5, primed. rs-l04-b00 (same race, health 16.9, food 20): TWO creepers, retreat from 32242 while 32245 primes at 2 (defend targets one creeper). Read sprint.rs pace_gate stops/HOLD_TICKS and defend's retreat away-from-all-creepers next.
- 5:25 AM #200: fix e476c5e7 on issue-200-creepers (worktree fx-combat-200, from main 59de0553), scratch wip-200-creepers: retreat turns to a nearer (by NEARER_BY 1.0) seen never-fought foe; note "defend turned to the nearer". Test probe 47812586210. Arms on #200 snapshot (beached-wreck, 47744845996 lane-1) after #175's. Scripts patch200a/b.ts.
- 5:35 AM #203 case rs-l05-b01 (47778094173 lane-5, jungle) = the #175 shape: 2.6 hp from 15360 to 28560 at food 14-16, nothing held, then a zombie. #175's fix should cover it; judge on #203's snapshot (lane-5 jungle? the body's reproduce names lane-1 far-stronghold: rs-l01-b00 died at 0.1 hp after 9 hits in a walk-to-log, low health only 560 ticks) later.
- 5:53 AM: #175 tests probe 47811853240 GREEN. FIX arm 47814214442 (wip-175-heal f7a83c8f, same snapshot 2x4). Base 47811076321 running.
- 05:06: #200 probe 47812586210 GREEN on e476c5e7.
- 5:22 AM BASE #175 47811076321 (main 59de0553): 0/8 skeleton deaths (6 cap, 2 NP); lowTicks 50380 (b02 9300, l01-b02 21300, l01-b03 19780); 6 up-for-food notes. #175 CLOSED by me (non-repro rule). Fix ships Part of #175 (and #203 rs-l05-b01 shape), judged on lowTicks + deaths vs fix arm 47814214442. Script fx-skel-scripts/arm175.ts <dir>.
- 5:23 AM #200 BASE arm main 47819355316 (beached-wreck lane-1 snapshot, 2x4). Fix arm on wip-200-creepers next.
- base 47811076321 senses (200-tick rows): hurt-only (hp<=8, food 14-17) 162 rows (l01-b02 96, l01-b03 66); hurt-hungry 87. Judge metric for the fix arm.
- 5:45 AM FIX #175 47814214442 (evidence, publish queued): 0 hurt-only rows, 0 'hurt, no healing' firings (state never arose); lowTicks 9520 vs base 50380, deaths pending batches. Not attributable. Next: second pair base2 main + fix2 wip-175-heal on same snapshot when nothing of mine queued.
- 5:50 AM FIX #175 47814214442 FINAL: 0/8 deaths (7 cap, 1 NP), hurt-only 0 rows, firings 0 (state never arose; 3 bots starved to food 0 instead). Not attributable. FIX2 arm 47823925652 (wip-175-heal). Replan probe 47824069487 on base rs-l01-b02 @14900 and rs-l01-b03 @16300 (hurt-only onsets) with the fix: does "food: hurt, no healing" fire? (probe-out/b02.txt, b03.txt)
- 6:10 AM replan probe 47824069487: at both onsets (14900, 16300) it is dusk: food_leg stands down at dusk by design, 5-6 skeletons near, "night: mining". No firing (expected). Both bots stayed hurt-only all next day (tick 23840-34000, 5.9/5.2 hp, food 14-15). Replan at 25000 (day) fix vs main: probe 47826703730 (probe-out/b0X-fix.txt, -main.txt). #200 base 47819355316 publish queued; FIX2 #175 47823925652 running.
- 6:45 AM replan probe 47826703730 (day, tick 25000) on base rs-l01-b02/b03: FIX fires in both ("food: hurt, no healing" -> look for food -> explore), MAIN's planner no food note at all. Note text fix committed on issue-175-heal (pushed wip-175-heal).
- #200 BASE 47819355316 (main): 0/8 creeper deaths (6 cap, zombie 1, skeleton 1). #200 CLOSED by me (non-repro). Fix e476c5e7 ships Part of #200 after a fix arm counts "defend turned to the nearer" firings (dispatch when #175 FIX2 47823925652 frees runners).
- 7:30 AM #200 FIX arm 47837185590 (wip-200-creepers e476c5e7). pr-175.md drafted (RESULT_PENDING for FIX2).
- FIX2 #175 47823925652 evidence: rs-l00-b01 hurt-only 71 rows; "food: hurt, no healing" fired at 23260 (dawn), look 4 walks (rabbits 113/87 off), nothing gained, "food look over", rest 6000. Path fires; the badlands look finds no food (existing look's limit). Final batches pending (publish).
- 7:55 AM FIX2 #175 47823925652 FINAL: 3/8 deaths (skeleton 1 = rs-l00-b01, the bot the path fired in twice: long food look toward rabbits 91-113 off at 6.1 hp, shooter in range, creeper retreat, 2 arrows; zombie 2 no firings). Pooled fix 3/16 vs main 0/8. HELD BACK (no gain; director's #168 ruling). Written in docs/problems/hurt-no-heal.md "Judged" on issue-175-heal, pushed wip-175-heal. pr-175.md is moot. Lead: hurt-only trip takes only food in reach, or stands down with a shooter in range.
- 8:00 AM #203 primary rs-l01-b00 (47778094173 lane-1): 8 skeleton arrows 23460-24000 -> 0.05 hp at food 16 (hurt-only again), retreat from zombie ended at 7.4 ("defended", 100 ticks), walk-to-log resumed, zombie hit at 24320. ASK.txt line filed (narrower hurt-only trip next unless told otherwise).
- 8:20 AM narrower trip 96694341 on issue-175-heal (wip-175-heal): hurt_only takes only food within starving_radius or crops, no explore, no walk while a shooter sees ("food: hurt, held (shooter)", Up.shot_held). Tests probe 47839869938. Next: FIX3 arm on #175 snapshot (+ need main pair 2 for 16/arm). #200 fix arm 47837185590 still QUEUED (fleet busy).
- 07:32: probe 47839869938 failed only on an over-strict test assertion (log explore after a dry look); fixed ea384c65, probe 47843021408. FIX3 arm on #175 snapshot after #200 fix arm 47837185590 frees runners.
- 07:47: tests probe 47843021408 GREEN (ea384c65). FIX3 arm 47846066873 (wip-175-heal ea384c65, #175 snapshot). #200 fix arm 47837185590 lanes running.
- 8:05 AM (Denver, by date) #200 FIX arm 47837185590 (e476c5e7): 8/8 cap, 0 deaths (main 47819355316: 2 deaths, zombie+skeleton, 0 creeper); "defend turned to the nearer" fired 0. Replan probe 47849174774 on 47744845996 rs-l04-b00 @98040/98060/98080, fix vs main, for a firing count.
- 08:18: #200 replan 47849174774: turn fires (step 25) then flips back (step 41) between two creepers; main ran straight to 17.8. HELD BACK (0 race firings, flip). Written creeper-standoff.md 'Judged' (wip-200-creepers). Lead: away step weighs all near creepers. Waiting FIX3 #175 47846066873.
- 08:34: FIX3 47846066873: 1/8 deaths (skeleton, no firing); hurt-only bot l01-b01 fired 2x, held by spawner, no food in reach, NP idle at 4.9. HELD BACK. ASK line filed. Next: #203 base on its snapshot (lane-1 far-stronghold) for repro; then #201.
- 08:34: #203 BASE main 47855793134 (far-stronghold lane-1 snapshot).
- 8:45 AM #201 (warden): cause rs-l06-b04 (47778094173 lane-6): lava-hunt stairs down to y-54, shriek at 7 (55380), warden nearby_close at 10 (55460), dug 10 more stairs tasks, sonic boom 60180-60380. Fix 7ab5f52a on issue-201-warden (worktree fx-combat-201, from main 63224924), scratch wip-201-warden: crates/plan/src/warden.rs alarm (warden sound/shriek within 32, last 1200 ticks) -> Plan::warden_leave first in decide: stairs up; notes "warden: leave the deep dark". Tests tests/warden_leave.rs; probe 47857256205. docs/problems/warden.md, iron-search note. Next: replan probe on rs-l06-b04 @55500 fix vs main; base + fix arms on #201 snapshot (lane-6 pale-garden).
- #203 BASE 47855793134 running.
- 09:07: #201 tests probe 47857256205 GREEN (7ab5f52a). Replan probe 47862473311 on rs-l06-b04 @55540/58720 fix vs main.
- 9:25 AM replan 47862473311: #201 fix fires at 55540 (stairs up), main explores; at 58720 only sensor clicks -> sensors added to the alarm, 479a6fbb (wip-201-warden). #201 BASE main 47866176726 (pale-garden lane-6, 2x4). FIX arm on wip-201-warden 479a6fbb next when base no longer queued.
- #203 BASE 47855793134: 0/8 zombie (5 cap, 2 NP place, 1 creeper). #203 CLOSED by me (non-repro), hurt-only noted.
- 09:40: #201 FIX arm 47869359016 (wip-201-warden 479a6fbb). Script arm201.ts. Tests probe for 479a6fbb still to run before CI.
- 10:31: #201 BASE 47866176726: 0/8 warden (5 cap, 3 skeleton arrow), no warden heard. #201 CLOSED by me (non-repro). Fix to ship Part of #201 if fix arm 47869359016 shows no harm.
- 10:31: tests probe 47879781185 on 479a6fbb.
- 10:52: #201 FIX arm 47869359016 (479a6fbb with sensors): 125 leaves on sensor clicks only, no warden heard; deaths 2 creeper 1 skeleton (none in a climb), 2 caps spent climbing. Sensors reverted 56e44b2b; merged main -> issue-201-warden 68e40aaf pushed, CI 47883905773. pr-201.md written (CI 48158568811). Next: CI green -> fill CI id, READY 'Part of #201'.

## HANDOFF (Dec 7, 11:27 AM, fx-combat)
- READY: issue-201-warden 68e40aaf (contains main c152ddb2), CI 47883905773 green, body pr-201.md, Part of #201. Worktree fx-combat-201. On resume: check merge; if sent back, fix and re-READY; if main moves and conflicts, merge main in that worktree (commit inside nix develop).
- CLOSED by me today (non-repro rule, main 0/8 each, cause traced on each issue): #175 (47811076321), #200 (47819355316), #203 (47855793134), #201 (47866176726). #168 stays open (finding posted).
- HELD BACK, no gain (written up, not shipped): #175 hurt-only food trip, branch issue-175-heal 4cf26db8 (wip-175-heal), docs/problems/hurt-no-heal.md "Judged": main 0/8 vs full trip 3/16 and narrow trip 1/8 on #175's snapshot; the hurt bots there find no food in reach. It is a food-supply wall (reserve before the mining leg), flagged in ASK.txt. #200 nearer-creeper turn, branch issue-200-creepers bd3c1bf5 (wip-200-creepers): 0 race firings, the replan shows it flipping between two creepers; lead: away step weighs every near creeper.
- Scratch refs of mine (deletable): wip-171-knock, wip-168-hold, wip-175-heal, wip-200-creepers, wip-201-warden.
- Open band:combat issues not yet worked: #237 (skeleton at stone_pickaxe), #226 and #205 (inwall), #209 (cave spider).
- Scripts: fx-skel-scripts/arm175.ts, arm201.ts <dir> (endings + new-path counts).

## fx-combat (Dec 7, 11:39 AM)
- PR #249 (issue-201-warden 68e40aaf) open, not merged yet.
- #171 (zombie, 34 bots) cause from wide race 47819125662 (fx-skel-runs/47819125662/b): 14 of 18 dig-ins fail at once "the feet left the shaft" (knock before the first dig); 3 of 5 dug-in shafts open at the sides (fell into a cave), sealed bots struck to death. Written docs/problems/dig-in.md.
- Fix 7d23248f on issue-171-dig-in (worktree fx-combat-171, from main c152ddb2), scratch wip-171-dig-in: knock re-anchors (KNOCKS 3), Phase::Wall walls open sides, hold ends on a melee hit. Notes: "dig in knocked to", "dug in open:", "walled a side:", "struck while held".
- Tests probe 47893100135. BASE arm main 47893158044 (ref race-171-base, #171/#168 snapshot lane-0 stone_pickaxe, 2x4). FIX arm on wip-171-dig-in after probe green.
- #178 (creeper, 17): rs-l04-b06 retreated from creeper 25557 at 17 while 25559 walked in and blew at 2 (the never-fought turn only fired from a fought foe). Fix 2e48bcbe on issue-178-creepers (worktree fx-combat-178), scratch wip-178-creepers: foe out of flee_radius -> turn to the nearest within it, note "(out of the radius)". Tests probe 47893913565. Arms: #178 snapshot = race-47819125662 lane-1 stone_pickaxe, seed fresh-183171998693169592. Script arm171.ts counts dig-in notes.
- 12:04 PM: probes GREEN: 47893100135 (#171 7d23248f), 47893913565 (#178 2e48bcbe). Arms: #171 BASE 47893158044 (main) / FIX 47898028861 (wip-171-dig-in), lane-0 snapshot. #178 BASE 47898035428 (race-178-base=main c152ddb2) / FIX 47898044740 (wip-178-creepers), lane-1 snapshot. Judge: node fx-skel-scripts/arm171.ts <dir> (dig-in notes); #178 count 'out of the radius' and creeper deaths.
- 12:30 PM: #171 BASE lane-0 47893158044: 1/8 zombie (no dig-in at all), 1 inWall, 6 cap: lane-0 does not exercise dig-in. Added #171 FIX arm on lane-1 (dungeon world) 47900831432 (ref race-171-l1 = 7d23248f); its base = #178 BASE 47898035428 (main, lane-1). Lane-0 fix arm 47898028861 still useful as a no-harm check.
- 1:21 PM: ARMS DONE (insight jobs show cancelled, batches in). #171 lane-0: main 1/8 zombie, fix 47898028861 1/8 zombie, 0 dig-ins either. Lane-1: main(178 base) 47898035428 0 zombie/1 creeper(cornered, not far-creeper), 0 dig-ins; 178-fix 47898044740 (main+178) 1 zombie, 5 dig-ins ALL 'feet left the shaft' (the defect on main); 171-fix 47900831432 0 zombie, 0 dig-ins. #178: 'out of the radius' fired 0; base creeper death was single-creeper cornered. Replan probe 47910387846 (race-171-l1) on 47898044740 lane-0 knocks rs-l00-b01 @6120/6480, rs-l00-b00 @24320/24500, fix vs main.
- #178 replan probe 47910449025 (wip-178-creepers) on 47819125662 lane-4 rs-l04-b06 @53580/53700/53800 fix vs main.
- 1:43 PM: replan probes useless for knocks (open loop: no mob hits); #178 replan fix==main. Merge of 171+178 refused by hook (E0658, likely shared target dir staleness), so race-combat-l1 = 7d23248f (171 only). Two more #171 FIX arms lane-1: 47914544184, 47914528675. Main moved 31 commits: merge main into both branches before final push.

## HANDOFF (Dec 7, 2:37 PM, fx-combat)
- PR #249 (#201, 68e40aaf) still open (main merges it).
- #171 fix: branch issue-171-dig-in 8c5626eb (main merged at d17770ef, pushed as wip-171-dig-in, NOT as issue-*), worktree fx-combat-171. Judged in docs/problems/dig-in.md: 0 firings in 32 fix bots (no dig-in began); main 24 bots: 5 dig-ins all failed on a knock. HELD; ASK.txt line filed (ship Part of on defect evidence, or wait for a wide race).
- #178 fix: issue-178-creepers 2e48bcbe (wip-178-creepers), worktree fx-combat-178; 0 firings; base 1/8 creeper (cornered, other shape). HELD, same ASK.
- If told to ship #171: check ci.yml count (<3/4), push issue-171-dig-in, CI, write pr-171.md (Part of #171, evidence = Judged section + tests), READY line.
- Next by bots lost: #168 skeleton (57): 7/9 deaths in 47819125662 are "retreat to cover" loops with shooters 3-10 off (cover breaks as they move). Then #226/#205 inwall, #209 cave spider, #237.
- Scratch refs of mine: wip-171-dig-in, wip-178-creepers, race-171-base, race-178-base, race-171-l1, race-combat-l1. Data: fx-skel-runs/<run>/b; script fx-skel-scripts/arm171.ts.

## DIRECTOR (Dec 7, 3:05 PM): #168 first, the biggest combat issue (57 bots)
Your own read: 7 of 9 deaths are retreat-to-cover loops, with shooters 3 to 10 blocks off, because cover breaks as skeletons move. A player does not keep retreating from a skeleton at 3 to 10 blocks. They close in and kill it with the sword (a skeleton has 20 hp; the iron sword takes 3 or 4 hits), shield up while approaching if a shield is held, or put a block between when two or more archers see them. Make "engage a lone close skeleton" win over "retreat to cover" when health allows, and count kills, arrows taken and deaths before vs after on #168's snapshot plus the wide race's cases. #249 merged already.

## fx-combat (Dec 7, 3:08 PM): #168 close-in
- Wide race 47819125662: 9 bow deaths, 7 cover loops ("in cover" then shot in that cell), fights given up on "no way" (straight close-in only). Script fx-skel-scripts/skel168.ts <lanes dir> (bow deaths, arrows, uf, close-ins).
- Fix da6c0681 on issue-168-close (worktree fx-combat-close, from main a435bcbb), scratch wip-168-close: plan::close_in: lone bow shooter <=10, health >13 -> Fight (closing, held to danger 8), routed close-in for bow shooters <=10, refusal memory. Notes "defend Skeleton N (close in)", "close in on ... by a route", "close in on ...: no way". Doc under-fire.md wall 6. Brain note combat-and-pacing still to bump.
- Tests probe 47930721226. BASE 47930733529 (race-168c-base = main a435bcbb), FIX 47930753928 (wip-168-close), #168 snapshot lane-0, 2x4.
- 3:22 PM: probe 47930721226 failed on the step-up route test (no headroom); fixed 25ec3555 (+ brain note 56dd1162), pushed wip-168-close, new tests probe. FIX arm 47930753928 runs da6c0681 (same plan code). Base 47930733529 queued.
- 4:05 PM: tests probe 47932889000 GREEN (25ec3555). FIX lane-0 47930753928: 8/8 cap, 0 arrows taken, 0 close-ins (snapshot does not exercise it). Base lane-0 47930733529 still running. Lane-4 (cold) arms: BASE 47939980264 (race-168c-base), FIX 47939984941 (wip-168-close). Judge: node fx-skel-scripts/skel168.ts fx-skel-runs/<run>/b/lanes.
- 5:25 PM: lane-0 BASE 47930733529: 0 arrows (no repro). Lane-4 cold: BASE 47939980264 2/8 arrow deaths (cover loops; b03 = one archer 3.3 off at 15 hp), 9 arrows, 1 drown; FIX 47939984941 0/8 arrow, 6 arrows, 3 zombie deaths (l00-b01 route fired 1x then a spider+zombie crowd; l01-b00/b03 no new path); close-in fired 1x (rs-l01-b00 @5200: 7.5 off, 16 hp, 3 landed, skeleton dead in 80 ticks, back to work at 12). Lane-5 jungle pair: BASE 47951517407, FIX 47951522186.
- 6:25 PM: lane-5 jungle BASE 47951517407 1/8 arrow death (rs-l01-b01, one archer 12.5->4.7 off, 18->0 via 10 cover retreats), 12 arrows; FIX 47951522186 8/8 cap, 0 arrows. Pooled lanes 4+5: base 3/16 arrow deaths, 21 arrows, all deaths 4/16; fix 0/16 arrow, 6 arrows, all deaths 3/16 (zombie). Merged main 4f84fd3c -> 373e7a8b (clippy clean), pushed wip-168-close. Replan probe: l4 b03@14800, l5 b01@30940 fix vs main.
- 6:55 PM: replan 47959869138: base l4 rs-l00-b03 @14800 fix routes in (step 3), main gives up no-way (step 22). Merged main 75140cc1 -> 7e4009ee, pushed issue-168-close, CI 47962331215. Body pr-168c.md (CI 48158568811). On green: fill CI id, READY line 'Part of #168', exit.

## fx-combat (Dec 8, 10:05 AM): resume
- CI 47962331215 on 7e4009ee GREEN. Main moved 18; merged clean -> 14c38898, pushed issue-168-close, CI 48113583754. pr-168c.md filled. On green: READY line 'Part of #168', exit. If red: run_log, fix in fx-combat-close.
- Next after #168 ships: open band:combat (Dec 8): 280 zombie@stone_pickaxe, 268 skeleton@log, 254 cave_spider@gear, 237, 226/205 inwall, 209, 203/201/200/175 reopened (hal), 194 spider, 178, 171. #171/#178 fixes still HELD (ASK 12-07 14:37, unanswered).
- 10:44 AM: CI 48113583754 on 14c38898: all 7 jobs green, ci-ok aggregate queued for a runner. READY line filed (Part of #168). Exited. On resume: confirm ci-ok passed (re-run it if it failed on infra), check merge; then the next combat issue from the Dec 8 list.

## fx-combat (Dec 8, 11:05 AM): resume 2
- PR #285 (issue-168-close) open; merger updated it to 0953fb66 (main 3c13a297), CI queued. Retitled "fix(plan): close in on a lone bow shooter ... (168)", body now "Closes #168" (director's item). pr-168c.md line 3 edited to match.
- Combat by bots lost (Dec 8): 168 97, 171 68, 178 31, 203 23, 175 22, 226 14, 201 12, 200 12, 237 10, 254 9, 194 7, 209 6, 268 5, 205 5, 280 3. Next: #171 (fix 8c5626eb held, 0 firings) - read #171's new cases.
- 11:25 AM: #171 judge snapshot = race-48044024988/snapshot-stone_pickaxe-48044024988-race-48044024988-lane-4.tar.zst, seed near-village (all 3 issue cases: dig-in begun, failed at once "feet left the shaft"; lane had 4/14 zombie deaths, b04 also ping-pong "defend switched" x35). Data fx-skel-runs/48044024988/b.
- issue-171-dig-in merged main -> 1401c7a9 (clippy clean), pushed wip-171-dig-in. FIX arm 48125760539 (2x4). BASE arm on main: dispatch when FIX leaves the queue (12 queued fleet-wide). Judge: dig-in notes + zombie deaths, node fx-skel-scripts/arm171.ts <dir>.
- 11:50 AM: second #171 cause: defend target ping-pong (pressing() branch 2: any zombie when a zombie just hit; own >4 -> switch; each switch clears flee/cover/no_way). Fix 8f1b9eaa on issue-171-switch (worktree fx-combat-switch, from main 3c13a297), scratch wip-171-switch: Defend::kept_from, note "defend kept on". docs/problems/defend-switch.md, brain combat-and-pacing bumped. Tests probe 48126614727.
- Arms needed on the lane-4 snapshot: BASE main (shared for both fixes), SWITCH FIX on wip-171-switch. Dispatch when nothing of mine is queued. DIG-IN FIX arm 48125760539 in progress.
- 12:10 PM: switch tests probe 48126614727 GREEN. BASE arm (main) 48128675744 dispatched. SWITCH FIX arm still to dispatch (when BASE leaves the queue). Judge: node fx-skel-scripts/arm171b.ts <dir> (adds switched/kept counts).
- 11:37 AM-ish (18:37Z): SWITCH FIX arm 48132367904 dispatched (wip-171-switch 8f1b9eaa). BASE 48128675744 in progress, DIG-IN FIX 48125760539 in progress.
- 12:40 PM: DIG-IN arm 48125760539 judged (fx-skel-runs/48125760539/b): knocked 5, left-shaft 0, sealed 0, 3/8 zombie deaths (dig-ins begin at 2.6-11 hp in contact; die digging). Dig-in fix: mechanism works, no outcome gain -> HOLD.
- Third cause, the big one: NO SWORD. Race rows make no sword before iron_sword at gear (only end-kit web-sword row by chance). Swordless 7 bots: 6 zombie deaths; sword-makers 15: 1 zombie death. Fix 562f7ef0 (on issue-171-switch, on top of 8f1b9eaa): stone-sword row, Plan::sword_wanted, notes "stone sword: made ahead"/"held"/"not makeable". defend-switch.md wall 2, brain goal-table-and-needs. Pushed wip-171-sword; tests probe 48136413034 (cargo test -p plan).
- Next: when probe green and SWITCH arm 48132367904 leaves the queue, SWORD arm on wip-171-sword (same snapshot). Judge: arm171b.ts + count "stone sword" notes + sword crafted per bot.
- 12:58 PM: BASE 48128675744 judged: 1/8 zombie (l00-b03, HAD stone sword from 9880 + iron), 2 arrow (l01-b00 stone sword; l01-b03 none), 1 inWall, 4 cap; switched 14, dig-in 1 (left shaft). Sword correlation weaker in base; sword arm must decide. Base zombie rate low (1/8): pool more bots per arm if needed.
- 1:10 PM: PR #285 MERGED (#168 closes). Probe 48136413034 and SWITCH arm 48132367904 still running.
- 1:30 PM: sword probe 48136413034 GREEN. SWORD arm 48143296038 (wip-171-sword 562f7ef0) running. SWITCH arm 48132367904 running.
- 1:50 PM: SWITCH arm 48132367904 judged: 7 cap, 1 drown, 0 combat deaths; kept fired 5 (l00-b02 4x, survived at 10.7; l00-b00 1x), switched 15. vs BASE 48128675744: 1 zombie, 2 arrow, 1 inWall, 4 cap. SWORD arm 48143296038 running.

## fx-combat (Dec 8, 1:12 PM): resume 3 (Orca tab)
- Worktrees clean. SWORD arm 48143296038 still in progress; background check at ~1:27 PM. No replay-case tool on main yet (step 2 N/A).
- Plan: judge SWORD arm with arm171b.ts; if switch+sword holds 0 combat deaths with sword notes firing, ship issue-171-switch (562f7ef0, both commits) after merging main; else ship switch alone (8f1b9eaa).

## fx-combat (Dec 8, 1:55 PM): #171 shipping
- SWORD arm 48143296038 judged: 7 cap, 1 NoProgress (l01-b02 stairs Boxed x579 by water, stall band, not sword), 0 combat deaths; sword made+held 8/8; kept 0, switched 1.
- Shipping switch+sword as Part of #171 (issue cases rotated to race 48090188041, other seeds; base only 1/8 zombie). Merged main -> 1b89298d (brain frontmatter conflict, kept ours), pushed issue-171-switch. Body pr-171s.md (CI 48158568811). On green: fill CI id, READY line, then next combat issue (#178 held fix; then 203/175/226...).
- Dig-in fix (issue-171-dig-in) stays HELD (no outcome gain).
- 2:15 PM: #178 next. BASE arm on main (issue reproduce cmd, snapshot 48090188041 lane-0, seed fresh-179134877057806172) = 48158744492. Lead cases (fx-skel-runs/48090188041/b): both cornered (way out "none", sprint refused wall), creeper walks in, never struck, one blast kills at 14.3/19. Fix on issue-178-cornered (worktree fx-combat-cornered, from main 249909d6), uncommitted while tests run: Defend::cornered_strikes, note "cornered: strike Creeper N at d, no way out (why); strike k"; test in retreat_out.rs; creeper-standoff.md wall 2; brain combat-and-pacing. Old held fix issue-178-creepers (2e48bcbe) is a different shape, stays held.
- 2:20 PM: new rule seen (no cargo test/build on hal). The local retreat_out run (started 2:15, before the rule): 8/8 pass incl. new cornered test. Commit hook (clippy) for the #178 fix in flight. From now: tests only via runner probes.
- 2:28 PM: #178 fix committed cfec9e68 (issue-178-cornered), pushed wip-178-cornered. FIX arm 48165407116 (queued), BASE 48158744492 (in progress), same snapshot. Judge: creeper deaths + count "cornered: strike" notes (grep case.txt notes-by-kind). #171 CI 48158568811: 6/7 jobs green, test running.
- 2:43 PM: #171 CI 48158568811 GREEN; READY line filed (Part of #171, pr-171s.md, 1b89298d). Stay through merge (fix conflicts if asked). #178 BASE 48158744492 lanes done, publish queued; FIX 48165407116 queued.
- 3:10 PM: #178 BASE 48158744492 (lane-0 snapshot): 0/8 creeper (1 arrow, 7 cap) = NO REPRO, cornered=0. Capture problem: BASE arms on the other two case snapshots: lane-5 beached-wreck 48173091290, 48044024988 lane-0 fresh-127632163573961027 (id below). FIX 48165407116 (lane-0) running. FIX arms on the reproducing snapshot only.
  - fresh-127632163573961027 BASE id: 48173096314
- 3:50 PM: #178 FIX 48165407116 (lane-0): 0/8 creeper, 1 lava death (l00-b01, new path fired 0x so not the fix), 7 cap; cornered=0. Lane-0 no repro either arm. Waiting BASE 48173091290 (lane-5, queued), 48173096314 (48044024988 lane-0, running).
- 4:15 PM: #178 NO REPRO on main across all 3 case snapshots: 0/24 creeper (48158744492, 48173091290, 48173096314). Commented on #178 (capture problem, stays open). Fix cfec9e68 on wip-178-cornered HELD (unit test only, 0 firings). Next: #237 (skeleton arrow at stone_pickaxe) - reproduces on those same base runs: 48173091290 (beached-wreck, 48090188041 lane-5 snap) 3/8 arrow, 48173096314 (fresh-127632163573961027, 48044024988 lane-0 snap) 2/8, 48158744492 1/8. #171 READY filed; awaiting merge.
- 4:30 PM: correction: "stops at X" = next stage after "reached". My 6 base arrow deaths (reached stone_pickaxe) are #168's signature (closed), 3/3 on beached-wreck at an active TRIAL CHAMBER (no plan handling of trial spawners). ASK filed. #237 (reached table, arrow): BASE reproduce on main 48184061073 (pale-garden, 48044024988 lane-2 table snap). Lead case = lone-skeleton cover loop from 15 hp, on pre-#285 main: close-in may already fix it; judge with node fx-skel-scripts/skel168.ts <dir>/b/lanes.

## DIRECTOR (Dec 8, 4:25 PM)
#168 reopened with the trial-chamber case (beached-wreck lane-5, run 48173091290, 3/8). It is yours. Order by bots lost: #237 first if it loses more, else the trial chamber. Fix direction: an active trial spawner seen (its block and its mobs, exposed faces only) is a danger zone: leave it or never enter, do not fight three shooters at once. Prove on that snapshot, before vs after.

## fx-combat (Dec 8, 5:00 PM): #168 trial chamber (director 4:25 PM)
- Correction: beached-wreck base 48173091290 = 2/8 trial-chamber arrow deaths (l00-b03, l01-b02); l00-b00 heard lane-mate's spawner at 4020, died 13280 on surface (not this wall).
- Fix ba5eb960 on issue-168-trial (worktree fx-combat-trial, from main e3c2f798), scratch wip-168-trial: plan::trial (alarm = trial_spawner level events at an exposed trial_spawner block, 18 range, 1200 ticks, server_ticks clock), stance_for/step -> shooter Retreat, no cover, flee from spawner past 20 (note "trial: away from the spawner", Defend::trial_turns); Plan::trial_leave stairs up ("trial: leave the chamber"). tests/trial.rs (3 tests), docs/problems/trial-chamber.md, brain combat-and-pacing.
- Tests probe 48186626622. FIX arm 48186631779 (beached-wreck lane-5 snap, 2x4) vs BASE 48173091290 (2/8 trial deaths). Judge: arrow deaths in chamber + count trial notes (grep 'trial:' case.txt).
- #237 BASE 48184061073 still running. #178 cornered fix held (no repro).
- 5:22 PM: trial tests probe 48186626622 GREEN.
- 5:45 PM: #237 BASE 48184061073 (pale-garden table snap): 1/8 repro (l01-b00, y160 snowy mountain, skeletons 286/436 + creeper 439, creeper ranked over the skeleton fight, then 5 arrows 17->1 by 5960), also l00-b03 arrow at gear (bow defend at 7.8 hp), l00-b02 NoProgress 24000 in task defend (look later), 1 zombie. k=1: weak; #168 trial first. Data fx-skel-runs/48184061073/b.
- trial FIX 48186631779: lanes done, publish queued.
- 6:12 PM: trial FIX 48186631779: 7 cap, 1 creeper death (l01-b03), 0 arrow; but NO bot met the chamber (0 spawner events) -> no evidence. Second pair on beached-wreck lane-5: FIX 48196912199 (wip-168-trial), BASE 48196916614 (main). Pool chamber-meeting bots: base so far 2 deaths of 3 bots that met it.
- 7:15 PM: trial FIX 48196912199: 6 cap, 1 witch, 1 fall; 0 arrow deaths. Met the chamber: l00-b03 (17 ev, away 1, leave 1) and l01-b01 (14 ev, away 1, leave 1), both survived to cap at gear; l00-b02 leave 1 (spawner 17 off, its own ledger omits far level events). Pooled FIX: 2 bots met chamber, 0 died; BASE so far 3 met, 2 died. BASE 48196916614 running.
- 7:50 PM: BASE2 48196916614: 2/8 trial-chamber arrow deaths (l00-b03, l01-b01), 1 zombie. Pooled main 4/16 vs fix 0/16. Merged main de54e729 -> 8bfa7e2e (NOTE: run git merge under nix develop, else hook uses old rustc), pushed issue-168-trial, CI 48209615976. Body pr-168t.md (Closes #168). On green: READY line.
- 7:42 PM: CI 48209615976 GREEN on 8bfa7e2e; READY filed (Closes #168, pr-168t.md). (Earlier STATE times after 5 PM ran ~15-25 min ahead; trust run ids.) Next: #237 (k=1/8 on 48184061073) or the l00-b02 'NoProgress 24000 in defend' there; #178 cornered fix held.
- 7:48 PM: #171 PR #289 MERGED. 48184061073 l00-b02 NoProgress = creeper standoff 23,000 ticks (Creeper 728 at 5-8, way out none x15, starved food 0) on pale-garden table snap: a #178-standoff/stall shape, not taken. Next: #203 (zombie at ready, 24 bots).
- 7:58 PM: #203 BASE 48215231058 (main, lead snap 48143042042 lane-0 gear, seed fresh-104059122243802234, 2x4 not 8x1 for budget, cap 49240). Lead case rs-l00-b11 (pre-#289 main): hurt 4.5-6 hp at food 12 (no regen), craft-bucket walk back into Zombie 10176 every 20 ticks (11 crafts), then a creeper-rank (Creeper 10198 at 8) vs pressing-zombie (1.8) switch thrash, 11 flips in 40 ticks; zombie at 4.52 hp (one iron-sword blow) never struck under the danger line. Candidate fixes: (a) finish a lone foe in reach whose health <= one blow, even under the danger line; (b) creeper-rank/pressing thrash hysteresis. Decide on the base's cases.
- 8:45 PM: #168 trial PR #300 OPEN (merger). #203 BASE 48215231058 in progress.
- 9:20 PM: #168 PR #300 MERGED. #203 BASE 48215231058: 3/8 zombie deaths (l00-b00, l00-b01, l01-b02), all starving (food 0-2, polar-bear-only snow seed, fights_back skip, food walks dry) -> food cause; ASK filed. 2 NoProgress (idle, defend), 3 cap. Next: #175 (skeleton at ready, 24).
- 9:30 PM: #175 BASE arms on main: far-fortress lane-2 (lead) 48226917751, jungle lane-5 48226921427 (2x4, cap 93060, ~100 min). Cases (fx-skel-runs/48185698354): l02-b13 multi-archer (5 shooters, 7 fights, 13 arrows), l05-b08 lone archer 12.2 off (past close-in 10), 8 under-fire, 0 fights; l05-b11 low-health (6.2 at 1st) cover loop. No trial spawners. Judge with skel168.ts.

## DIRECTOR (Dec 8, 9:20 PM)
#203 stays yours, with the food fix: when geared (iron sword and armour) and starving with no other food seen, hunt a polar bear (food.toml fights_back), never under danger health. It has a reproducing case (3/8, run 48215231058, lead snap 48143042042 lane-0): prove before vs after there. Do it before #175.

## fx-combat (Dec 8, ~9:50 PM): #203 polar bear (director 9:20 PM, before #175)
- Fix d96289c7 on issue-203-bear (worktree fx-combat-bear, from main aa08327a), scratch wip-203-bear: food::geared (iron+ sword held, iron+ armour in slots 5-8), food::bear_hunt_ok (food <= bear_when_geared_food_at_most=6, health > danger), hunt::prey admits fights_back kinds then, ranked last; look note 'hunt: polar_bear after all (geared and starving)'. Tests food.rs (2), docs food.md wall 7.
- Tests probe 48228651800. FIX arm 48228655071 vs BASE 48215231058 (3/8 zombie, all starving). Judge: zombie/starve deaths + 'after all' notes + 'hunt PolarBear' task starts.
- Caveat noted: only l00-b01 had a bear near; bots' village fetch listed food (apple, bread, cod, potato, salmon) at (127,63,-284), not taken - possible better fix.
- #175 BASE arms 48226917751 / 48226921427 running (park until #203 done).
- 10:24 PM: bear tests probe 48228651800 GREEN. FIX 48228655071, #175 bases running.
- 11:25 PM: #203 bear FIX 48228655071: 0 bear hunts (path noted 1x, bears out of sight), 2 zombie (food 6, not starving) + 3 creeper deaths vs base 3 starving zombies -> no effect, HELD; ASK filed proposing village-food fetch. #175 bases 48226917751/48226921427 publishing.
- 11:42 PM: #175 NO REPRO: 0/16 (48226917751 lane-2, 48226921427 lane-5), commented. Next: #226 inwall at ready.
- 11:55 PM: #226 (inwall at ready) cases: all falling sand/gravel during stairs up, at health 0.3-2.0; l04-b08 food 0 (starved to 0.3 hp, "up for food"), l03-b08 food 6 / 1.2 hp, l01-b08 2.0 hp. Root again = starvation/low health, falling block only the last tick. BASE 48244909993 (cold lane-4 snap, 2x4, cap 69540). If it reproduces as starvation, report to director: #203 + #226 share the food root.

## DIRECTOR (Dec 8, 11:50 PM)
#203: drop the bear fix (no hunts fired, and deaths rose 3 to 5). Do the village-food fetch: food the bot has seen in a village (chests opened, crops, bread/apples/fish/potatoes it can reach) taken when hungry, from what is seen only. Prove on the same lead snapshot, before vs after, 8 bots: the starvation deaths drop, total deaths do not rise, the fetch note counted. #175 after.

## fx-combat (Dec 9, ~12:30 AM): #203 village food (director 11:50 PM: drop bear, village food)
- Found: village chests empty in the snapshot (each open showed 1 stone_pickaxe); village potato farm (99,65,-283/-282) ages 1-5/7 seen by starving bots, left (crop cover = ripe only).
- Fix ba79bcd1 on issue-203-crops (worktree fx-combat-bear, from main 3af4f52f), scratch wip-203-crops: starving (food <= unripe_when_food_at_most=6) unripe potatoes/carrots (unripe_count 1.0) are covers after ripe; notes 'food: dig unripe crop', 'food: walk to unripe crop'. Test food.rs; food.md wall 7. Bear fix (issue-203-bear d96289c7) DROPPED.
- Probe 48247445893, FIX arm 48247450266 (2x4, lead snap) vs BASE 48215231058 (3/8 starving zombie). Judge: starvation deaths, total deaths, unripe notes count.
- #226 BASE 48244909993 (cold lane-4) running. #175 after #203.
- 12:27 AM: crops probe 48247445893 GREEN. #226 base 48244909993 failed pre-flight (minutes 75 < 77); re-dispatched 48251801236 (minutes 80). FIX 48247450266 running.
- ~1:10 AM: FIX1 48247450266: 2/8 deaths (l00-b01 zombie at food 11, l01-b02 creeper), 0 unripe firings (no look ran beside farm: dusk/rest gate). Fix 2 655bd3bc (crop_any_time: crop seen taken outside look rest/dusk). Probe 48257467361, FIX2 arm 48257473220. #226 base 48251801236 running.
- ~2:00 AM: probe 48257467361 (fix 2) GREEN. FIX2 48257473220 running; #226 base 48251801236 lanes queued.
- ~2:30 AM #203 FIX2 48257473220 (655bd3bc) vs BASE 48215231058, lead snap 2x4:
  deaths 3 -> 2 (base 3 starving/zombie; fix: l01-b01 spider at food 0 hp 0.5, l01-b02 zombie at food 3). Starving deaths 3 -> 2.
  Firings: 'crop outside the look' 8 (6 bots), all ripe digs at food >= 7; 'unripe' 0. Neither dead bot came near the farm while starving:
  l01-b01 spent ticks 15100-24300 in a creeper standoff (retreat 8 blocks off, Creeper 595 ~8 times; the #178 shape) then smelted/explored under rock at y~30 to death;
  l01-b02 starved underground (last crop sighting at 6520, food 13).
  Verdict: fix fires but the 3->2 is not attributable to it (n=8, dead bots never reached its path). Not "Closes". ASKed director.
- 2:40 AM: #175 nothing new since my 06:34Z no-repro comment (repro:pending removed 08:04Z). Waiting on #226 base 48251801236 + director reply on #203 ASK.
- 3:45 AM: #226 BASE 48251801236 (main 5518048f): 0/8 inwall -> NO REPRO, commented. 3/8 DROWN at ready in lane 0 during escape (#176 signature, not my band) - note for director. Still waiting on #203 ASK.
- 4:20 AM: no director reply. Ran option (b) on scratch ref race-203-stack 38a491e7 (crops 655bd3bc + #178 cornered, union merge). Probe 48286722050, race 48286727295 (2x4 lead snap). Judge vs BASE 48215231058 (3/8) and FIX2 48257473220 (2/8); count 'cornered: strike' + 'crop outside the look'.
- 5:00 AM: stack probe 48286722050 GREEN; race 48286727295 queued (runners busy). No director reply.
- 5:50 AM: STACK 48286727295 (crops + #178 cornered on main 3af4f52f): 0/8 deaths (7 cap, 1 NoProgress idle), 0 bots ever at food <= 6.
  Firings: crop outside the look 7 (ripe, fed), unripe 0, cornered 0. Potato eats: base 0, FIX2 2, STACK 2; crop digs base 11 / FIX2 8 / STACK 7 (base already dug ripe crops).
  Bots reaching food <= 6: base 6/8, FIX2 3/8, STACK 0/8. Not attributable to my paths (2 potato eats, 0 unripe, 0 cornered); base is main aa08327a, the fixes sit on 3af4f52f (#300 etc. between). A fair before needs main 3af4f52f on the same snap.
- 5:55 AM: #203 BASE2 on main 52170ebc dispatched 48301435000 (lead snap 2x4). Fleet queue 11.
- ~7:50 AM: #203 BASE2 48301435000 (main 52170ebc): 0/8 zombie, 0 bots starving -> NO REPRO on main, commented on #203 (crops fix held on wip-203-crops). Same run: 2/8 skeleton-arrow at ready (#175 signature): rs-l00-b00/b01 shot by Skeleton 1960 riding Spider 1959 (jockey) near (117,66,-295) during scoop; defend retreated from the spider at 3.9.
  Cause: the server sends no position for passengers; world kept the skeleton at its spawn spot, so under_fire found no shooter.
  Fix a4f08be1 issue-175-jockey (worktree fx-combat-bear, from main 52170ebc?), scratch wip-175-jockey: world ride_along on mount move/sync/teleport/set_passengers, rider_height (spider 0.765). Test crates/world/tests/riders.rs.
  Probe 48318917836 (world+plan), FIX arm 48318923962 (same lead snap 2x4) vs BASE2 2/8. Count: under_fire defends on Skeleton near a spider.
- 7:27 AM: #175 jockey probe 48318917836 GREEN (world+plan). FIX arm 48318923962 in progress. Background wait was killed by hal low-memory reaper; not restarted (check manually).
- 8:30 AM: #175 FIX arm 48318923962: 0/8 deaths, but no jockey spawned (no Skeleton 1960; 0 firings) -> not proof. Added plan test 34665e27 (jockey sealed in rock, spider walks into line, under_fire finds the rider). Probe fix 48335209195; probe test-only on main (race-175-testonly 84199992) 48335296839 should FAIL.
- 8:50 AM: test-only probe 48335296839 FAILS on main as expected (under_fire.rs:245 'the rider came into line'). Fix probe 48335209195 queued.
- 9:25 AM: #175 fix probe 48335209195 GREEN. Merged main f39d2db0 -> 178b19a6, pushed issue-175-jockey; CI 48345212282. PR body pr-175j.md (Part of #175). On green: READY line.
- 10:00 AM: #175 CI 48345212282 GREEN -> READY (pr-175j.md, Part of #175). Held: wip-203-crops (#203 no repro on main), wip-178-cornered. Next: next band:combat item.

## DIRECTOR (Dec 9, 10:20 AM)
Next: the open combat issue with the most bots lost that has a reproducing case (Reproduces k/8 in its body); finish #203's base-vs-fix read first if its runs are done. Keep a background check armed for anything you wait on.
- 10:30 AM: DIRECTOR 10:20 -> #168 (only combat issue with a k/8: 2/8 on 414d5da8, race 48334006171, prewall rs-l02-b02 near-wreck, 8x1 exact cap 15600). Base downloaded: l01 & l04 skeleton deaths (plus spider 1, zombie 2). Shape: under-fire retreat to a cover 1 block off with '2 shooters see the bot', skeleton closes 10.8 -> 3.3 and kills.
- ~11:15 AM: #168 fix 00e27c93 issue-168-dig (from main bc38ee20), scratch wip-168-dig: under danger line + shooter line -> dig_in (sealed shaft), pillar refused, note 'dig in from archers'. Probe 48361197412, FIX 48361204358 (8x1 exact, cap 15600) vs BASE 48334006171 2/8 skeleton.
- 11:55 AM: #168 dig probe 48361197412 GREEN; FIX 48361204358 running.
- ~12:40 PM: #168 FIX1 48361204358 (00e27c93): 3/8 skeleton vs base 2/8, 1 firing failed by knock-back, l00 4 archers from 16 hp. v2 cc102b53 (2+ shooters any health; 3 retries after knock-back). Probe 48375762178, FIX2 48375768210.
- ~1:20 PM: v2 probe 48375762178 FAILED (two_archers test: dig_in_step gate needed danger||swarm). Fixed 051883a3. Cancelled my stale runs 48375768210, 48382046863, 48382040754. Probe 48382428960, FIX2 48382434261 (051883a3).
- 1:50 PM: probe 48382428960 GREEN (051883a3). FIX2 48382434261 queued.
- 2:35 PM: #168 FIX2 48382434261 (051883a3): skeleton 1/8 (base 2/8, FIX1 3/8), total deaths 4 (fire, skel, creeper, zombie) vs base 6; 'dig in from archers' 4 (2 failed), l01's skeleton death: dig in refused (no shaft, pillar refused) at 4 hp; earlier at 9 hp '3 shooters' counted all shooters, <2 with a line. Eat <-> defend thrash every 20 ticks under fire.
  Variance high -> 16 v 16: FIX2b 48396460455 (051883a3), BASE2 48396466975 (main 68947d75). Fleet queue 16.
- 4:15 PM: #168 FIX2b 48396460455: 5/8 skeleton (archer dig-ins 19). BASE2 48396466975 main 68947d75: 0/8 skeleton (2 creeper). Fix total 9/24 vs main 2/16 -> archer dig-in DROPPED (wip-168-dig kept, not shipping). #168 commented no repro on current main. Next: per DIRECTOR 10:20, next combat issue with a k/8.

## DIRECTOR (Dec 9, 3:05 PM)
Take #176 (drowned at ready) from fx-stall's queue: it reproduces 3/8 on main (race 48251801236, lane 0 of race-48185698354 lane-4 snap), all during escape ("trapped in water", stairs refused "cut into water"). First check whether #311 (the water door, now on main) already clears it on that case; if not, fix and prove there. fx-stall stays on #186.
- 4:40 PM: DIRECTOR 3:05 -> #176. BASE on main bbb945e5 (has #311 water door) dispatched 48415979376 (cold lane-4 snap, 2x4, cap 69540). Old base 48251801236 (5518048f) 3/8 drown lane 0.

## HANDOFF (fx-combat, Dec 9, ~5:00 PM; moving to cloud per DIRECTOR 3:35 PM)

**Current item: #176 (Bot stops at ready: drowned)**, assigned by DIRECTOR 3:05 PM. Orders: first check whether #311 (the water door, now on main) already clears it on the reproducing case; if not, fix and prove there. fx-stall stays on #186.
- Reproducing case: race 48251801236 (main 5518048f), 3/8 drowned, all in lane 0. Snapshot `race-48185698354/snapshot-gear-48185698354-race-48185698354-lane-4.tar.zst`, seed `cold`, 2 lanes x 4 bots, cap 69540, minutes 80 (77 is the pre-flight minimum; 75 fails).
  - rs-l00-b00 died at tick 32,320 during "escape-water (trapped in water; cut idle)". Earlier escapes were refused with "its stairs cut into water".
  - rs-l00-b01 died at 6,460 during escape #606. The air notes show a dig up out of the water refused because "it holds water back" (air 176). Then "swim back to the air at (-159, 62, -300), 9 cells, budget 9" was held past its budget at air 59, and it drowned from 18 health over 200 ticks.
  - rs-l00-b03 died at 14,420, also during an escape.
  - The data is in /storage/Developer/rs-agents/fx-skel-runs/48251801236/b/lanes/ (not on the cloud; re-download with `gh release download race-48251801236 -R BridgerB/ruststeve -p 'batches-*'`).
- **Run in flight:** BASE 48415979376 on main bbb945e5 (has #311), same snapshot and config. Judge drowned-at-ready k/8. If it is 0/8, comment the non-reproduction on #176 (keep it open) and report. If it reproduces, fix it (the `air` module's swim-back budget, and the escape into water) and prove on this case: before k/8, after 0/8, firings counted.
- No #176 code yet; no branch.

**Done today**
- #175: PR #331 MERGED (spider jockey's rider moves with its mount; "Part of #175"; branch issue-175-jockey).
- #203: no repro on main 52170ebc (0/8 starving, race 48301435000); commented. The crops fix is held, not shipping: `wip-203-crops` 655bd3bc, plus the stack with #178 at `race-203-stack` 38a491e7. Bear fix DROPPED: `wip-203-bear` d96289c7.
- #226: no repro (0/8 inwall, race 48251801236); commented.
- #168: no repro on main 68947d75 (0/8 skeleton, race 48396466975); commented. The archer dig-in fix is DROPPED (9/24 vs main 2/16): `wip-168-dig` 051883a3, do not ship.
- #178: the cornered fix is still HELD, unproven: `wip-178-cornered` cfec9e68.

**Refs of mine on origin** (all code is pushed; no local-only work):
- `issue-175-jockey` (merged)
- `wip-175-jockey` 34665e27
- `race-175-testonly` 84199992 (test alone; fails on main as designed)
- `wip-168-dig` 051883a3 (dropped)
- `wip-203-crops` 655bd3bc (held)
- `race-203-stack` 38a491e7
- `wip-203-bear` d96289c7 (dropped)
- `wip-178-cornered` cfec9e68 (held)
- Older, deletable: wip-171-knock, wip-168-hold, wip-175-heal, wip-200-creepers, wip-201-warden.

**Open asks in ASK.txt:** the 4:15 PM "next item?" is answered by #176. The #203 2:30 AM options are moot (no repro).

READY TO MOVE

## HANDOFF (fx-combat, Dec 9, 3:34 PM, on cc-cloud)
Setup done on cloud. BASE race 48415979376 (main bbb945e5, #176 case) still in progress; wake-after armed. Next: read drowned-at-ready k/8 from its release (`gh release download race-48415979376 -p 'batches-*'` into /workspace/scratch). 0/8: comment non-repro on #176, keep open. Else fix per the earlier handoff above (air swim-back budget, escape into water) in a worktree under /workspace/wt. Other refs unchanged.

## HANDOFF (fx-combat, Dec 9, ~3:45 PM, cloud)
#176: BASE race 48415979376 (main bbb945e5, has #311) = 0/8 drowned (4 cap, deaths: arrow piglin, witch, lava piglin; 1 no-progress). Non-repro commented on #176, issue stays open. rs-l00-b01 still caps on "escape refused: its stairs cut into water" (survived). Nothing in flight. Next item needs the director: ask.txt line pushed.

## HANDOFF (fx-combat, Dec 9, ~4:50 PM, cloud)
Director 4:43 PM: next #327 (killed by zombie at log; seed mountain-portal, spawn start), then #326 (zombie_villager at gear). Step 1 reproduce: race 48433218691 on main c8f3590a, 4 lanes x 2 bots, start spawn, cap 12960, minutes 31. Read zombie deaths at log k/8. If 0/8: comment non-repro, keep open, move to #326. If >0: read cases, fix with unit test + ledger note, prove before/after on the same case.

## HANDOFF (fx-combat, Dec 9, ~5:35 PM, cloud)
#327: race 48433218691 on main c8f3590a = 0/8 zombie, 0 deaths; non-repro commented, issue left open (repro:pending). Now #326 (zombie_villager at gear): repro race 48440718991 on main, beached-wreck, exact prewall snapshot of rs-l05-b01 (race-48256229448 lane 5), 4 lanes x 2 bots, cap 15600. Next: read zombie_villager deaths k/8. 0/8: comment, keep open, ask director for next. >0: read case rs-l05-b01 in batches-48256229448 (swim/craft task at the end), fix + unit test + ledger note, prove before/after on the same snapshot.

## HANDOFF (fx-combat, Dec 9, ~6:10 PM, cloud)
#326: race 48440718991 was void (exact=true needs bots=1; lanes wrote no batch, publish failed). Redispatched as race 48445167687 on main: 4 lanes x 1 bot, exact prewall snapshot of rs-l05-b01 (race-48256229448 lane 5), beached-wreck, cap 15600 (wake-after armed). Next: read zombie_villager deaths k/4; then run a second 4-lane batch (same command) for k/8 if needed. 0/8: comment, keep open, ask director. >0: read case rs-l05-b01, fix + unit test + ledger note, prove before/after on the same snapshot.
Note for #327: the non-repro race was from spawn (no prewall exists), 8 bots as 4x2.

## HANDOFF (fx-combat, Dec 9/10 night, cloud)
#326: BEFORE arm race 48445167687 (main 75fbbcd, 4 lanes x1, exact prewall snapshot rs-l05-b01): 0/4 zombie_villager but 2/4 died to plain zombie at gear (rs-l00-b00 tick 9800, rs-l01-b00 tick 9660), both 40-60 ticks after "defend: dig in" began with a zombie within 3 at health 5-6.3 (<8 danger). Cause: dig-in (needs 40+ ticks) against a lone walker foe; the retreat had held the zombie at 3.5-6 for 180 ticks.
Fix: branch issue-326-walker-dig (local clone /workspace/ruststeve, pushed as race-326-walker a6fef1c3): config/footwork.toml swarm.walkers; defend.rs dig_in_step skips dig-in for a lone walker (note "dig in skipped: ..." once); test in crates/bot/tests/footwork.rs (old zombie dig-in test became spider). UNBUILT: CI has never run on it.
In flight: AFTER arm race 48450069828 on race-326-walker (4 lanes x1, same snapshot). Next: read k deaths; count "dig in skipped" notes in summary note table; run a 2nd 4-lane batch of each arm for k/8 (main arm: dispatch with --ref main, same args); then push issue-326-walker-dig for ci.yml if <3 running; brain note touch via CI brain-check; PR file pr-326.md. Caveat: the issue is zombie_villager; this evidence is plain-zombie deaths at the same stage. PR is "Part of #326"/#327-adjacent unless zombie_villager reproduces.

## HANDOFF (fx-combat, Dec 10, cloud) — #326 walker dig-in fix DROPPED
AFTER arm race 48450069828 (race-326-walker a6fef1c3): 4/4 died (3 zombie, 1 skeleton arrow) vs BEFORE 2/4 zombie (race 48445167687, main 75fbbcd). Worse, not shipped; branch kept as `wip-326-walker-dig-dropped` a6fef1c3. The dig-in skip fired once (rs-l01-b00 tick 9340) but the bot was already at 1.0 health.
Real cause seen in rs-l01-b00 (after arm): task #139 "swim: relocate" (300 ticks, crossing water at night) is deliberately not cut by foes (crates/plan/src/lib.rs ~3444, "a foe or hunger waits for the far shore"); it landed at 9300-9340 in a crowd (3+ zombies, 3+ skeletons appeared) and health went 20 -> 17 -> 4 -> 1 in 40 ticks, before any defend task began. Same in before-arm rs-l01-b00 (9580: 20 -> 8 during #139 swim, then zombie + dig-in). The issue's own cases end in "swim 2, craft 1": consistent. Hypothesis, NOT confirmed: the swim's landing at night into a mob crowd. Zombie_villager did not reproduce (0/4 before, 0/4 after).
Nothing in flight; no branch. #327 and #176 stay open, non-repro commented. #326 not commented (rule: no per-occurrence comments).
Next candidates (need director): swim landing check (look at the far shore for hostiles before landing / hold in the water or pick another shore), or night-time relocate swims. Asked in ask.txt.

## HANDOFF (fx-combat, Dec 9 evening, cloud)
Director 7:43 PM: #326 revert done (wip-326-walker-dig-dropped). Swim-landing fix only if a prewall case reproduces it on main (k/8>=1, deaths in a mob crowd at the landing); else take #327. Repro race 48458814447 on main: 4 lanes x1, exact prewall of rs-l01-b00 (race-48445167687 lane 1), beached-wreck, cap 4000. Next: count deaths + whether during/after the swim at a crowd; run a 2nd batch to reach 8. If 0/8: #327 (needs a prewall case; none exists: capture one or comment).

(update) race 48458814447 was void (minutes 20 < 23 for cap 4000). Redispatched as 48459259373 (minutes 23), wake armed; same plan as the handoff above.

## HANDOFF (fx-combat, Dec 9 night, cloud)
#326 repro on main: race 48459259373 (exact prewall of rs-l01-b00 from race 48445167687, beached-wreck, cap 4000): 4/4 zombie deaths. Cause is NOT the crowd/landing (director's hypothesis): in 3/4 (rs-l00-b00 9680, rs-l02-b00 9640ish, rs-l03-b00 9640) health goes 20 -> 8 as "hit fall" during task #139 swim (relocate to (84,45,-38)) walking from (78,47,-31) to (82,33,-35): a 14-block drop; zombies at the foot then finish it. Escape::step walks straight at the bank with no ledge check (crates/plan/src/escape.rs).
Fix: branch issue-326-ledge (clone /workspace/ruststeve), pushed as race-326-ledge: escape.rs `ledge_ahead` + refuse the bank and re-pick when a ledge is within 1.6 ahead on land, note "escape: a ledge ahead, the bank refused", counter `ledges`; test crates/bot/tests/escape_ledge.rs. UNBUILT until CI.
In flight: AFTER arm race 48462811159 (race-326-ledge, same prewall, 4 lanes x1). Next: deaths k/4 vs 4/4 before; count the ledge note in the summary; a 2nd batch each arm to reach 8; then push issue-326-ledge for ci.yml (<3 running), pr-326.md ("Part of #326": zombie_villager itself unreproduced), ready.txt after green CI.

## HANDOFF (fx-combat, Dec 9 night, cloud)
AFTER arm race 48462811159 (race-326-ledge): 0 zombie deaths, 3/4 cap, 1 arrow death, no "hit fall" anywhere, BUT the new note "a ledge ahead" fired 0 times (rule 8: no count = not proven; the change is not the explanation). Possible causes: nondeterminism in the same prewall, or the swim route differed. CONTROL in flight: race 48466994119 on main, same prewall, 4 lanes x1. If main again shows the 20->8 fall in 3/4, then my change altered behaviour without firing (look why: struct/serde change? swim target chosen differently) ; if main now also has no falls, the case is not stable: say so, drop the fix (`race-326-ledge` stays as a ref), report to ask.txt.

## HANDOFF (fx-combat, Dec 9 late, cloud)
Control race 48466994119 (main, same prewall): 2/4 "hit fall" (+3 deaths: 2 zombie, 1 arrow). So main falls 5/8 over two batches (3/4, 2/4); fix arm race 48462811159: 0/4 falls, 0 zombie deaths, 1 arrow. But the ledge note could not show: Task::Swim never drained Escape.notes. Fixed (lib.rs Swim branch drains e.notes), pushed race-326-ledge. Re-run AFTER arm race 48470589817 (4 lanes x1). Next: count "escape: a ledge ahead" firings in ledgers (grep batches' *.ledger.txt) and falls; if fires >0 and falls 0: second batch for 8, push issue-326-ledge for CI (<3 ci.yml running), pr-326.md "Part of #326" (zombie_villager unreproduced), ready.txt after green CI. Fires 0 and still no falls: no credit; ask.

## HANDOFF (fx-combat, Dec 9 late, cloud)
#326 ledge fix evidence so far: main (same exact prewall of rs-l01-b00, race 48445167687): falls 5/8 (races 48459259373 3/4 + 48466994119 2/4); deaths 7/8 (zombie 4, arrow 1... see summaries). AFTER (race-326-ledge, 4 lanes x1): race 48470589817: 4/4 cap, 0 falls, "escape: a ledge ahead, the bank refused" fired 8 times (2 per bot). Second after-batch race 48475300673 in flight (wake armed) to reach 8. CI: pushed issue-326-ledge head 506a5b4d (main merged) -> ci.yml running; find its run id with `gh run list --branch issue-326-ledge --workflow ci.yml`, wake-after it. Next: when both done and CI green: write agents/fx-combat/pr-326-ledge.md ("Part of #326": zombie_villager unreproduced; evidence = fall deaths on the prewall, k/8 before vs after, firings), append ready.txt line, brain note if brain-check complains (CI). Do not open the PR.

(update) CI run 48475330087 on issue-326-ledge head 506a5b4d: GREEN. Waiting only for race 48475300673 (after-batch 2; wake armed), then pr-326-ledge.md + ready.txt.

## HANDOFF (fx-combat, Dec 9 late, cloud)
#326 READY: issue-326-ledge 506a5b4d, CI 48475330087 green, pr-326-ledge.md and ready.txt written. Evidence: main damaging falls 5/8 (deaths 7/8) vs fix 0/8 (deaths 1/8, arrow), firings 14. Part of #326 only. Nothing in flight. Next: wait for director/merger; then #327 needs a prewall case (none), else ask.

## HANDOFF (fx-combat, Dec 10, cloud) item #259 (director 11:13 PM; after it #327)
BEFORE (k/8): race 48474552074 (main f6229131, exact prewall rs-l05-b02 race-48222665856 lane 5, near-portal, cap 15600, 8 lanes x1): 8/8 cap, "escape: refused ... its stairs cut into water".
Cause (rs-l00-b00 ledger): the stairs toward a log under water cut into the flooded column; the escape refuses ONLY that log cell (lib.rs ~3680 `self.refuse(target)`), the next log of the same tree ((-135,69,783) -> (-134,70) -> (-136,68)) takes the same stairs: ~380 ticks a cycle, 10+ cycles.
Fix: branch issue-259-water (clone /workspace/ruststeve), pushed as race-259-water: `refuse_water_stairs` = refuse + `stalled_area` (area radius 6, for good at 3rd in one area, existing mechanism), ledger note "log area refused after water", unit test in lib.rs tests. UNBUILT until CI.
In flight: AFTER arm race 48485794565 (race-259-water, same case, 4 lanes x1). Next: k/4 still looping + count "log area refused after water" notes + bots getting past (next stage or alive and moving 6000 ticks beyond); second 4-lane batch for 8; push issue-259-water for ci.yml (<3 running; merge main first); pr-259-water.md ("Closes #259" only if before 8/8 -> after 0/8 stops; else Part of); ready.txt after green CI.

## HANDOFF (fx-combat, Dec 10, cloud) #259: fix partial, NOT ready
AFTER arm race 48485794565 (race-259-water 866f479, exact case, 4 lanes x1): 4/4 still at the cap (0 past the stop). The new note "log area refused after water" fired 5x per bot (20 total): the log-by-log repeat now ends after 5 areas (before: 10+ cycles on one tree). But the bots then sit in a flooded pocket: escape #888 5120 ticks (digs of ~800 ticks each by hand), then night hut to the cap.
Root cause underneath (read from the ledger of rs-l00-b00, same in the 8 before): the snapshot bot is at y 42-54 with NO PICKAXE ("no pickaxe: from tick 218440, 15540 ticks in all"; 0 pickaxe uses, 1 plank, 0 sticks, "no pickaxe makeable; climb out for wood ... 48 to climb to y 64"), holding 59 cobbled_deepslate, 63 dirt, a water bucket, 1 ladder. It climbs by hand-digging deepslate (~800 ticks a block) toward logs at y 68-72 under a lake, whose water floods the stairs. So the stop is "pickaxe lost underground, wood 48 blocks up through an aquifer", not water refusal alone.
Decision for the director (ask.txt): my area-refusal is a real fix of the repeat but moves no bot past the stop; do not merge as "Closes". Options: (a) ship it as Part of #259 with the firings; (b) a climb-by-placing design (pillar up with the held blocks / swim up the lake) for a bot with no pickaxe - larger. Branch kept: issue-259-water / race-259-water 866f479 (not pushed to CI).

## HANDOFF (fx-combat, Dec 10, cloud) #259 per director 12:43 AM: build the pickaxe-less climb
WHY the case bot has no pickaxe (director asked, for the next item): rs-l05-b02 (race 48222665856 ledger): at tick 88,560 a `craft bow` spent its LAST 3 sticks ("item stick 3 -> 0"; planks 1); the 4 spare stone pickaxes then wore out one by one, the last broke at tick 101,520 ("item stone_pickaxe 1 -> 0"); from then on 117,000 ticks of "tool reserve: no pickaxe, one made from the pack (... 0 sticks, 1 tables held)" and "spare pickaxes not makeable": cobblestone (59 cobbled_deepslate) and a table were held, only 2 sticks' worth of wood (1 plank) was missing. Root: no wood reserve for a pickaxe; the bow, ladders and the table take the last sticks. Cheap structural fix (separate item): keep 2 sticks/planks in the pack (keep.toml) so reserve.rs can always make a pickaxe.
For the exact case that reserve does not help (the snapshot has 1 plank, 0 sticks), so the climb is needed: probe 48498250697 (main) reads the blocks round (-132,51,783) at tick 224000 of rs-l00-b00 (race 48474552074), y 48..74, radius 15 (artifact probe-out/why.txt) to design the swim-up / pillar climb. Held items in the case: 59 cobbled_deepslate, 63 dirt, water bucket, 1 ladder, 175 furnaces (!), no pickaxe.
Branches: issue-259-water (area refusal, keep only if the climb needs it). Local clone /workspace/ruststeve is on issue-259-reserve = main (no changes).

## HANDOFF (fx-combat, Dec 10, cloud) #259 climb: geometry read, dry-stairs fix in flight
Probe 48498250697 (rs-l00-b00 tick 224000): NOT a lake. The bot is in a 2-cell air pocket at (-132..-131, 51..52, 783), solid stone y53-63 above, dirt 64-66, grass 67 (surface ~15 up). Aquifer water veins (stone-embedded 'water') sit at x -147..-133, y 51-55 right beside the pocket, e.g. (-133,53,783). Stairs toward the western logs cut a cell beside that water, it floods the shaft, escape, refuse one log, repeat. The bot has 49+8 cobbled_deepslate, 63 dirt, 1 plank, no pickaxe, so no swim-up/pillar exists; the way out is a hand-dug shaft away from the veins.
Fix (smaller than a new climb): `Stairs::dry` already turns the heading away from water beside a cut cell (used by the lava hunt, end, stronghold). New in lib.rs `dig_toward`: after a stairs target was cut into water (`Plan::water_cuts`), stairs within 24 blocks of it are built `dry` and note "stairs kept dry toward ..." (counted). Branch issue-259-dry (clone /workspace/ruststeve), pushed as race-259-dry. Earlier area-refusal dropped from this branch (issue-259-water kept, unshipped). UNBUILT until CI.
In flight: AFTER arm race 48499105264 (race-259-dry, exact case, 4 lanes x1). BEFORE is race 48474552074 (main, 8/8 cap). Next: past the stop? (iron_kit->nether or alive and moving 6000 ticks beyond the stop 221400+...), count "stairs kept dry" notes; second batch for 8; push issue-259-dry to CI (<3 running, merge main first); pr-259-dry.md; ready.txt after green CI. If the bots dry-turn into Boxed/stuck, read why before iterating.

## HANDOFF (fx-combat, Dec 10, cloud) #259 dry-stairs: after arm 1 done
AFTER race 48499105264 (race-259-dry abcc30c9, exact case, 4 lanes x1): the water loop is gone in 4/4: "stairs kept dry" fired 6x per bot (24), the old signature "escape: refused (its stairs cut into water)" no longer ends any bot; stairs #885 ran 3,720 ticks and the bots end at (-128,56,789) (y 56 vs the loop's y 51-54 yo-yo ending at y 51), then a night hut to the cap. Endings now "walk-to-log: night". All 4 still end at the cap: hand-digging rock without a pickaxe is ~370 ticks a cell, the surface is 15 up, the cap leaves 15,600 ticks. Past the stop by the director's bar? Alive and moving 6,000+ ticks beyond the stop (221,400 -> digging to 228,980, y +5 net), not a new stage.
In flight: after batch 2 race 48506991939 (4 lanes x1); CI run 48507025683 on issue-259-dry abcc30c9 (main had not moved). Next: both wakes; read k/8; write pr-259-dry.md as "Part of #259" unless a bot reaches a log/pickaxe; ready.txt after green CI. Be honest in the PR: net +5 in height, not a stage.

(update) CI 48507025683 on abcc30c9 failed: my unit test arithmetic (near_cut edge). Fixed; head 93ef9b6a, CI run 48512293666 (wake armed). Race batch 2 48506991939 still has its own wake.

(update) after batch 2 race 48506991939: 4/4 same as batch 1 (y 56, 24 more firings; 48 total, 0/8 in the water loop vs 8/8). pr-259-dry.md written, needs the CI run id filled in and the ready.txt line once CI 48512293666 (head 93ef9b6a) is green. Do not open the PR. Next after that: the stick reserve (keep.toml) as its own item?, then #327.

## HANDOFF (fx-combat, Dec 10, cloud)
#259 READY: issue-259-dry 93ef9b6a, CI 48512293666 green, pr-259-dry.md + ready.txt written (Part of #259: water loop 8/8 -> 0/8, no new stage). Nothing in flight. Next: #327 (no prewall case; capture or comment already done) or the stick-reserve item (keep.toml: hold 2 sticks/planks so reserve.rs can always make a pickaxe) if the director wants it.

## HANDOFF (fx-combat, Dec 10, cloud) #327 (director 3:13 AM)
#327 still has no prewall case (cases from spawn, deaths at ~1000 ticks on mountain-portal). Earlier: race 48433218691 (4x2, spawn, main c8f3590a) 0/8, 0 deaths. Now: race 48522813311 on main, mountain-portal, start spawn, 4 lanes x1, cap 4000 (stops were at 960-1060 ticks). Next: zombie deaths at log k/4 (and the case texts of rs-l03-b08/b11 in batches-48256229448 if any die). 0 deaths: say so (comment #327 already exists; no new comment), take #322 (gear: died of stalagmite) per director.

## HANDOFF (fx-combat, Dec 10, cloud) #327 non-repro again; now #322
#327: race 48522813311 (main, mountain-portal spawn, 4x1, cap 4000): 0 zombie deaths (1 arrow, 3 cap). Total spawn evidence 0/12 zombie deaths over 3 races; no comment added (one exists), stays open, repro:pending.
#322 (gear: died of stalagmite): lead case rs-l02-b09 far-fortress, exact prewall race-48258574611 lane 2. Repro race 48527197549 on main: 4 lanes x1, cap 15600. Next: stalagmite deaths k/4 (second batch for 8 if >0), read the case, fix to the bar. 0: comment non-repro on #322, ask director.

(update) #322 batch 1 race 48527197549 (main, exact prewall rs-l02-b09): 0/4 stalagmite; 4/4 died anyway: arrow skeleton x3 (defend retreat to cover x2, explore x1), zombie_villager x1 (defend: retreat path, creeper). Batch 2 race 48532059343 in flight (wake armed) for k/8. Note for the combat band: 4/4 deaths at this snapshot are other signatures; the arrow and zombie_villager deaths are worth a look if stalagmite stays 0/8.

## HANDOFF (fx-combat, Dec 10, cloud) #322 not reproduced; #168 now has a case
#322: 0/8 stalagmite (races 48527197549 + 48532059343, main, exact prewall rs-l02-b09 far-fortress); commented on #322, left open.
But the SAME snapshot kills 5/8 by skeleton arrow (3 + 2; 3 "defend: retreat to cover from shooters", 1 explore) + 1 zombie_villager, all at stone_pickaxe/gear, underground at y -15 near (145, -15, -59) in a mob-dense cave (zombies, spiders, skeletons, slime, a witch): lane 2 case: 25,100-26,340: circle/back-out footwork on zombies, swarm, "dig in failed: the feet" x2, "shooter fight given up: health" x2, retreat to cover in the room the shooters see, poison and witch potions, dead at 26,340 from 14 health in ~60 ticks. That is the #168 signature (Bot stops at gear: killed by skeleton (arrow)) on a prewall case: 5/8 on main. Candidate fix area: the retreat leaves the room (out of every shooter's sight, along the bot's own tunnel) instead of "cover" in the same room; the bot is also underground with no log to hand ("walk-to-log: route climbs").
Cases to read: batches-48532059343.tar.zst lanes 2 and 3 (rs-l02-b00, rs-l03-b00); batch 1 batches-48527197549 lanes 0, 2, 3.
Nothing in flight. Asked director in ask.txt whether to take #168 on this case.

## HANDOFF (fx-combat, Dec 10, cloud) #168 on the far-fortress prewall (director 5:43 AM: yes)
BEFORE (main): races 48527197549 + 48532059343 (exact prewall rs-l02-b09, race-48258574611 lane 2, far-fortress, 2x4 bots, cap 15600): arrow deaths 5/8 (+1 zombie_villager, 2 cap).
Cause read (b1 lane 3 rs-l03-b00, ticks 26940-28140): "retreat to cover" picks a cell unseen from the shooters' exact positions this tick; "in cover" is judged by the same test; the 2 skeletons (6-12 blocks off) move a block, see the bot again, and the bot flip-flops at the edge of sight (5 cover loops in tick 28,020 alone) and is shot from 12.6 health to 0.4 in 120 ticks; 'fire hold' (fire_hold.rs) waits next to live shooters (needs 200 ticks with none within 16).
Fix: branch issue-168-cover (clone /workspace/ruststeve), pushed as race-168-cover b0c03ad0: cover.rs `stepped_eyes` (SHOOTER_STEP 1.5) + defend.rs cover_step: from a cell hidden only at the edge (hidden but seen from a stepped eye) look once for a deeper cell (cover_cells over stepped eyes), note "cover: edge of sight at ..., deeper cover at ..." counted (`Defend.cover_edges`); test in crates/bot/tests/cover.rs. UNBUILT until CI/race.
In flight: AFTER arm race 48548920528 (race-168-cover, 4 lanes x1). Next: arrow deaths k/4, count "cover: edge of sight" in ledgers; batch 2 for 8; push issue-168-cover for CI (<3 ci.yml; merge main first); pr-168-cover.md ("Closes #168" only if 0/8 after and past the stop; else Part of); ready.txt after green CI. If 0 firings or no better: drop and write why.

(update) AFTER batch 1 race 48548920528 (race-168-cover): arrow 2/4 (lane 1 retreat path vs spider, lane 3 cover), creeper 1/4, cap 1/4 (reached crafting iron_leggings = past gear's start). "cover: edge of sight" fired 3x (lane 3: 2, lane 2: 1). Before 5/8 arrow. Not yet better; batch 2 race 48555643755 (wake armed) for 8. Judge: arrow deaths k/8 after vs 5/8 before; if >=4/8 after, drop (race-168-cover stays), and read why lane 3 died after its 2 firings.

## HANDOFF (fx-combat, Dec 10, cloud) #168 cover-edge fix DROPPED
AFTER (race-168-cover b0c03ad0): races 48548920528 + 48555643755, 8 bots, exact prewall rs-l02-b09 far-fortress: arrow deaths 5/8 (2 + 3), creeper 1/8, caps 2/8; before (main) 5/8 arrow. "cover: edge of sight" fired only 4 times in 8 bots (3 + 1), and bots that fired it still died (rs-l03-b00 of the first batch). No gain, so not shipped; branch kept: race-168-cover / issue-168-cover (b0c03ad0, never through CI).
What the deaths share (8 + 8 bots read at summary level): all are underground at y -8 to -17 in skeleton/zombie/spider-dense caves at the stone_pickaxe stage ("explore" / "walk-to-log" through caves with the bot's health 14-20, shot over 100-1,100 ticks); the cover logic is not the cause, being in those caves with shooters around is. Not tried yet: (a) leave the cave when 2+ shooters are in range (retreat along the bot's own tunnel out of the area, beyond 16 blocks), (b) the 'explore' leg avoiding dark/deepslate caves at y < 0 before gear, (c) fight the lone skeleton in melee when it is within 6 (health >= 12) instead of 'to cover'. A paired 8x1 test of each is ~1 hour of runners.
Nothing in flight. Asked the director (ask.txt) which of (a)(b)(c) to try, default (a).

## HANDOFF (fx-combat, Dec 10, cloud) #168 (a): leave the shooters' range (director 7:43 AM)
Fix: branch issue-168-leave (clone /workspace/ruststeve, from main), pushed as race-168-leave 4595931b: cover.rs `leave_cells` (LEAVE_SHOOTERS 2, LEAVE_RADIUS 24, LEAVE_GAP 18: a standable cell >= 18 from every shooter, nearest first) + defend.rs cover_step: with 2+ shooters in range, one try per defend to walk there, note "leave: N shooters in range ..." counted (`Defend.leaves`); test in crates/bot/tests/cover.rs. UNBUILT until the race/CI.
Judge (director): arrow deaths on the same far-fortress prewall k/8 vs main 5/8 (+ creeper/zombie_villager), stage reached must not drop (gear progress: stone_pickaxe 8/8 -> gear/iron_leggings reached), firings counted ("leave:" in ledgers). If it does not cut deaths: (b) next.
In flight: AFTER arm batch 1 race 48571553907 (race-168-leave, 4 lanes x1). Next: read deaths + "leave:" firings; batch 2 for 8; then CI on issue-168-leave (merge main first, <3 ci.yml) and pr-168-leave.md if better.

## HANDOFF (fx-combat, Dec 10, cloud) #168 (a) leave-range: DROPPED after batch 1
AFTER (a) race 48571553907 (race-168-leave 4595931b, exact far-fortress prewall rs-l02-b09, 4 bots): deaths 3/4 (arrow x2, zombie x1), cap 1/4, gear 0/4; "leave:" fired 6x in the two lanes that died of arrows (lanes 1, 3), both died DURING the walk out: rs-l03-b00 started a fight at 20 HP (skeleton 143), fired "leave" at 13.9 HP (25120), again at 25220 and 25600, and died at 25820: a walking bot is shot in the back by the skeleton that follows it (14 -> 1.7 HP over 220 ticks). Before (main): 5/8 arrow. Not better, with a mechanism that explains why: leaving on foot does not outrun a skeleton. Branch kept: race-168-leave / issue-168-leave (never through CI). No batch 2.
What the snapshot bots are (the first senses row at tick 23,780: "held nothing picks 0 filler 0 kills 5 swords 0"): bots with NO pickaxe and NO sword, underground at y -1..-17 on a "walk-to-log" to logs at y 70 (route climbs, NoProgress) with no wood in the pack, wandering skeleton/zombie caves at the stone_pickaxe stage; they craft stone tools later when they find wood (lane 0 died holding a stone pickaxe, 15 uses). Same family as #259 (no pickaxe, no wood). So (b) "explore avoids caves below y 0" would not apply: they are already at y 0 and need to climb out ~70 blocks, toolless.
The upstream cause (shared with #259): nothing keeps 2 sticks/planks (or a held pickaxe + spare) when a bot goes underground; the bow, ladders and the table spend the last sticks (#259's source ledger: "craft bow" took the last 3 sticks at tick 88,560). Candidate structural fix: a wood reserve (2 sticks or 2 planks, 4 for a spare pickaxe pair) the crafts and the table must leave in the pack when no log is within reach; plus a 'climb out toolless' in caves. Both need snapshots from BEFORE the loss to prove (the exact prewall bots already lack wood): the lane-2 prewall can only show the second.
Nothing in flight.

## HANDOFF (fx-combat, Dec 10, cloud) #268 (director 8:43 AM: take #268 then #237; the wood reserve is fx-ready's #258, do not duplicate; re-sample #168 once it lands)
#268 (log: killed by skeleton arrow): no prewall case (cases from spawn on badlands, stops at 13,220-43,900 ticks). Repro race 48584018661 on main: badlands, spawn, 4 lanes x 2 bots, cap 20000, minutes 40. Next: arrow deaths at in_world/log k/8, read the cases of the dead (task: defend); if 0: comment on #268 once, go to #237. If >0: find the structural cause from the ledgers (an early-stage skeleton at night/cave?), fix + unit test + firings, paired 8 bots.

## HANDOFF (fx-combat, Dec 10, cloud) #268 non-repro; #237
#268: race 48584018661 (main, badlands spawn, 4x2, cap 20000): 0/8 skeleton (7 cap, 1 zombie); commented once; stays open.
#237 (stone_pickaxe: killed by skeleton arrow, 14 bots): the issue's command (not exact, non-prewall snapshot): race 48591633626 on main, badlands, snapshot race-48185698354 table lane 3, 4 lanes x1 (issue says 8), cap 45440, minutes 58 (long: ~1 h). Next: arrow deaths k/4 (+ batch 2 on seeds far-stronghold: snapshot race-48143042042/snapshot-table-...lane-5 cap? see issue body) ; read the dead bots' ledgers (task defend) for a cause; fix to the bar. 0 deaths in 8: comment once, ask director.

(update) #237 batch 1 race 48591633626 (main, badlands table snapshot, 4x1, cap 45440): 0/4 arrow (1 spider death at defend/dig in, 3 cap; stone_pickaxe 4/4, gear 2/4). Batch 2: race 48603423326 (main, far-stronghold table snapshot race-48143042042 lane 5, 4x1, cap 20000). If 0 arrow deaths in the 8: comment once on #237, ask director (note the spider death with 'dig in' at defend: the dig-in (75) path dies to melee, cf. #326's walker note).

## HANDOFF (fx-combat, Dec 10, cloud) #237 non-repro
#237: races 48591633626 (badlands table snapshot) + 48603423326 (far-stronghold table snapshot), 8 bots: 0 skeleton arrow deaths (7 cap, 1 spider death during a dig-in); commented once; open. Today's non-repros: #176, #327, #322, #268, #237 (all commented, open). Reproducing and unshipped: #168 (5/8 on the far-fortress prewall; 2 fixes dropped), #326 (ledge fix ready), #259 (dry stairs ready, Part of). Nothing in flight. Asked the director for the next issue; default: re-sample #168 once fx-ready's #258 lands.

## HANDOFF (fx-combat, Dec 10, cloud) director 11:13 AM list: #327, #271, #306, #175 (stop at first k>=1 from own prewall; comment each non-repro with the race)
#327: still only spawn cases (no prewall); already commented (0/12 over 3 spawn races: 48433218691, 48522813311 +); skip.
#271 (fortress: skeleton arrow): not a prewall case (stage snapshot nether, race-48002828210 lane 5, jungle). Repro race 48613776159 on main, 4 lanes x1, cap 110100, minutes 112 (~2 h). 
Queued next (dispatch one at a time, 4 lanes x1, issue's own command with lanes=4): #306 near-ruin race.yml seed=near-ruin start=snapshot snapshot=race-48143042042/snapshot-table-48143042042-race-48143042042-lane-3.tar.zst cap=21200 minutes=38; #175 seed=wreck-treasure exact=true snapshot=race-48256229448/snapshot-prewall-rs-l04-b08-48256229448-race-48256229448-lane-4.tar.zst cap=15600 minutes=33 (also far-fortress prewall rs-l02-b12 race-48258574611 lane 2, badlands rs-l03-b00 lane 3). #175 has real prewalls, so it is the best case: consider running it right after #271's wake.

(update) #271: race 48613776159 (main, jungle nether snapshot, 4x1, cap 110100): 0/4 arrow (1 magma cube death, 3 no-progress under shooters: "take cover", "no ladders under a shooter", tunnel stairs; fortress reached 3/4); commented with n=4. Now #175 on its own prewall: race 48629902966 (main, wreck-treasure exact prewall rs-l04-b08 race-48256229448 lane 4, 4x1, cap 15600). Next: arrow deaths k/4 and batch 2 (far-fortress prewall rs-l02-b12 race-48258574611 lane 2, badlands rs-l03-b00 lane 3 are the issue's other cases); then #306. Note: the 3 no-progress bots in #271 ("walk: no ladders under a shooter", "take cover ... shooters in range, burning false") are idle-stuck under shooters = a different failure worth its own look.

## HANDOFF (fx-combat, Dec 10, cloud) #175 REPRODUCES (director: stop at first k>=1)
#175 batch 1: race 48629902966 (main, exact prewall rs-l04-b08 race-48256229448 lane 4, wreck-treasure, 4x1, cap 15600): 4/4 died, all in "defend: retreat path" at y -8..-18 (tick ~143-146k) in deepslate caves: arrow skeleton 1, creeper explosion 2, witch (indirect magic) 1. (k=1 arrow; the cluster is creepers + shooters in caves.) Batch 2: race 48635755664 (same case, wake armed) for 8.
Reading so far (lane 2, rs-l02-b00, full 20 HP -> 0 in one tick): 4 creepers (#573-576) at 3-19 blocks; "defend: retreat ... Creeper at 7.2" then "strafe: retreat backs off facing the creeper (keys B/F, no sprint) (the sprint not had)" for 80 ticks, creeper#574 fuse at 3 -> explosion kills from 20. The retreat walks at the creeper's own pace backing off facing it; the sprint is refused (wall / drop / water / food budget); creeper never fought by config. Candidate cause: backing off facing a creeper at walking pace cannot break its 3-block fuse radius; what stops it is distance > 3 plus the fuse cancelling (vanilla: fuse resets when the player leaves the 7-block... check the jar: Creeper swell dir -1 beyond 7 blocks? / sees no target) or a hit that knocks it back. To confirm from the ledgers of all 8 bots: distance at fuse, keys, and whether a strike was possible. Not fixed yet.

## HANDOFF (fx-combat, Dec 10, cloud) #175: 7/8 die on the same route; reading
#175 batch 2 race 48635755664: deaths 3 arrow + 1 creeper, 1 cap (lane 0 at stairs up toward a log). Total on main (races 48629902966 + 48635755664, exact prewall rs-l04-b08 wreck-treasure): 8 bots: 7 deaths (arrow 3, creeper 3, witch 1), 1 cap. Deaths at y -8..-18, x -674..-561, z 302..378, ticks ~143.7k-147.5k i.e. within ~3-4k ticks of the resume, all in "defend" (retreat path / retreat to cover): the same route, a mob-dense deepslate cave region (4+ creepers 573-576 / 634 / 775 / 779 / 504 and skeletons at once; the bots at "walk-to-log" / "stairs up toward the log" with logs at y > 60, from a bot at y ~ -9).
What the defend does there: backs off facing a creeper at walking pace ("the sprint not had": the pace gate refuses a sprint for wall / drop / water / food budget); creepers prime at 2-3 and kill from 10-20 HP; skeleton pairs shoot from the side; no fight (creeper never_fight config).
Existing hook: Plan.dangers (lib.rs ~4011) records a danger centre for never_fight kinds (creeper) for FAILURE_MEMORY_TICKS and `refused_now` refuses TARGETS within flee_clear of it, but routes (paths) are not steered around it: the walk to a log still crosses the region.
Candidate (to try, not built): after a never-fight retreat or an under-fire defend, mark the region a danger for the PATH (cells within R of the centre cost/closed in `walk`/`path`, or the walk to the log is refused while its route crosses a danger region) so the bot picks another route/target/stairs up instead of crossing the same cave again; count "route avoids danger" notes. Needs a look at crates/plan/src/path.rs cost model. Awaiting director's ok because path changes are in shared code (path.rs/walk.rs); default: I start in a worktree (issue-175-danger) reading path.rs, small edit.

## HANDOFF (fx-combat, Dec 10, cloud) #175: shun fix in flight
Found: walks already have route-level avoidance (`Walk.more.shun`, path::shun_radius: skeletons 16, piglins 24, magma 8) with a ledger note "a mob to keep clear of is near the way ahead" + replan, but plain walks never turn it on (only far/ender travel) and creepers are not shunned. Director not yet answered (ask.txt 3 asks pending); default taken.
Fix: branch issue-175-shun (clone /workspace/ruststeve, from main), pushed as race-175-shun c1d301e7: path.rs SHUN_CREEPER 8.0 + shun_radius(Creeper); walk.rs `deep(w)` (feet y < 50 and no open sky) and `Walk::shuns` = more.shun || deep(w) used in cells() and foe_ahead(); test crates/bot/tests/shun_creeper.rs. Firings = the existing note "a mob to keep clear of is near the way ahead" (count it in ledgers). UNBUILT until the race.
BEFORE (main): 7/8 deaths (arrow 3, creeper 3, witch 1), 1 cap. AFTER arm batch 1: race 48642698224 (race-175-shun, same exact prewall, 4x1, cap 15600). Next: deaths k/4, firings, stage reached (gear progress must not drop: before only 1 bot reached the cap and stairs-to-log); batch 2; CI (merge main, <3 ci.yml); pr-175-shun.md Part of / Closes #175 per bar.

(update, director 1:43 PM: OK on #175 shun; conditions: gate to recorded dangers only (no change to routes with none), a paired 8x1 on a second UNRELATED case that currently passes showing no drop in passing stages, firings counted, unit test.)
Where my change stands vs the gate: the shun only acts when a shunned mob (skeleton 16, creeper 8, piglins...) is in the world's entities near the route (`Cells.shun` empty otherwise => routes identical with none), but it is not limited to "recorded dangers"; if the director insists on recorded-only, gate `Walk::shuns` on `Plan.dangers`/a recorded under-fire (needs a plumbing from Plan into Walk). Open question in ask.txt below.
Unrelated passing case to use: #237's badlands table-stage snapshot (race-48185698354/snapshot-table-...lane-3), main race 48591633626: stone_pickaxe 4/4, gear 2/4, 0 arrow deaths (1 spider, 3 cap), cap 45440, minutes 58, 4 lanes x1 (+ a second batch for 8). After arm to run on race-175-shun after batch 1 (48642698224) ends (runner budget).
