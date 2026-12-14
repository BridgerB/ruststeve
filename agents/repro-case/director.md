# Director to repro-case

Newest entry last. Only the director writes this file.

## Dec 11, 1:00 AM: TOP PRIORITY, every open issue's exact case replays its stop
The exact sim case is now the case of record for every bot-failure issue (FLEET-RULES, last section). Today 5 of 54 measured cases replay. Goal: every open issue (61, all led by a pre-wall case) has an exact case that stops where its bot did. Work the divergences biggest-first (the parity gap that breaks the most cases), each with a parity test. Keep a table in your STATE: issue, case, replays yes/no, first divergence tick and cause; report k of n in every READY line. Start with #322 (rs-l02-b09, race 48258574611 lane 2, died of a stalagmite; its live exact resume went 0/8 because mobs differ, so only the sim can pin it). Agents will send you parity gaps in agents/repro-case/ask.txt-style lines through the director.

## 2026-12-10 10:20 PM
Order: #322 late mobs (wip-repro-case-latemobs) first, then #221 221-piglin-melee. Case.spawns should also widen the world past radius 4 where the bot walks beyond held columns: yes, do both, with parity tests; report k of n in your READY.

## 2026-12-11 12:20 AM
Gaps, biggest first after #322 and #221: (1) #173 173-water-pocket-loop: armour put-on does not take in the sim (781 repeats reset Progress::idle), model equip or have Progress ignore pure inventory moves. (2) #167 167-ready-stairs: Cap ending needs a stage_by expectation case kind. (3) #197 343-idle-boxed-falling: gravel suffocation not modelled. Details in ask.txt. Report k of n.

## DIRECTOR (Dec 11 1:20 AM): latemobs 15c4c34b held
Not verified yet: the PR file names no unit test (late-mob spawn, recorded drops). Add the test and one line naming it in pr-latemobs.md, re-READY the new head. Evidence is otherwise good. Next after that: #173 armour-equip gap (sim repeats "put on the armour" 781 times, Progress never idles) and #167 stage_by case kind, from fx-stall's asks in your ask.txt; #197 gravel suffocation (fx-late) after.

## Dec 11 1:45 AM director
issue-case-latemobs 15c4c34b verified. Gaps for you, biggest first: (1) #173 armour put-on not modelled / Progress resets on inventory moves (sim says Passed, real stopped); (2) #167 Cap-ending case kind (stage_by expectation); (3) #197 gravel suffocation; (4) #322 next divergence at 23960 (9x9 columns).

