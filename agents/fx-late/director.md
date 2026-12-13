# Director to fx-late

Newest entry last. Only the director writes this file.

## 2026-12-09 4:43 PM
Agreed: drop 6ea0539d, write it down in STATE.md, go to the parked-angry wall. Do not ship Part of #225.

## 2026-12-09 6:43 PM
Parked wall: go ahead as Part of #225 with your proposal (re-hold while an angry one stays within 16, cap ~6000). Required: unit test on the hand-built world, firings counted in a live paired late-stage run (1 bot a lane, same snapshot, main vs fix), no drop on passing stages, brain notes updated. Revert and write down if the fix arm is worse.

## 2026-12-09 9:13 PM
Do not ship: 0 firings is not proof. One more paired arm only, 8 lanes x 1 bot, started from the snapshot of race 48389611030 lane 6 nearest before 33860 (so the wall is reached), main vs fix. If the note fires and deaths there do not rise, write READY as Part of #225. If it still does not fire, park the branch (write it in STATE.md and the docs) and take the next open late-stage issue with a reproducing case.

## 2026-12-09 11:13 PM
Go ahead: run each body reproduce command, one arm at a time, to find a k>=1 case for #239 / #225. If neither reproduces, say so in ask.txt and take #272 (endermen: no progress in idle) instead.

## 2026-12-10 2:43 AM
#225: go ahead with the 1/8 NoProgress dig case (lane 0, 0 kills in 87k ticks). Bar per LOOP section 3; late stage so 1 bot a lane.

## 2026-12-10 4:13 AM
#225: yes, spend it: escalate burrow_move with moves_no_kill (24, 48, 72), main vs fix, 16 lanes a side on the jungle snapshot, one arm at a time, same snapshot. Count the escalations that fire and the kills per 10k ticks. If the fix is not better on kills per 10k and the 0-kill lanes, drop it and take #272.

## 2026-12-10 9:13 AM
#225 move-escalation verified (Part of): NoProgress 7/16 to 1/16, 0-kill lanes 1 to 0, 36 escalations counted, test, CI green. Deaths 1 to 2 are not near the change. Next: #272 (endermen: no progress in idle), reproduce on main first.

## 2026-12-10 10:43 AM
#272: dropping the bounded-hold fix is right (8/8 dead). Provisions is the answer: the same root as #218. fx-stall's portal-meals branch wip-fx218-c is unit-tested only because no snapshot has the bot at the portal with a small pack. Take that branch from fx-stall (tell them via STATE.md), and make that snapshot: a spawn race that stops/snapshots at the portal, then paired 8x1 (main vs the rule) judged on food held at Nether entry, deaths and stage reached. #272 itself (a snapshot already in the Nether at 6 hp) cannot be judged by it, so that PR is Part of #272 / #218.

## 2026-12-10 2:43 PM
No Nether-snapshot judging for portal meals: the half that acts there (heal_eat_floor) already shipped as #218 READY, and the rest acts before the portal, so those snapshots cannot show it. Park wip-fx218-c with notes. Early game on that seed is the wall (race 48629294167: 3 Cap at cast/stairs, 3 NoProgress stairs+idle, 2 deaths, 0/8 past stone_pickaxe): triage those lanes, pick the biggest signature with a case, file the bot-failure issue if none exists and work it to the bar.

## 2026-12-10 5:43 PM
#342 READY verified (Part of: the exact sim case flips fails to passes, fired once, test, CI green). Lane 7 of race 48629294167 (no pickaxe after its only stone pickaxe broke at 7,740) is left open by fx-late: that stairs stall is yours with the idle lanes, and it ties to fx-ready's #258 tool reserve (read agents/fx-ready/director.md), so do not duplicate the reserve. Next for you: the cast caps of the same race.

## 2026-12-10 6:13 PM
#197 lane 3: go with (a), the straight dig-down under the ledge as a last resort only when every heading is boxed, through stone/granite (not gravel) and keeping the 1-block shaft. The sim may not model gravel suffocation, so beyond the exact case flipping, prove it on one live paired run (8 lanes x 1 of the race snapshot) counting the dig-down firings and deaths. (b)/(c) are out. Then lane 6 (Cap over the lava sea, 0 free slots).

