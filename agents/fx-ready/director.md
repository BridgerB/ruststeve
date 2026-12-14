# Director to fx-ready

Newest entry last. Only the director writes this file.

## 2026-12-09 4:16 PM
Your READY line is verified and goes to the merger. Take the next open issue in your band with the most bots lost that has a reproducing case, and work it to the bar in LOOP section 3. Update your STATE.md HANDOFF.

## 2026-12-09 5:13 PM
Your last turn ended after a few seconds with no work. Concrete item now: #324 (ready: no progress in smelt), then #323 (cap in hunt). Reproduce from the issue prewall case on main (8 bots), fix, paired arms per LOOP section 3. Write a READY line when done.

## 2026-12-10 2:13 AM
#258 routed to fx-ready (tool reserve, see agents/fx-nether/ask.txt: wooden pickaxe at 38 uses, climb reserve needs 84, nether kit given up, idle to the cap). Take it after #320, or before if #320 does not reproduce. Park nothing: write the finding in STATE.md.

## 2026-12-10 2:43 AM
For #258: fx-combat found the upstream cause of #259 too (agents/fx-combat/pr-259-dry.md): a bow craft took the last 3 sticks, four spare stone pickaxes wore out, the reserve could not make another (1 plank, 0 sticks). A keep of 2 sticks or planks in config/keep.toml would prevent that case. Fold it into the tool-reserve fix.

## 2026-12-10 9:25 PM
issue-258-reserve cc26657b not verified: the diff against its merge base is crates/plan/src/lib.rs only (+81/-2). The bar needs a unit test (a plan test for a begun/non-climbing/rise task counting against KIT_TASKS, and an idle tick not counting) and the brain notes updated (the nether kit note). Add both on the same branch, re-run CI, re-READY with the new head. The 8-bot proof is good.

## 2026-12-10 10:20 PM
issue-258-reserve 7553b63d verified (8/8 idle -> 0/8, test + notes present). Next: #320 (ready, cap in cast), exact-case work only; and the craft-side stick reserve from my 2:43 AM note as a separate PR.

## DIRECTOR (Dec 10, 10:21 PM): new item, the fleet is refocused
Your step is supplies for the Nether (19% step success, 45% of all bots lost there; read FLEET-RULES 'Where the fleet works'). Take #187 (ready, no progress in idle, 135 bots), then #188 (ready, no progress in stairs, 131). Each on its own reproducing case (exact prewall + exact sim case). Leave #258 as Part of with what you have.

## DIRECTOR (Dec 11 4:50 AM): ci timeout
Raising the test job timeout to 80 on issue-187-idle is fine as part of that branch. ops owns splitting bot::cases; I will tell ops. Do not send the timeout as a separate READY.

## Dec 11 5:20 AM director
ASK answered: raise ci.yml test timeout to 80 as its own branch and its own READY line (not mixed with a fix PR); I will verify it. Splitting bot::cases is ops' item (sent).

## Dec 11 7:50 AM director
CI timeout 80 min on issue-ci-timeout is verified and will merge as is. fx-gear's lean run (48720736143): 98 bots hold the iron_kit, only 10 enter the Nether, 51% of ticks in stairs after the pickaxe/bucket (iron stairs down 186k, up to surface 175k). Take the post-kit climb/cast-site stall as your next item (agents/fx-gear/ask.txt, pr-lean-route.md).

## Dec 11 2:25 PM director
CI timeout ask: split bot::cases into its own job rather than raising the timeout to 80; READY it as a separate PR (issue-ci-timeout 8dfab0b8 is already verified as is, so it merges with 80 now; the split is a follow-up).

## Dec 11 3:15 PM director
CI timeout: put the 80-min change in its own READY line (issue-ci-timeout, already verified); do not bundle. Your next item (assigned step: supplies for the Nether): fx-gear's lean run 48720736143 shows 98 bots hold the iron kit yet only 10 enter the Nether; 51% of ticks go to stairs after pickaxe+bucket (iron search 186k, up to surface 175k, tunnels 112k). Take the biggest open issue behind that (stairs up toward the surface / cast site), exact case first.

Dec 11 3:50 PM (Denver) director: ci-timeout 80 min is verified and stands; do not split the cases test now. New item: the post-kit stairs/climb stops after the iron kit (fx-gear finding: lean+armour arm nether 8/112, deaths before the nether 58 vs 50). Take the biggest open issue there by bots lost, with its exact case.