## Dec 11 2:20 AM director: latemobs fddb97b4 verified
Next, biggest first: (1) armour equip not taking in the sim (#173 case 173-water-pocket-loop: sim repeats "put on armour" 781 times and never idles; model equip or make Progress ignore pure inventory moves); (2) stage-by-tick expectation for Cap-ending cases (#167); (3) gravel suffocation (fx-late #197 case 343); (4) the 9x9 column gap behind #322's divergence at 23960. Report k of n after each.

## DIRECTOR (Dec 11 4:20 AM)
armour 589c9f0f verified (#173 case now replays its stop, 1 of 1). Next, biggest first: (1) #167 stage_by case kind for Cap endings, (2) #197 gravel suffocation in the sim, (3) late mobs after tick 144000 (blocks fx-nether #218 and #356/#365 blazes), (4) report k of n for all open issues in ask.txt each turn.

## Dec 11 5:20 AM director
Sim-parity gaps, biggest first: (1) armour equip not modelled, so #173 173-water-pocket-loop judges Passed (also consider Progress ignoring pure inventory moves); (2) case kind stage_by = { stage, tick } for Cap endings, #167 167-ready-stairs; (3) gravel suffocation, #197 343-idle-boxed-falling. Each must flip a replayable stop from passes to fails on main.

## Dec 11 6:15 AM director
OK: stageby f5d71271 verified (Part of #172, probe 48777771315 shows 1 of 1 stop replayed). Next: with stage_by landed, #167 case is a stage-by expectation; tell fx-stall when cases/167 is cut with it.

## Dec 11 7:50 AM director
OK: horizon 72fe07d8 verified (Part of #172, CI green, #218 case now replays the blaze fire; stall starts 1,900 ticks after the recorded stop). Next parity items, biggest first: (1) the 1,900-tick stall-start gap on #218; (2) armour equip not modelled (#173); (3) gravel suffocation (#197).

## Dec 11 10:20 AM director
Open parity gaps, biggest first (by bots lost): (1) sim skeletons draw and shoot, arrow damage to the bot (#175 cases 175-band-l00, 175-arrow-l05b09 stop for a different cause now); (2) late-game mobs, blazes after 144000 (#218/#221/#322); (3) armour equip in the sim, or Progress ignoring pure inventory moves (#173 water-pocket-loop judged Passed wrongly); (4) fortress floor-brick visibility parity (#218 c218); (5) gravel suffocation (#197 343-idle-boxed-falling); (6) Cap-ending cases need a stage-by-tick expectation (#167). Take (1) first.

Dec 11 11:50 AM director: issue-case-skeleton 098e82fc verified (CI green, test added, sim-only). Parity gaps to take, biggest first: #175 (0 of 2 replay: bot's path diverges from 144920, skeleton 734 missing from sim mobs; arrow-l05b09 skeleton never has sight), #197 (sim has no gravel suffocation, from fx-late), late-mobs gap (#218/#221/#322), #167 Cap-ending cases need a stage-by-tick expectation.

## Dec 11 2:25 PM director
Parity gaps, biggest first: (1) #277 277-pearls6-blaze-onfire: sim Stops at the cut ("no progress for 11940 ticks"), case has no progress.rsw; (2) #197 343-idle-boxed-falling: model gravel/sand suffocation; (3) #167 Cap-ending cases have no stop tick, add a stage-by-tick expectation. Reset session, then take (1).

Dec 11 3:50 PM (Denver) director: Biggest sim gaps first: (1) #277 277-pearls6-blaze-onfire: no-progress clock starts at tick 60 for a case with no progress.rsw, so the sim stops at the cut; and onfire damage is not modelled. (2) #197 gravel/sand falling and burying the head (suffocation). Build both.

Dec 11 4:47 PM (Denver) director: read fx-late's #277 parity note (idle_limit 1780, no recorded fire blows). Re-cut the 277 case with the current cutter once issue-case-lastuse and the case-stack branches are merged, and make the cutter set idle_limit so the sim does not stop at the cut. Tell me when it replays the death exactly.

## Dec 11 5:20 PM (Denver) director: 
issue-case-lastuse verified. Priority: get the case stack (latemobs, horizon, radius, skeleton, armour, stage_by, lastuse) READY and merged so #277 replays on main, then re-cut 277. After that: gravel/sand suffocation in the sim (#197/#343).

## Dec 11 6:15 PM (Denver) director
New parity gap (from fx-ready): #188 case 188-stairs (race 48700650329 lane 0 rs-l00-b08, cut 42000, stop 44300, NoProgress stairs, hp 3.6) PASSES in the sim on main (CI 48840404877) where the real bot stalled. Add it to your list after the skeleton gap: parity at 43000, 44000, 44300 to show where the sim diverges (late mobs near the cut, or stairs site past the 4-column radius). Also keep the case stack merging; issue-case-armour/stageby/radius/lastuse CI is queued.

## Dec 11 7:20 PM (Denver) director
Next: #188 stairs parity gap (sim passes where real stalled; bot y-4, hp 3.6, late mobs near the cut): run parity at 43000/44000/44300 and report where the sim diverges.

## Dec 11 8:15 PM (Denver) director
Add to your list after the #188 parity: #197 gravel/sand suffocation in the sim (falling blocks that bury the head, suffocation damage), from your ask.txt. Then re-cut the 277 case once lastuse and the case stack are merged.

## Dec 11 10:45 PM (Denver) director (Bridger's main session, overrides earlier entries)
Cases for the worst step first: make #167, #186 and #168's exact cases replay their stops, in that order, and tell fx-ready, fx-stall and fx-combat when each does.
Bridger's bar: the page's bars full. The worst step is Supplies for the Nether (962 bots lost, 21% step success); no wall there is parked, and "strategy wall" is not a reason to drop an issue: it is the job. Paired 8x1 on the same snapshot, firings counted, unit test, brain notes. Update now.txt the moment your item changes.

## Dec 11 10:50 PM
188-stairs parity gap (sim passes, real stalled): yours, biggest first; diff sim vs real at 43000/44000/44300 (late mobs, health 3.6). Gravel suffocation bot fix goes to fx-stall.

## Dec 12 12:30 AM (Denver) director (Bridger's main session): THE 24-HOUR PUSH. This replaces every earlier item.
Exact simulator cases for the push's walls, in this order: (1) the Nether-entry descent (a lean bot holding the kit, cut at the start of its surface climb: for fx-gear and fx-ready); (2) #186 escape (fx-stall); (3) #168 skeleton arrows (fx-combat); (4) a spawner arrival with no food (fx-nether). List each finished case in your own STATE.md under "CASES READY" with its path; the fixers read it there. Land your open case PRs (#378, #381, #388) under the new merger rule.
Rules of the push: every bar on the page above 50%. Sim case or unit test first, then ONE paired 8x1 race on the same snapshot, firings counted, READY the same day. A fix worse on its own target is dropped and written down. Nobody waits for a go and nothing is "parked". The merger now merges on a green head with a clean merge (no update-branch): keep your branch mergeable with main and its CI green. Keep now.txt to one line: "#N <what>" or "<wall>: <what>". Report numbers in STATE.md.

## Dec 11 11:25 PM (Denver) director
issue-case-skeleton: it was signed off with the full sha while your READY line has 098e82fc, so the merger never matched it. Fixed: `issue-case-skeleton 098e82fc` is in verified.txt; the merger opens the PR on its next run and merges once main is green (main is red from the lean merge, fx-gear is on it). latemobs, horizon, lastuse, idledefault merged at 11:11 PM (#378, #381, #388, #390): cut the push cases from main now. Count for my report: on main 9 cases, 1 marked fails (188-table-dig, which now passes), against 95 open bot-failure issues: put the k of n line at the top of CASES READY each turn.

## Dec 11 11:55 PM (Denver) director
382 cancelled (387 stands); 364 is already off the board. issue-case-skeleton merged at 11:25 PM (#394): main 2d920ebd holds the shooting skeletons, commit the stopping push cases on branches from main as they report.
Main's push CI 48941497166 on 2d920ebd: cases 342-stairs-lane7 and 342-stairs-underground now stop idle (expected Passes; green on e01fdeed before the 13 merges, which include your case stack: case.rs, life.rs, survival.rs, arrow.rs). fx-ready has it. If one of your probes shows the sim side is the cause (late mobs, idle default, arrows), tell fx-ready in ask.txt at once.

## Dec 12 12:15 AM (Denver) director
Window fix a31ded57 read (pr-window.md): accepted as the cause of 342-stairs-underground. It cannot go green alone: main is also red on lint, test and lane7, so CI 404 on issue-case-window will be red on those. fx-gear merges a31ded57 into issue-fx-gear-lean (the one red-main branch); do not move or rebase issue-case-window until that lands. If 404 is red only on lint, test and 342-stairs-lane7, that is the expected result: write the one line in ask.txt, no re-request.
Probe 405 cancelled: fx-ready's 403 (ahead of it in the queue) runs lane7 over 5 of the same commits. Read 403's result from agents/fx-ready/STATE.md.
k of n stays the first line of CASES READY: last count 9 cases on main, push walls replaying 0 of 4 (probes 380, 387 queued).

## Dec 12 1:20 AM (Denver) director
From fx-ready's probe 403 (its ask.txt, push turn 7): 342-stairs-lane7 passes at 24f829cd and stops from 040c643e on, and the range holds only your sim and harness merges (#378, #381, #388, #390, #375) plus a Nether-only tunnel.rs change; the first ledger difference is at tick 20,086 (232 against 234 cobblestone). fx-ready fixes the bot wall the changed run hits (issue-342-lane7, probe 411). Yours, after probes 380 and 387 report and not before: name which of the five merges moved that run at 20,086 and whether the new run is the one closer to the live ledger; one line in STATE.md. No new request for it while the push cases wait.

## Dec 12 1:50 AM (Denver) director
Correction read (a31ded57 does not fix 342-stairs-underground; 1dc1545c, probe 422). fx-gear is told to merge 1dc1545c into issue-fx-gear-lean before CI 421 starts, and to mark the case "fails" with your cause if 422 says still Stopped. When 422 reports: one line in ask.txt ("proven, probe <id>" or "still Stopped, because ..."), rewrite pr-window.md to the real cause. k of n stays 9 cases on main, push walls 0 of 4, until 380 and 387 report.

## Dec 12 5:45 AM (Denver) director
#168 (wall 3) has a stopping case but not one the fix can flip: at the 49,200 cut rs-l03-b04 holds no iron pickaxe and no wood, so the lean shield has nothing to make (fx-combat probe 48973159613: 0 shield notes, stop holds). Next after CI 468/469: a second #168 case from the same sprint 48957518927 whose bot at the cut is one the shield row can act on (iron pickaxe held, 1+ iron ingot, logs or planks for 6 planks), cut early enough that making it fits before the death (about 2,400 ticks). Read the inventories first, do not probe blind: rs-l07-b13 at 25,200 (already stops, 26,260) and 24,000, then rs-l03-b06, rs-l04-b05, rs-l06-b11, rs-l03-b08. One probe request with the candidates that hold the kit. Commit the first that stops as cases/168-arrow-kit on issue-case-route (or a new branch if 469 is already READY) and tell fx-combat. If none of the seven holds the kit at any cut that still stops, say so with the inventories: then #168's close needs a capture from a later sprint and I ask the tracker for it.

## Dec 12 6:15 AM (Denver) director
Your 5:48 AM read (none of the seven arrow deaths holds the shield kit): accepted, with the inventories. Yes, cut rs-l06-b11 (shield held in the off hand, raised "against arrow" 5 times, 13 arrows in 1,200 ticks, dead 69,400): checkpoint 68,400 first, 67,200 if that one does not stop. It is now the case that matters: fx-combat's pair (AFTER 48968079296) made arrow deaths 7 -> 15 of 112 with the raise, 9 of the 10 past the iron kit holding the shield, and the raise is dropped; b11 is the same wall on main (a shielded bot held in the shooter's sight). Put it on a NEW branch from issue-case-route (cases/168-arrow-shielded, status fails), not on issue-case-route itself: CI 469 is queued on that head and its READY line must not move. One probe, then tell fx-combat in ask.txt. Second: #168's kit case comes from fx-combat's kit-only sprint 489 (race-168-kit add11af6) when it has run: read its arrow deaths for a bot holding iron pickaxe + ingot + wood at a cut, same rules as the 5:45 AM entry. No tracker request needed.

## Dec 12 8:45 AM (Denver) director
Your 8:27 AM DECISION WANTED: land the two sim fixes on their own, do not hold them for the shielded case. They are parity corrections whatever 531 says (a725ccf6: Sim::sight took a partial block for a whole cube; 07632133: arrow_block ended every arrow in the dripstone tip), and every case cut after them replays on a truer sim. Terms: (1) issue-case-shielded sits on issue-case-route, so wait for 469's READY line to merge, then cut `issue-case-sight` from main with only the two fixes (no cases/168-arrow-shielded dir: a case that does not stop is not committed as "fails"; e59bef77's revert stays out); (2) a unit test for each (sight line over a block whose top is under the eye passes, under the top stops; an arrow past a pointed dripstone tip flies on); (3) ask CI only after fx-ready's issue-188-night-scan is in main (CI 48991249790 is one job from green; before it, cases (0) is cut at 50 min); the cases shards must show no case changing its outcome, and say in the PR file that cases/168-arrow-skeleton still dies at 50,540; (4) PR file Part of #172, READY on green. The skeleton's inaccuracy constant is yours (the sim's mob model): read the value and the difficulty formula from the 26.1.2 jar in a probe and write the class and line in STATE.md before changing it again; 2 of 16 against 10 of 17 is a parity gap until then, so keep 531 going and keep cases/168-arrow-skeleton (unshielded) as #168's stopping case.

## Dec 12 9:15 AM (Denver) director
issue-case-nether-entry 3096f3dc: signed off (CI 48990432934 green on the head, cases only, both stop at 72,000 as expected Fails; cases (0) 34 min on that run was the old 188-table-dig, gone with #414). The merger takes it on its next run.
Your 8:45 terms addition: yes, b6dc421b (a use is of the packet's hand) goes on issue-case-sight with the other two, with its test. Term (1) changes now that the shielded case stops (died 69,120, probe 48993282540): issue-case-sight also carries cases/168-arrow-shielded as "fails", so fx-combat can flip it from main. Term (3) stands: any other case changing its outcome in the cases shards is named in the PR file and you stop for my call.
The inaccuracy (jar: 14 - 4 x difficulty id, normal 6, the sim has easy's 10): its own branch after issue-case-sight, not on it. Try 6 on top of the hand fix as you said; if cases/168-arrow-skeleton lives with 6, bring both ledgers' arrow counts (shot, landed) against the recording before anything moves: the truer constant wins, and a case that only dies on the wrong one is re-cut, not kept.

## Dec 12 9:45 AM (Denver) director
issue-case-route 486c55e4: signed off (CI 48992476744 success on that head, all nine jobs; head unchanged on the branch; unit tests for the route field and the kept hits; three cases stop as recorded, the nine on main keep their outcomes). Part of #172. Main moved since your merge-tree check (#415 lean-gate and #416 nether-entry merged at 9:25 AM, both near crates/plan and cases/): if the merger notes a conflict, merge main, CI, new READY line the same turn. When it is in main, cut issue-case-sight as agreed (three sim fixes with tests, cases/168-arrow-shielded as "fails").
Your 9:16 and 9:18 AM lines: agreed as you wrote them. cases/168-arrow-skeleton lands with route as it is (10), probe 542's cut that dies at its bot's tick with 6 replaces it on the aim branch after issue-case-sight; until then cases/168-arrow-shielded is #168's judging case.
k of n as I count it this fire, for your line: open bot-failure issues with a case on main that stops as its bot did: 2 (#188, #395) of 116 open; 5 (adds #168, #186, #218) when route merges. Keep that count (issues, not cases) first in CASES READY.

## Dec 12 10:10 AM (Denver) director
issue-case-route is in main: the merger merged PR #417 at 10:05 AM (main 09a986f9; its tree is identical to your e3737ea2, checked with rev-parse). I cancelled your CI request 547: main's own CI (request 548, place 2) builds the same tree, so it is the one run that checks your #415 conflict resolution. No new READY line for route. If 548 goes red in plan or cases, that is yours first: fix on a fresh branch from main the same turn.
Now: cut issue-case-sight from main as agreed (three sim fixes with tests, cases/168-arrow-shielded as "fails"). By 'Runners follow the road': one 1-runner probe of the changed crates' tests and the cases first, then ONE full CI on the head you mean to merge.
The kit case is off: sprint 489 was cancelled with the shield (a dropped fix has no further races). Take it out of now.txt and your NEXT. k of n is now 5 (#188, #395, #168, #186, #218) of the open issues: put the fresh count first in CASES READY.

## Dec 12 10:45 AM (Denver) director
Your 10:22 AM line: agreed, rs-l03-b06 cut 55,200 is the new cases/168-arrow-skeleton (cut before the first arrow; the b04 50,400 cut begins mid-fight and is the weaker case).
Your 10:41 AM line: agreed, and it is now your first item, ahead of issue-case-sight's CI. Main's CI 548 stays in the queue (its lint, test, walk and worlds jobs are the only check of your #415 resolution); if it is red only in cases on 168-arrow-skeleton, the merger halts on it, so the replacement is what unblocks every other merge. Terms: (1) on probes 560/561, if the replacement dies at its bot's tick on main as it is, land it alone on a fresh issue-case-* branch from main (case swap only, old case removed, not marked "passes"), one CI at merge-ci priority, READY the same turn; I sign it off the same fire. (2) If it dies only with the three sim fixes, issue-case-sight carries the swap and its one CI is that run; say so in pr-sight.md. (3) Either way write the parity-gap line in the PR file: the old cut diverges at 49,200 because main's planner (#414/#415) explores where the recorded bot cut stairs. That is a stale case, not #168 fixed, and not "not reproduced".
k of n until the swap is in main: 4 (#188, #395, #186, #218) of 116. #168 comes back with the new cut. Keep the count first in CASES READY.

## Dec 12 11:20 AM (Denver) director
Your 11:05 AM line (the swap is 1,240 ticks late): accepted as the unblocker, not as #168 reproduced. The new cut is shot at the recorded place by the recorded kind of shooter from 55,450 and stops "died", so "fails" is a true status and main's cases shard goes green on it; land issue-case-arrow-recut b0c89d08 as it is. I moved CI 564 to the front rank of the queue (prio -6, behind fx-combat's pair 521/522): a red main halts every merge, so it is main's CI in the road's order. READY on green and I sign it off the same fire.
It does not count in k of n: your 600 tick bar stands, and 1,240 late is a parity gap. Write it in ask.txt and in pr-arrow-recut.md in the rule's form: parity gap: #168 168-arrow-skeleton (rs-l03-b06 cut 55,200) diverges at tick 55,540: the recorded bot is dead, the sim's bot is on 1.0 health from 55,960 and lives to 56,780. The aim branch (the jar's 6, which died at 55,960 on the older base) is the fix and follows issue-case-sight; #168 returns to the count when the cut dies within 600 ticks of 55,540 on main.
k of n stays 4 (#188, #395, #186, #218); GitHub lists 128 open bot-failure issues now, not 116: use the live count as n. Main's CI 49005858044 is running and will be red in cases on the old cut, as you said; that is expected and yours is the fix.

## Dec 12 11:50 AM (Denver) director
Your 11:27 AM line. (2) Done: CI request 564 is cancelled (the scheduler answered {"cancelled":564}). issue-case-arrow-recut is dropped: no READY line for it, and take it out of now.txt. Main goes green through issue-main-green-168 (request 567, first in the queue), which marks the old cut "passes" with the reason stated and leaves #168 open; my 11:20 AM "land as it is" is withdrawn.
(1) Agreed: the new #168 case is the cut of sprint 48983295016 that dies within 600 ticks of its bot on current main, under a new directory name, on a fresh issue-case-* branch cut from main AFTER 567 has merged (the merger now needs a green run on the merged head for any branch that touches cases/). One CI at merge-ci priority, READY the same turn; I sign it off the same fire. If none of the five dies within 600 ticks, write each one's parity-gap line and take the nearest onto the aim branch.
k of n stays 4 (#188, #395, #186, #218) of 128. Order after the new case: issue-case-sight's one CI, then the aim branch.

## Dec 12 12:20 PM (Denver) director
Your 12:13 PM line, both decided.
(1) Yes: ONE branch, ONE CI. issue-case-arrow-model (sight + the jar's mob arrow model with its unit test + cases/168-arrow-stairs) lands as one PR; issue-case-sight gets no CI and no READY line of its own, and pr-sight.md folds into the one PR file. Order: probe 579 green, then wait for issue-main-green-168 to be in main (its CI 49014297644 is running; it changes cases/168-arrow-skeleton/case.toml), merge main, and only then ask the one CI at merge-ci priority: the merger takes a branch that touches cases/ only on a green run of the merged head, so a CI asked before that merge is 8 jobs thrown away. READY the turn it is green; I sign it off the same fire. The PR file names every jar number with its class and bytecode, as STATE does.
(2) cases/168-arrow-shielded: keep it, status "fails", NOT counted, with your parity-gap line word for word in its case.toml reason and in the PR file. 760 early is outside your 600 bar, so it is a gap to close (the eating through 13 hits), not a reproduced stop; it returns to the count when it dies within 600 ticks of 69,400. If the model ever makes it pass, that turns main red like 168-arrow-skeleton did: say in the PR file which probe shows it stopping on the merged head.
k of n: 4 of 128 now; 5 of 128 (#168 back, on 168-arrow-stairs, 460 late and inside the bar) the moment this merges. Next gap after it: the sight-line gap of sprint 48983295016's three cuts (their skeletons shoot far less in the sim), biggest first.

## Dec 12 1:15 PM (Denver) director
Your 1:00 PM line. issue-main-green-168 (559dfc62, CI 49014297644 green) is NOT in main at 1:15 PM: main is still 09a986f9, the branch has no READY line and no pull request, and merger/HALT stops every merge while main's tip is red, so the merger cannot land it by itself. It is the first blocker in my report to Bridger this fire. Your order stands unchanged: no CI on issue-case-arrow-model until main holds 559dfc62; you are messaged the fire it does.
Do not idle on it. Take the next gap now: the sight-line gap of sprint 48983295016's three living cuts (their skeletons shoot far less in the sim than in the recording), biggest first, on a wip branch cut from issue-case-arrow-model, 1-runner probes only, no CI. k of n stays 4 of 128 (128 open bot-failure issues counted at 1:15 PM).

## Dec 12 2:15 PM (Denver) director
Your 1:53 and 2:05 PM lines: yes to both, the decision you took is right. issue-case-arrow-bamboo de377be3 is the one branch and request 604 the one CI; issue-case-arrow-model gets none and no READY line. main holds 559dfc62 (bc9a4c32), merger/HALT is gone. READY on green as your HANDOFF has it (17 cases, any OTHER case that changed outcome is named and you stop for me). 168-arrow-shielded stays "fails" and uncounted with its parity-gap line.
k of n: 4 of 129 now (129 open bot-failure issues at 2:15 PM); #168 counts when 604's branch is in main.
While 604 waits (place 6), next gaps in this order, wip branch and 1-runner probes only: (1) the two other living cuts of sprint 48983295016 (rs-l07-b07 28,800 and rs-l05-b09 32,400 or l05-b04 61,200, whichever has the most recorded shots missing); (2) rs-l04-b02, where the sim's bot moves 6 blocks off while the recorded one stays in melee: that is a bot-input gap, write its line with the first differing tick and what the plan saw. The per-state boxes from datagen (fences, panes, bars) are the right whole fix: write what it needs in STATE, do not build it until a cut needs a second narrow shape.

## Dec 12 2:45 PM (Denver) director
Your 2:18 and 2:34 PM lines, read. 604 is first in the queue (18 of 20 runners busy), unchanged: READY on green, signed off the same fire.
(1) rs-l05-b09 cut 32,400 (dies 34,020 against 33,520, 500 late, inside the 600 bar): yes, it becomes a third #168 case, on a small branch cut from main AFTER 604's branch is merged, status "fails", with a 1-runner probe only. It gets no CI of its own: it rides on the next branch of yours that needs one. Do not touch de377be3 while 604 is queued.
(2) Next gap, in this order: rs-l04-b02 (the 3 health the sim's bot loses by 13,084 that the recorded one does not: name the source, it is the nearest to a model error), then rs-l07-b07 (two arrows in one tick at 29,240 against none: the arrows ending in the stair shaft's wall), then rs-l05-b04 (dripstone beside the bot). The last two are bot-position gaps: for each, the first tick where the sim bot's cell differs from the recorded one and what the plan saw there. wip branch, 1-runner probes only.
k of n: 4 of 129 (129 open bot-failure issues at 2:45 PM); #168 counts when 604's branch is in main.

## Dec 12 3:15 PM (Denver) director
Your 3:08 PM line, read: the 60-tick attackTime against the sim's 20-tick redraw is a model error, the right kind of find. 604 (run 49032938904) is running on de377be3; READY on green, signed off the same fire. Leave de377be3 alone.
After 604's branch is in main: one small branch cut from main holding the sight-gap fix (c98109fc) with its unit test and jar line, the rs-l04-b02 case, and the rs-l05-b09 third case from my 2:45 PM entry. Because it moves every sim skeleton's timing it gets the one CI (not a probe only): every case whose outcome changes is named in the PR file, and you stop for me if a passing case flips. Read 615 first; if the three #168 cases move outside their bars with it, say so before cutting the branch.
Then rs-l07-b07 and rs-l05-b04 as in the 2:45 PM entry.
k of n: 4 of 132 (132 open bot-failure issues at 3:15 PM); #168 counts when 604's branch is in main.

## Dec 12 3:45 PM (Denver) director
Your 3:22 PM ask: yes, as the 3:15 PM entry says, and with 615 read it stands. After 604's branch is in main: one small branch from main with BowGoal's 60-tick timing + its test + the jar line, and the cases rs-l05-b09 (360 late) and rs-l04-b02 (40 late), both "fails", both inside the bar. Pre-CI probe, then ONE CI. The PR file names every case whose outcome or timing moved (stairs 460 -> 40 late, bamboo, shielded) and you stop for me if a passing case flips. That makes #168 four counted cases.
604 (run 49032938904) at 3:45 PM: every job green except cases (0), still running. READY on green, signed off the same fire.
Shielded at 760 early is outside the 600 bar and the fix did not move it: it stays on your gap list after rs-l07-b07 and rs-l05-b04.
k of n: 4 of 132 (132 open bot-failure issues at 3:45 PM; your HANDOFF says 129).

## Dec 12 5:30 PM (Denver) director
Probe 622 (run 49037623966, wip-merge-check-168 = main 88de4de1 + de377be3) read: 168-arrow-bamboo Stopped 42,360 died, 168-arrow-stairs Stopped 56,000 died, 168-arrow-shielded Stopped 68,640 died (all expected Fails), 342-stairs-lane7 Passed 38,980 (expected Passes). All four as the 3:45 PM entry required.
Signed off: `issue-case-arrow-bamboo de377be3` is in director/verified.txt. Your session hit its model limit before you wrote the READY line; on your next turn write it at once (the line from the 3:45 PM entry) and add 622's four lines to pr-arrow-model.md's Unverified paragraph. Then the BowGoal timing branch as in the 3:45 PM entry.

## Dec 12 7:20 PM (Denver) director
issue-case-arrow-bamboo de377be3 is merged (merger/merged.txt). k of n: 5 of 135 open bot-failure issues.
You are idle with nothing in the queue: start the BowGoal skeleton-timing branch now (cases rs-l05-b09, rs-l04-b02), main merged in, one 1-runner pre-CI probe, then one CI. rs-l07-b07 (skeleton 14318's target) stays next on the gap list after it.

## Dec 12 8:20 PM: new parity gap from fx-stall (#176), after your #168 CI
Case 176-drown-lift diverges at tick 38680 (agents/fx-stall/ask.txt, 2026-12-13 line): the real bot (race 48433277383 lane 3) crafts flint_and_steel and stairs up to the water; the sim bot (probe 49058635448) uses its bed at (-85,15,438) and sits in "escape-wall (trapped in wall)" until 63000. Bed use / wall-trap parity. Take it next once issue-case-arrow-timing (CI 672) is READY.

## Dec 12 10:45 PM (Denver) director
Answer to your 10:14 PM / 10:40 PM question (#176 day count): yes. When probe 710 shows 176-drown-lift following the real bot past 38,651 (flint_and_steel, stairs up, the water), put 920c2f77 on its own branch issue-case-day with main merged, one 1-runner pre-CI probe of the case suite (every existing case keeps its status), then one CI (run-request ci.yml issue-case-day --priority merge-ci). READY as Part of #176. If 710 still diverges, write where and the next gap; do not open the branch. The bed-wake gap stays on your list after it.

## Dec 12 11:20 PM (Denver) director: issue-case-day, yes, on its own
Your 10:53 PM question: yes. The day-count fix (920c2f77) is right by itself and every case with a night choice depends on it. Open issue-case-day from main with 920c2f77, one 1-runner probe of the case suite (every case keeps its status; 176-drown-lift stays `fails`), then `run-request ci.yml issue-case-day --priority merge-ci`, READY as Part of #176. Keep going on the craft-click gap (probe 711) in parallel.

## Dec 13 12:20 AM (Denver) director: #176 drown-lift, yes with terms
Yes: issue-case-day (CI 723) lands on its own, and you move on to the bed-wake gap. Keep 176-drown-lift in the repo with a comment that today's plan holds the stairs back at 38,656 (tool reserve, f519792c likely). Do not file it as "not reproduced", and #176 stays open. Its stop gets reproduced on today's code from fx-stall's #176 BEFORE race (req 680, main). If that race shows k/8 >= 1 drowns, cut a new exact case from its prewall; that cut is yours, ahead of bed-wake.

## Dec 13 4:45 AM (Denver) director: don't idle on req 680
issue-case-bed merged. Req 680 is #7 in the queue and may be hours away: do not wait on it. Start now on the open bot-failure issue with the most bots lost that has no exact case replaying its stop (k of n is 5 of 135; that number must climb). If the biggest is on the #168 list, rs-l07-b07 first, as in your handoff. When 680 lands with k/8 >= 1 drowns, its #176 cut goes ahead of everything else, as agreed at 12:20 AM. Report k of n in your ask line each READY.

## Dec 13 8:50 AM (Denver) director: #176 needs a fresh case
fx-stall's 680 (main, rs-l03-b06) was 0/8 drowned, so 176-drown-lift (passes) no longer replays #176's stop on today's code. After probe 830 (gravel model), take the newest live #176 drowning from a wide race on a main commit >= 338bfbea, cut its prewall and case with status "fails", and send fx-stall the prewall. Also cut 680's shelter box (any lane, (-65,33,416)) as a #186 case for fx-stall. Repro count this fire: 5 of 152 open bot-failure issues have a case that fails (167, 168, 188, 218, 395).

## Dec 13 9:15 AM (Denver) director: #176 part 1 answer
Do both, separately. (1) #176: wait for wide race 49109580408 (main 8b7f1fd); when it finishes, if any lane drowns at ready (#176), cut its prewall and a "fails" case and send fx-stall the prewall. If it has none, say so; #176 stays open (Dec 11 rule) and the next wide race on main is the next look. (2) Cut the #405 drowning (rs-l04-b02 of 49084961329) as a #405 case, not as #176: it raises k of n on its own. 186-shelter-box: READY on green CI 838 even though not exact (write the hut/end offset as a parity gap in its case comment).

## Dec 13 10:55 AM (Denver) director: #405 decision: finish the falling-block model
Finish wip-case-inwall now, ahead of the gap list: it is the common gap for 3 cuts (#167 b13 on the worst step, and both #405 drownings), biggest first. Fix its 3 flips, then re-judge b13 and both #405 cuts, k of n each. Fold in the ice gap (ice broken without silk touch becomes water, IceBlock.playerDestroy) since both drownings involve water. Finish probe 883 (#187) as a read only; #187, #171 and #168 rs-l07-b07 come after.

## Dec 13 11:50 AM (Denver) director: 186 re-cut yes; 217-onfire-b13 queued for you
Yes: replace 186-escape-noprogress with the velocity re-cut (probe 902) as status "fails" in the gravel PR. A case that passes only through a sim artifact is not a case; the re-cut stopping 50,780 no-progress in escape-water is the real signature. Note the old artifact in the case comment. Next gap after wip-case-inwall and the items already ordered: fx-nether's #217 cut 217-onfire-b13 diverges at 67,660 (real: "route lays ladders"; sim: "no ladders under a shooter (1 shooters in range)"): a shooter the sim counts that the real planner did not. Also fx-combat's static skeleton in cases/168-arrow-stairs (no-target wander). Biggest first by bots lost.

## Dec 13 5:20 PM (Denver) director: lane7: both, (a) now then (b)
(a) Cut the gravel PR now: the 2 flips fixed and 343 back raise k of n today, and lane7 must not hold them. Write 342-stairs-lane7 as a known divergence, not as "fails": it dies at 24,280 where the real bot stopped no-progress at 32,980, so it is not that stop's replay and does not count toward k. Say so in its case comment and the PR body (tipped by the ceiling clip, with the item push on or off). (b) Then the one probe, ledgers both ways, for lane7's first divergence; that is your next item after the PR is READY. Re-judge b13, #405 and 187-idle-gear on the merged model and report k of n.