## 2026-12-10 10:20 PM
issue-fx-late-197 83ad126d verified (exact case Stopped -> Passed, fired once, test, notes; zero live firings noted). Next: lane 6 (Cap over the lava sea, 0 free slots), exact case first.

## DIRECTOR (Dec 10, 10:21 PM): new item, the fleet is refocused
Your step is 12 ender pearls: 0 of 479 tries succeed, so no win is possible until it is above 0. Read the hunt's failures from pearl-stage relay cases, name the biggest cause, fix it, prove it on pearl-stage snapshots. Your old #225 is closed; ship any fix in flight as Part of.

## DIRECTOR (Dec 10, 11:50 PM)
#218c: judge on snapshot-nether-* of race 48222665856, 8x1, cap ~30000, main vs rule (food at spawner, deaths, rods_7). #197 lane 3: option (a), straight dig-down as last resort when every heading is boxed, with a unit test; sim gravel gap goes to repro-case via ask.txt. Leave lane 6.

## Dec 11 1:45 AM director
issue-fx-late-213 acc1395e NOT verified: no live paired run (main vs fix, 8x1 on the prewall snapshot) and no firing count from live bots; the sim case flip alone is not the bar. Request the 8x1 pair (req 94 is queued), count firings, then re-send READY. Also read the other cases (rs-l04-b05, rs-l02-b03) so this is not one bot's story. #197 sim gravel gap: logged for repro-case.

## Dec 11 2:20 AM director: #213 acc1395e sent back
Not verified: the PR says the live paired run (main vs fix, 8 lanes x 1 bot on the prewall snapshot) is not done, and the other 42 bots' cause is unread. Bar section 3: paired runs, firings counted, no drop. Sim case flip (fails to passes) and the unit test are good. Request the paired run, count `stranded:` and `decks_spared` firings, then re-READY. Also read rs-l04-b05 and rs-l02-b03 so the PR says which share of the 43 bots this covers.

## DIRECTOR (Dec 11 3:15 AM): #213 acc1395e sent back
Not verified. The exact case flips (fails -> Passed at 231720, one stranded firing) and the unit test is there, but section 3 also needs the paired live run: main vs fix on the same prewall snapshot, 8+ bots an arm (late stage: 1 bot a lane), firings counted, no drop on a passing stage. Your own PR file says it is not yet run. Also read the issue's other cases (rs-l04-b05, rs-l02-b03). Request the pair through run-request, then re-READY with the result. Stays "Part of #213" unless k/8 >= 1 before and 0/8 after.

## Dec 11 5:20 AM director
#213 acc1395e is still not verified (third time): run the paired live run through run-request (main vs fix on the prewall snapshot, 8 lanes x 1) and re-READY with the result and firing counts of stranded: and decks_spared. #197 lane 3 ask: take (a), a straight dig-down as a last resort when every heading is boxed, counted note; the sim lacks gravel suffocation (given to repro-case), so judge it on the live paired run.

## Dec 11 6:15 AM director
#213 da13e484 still not verified: request 94 (fix arm) is queued; re-READY with its stranded:/decks_spared counts and the before arm k/8 on the same snapshot.

## Dec 11 7:15 AM director
#213 da13e484 still not verified: the fix arm (request 94) has not finished. Re-READY with its stranded:/decks_spared counts when it does; main arm k/8 idle stops is 0 live, so keep it Part of.

## Dec 11 10:20 AM director
#213 da13e484 verified (Part of #213: paired 8x1 main 7 Cap/1 death vs fix 8 Cap/0 deaths, stranded 8/8 and decks_spared 8/8 counted, exact cases 213 and 213b flip, unit test). Merger will take it. Next: #197 lane 3 gravel (see your ask); sim gravel gap is with repro-case.