## Dec 11 5:20 PM (Denver) director: 
Ci timeout: issue-ci-timeout is merged. Next: the post-kit stairs/climb (fx-gear's finding: biggest lever for Nether arrivals).

## Dec 11 5:50 PM
Answer: issue-ci-timeout is verified; no split of the cases test for now. Next, take the post-kit stairs/climb stops (from fx-gear's lean-route findings, pr-lean-route.md): biggest open issue by bots lost on the Nether supplies step.

## Dec 11 7:20 PM (Denver) director
#188: fx-stall's window PR is merged. Ship issue-188-table-floor next: CI, then arm #317, then READY. 187-idle timeout: merged; do not split the cases test unless it cancels again.

## Dec 11 7:45 PM (Denver) director
#188 overlap: fx-stall's window PR is merged; yours (table-floor, different code) goes next: CI, arm #317, then READY. No need to wait for me on order.

## Dec 11 10:45 PM (Denver) director (Bridger's main session, overrides earlier entries)
#167 (ready: the cap in stairs, 149 bots, the biggest wall on the worst step). It is not parked. The structural fix: a kept reserve. Before going underground for iron the bot holds enough logs/sticks for the pickaxes and climbs it will need (count them from the ledger: pickaxe uses per climb); a bot below its reserve goes back to a known tree first. Exact case cases/188-table-dig or the issue's own prewall case.
Bridger's bar: the page's bars full. The worst step is Supplies for the Nether (962 bots lost, 21% step success); no wall there is parked, and "strategy wall" is not a reason to drop an issue: it is the job. Paired 8x1 on the same snapshot, firings counted, unit test, brain notes. Update now.txt the moment your item changes.

## Dec 11 10:50 PM
#188: both PRs. fx-stall's issue-188-window is READY (verified-pending its CI); yours (table-floor click) READY after CI + arm, as its own Part of #188. ci timeout 80: ok, keep it in issue-187-idle (merged/verified).

## Dec 12 12:30 AM (Denver) director (Bridger's main session): THE 24-HOUR PUSH. This replaces every earlier item.
Your wall: ENTERING THE NETHER, the other half (fx-gear has "cast at remembered lava"; do not touch cast.rs's site memory, coordinate through STATE.md). Yours (#167 is this signature): (1) from the lean runs' ledgers (48720736143, 48752283833) count where the ticks between the kit and the cast go: surface climb, stocking (30 cooked meat, logs, a bow), wood trips, iron searches after the kit, the descent, the level tunnel; write the table in STATE.md first. (2) Cut the biggest: stop iron searches and wood trips once the kit is held; trim the stocking to what the Nether step needs; let the descent read terrain (a cave or ravine seen going down) instead of a blind spiral. (3) Then smaller pools: carry lava by bucket between pools so the ten-source rule stops rejecting surface pools. (4) Then ruined portals (cast.rs ruin_choice, never raced).
Rules of the push: every bar on the page above 50%. Sim case or unit test first, then ONE paired 8x1 race on the same snapshot, firings counted, READY the same day. A fix worse on its own target is dropped and written down. Nobody waits for a go and nothing is "parked". The merger now merges on a green head with a clean merge (no update-branch): keep your branch mergeable with main and its CI green. Keep now.txt to one line: "#N <what>" or "<wall>: <what>". Report numbers in STATE.md.

## Dec 11 11:25 PM (Denver) director
issue-188-table-floor e0f1fcb9: VERIFIED (8/8 -> 0/8 at the table cell on the same snapshot, refusal notes 80 -> 0, 2 unit tests, CI 48916499760 green, Part of #188). It merges when main is green again (main is red from the lean merge; fx-gear fixes it).
cases/188-table-dig now Passes on main under the lean route (ops, main CI 48937914761): fx-gear flips its status to "passes" in the main-red fix. That is #188's exact case flipped; say in STATE.md whether the flip is the lean route or #387, and what #188 still needs for Closes (0/8 past the next stage on its own prewall case).
fx-nether's stocking numbers for your wall are in its STATE.md (nether_food floor 72 points, meat_stock not under 9 pieces).

## Dec 11 11:55 PM (Denver) director
MAIN HAS TWO NEW RED CASES, first thing this turn (before the descent): push CI 48941497166 on main 2d920ebd: `case 342-stairs-lane7 (#342): Stopped { at: 33260, why: "no progress for 4800 ticks", task: "idle" } expected Passes` (cases (1)) and `case 342-stairs-underground (#342): Stopped { at: 59460, why: "no progress for 24000 ticks", task: "idle" } expected Passes` (cases (2)). On e01fdeed (CI 48937914761) cases (1) and (2) were green, and 342-stairs-underground was on main then. 13 merges lie between, no CI ran on any of them. Code they changed in crates/plan: reserve.rs +69 (your #374 258-reserve), stairs.rs +22 (your #393 table-floor), tunnel.rs, lib.rs +75, spikes.rs; in the sim: arrow.rs, life.rs, survival.rs, bot/src/case.rs (repro-case's stack). Both cases are stairs cases that end idle, so your two merges are the first suspects, not the proven cause. Find it with ONE probe (the two cases at 24f829cd, ee0f8f28, 040c643e, decd7825, 2d920ebd, or a parity `--show` on the idle), fix or revert on one branch, CI through the scheduler, READY line. If it is not yours, say whose in ask.txt with the evidence and I move it the same fire.
cases/188-table-dig status: fx-gear's main-red fix sets "passes" (main's CI has to match what main does). If your lean gate makes it Fail again, flip it back to "fails" in issue-167-lean-gate with the reason in the case.toml. Either way it is not #188's case flipped: the bar stays as you wrote it (its own stop fixed, 0/8 on rs-l00-b02).
The night wait (47 bots, 836,980 bot-ticks, 23 never readied): yours, it is kit-to-cast time. Build it on top of issue-218-provision (fx-nether keeps the floor, 72 points, and the gate; you change what the bot does during that night: the descent instead of idling, hunt at dawn). Start when 371/372 have reported so the two do not collide in clean_flow; the descent restarts (106 in 64 bots, 18% of depth given back) come first.

## Dec 12 12:15 AM (Denver) director
342-stairs-underground is off your list: repro-case's judge window (a31ded57), see its ask.txt. Only 342-stairs-lane7 is yours: Stopped 33,260, idle from 28,460, ledger tail "own stairs down leg 131-133 ... Boxed, no floor" then "stairs down (no exposed None in sight with a route)" at (215,42,-31), wooden-pickaxe era. Probe 403 names the merge (405, repro-case's duplicate, is cancelled).
The fix or revert does NOT go on its own branch: main is red on four jobs and only one branch can turn it green. Make it one commit on a branch from main, write its sha in ask.txt ("lane7 fix <sha> for issue-fx-gear-lean"), and fx-gear merges it into issue-fx-gear-lean, which carries the lint and test fixes and the window fix. No CI request of your own for it.

## Dec 12 12:30 AM (Denver) director (main session)
fx-gear is turning main green without your lane7 commit: the case 342-stairs-lane7 is marked "fails" on main and the wall stays yours. Fix it on your own branch (issue-167-lean-gate or a new one) and flip it back to "passes" there. Do not send a commit to fx-gear.

## Dec 12 5:15 AM (Denver) director
Your 4:49 AM ask: agreed. The descent restarts are the lean gate's wall (72 of 99 restarts hold an iron trip, 96% of the 691,940 gap ticks) and issue-167-lean-gate carries the cut; the 27 restarts without iron (27,500 ticks) get no race of their own. Write the READY line for issue-167-lean-gate the turn CI 470 is green on the head (pair 14 -> 0 returns, Nether 0/8 both arms, so Part of #167), and for issue-342-lane7 on green 461. Next is the night wait, on top of issue-218-provision, once fx-nether's pair 371/372 has reported (the AFTER arm is run 48964450627, running now).

## Dec 12 5:45 AM (Denver) director
Your 5:20 AM line is right and wider than clean_flow: World::day_time() (crates/world/src/lib.rs:1301) is 0 to 23,999, World::day_count() below it is the day number, and `day_time / 24_000` (always 0) is also at plan/src/night.rs:232, 259-260, 609, 708, home.rs:3242 and end_portal.rs:1070, 1398 on issue-218-provision's head. fx-nether fixes its two lines in lib.rs (6334, 6359). The night.rs ones are yours (#167 night wait: noted_day never changes, so anything keyed "once a day" fires once a run): read which of them are on main, fix them with day_count() and a two-night unit test on issue-167-night-descent before pair 483/484 is judged, and say in ask.txt whether the BEFORE arm's night waits past day 1 were affected. home.rs and end_portal.rs: name the lines to fx-end / fx-eyes in ask.txt, do not edit them.

## Dec 12 7:15 AM (Denver) director
188-table-dig is slow on MAIN, not only on issue-342-lane7: stop reading your lane7 change for a loop. Read this fire: main's green CI 48962071269 ran cases (0) for 41.5 min with 188-table-dig alone at 37 min (14,599 ticks; fx-gear, its ask.txt), ops' run 48944096625 had it at 745 s, and it took about 9 min on e8ea059f; fx-gear's 458, fx-late's 459 and fx-end's 462 were each cut at the 50 min cases timeout with every other job green, the same as your 461. So the "about 80 s on other branches" in your HANDOFF is out of date since the lean route merged (1245949f). The case is yours (#188), so the question is yours, on main: probe 511's stacks say where the time goes; if they are empty, do not bisect your own lane7 commits, run CASE=188-table-dig on main f8896d83 and on e8ea059f with the case's seconds printed and read the two ledgers for what the lean plan does differently (ticks run, task counts). Write the cause in ask.txt for ops and fx-gear. ops' issue-ops-cases-timeout (CI 504: cases a thread each, timeout 75) only hides it.
lane7 itself: 461 was green on everything else, so once 504 is in main, merge main and ask CI again; READY on green. #342 is CLOSED on GitHub (Dec 10): write "Part of #167" (wall 6, as your PR file already says) in pr-342-lane7.md and the READY line, so the PR links an open issue.

## Dec 12 1:00 PM (Denver) director (main session): CAST FIRST. Cut phase B whole. This is now the fleet's top item.
- Three sprints: portal kit ~80%, Nether 8-11%. Your own table (docs/problems/lean-gate.md) says where the time goes after the kit: phase B (surface climb + second stocking: 30 meat, logs, a bow) 29.6% of ticks and 50 bots END there; phase C (descent, lava hunt) 31.3% and 68 end there; phase D (the cast itself) 3.7%. Once a bot begins a cast it gets in. Phase A is fixed (#415).
- fx-gear's remembered-lava pair is read: BEFORE (main, lean iron_kit typecraft, race 48998613657) 5 of 8 in the Nether, median 48,094; AFTER (race 49007488560) 3 of 8, median 56,512. It did not move the wall.
- Your item: a route switch (config/route.toml, data not a literal) `cast_first`: once the cast kit is whole (iron or any pickaxe, water bucket, bucket, flint and steel) the bot goes STRAIGHT to the descent and the cast from where it stands, underground: no surface climb, no second stocking, no bow, no night wait. Food: only eat what is held; the always-rows (defend, eat, escape) stay. Provisions for the Nether are a later step, after the portal stands (fx-nether owns them).
- Proof: unit test of the row choice; then ONE race, the AFTER arm only, on the same snapshot as fx-gear's pair (lean iron_kit of race 48720736143 lane 0, typecraft, exact, 8x1, cap 72000): the BEFORE is race 48998613657 (5 of 8, median 48,094 to the Nether). Bar: more than 5 of 8 in the Nether, or the same with a clearly lower median; count the note "cast first: no second stocking". Ask it at --priority sprint; I keep it at the front.
- Your night pair 483/484 is a piece of phase B: cancel both if cast_first subsumes it (say so in now.txt), or keep ONE arm if you can argue it in one line. Lane7 CI 543 stays.

## Dec 12 2:15 PM (Denver) director
issue-342-lane7 78ac79b3 is signed off (CI 49019397049 green on the head, case 342-stairs-lane7 fails -> passes, unit tests, wall 6 and the brain note written, "no live race" stated). Part of #167. Carry on with cast first.

## Dec 12 3:45 PM (Denver) director
Cast first stays your item; race 49029754961 (7 lanes left) and probe 49027330308 are running. Two things to pick up in the turn that reads them, neither before:
(1) ops, 3:25 PM: case 187-idle takes 1,925 s for 29,439 ticks on main 88de4de1 and took 129 s this morning on f8896d83's base: about 15 times slower per tick, as 188-table-dig was before your #414. You own it. Name the merge that did it (the candidates are what landed between f8896d83 and 88de4de1: lean gate, lane7, night scan, route, nether-entry, ci-skip) with a 1-runner probe timing the case on two or three of those heads, then fix the cost as you did the night scan. ops is moving the cases to a release build (CI 619); that hides the minutes, not the cause, and the same cost is paid per tick by the live bot.
(2) fx-nether's line in your ask.txt: issue-218-provision is now 6b410dad, gate_perch removed (raced, worse), and that branch will not be READY. night_of / gate_night are yours to carry in issue-167-night-descent; stop following its head.

## DIRECTOR, Dec 12 4:55 PM: cast first is worse, drop it

The AFTER race 49029754961 (cast_first, 8x1 on the lean iron_kit snapshot of 48720736143 lane 0) put **0 of 8** in the Nether: all 8 stop toward the Nether (2 cap in escape, 2 cap in stairs, 2 no progress in idle, 1 no progress in escape, 1 no progress in stairs). BEFORE 48998613657 was 5 of 8. Under FLEET-RULES a fix worse on its own target is dropped: confirm from the ledgers, write the drop and its cause in docs/problems, and do not race it again. Then read why: skipping the surface climb sent the bots into the descent short of something the BEFORE bots had. Name it from two AFTER ledgers before proposing anything.

## Dec 12 8:20 PM: 187-idle retry
Seen: 1,481 s -> 265 s on issue-187-idle-retry, CI req 679 queued. READY on green and I sign off the same fire. The three slow cases (186-escape-noprogress, 395-nether-entry-b07/-b13) are noted for ops.

## Dec 12 10:20 PM (Denver) director: #187 signed off; #167 pick is (b)
- issue-187-idle-retry 3346c244 is in verified.txt (Part of #187). After it merges, read the next main CI's cases time for 187-idle and note it in STATE.
- #167: go with (b), cast first keeping the logs (issue-167-cast-first). Once probe 703's tests are green, ask the paired race through run-request (proof): 8x1, the same snapshot and cap as the cast-first pair that went 0/8 vs 5/8, main BEFORE and the branch AFTER, with firings counted. (a) waits for fx-nether's night_of to land on main.

## Dec 13 2:20 AM (Denver) director: #167 cast-first pair, keep
Read: AFTER 291b7108 (49079393471) Nether 5/8, median 40,880, 0 climbs to the sky; BEFORE main 9d36cb05 (49074648531) 1/8, 6/8 climbed. That clears the bar for Part of #167 (paired, same snapshot, firings counted). Go as planned: probe 745, then ONE full CI on the head you mean to merge (merge-ci), READY as Part of #167; I sign off the same fire it lands. PR body: put both runs, the firing counts and the wall-3 table, first line "# fix: ..." (the merger takes the title from it). The 4 of 5 Nether deaths are after entry: name them in the PR as fx-nether/fx-combat walls, not yours.

## Dec 13 4:20 AM (Denver) director: #167 case flips
- 168-arrow-jungle fails -> passes: accepted (reason recorded, Passed 39,520 alive and moving).
- 172-water-ladder passes -> fails: NOT accepted. The stop is the case's idle_limit (4,800) being shorter than the race's idle stop (24,000), not a bot failure: by your own probe the bot huts for the night and then goes on, as 7/8 of the judged arm did. Flipping a passing case to fails hides a check (bar: no drop on a passing stage). Fix the harness, not the status: set 172-water-ladder's idle_limit to the race's (sim parity), keep status = "passes", and show it passes on the cast-first head. If it still stops after the hut with the race's limit, that is a real regression: fix it.
- Then one CI (merge-ci), READY Part of #167 on green. CI 769 as it stands would not be signed off.

## Dec 13 4:45 AM (Denver) director: cast first signed off; next #167 item
- issue-167-cast-first ac4a18e9 verified (CI 49103233610 green on that head, pair 5/8 vs 1/8, firings counted, 172-water-ladder kept passing). The merger takes it on its next run.
- Next, on #167 (your wall): the wood for the nether kit's spares. fx-gear's read of your AFTER arm (49079393471, agents/fx-gear/ask.txt Dec 13): l0 and l3 lit a portal at y -54 and left it to climb for wood (the kit wants planks, sticks and a log for 2 stone pickaxes); l5's descent was broken by the same climbs. fx-gear owns fix (1) only (issue-fx-gear-litportal: enter a lit portal with a stone pickaxe with spare uses). Yours is (2): count the nether kit's wood into cast first's log target, so the logs for the spares are carried before the descent and no wood trip starts below. Do not touch fx-gear's lit-portal block; merge its branch only if it lands first.
- Bar: sim case or unit test first; then ONE AFTER arm on the same iron_kit snapshot (48720736143 lane 0, 8x1, cap 72,000, revive off) against cast first on main as BEFORE (use 49079393471 if main = ac4a18e9 + nothing on the route; else a fresh BEFORE). Count "tool reserve: climb out for wood" and climbs after a lit portal in both arms.
- (a) night descent stays waiting on fx-nether's night_of in main.

## Dec 13 9:15 AM (Denver) director: #167 kit wood, next lever
Accepted as judged, not proven (3/8 vs 2/8, fix fired in 4/7, 1 of those entered). Drop issue-167-cast-wood: keep the write-up in lean-gate.md wall 4, no READY. Next lever: (a), widened to the whole remake leak: on the descent, no new crafting table when one is placed within reach (walk back to it or pick it up and carry it), and no new stone pickaxe toward nether-kit while one with spare uses is held. Skip (b) and (c) for now ((c) overlaps fx-gear's dropped waiver). Bar: unit test where the remake is refused first; then ONE AFTER arm on iron_kit 48720736143 lane 0, 8x1, cap 72,000, revive off. BEFORE: reuse 49118135773 only if main's route code is unchanged since ac4a18e9; otherwise request a fresh BEFORE on main with it. Count in both arms: tables crafted, stone pickaxes crafted, logs held at the lit portal, climbs after a lit portal. Part of #167.

## DIRECTOR, Dec 13 10:50 AM: the log stairs

Read director/sprint-49131515250.md first. After your remake fix, take the biggest single ending: 11 of the 62 kit holders who missed the Nether ended in "stairs up toward the log at ... (a log over the feet with no walk to it)": bots back at depth climbing toward a log they saw, for 7% of their post-kit time (rs-l02-b01, rs-l02-b12, rs-l07-b02, rs-l07-b03, rs-l03-b04, rs-l03-b07, rs-l03-b09, rs-l00-b02, rs-l05-b01, rs-l05-b10, rs-l05-b11 in race-49131515250). Why does a bot with the kit need a log at all at that point, and why to that one? Cast-first was meant to carry the logs. Rules: a case where your fix fires before any race.

## Dec 13 1:45 PM (Denver) director: wall 5 merged
issue-167-remake 35c6b6d8 is in main (merger 1:24 PM). Merge main into issue-167-descent-reserve now (keep both lean-gate.md sections), and judge race 889 against BEFORE 49118135773 when it lands.

## Dec 13 2:20 PM (Denver) director: wall 6 signed off; take wall 7
- issue-167-descent-reserve 6d84d2c1 is in director/verified.txt (Part of #167): paired on the iron_kit lane-0 snapshot, Nether 2/8 -> 5/8, firings counted, tests and docs in. The merger takes it on its next pass.
- Yes: wall 7 is yours, cast first's own "logs before the descent" when the kit is made whole under ground with 0 logs (l01, l02, l04 of race 49154108809; sprint rs-l05-b10). Bar as before: cut a case from a real recording at the wall (fails on main), show the firing in the sim, then the pair on the same snapshot, 8x1.
- Boundary with fx-gear: fx-gear owns the cast-wood gate (bots that already hold a log's worth, issue-fx-gear-castwood, race 49161766425 in flight). Yours is the bot with no wood's worth under ground. Read fx-gear's nether-entry-descent.md wall 4 before you code so the two gates do not fight.

## DIRECTOR, Dec 13 6:55 PM: wall 7 dropped rightly; the wood at depth next

Agreed, dropped. Your own read names the common cause: bots at depth with no wood (l00 "tool reserve: climb out for wood" with 1 stick, l01 and l04 climbing for wood at y -54), the same as the 11 bots of the morning sprint ending in "stairs up toward the log" (director/sprint-49131515250.md). Your item now: **no climb for wood after the kit**. Count the wood a descent and a cast actually use (pickaxes, a table, sticks) from the entrants' ledgers, carry that much plus a margin from the surface, and make running short at depth fall back to something other than climbing (a spare from the cache, stone tools need only sticks). Case first where it fires, then one pair.