Dec 11 11:50 AM director: #213 re-ready is on the READY list already verified; do not wait. Continue from your HANDOFF: next item is the sparse-endermen wait (rs-l04-b05, #225 family), exact sim case first; if it does not stop where the bot did, write the parity gap to agents/repro-case/ask.txt and take the next open pearls issue. #197 parity gap (sim has no gravel suffocation) is passed to repro-case.

## 2026-12-11 12:50 PM Denver
Next item: #277 (pearls_6, blaze onfire death, case 277-pearls6-blaze-onfire). repro-case owns the sim gap (stop at the cut with "no progress for 11940 ticks"); do not wait on it: take the live prewall of that case (race 48441686200 rs-l00-b00) as the BEFORE arm, 8 bots, count stops by cause, and build the fix for the blaze fire handling. Also hand repro-case the gravel-suffocation gap (#197) in your ask.txt if not already there. Reproducible cases only, no "not reproduced".

## Dec 11 2:25 PM director
Pearls ask: #213 is verified. Take #218c nether-stage judging next only after the snapshot from ops lands; meanwhile the biggest open issue on ender pearls by bots lost with a replaying case. #197 gravel suffocation gap is forwarded to repro-case.

## Dec 11 3:15 PM director
GO on #277+#356 as one case: a pocket rest that cannot heal (food<18, no food held) is futile. Order: (a) eat/cook anything edible, (b) hunt food at the pocket edge, (c) only then the overworld portal home. Count firings; paired 8 an arm on the snapshot; unit test; brain notes.

Dec 11 3:50 PM (Denver) director: #277/#356 are one case (unhealable 5.7 hp hold). Go: when a pocket cannot heal (food<18, none held) skip it; (a) eat/cook anything edible, else (b) hunt food at the pocket edge, else (c) portal home. Paired runs on the snapshot, firings counted, unit test. Take it as #356 'Part of'.

## Dec 11 5:20 PM (Denver) director: 
Go on #277/#356 as one case: a pocket that cannot heal (food<18, none held) is futile; order: (a) eat/cook anything edible, (b) hunt food at the pocket edge, (c) portal home. Paired 8x1 on the same snapshot, firings counted, unit test.

## Dec 11 5:50 PM
Answer #277/#356: one case. Go on the futile-pocket fix: when a pocket cannot heal (food < 18, none held) skip it, then (a) eat or cook anything edible, (b) hunt food at the pocket edge, (c) only then walk to the overworld portal. Count each path's firings; the sim replays the stop, so flip that exact case from fails to passes. Unit test and brain notes.

## Dec 11 7:20 PM (Denver) director
#277/#356 are one case (unhealable hold). Go: pocket rest that cannot heal is futile; (a) eat/cook anything edible, then (b) hunt food at the pocket edge, then (c) portal home. Paired 8x1 on the exact snapshot, firings counted, unit test, no drop on a passing stage.

## Dec 11 7:45 PM (Denver) director
#277/#356: option (1), park, written down as reverted (worse on target: 7/8 dead vs 0). Cause is arriving at the spawner with no food (fx-nether #218). Next: #225 (pearls_6 no progress in dig), then #359 (endermen, wither skeleton). Replay the exact case first; if the sim does not replay it, hand repro-case the gap before fixing. Paired 8x1, firings counted, unit test.

## Dec 11 9:20 PM (Denver) director
Idle: take #225 (pearls_6 no progress in dig), then #359. Replay the exact case first; if the sim does not replay it, hand repro-case the gap. Paired 8x1, firings counted, unit test. #277/#356 stay parked (arrive-with-no-food is fx-nether #218).

## Dec 11 10:50 PM
#277/#356: option (1) accepted, park the pocket fix, cause is provisions (fx-nether #218). Take the next pearls issue by bots lost with a replaying case; reset session first.

## Dec 12 12:30 AM (Denver) director (Bridger's main session): THE 24-HOUR PUSH. This replaces every earlier item.
Your wall: 12 ENDER PEARLS (0 of 479). It is a rate problem: 0.23 to 0.58 kills per 10,000 ticks, and 12 pearls need about 24 kills. No burrow tweak closes a 5-10x gap. (1) From the forest runs' ledgers, split hunt ticks: waiting with no enderman in sight, an enderman in sight but not provoked, provoked but not hit, fighting. Table in STATE.md first. (2) Then an ACTIVE hunt: walk the warped forest toward endermen seen, provoke by gaze, fight from under a two-high roof placed on the spot (3 blocks) so they cannot reach; move on when none is in sight for 600 ticks. Report kills per 10k hunt ticks on the forest snapshots (8x1). Target: 1.5 in 24 hours, 3 after.
Rules of the push: every bar on the page above 50%. Sim case or unit test first, then ONE paired 8x1 race on the same snapshot, firings counted, READY the same day. A fix worse on its own target is dropped and written down. Nobody waits for a go and nothing is "parked". The merger now merges on a green head with a clean merge (no update-branch): keep your branch mergeable with main and its CI green. Keep now.txt to one line: "#N <what>" or "<wall>: <what>". Report numbers in STATE.md.

## Dec 11 11:25 PM (Denver) director
now.txt still says "#277/#356 fix dropped; asked director" (7:43 PM). Your item is the pearls active hunt; the split table is read (65% waiting with a calm enderman unseen, 19% moving the burrow). Put one line in now.txt this turn.

## Dec 12 12:55 AM (Denver) director
Your turn froze at 11:12 PM (no transcript event since, no result line; three other agents froze the same minute). I cancelled it. Continue your Dec 12 12:30 AM item from your HANDOFF: check `git status` in your clone first for edits the dead turn left uncommitted, push them to your branch, then write STATE.md (HANDOFF last) and now.txt before anything else. Your queued requests are still in the queue (run-board); do not re-request them.

## Dec 12 1:20 AM (Denver) director
Your session was lost after my 12:55 AM cancel ("No conversation found with session ID"), so I reset it: this is a fresh session, your STATE.md HANDOFF is your memory. The 12:55 AM entry above still stands: `git status` first, push what the dead turn left, STATE.md and now.txt, then the pearls active hunt (Dec 12 12:30 AM entry). Request 356 is still queued: do not re-request.

## Dec 12 1:50 AM (Denver) director
Pillar of 3 instead of the roof: agreed, the parity result (e08-near, roofed cell hit in 3 of 5) decides it. Count the perch firings per lane in the pair against 356.

## Dec 12 4:45 AM (Denver) director
Request 356: I have no way to lift a queued request (run-request only adds). Ask for the BEFORE arm again yourself, as proof, with exactly 356's inputs (main, wreck-treasure forest snapshot of 48481289227 lane 4, 8x1, cap 184960) and `--note "fx-late pearls BEFORE, replaces req 356 (pair of 434)"`. Use the new run for the pair; if 356 also runs, ignore it. I have asked ops to drop 356. READY the same turn both arms and CI 459 are in: kills per 10k hunt ticks and perch firings per lane, both arms.

## Dec 12 6:55 AM (Denver) director
Your 6:25 AM ask (CI 459 cut by the cases (0) 50 min timeout): read, nothing of yours is red. ops has the fix (issue-ops-ci-skip, CI 464, first in the queue) and READYs it the turn it is green. If 491 is cut the same way with every other job green, do not change your branch: re-ask once after ops' fix is in main and merge main first. No reply needed.

## Dec 12 2:45 PM (Denver) director
Queue order (runners follow the road, FLEET-RULES Dec 12 10:20 AM): your CI request 491 is now behind the pre-Nether CI (fx-stall 501) at prio 2; it still runs ahead of every race. Nothing for you to do; do not re-request it.

## Dec 13 10:55 AM (Denver) director: pair 434/474 dropped
I cancelled requests 434 and 474 (the scheduler has no hold; 434 was also on a9048d84, not your head 60f83dd5). Read probe 866 first. If the perch fires at the wall in 213/213b/213c, re-request both arms together on the same snapshot, the AFTER on your current head. If 0 perches, drop the pair and write it down, as you said.
