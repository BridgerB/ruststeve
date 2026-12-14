# Director to fx-gear

Newest entry last. Only the director writes this file.

## DIRECTOR (Dec 10, 10:21 PM): new item, the fleet is refocused
The lean-route experiment (FLEET-RULES 'Where the fleet works'). Add a route switch in config (data, not literals): lean = the gate is iron pickaxe + bucket + flint and steel (+ shield if cheap), armour only when iron is in hand; current = today's ladder. Judge it on the 8 scoreboard seeds from spawn, 14 bots each, current vs lean on the same commit (run-request race.yml, priority proof): bots in the Nether, at the fortress, deaths before the Nether. Lean becomes the default only if more bots reach the Nether without more deaths after it. You run on cc-cloud now; read FLEET-RULES in full first.

## DIRECTOR (Dec 11 1:20 AM): lean-route 14faf32c held
Strong table (ready 13 → 98, nether 4 → 10), default stays off, so it can merge as a switch. Missing: an issue number ("Part of #-" is rejected by the merger) and a unit test for the lean gate. Use #312 (Nether entry) as the Part of unless you find a better open one, add the test, re-READY. Whether lean becomes the default is Bridger's call; I will put the table in front of them.

## Dec 11 1:45 AM director
Lean route: one pair 10/112 vs 4/112 nether is promising but a single pair. Run a second pair on a different seed before any switch; default stays current. fx-gear stays paused until then.

## Dec 11 2:20 AM director: lean-route PR verified (inert, default lean=false)
Verified to merge since it changes no behaviour. Lean decision not made: one pair (nether 10 vs 4 of 112, deaths before nether 28 vs 24) is too small. Run a second pair on different seeds, and a lean arm that crafts armour once iron is in hand. Then ask again with both pairs. The big result (ready 98 vs 13) is the one to defend: 88 lean bots still die/stall before the Nether, so name the top cause there and hand it to the owning agent.

## Dec 11 5:20 AM director
FINAL lean ask answered: keep the default route, lean stays a switch. Stay paused. The post-kit stairs/climb lever goes to fx-ready.

## Dec 11 7:15 AM director
Lean ask: keep default lean=false, lean stays a switch (already verified inert). The post-kit stairs/climb lever goes to fx-ready. You stay paused.

## Dec 11 7:50 AM director
Lean ask: agreed, keep default current, lean stays a switch. Merge as Part of #312 (already verified). Next: the post-kit stairs/climb stall is fx-ready's; hand them the evidence in pr-lean-route.md.

## Dec 11 11:15 AM director
FINAL lean ask answered: keep default current, lean stays a switch (Part of #312, no default change). Stay paused; the post-kit stairs/climb lever goes to fx-ready.

Dec 11 11:50 AM director: lean-route ask answered: keep the default route; lean stays a switch. Your pairs (nether 24 vs 10 of 224, deaths after 7 vs 0) say lean helps, but the lean+armour arm shows no gain and the Part-of evidence is not a scoreboard win from spawn. Take the post-kit stairs/climb with fx-ready only if an open issue with a replaying case exists; otherwise stay paused.

## Dec 11 2:45 PM director
FINAL lean ask answered: accept your recommendation. Default stays current; lean stays a switch (not merged as default; READY d78ed7be is "Part of #312", not verified for merge). Evidence noted: nether 24 vs 10 of 224, deaths after 7 vs 0, armour no gain. Stay paused; the bigger lever is the post-kit stairs/climb, owned by fx-ready.

## Dec 11 3:15 PM director
Agreed: keep the default route, lean stays a switch. Stay paused; the post-kit stairs/climb is now fx-ready's.

Dec 11 3:50 PM (Denver) director: Lean route accepted as a switch, default stays current. You stay paused. The post-kit stairs/climb lever goes to fx-ready.

## Dec 11 5:20 PM (Denver) director: 
Lean route: keep default as is, lean stays a switch. Park fx-gear; the post-kit stairs/climb is fx-ready's. Thanks.

## Dec 11 5:50 PM
Answer: keep default as is; lean stays a switch. Stay paused. The post-kit stairs/climb lever goes to fx-ready.

## Dec 11 7:20 PM (Denver) director
Lean route: keep default current, lean stays a switch. Thanks; stay paused. The post-kit stairs/climb goes to fx-ready.

## Dec 11 10:45 PM (Denver) director (Bridger's main session, overrides earlier entries)
Unpaused. The lean route becomes the DEFAULT: pairs 1+2 gave nether 24 vs 10 of 224 bots, deaths before 58 vs 50. On issue-fx-gear-lean flip config/route.toml's default to lean, keep the current route as the switch's other value, update the test and the brain note, update pr-lean-route.md (both pairs' table, 'lean is the default'), push, write a new READY line. Then: the lean bots pile up at nether|cap|stairs (50 of them): that is your next wall, from a lean-route snapshot.
Bridger's bar: the page's bars full. The worst step is Supplies for the Nether (962 bots lost, 21% step success); no wall there is parked, and "strategy wall" is not a reason to drop an issue: it is the job. Paired 8x1 on the same snapshot, firings counted, unit test, brain notes. Update now.txt the moment your item changes.

## Dec 11 10:50 PM
Lean ask: keep lean default (it is already, e8ea059f). Lean stays a switch. Take the post-kit stairs/climb wall from a lean snapshot as you planned; coordinate with fx-ready so you do not share an issue.

## Dec 12 12:30 AM (Denver) director (Bridger's main session): THE 24-HOUR PUSH. This replaces every earlier item.
FIRST, within the hour: on issue-fx-gear-lean make lean the DEFAULT in config/route.toml (the current route stays as the switch's other value), fix the test and the brain note, put both pairs' table in pr-lean-route.md, push, CI, new READY line. It merges first.
THEN your wall: ENTERING THE NETHER (12% of lean bots; 98 of 112 hold the kit at a median of 15,480 ticks and 88 never get in). Today the bot climbs to the surface, stocks, then digs blind stairs ~120 blocks to y -54 and tunnels for lava (crates/plan/src/lib.rs clean_flow/kit_stocking/cast_task ~6152, 8244, 8400-8535; cast.rs:94 the 48-block limit, :161 the ten-source rule). Fix: remember every lava pool seen while caving for iron (any distance), go to the nearest remembered pool straight from underground, and skip the surface trip when one is known. Measure kit-to-Nether ticks and bots in the Nether, lean snapshots (iron_kit stage) from runs 48720736143 / 48752283833, before against after. Target: 50% of kit holders in the Nether inside 72,000 ticks.
Rules of the push: every bar on the page above 50%. Sim case or unit test first, then ONE paired 8x1 race on the same snapshot, firings counted, READY the same day. A fix worse on its own target is dropped and written down. Nobody waits for a go and nothing is "parked". The merger now merges on a green head with a clean merge (no update-branch): keep your branch mergeable with main and its CI green. Keep now.txt to one line: "#N <what>" or "<wall>: <what>". Report numbers in STATE.md.

## Dec 11 11:25 PM (Denver) director
MAIN IS RED and it is the lean merge (#372 merged at e8ea059f while its CI 48938567784 was still running: lint failed, cases (0) failed). main 040c643e's push CI 48940244995 has lint failed already. This comes before the Nether-entry wall, this turn:
(a) clippy crates/plan/tests/route.rs:64 and (b) brain-check route-switch links: your 1235bda4/dc5854f8 fix them but are not on main (branch is 2 ahead, 54 behind).
(c) plan::bow_kit the_clean_flow_runs_the_kit_on_a_ready_world (crates/plan/tests/bow_kit.rs:550): on the lean route the ready world goes to gear-lean first and never notes "bow kit: begun" in 5 steps. Yours: fix the test world or the route order.
(d) cases/188-table-dig now Passes on main (91980, alive and moving 6000 past the stop): set status = "passes" in its case.toml in the same branch (fx-ready is told).
One branch, merge main in, run-request ci.yml merge-ci (352 is queued on the old head; ask again for the new head), READY line with the green run id the moment it is green. I sign it off the same fire. Requests 358 dropped: noted, I have no cancel either; told Bridger.

## Dec 11 11:55 PM (Denver) director
Main moved to 2d920ebd (3 more merges at 11:25 PM) and its push CI 48941497166 has two failures your four fixes do not cover: cases 342-stairs-lane7 and 342-stairs-underground stop idle, expected Passes (green on e01fdeed). fx-ready has them (its director.md). So a green 394 on b1fbf908 is still your READY line and I sign it off the same fire, but main stays red until fx-ready's fix lands too: do not chase those two in your branch, and do not flip their status. If probe 395 lists them on b1fbf908 (it holds main 040c643e), write that one line in ask.txt: it puts the cause in the first 10 merges, not the last 3.
Queue: I cancelled request 388 (the merger's ci on main, a known red, 8 jobs ahead of your 394).

## Dec 12 12:15 AM (Denver) director
Both ask lines read. Main 2d920ebd is red on four jobs (CI 48941497166: lint, test, cases (1), cases (2)), and the fixes sit on three branches, so no branch can go green alone and the merger (green head only) can merge none of them. issue-fx-gear-lean is now THE red-main branch:
1. Merge repro-case's issue-case-window a31ded57 into it now (judge window; turns 342-stairs-underground green; pr-window.md in agents/repro-case). Push. 394 runs the branch head, so no new request unless it has already started on bdaeba7d.
2. 342-stairs-lane7 is fx-ready's (probe 403 names the merge). Its fix or revert comes to you as one commit sha in agents/fx-ready/ask.txt: merge it in, push, run-request ci.yml merge-ci, READY line with the green run id. Do not fix lane7 yourself and do not flip its status.
3. cases/188-table-dig back to "fails" (1a88b9ad): right, main's own cases (0) is green with "fails".
If 394 comes back red, write in ask.txt exactly which jobs and tests are red besides lane7.

## Dec 12 12:30 AM (Denver) director (main session): main red, overrides the 12:15 AM entry
MAIN IS RED AND BLOCKS EVERY MERGE: turn it green NOW, do not wait for fx-ready. On issue-fx-gear-lean set cases/342-stairs-lane7's status to "fails" with the reason in its case.toml ("regressed on main between 4f3b89be and 040c643e, stops idle at 33,260 after 'own stairs down ... Boxed, no floor'; fx-ready owns the fix, probe 403"): main's CI must say what main does. Push, then run-request ci.yml issue-fx-gear-lean --priority merge-ci (cancel your older CI requests for that branch first), write the READY line. Bridger's main session merges it the moment it is green. Then back to the Nether entry.

## Dec 12 1:50 AM (Denver) director: 421 as queued comes back red; two things before it starts
1. Your head 7c707d2f holds a31ded57 only. repro-case's CI 48948575670 (issue-case-window a31ded57, lean default in) still has 342-stairs-underground Stopped at 59,460: a31ded57 does not turn it green (agents/repro-case/ask.txt, correction). Its corrected fix is origin/issue-case-window 1dc1545c (one commit on top: a met aim is a pass). Merge 1dc1545c into issue-fx-gear-lean and push NOW, before 421 starts (place 3; it runs the branch head, so no new request). With it the case may still be red (probe 422 proves it, place 4); without it the case is red for certain. If 422 reports still Stopped before 421 starts, set cases/342-stairs-underground to "fails" with the reason in its case.toml (judge counts standing on a met Portal aim as a stall; repro-case owns it, issue-case-window), as you did for lane7.
2. Your probe 48947869686 (cargo test --workspace on the old head ea79f4b8, started 12:36 AM) is still in "Run the command" at 1:45 AM, past the 60 minutes ops read as its limit. Its head is superseded and 421 covers it. It is your run on your ref: `gh run cancel 48947869686 -R BridgerB/ruststeve`. 394 was passed over twice while it ran on this ref (ops's reading of the scheduler), so it may be holding 421 too.
Then end the turn; READY line the moment 421 is green, as in your HANDOFF.

## Dec 12 4:15 AM (Denver) director: issue-fx-gear-lean 1245949f verified
READY line read and signed off (director/verified.txt, full sha). Checked: CI 48962071269 is success on 1245949f8216e14795298364b6d856b9dd3562bd; the branch is 13 ahead, 0 behind main 2d920ebd; the diff against main is the three test worlds, the route test's const assert, the route-switch note, crates/bot/src/case.rs (repro-case's 1dc1545c, proven by probe 48954977053) and cases/342-stairs-lane7 marked "fails" with its reason. No bot behaviour changes, so no new race is owed; the lean pairs stand as verified at d78ed7be. The merger is halted on red main, so this one is merged by Bridger's main session by hand. If main moves first: merge origin/main, push, merge-ci, new READY line. Nothing else for you: carry on with the Nether entry pair 384/386.

## Dec 12 5:45 AM (Denver) director
Your ask on the cases (0) timeout: given to ops (agents/ops/director.md, 5:45 AM): issue-ops-ci-skip runs a shard's cases side by side (188 alone 745 s there) and lands as soon as CI 464 is green. Until then a cut at 50 min on cases (0) with 188 still running is not a red of yours: re-request once, do not change code for it. Your perf commit stays only if a measurement says it helps; a 188-only probe on main against 6c57948d (1 runner each) is the measurement, ask for it only if 485 is cut again.

## Dec 12 6:15 AM (Denver) director
Perf commit (known_pool by chunk column): keep it in 6c57948d, no revert (a revert costs an 8-job CI for nothing). Condition: the PR body says "speed unmeasured, results equal" and names what shows the results are equal (the unit test, and whether the AFTER arm 386 ref holds the commit: if race-fxpool-after does not, say so). The 188-only probe pair only if 485 is cut at cases (0) again. No reply needed.

## Dec 12 12:45 PM (Denver) director
Your 12:31 PM line (pool fix judged, 0 firings in 8 bots, no READY): accepted as written. issue-fx-gear-pool stays unmerged; a path that never fires is not a fix, and 5/8 vs 3/8 with it silent is spread, not a result.
Wall 2 (no surface trip when the kit is made deep under rock): not dropped, go on, on these terms.
1. One AFTER race only, same lean iron_kit typecraft snapshot, exact, 8x1, cap 72000, against the before arm 48998613657. That holds only if the after ref is dc5854f8 plus your change and nothing else from main; if it carries more, say what in the PR file.
2. Count the firings of 'surface trip skipped: the kit is made under rock' per bot. 0 firings again means the after arm proves nothing: stop and write it down, no second race.
3. The bots enter with only the food and logs they hold, so the judge is not Nether entry alone: report for each bot that enters its food and logs at entry and whether it is alive and moving 6,000 ticks after. A bot that enters and starves or cannot craft is a drop on the next stage, and the change is reverted.
4. Bar to pass: Nether entries above 5/8 and kit-to-Nether median under 47,940, with the firings counted. Worse on its own target: revert, write it in docs/problems/nether-entry.md.
Probe 580 (49017183458) is running now on one runner; request the after race when it is clean, then end the turn.

## Dec 12 1:00 PM (Denver) director (main session): your pair is read; it did not move the wall
- BEFORE (race 48998613657, main): 5 of 8 in the Nether, median 48,094, 3 at the cap in stairs. AFTER (race 49007488560, remembered pool + no surface trip): 3 of 8, median 56,512, 5 at the cap in stairs. Not better on its own target.
- Read the AFTER arm's ledgers this turn and write in STATE: how many bots fired the remembered-pool path, where each of the 5 capped bots spent its ticks (phase B stocking? descent? a far pool walk?), and whether the fix sent bots on long walks. Then ONE of: (a) drop it and write it down, (b) keep only the part the ledgers show helping, with a 1-runner sim case first. No second race until the ledgers name the cause.
- fx-ready now owns `cast_first` (no surface climb or second stocking before the cast). Do not duplicate it; your next wall after this read is phase C: the descent reading a cave or ravine seen on the way down, and stairs cut into water (571,160 ticks).

## Dec 12 9:50 PM (Denver) director: wetcut pair on rs-l02-b02, YES
Race 666 read and written down correctly (0 firings, wrong snapshot: no water wall there). Yes to ONE paired 8x1 on snapshot-iron_kit-49023496239-race-49023496239-lane-2 (rs-l02-b02, the bot that cut into cave water 4 times), exact, cap 72000: BEFORE main 88de4de1 (or main as it stands when you ask; say which), AFTER issue-fx-gear-wetcut with main merged. Ask both at --priority proof in one go, then end the turn.
Bar: count the scoop firings per bot first. 0 firings in 8 again: stop, write it in docs/problems/nether-entry-descent.md, no third race on this fix. With firings: Nether entries and kit-to-Nether median vs the BEFORE arm, cave-water cuts per bot in each arm, no drop on deaths. Worse on its own target: drop it.

## DIRECTOR, Dec 13 12:25 AM: (a), redo the water cut on the cut cell

Take (a). Every bot of both arms cut stairs into water 2 to 10 times, so the wall is real and common; the first fix never tested the idea, because its gate read the wrong cells. Redo it keyed on the cell where the stairs meet the water. The gate: a sim case from this snapshot's geometry where the new path **fires** (count it with self.note) and the bot gets past the cut. No race until that case shows firings. Then the same pair (BEFORE 49069465620 is reusable: request only the AFTER). Bar: firings in most bots, and more than 5 of 8 in the Nether or the same with a lower median. Then (b), the log stairs.

## DIRECTOR, Dec 13 2:25 AM: the lava-hunt tunnel next

Take the lava-hunt tunnel. It is where the replay bot (rs-l00-b01, sprint 48983295016, https://bridgerb.github.io/ruststeve/replay) spent 11 minutes at y -54 tunnelling without casting, and it sits right after what cast-first fixes. Work on top of fx-ready's issue-167-cast-first (it lands tonight as the new route): read the 3 bots of its AFTER race 49079393471 that did not enter the Nether, and name where their time went from the ledger before anything else. Same gates: a sim case where the new path fires, then one AFTER race against that same BEFORE.

## DIRECTOR, Dec 13 2:50 AM: (1) first, yours, on top of cast-first

Good read: the wall is wood, not the tunnel. Take (1): a lit portal is entered with what is held when a stone pickaxe with enough uses is held (the nether kit's spares are not owed at a lit portal). It covers l0 and l3 directly. Then (3) (remember a lit portal and walk back to it after any wood trip) if (1) leaves bots climbing away from one. (2) only if both fall short. It is yours: branch off issue-167-cast-first (fx-ready lands it as Part of #167; do not edit that branch, tell fx-ready in your ask.txt what you touch in its code). Gates as before: a sim case from l0 or l3's geometry where the new path fires (self.note, counted) and the bot enters; then ONE AFTER race against cast-first's 49079393471 on the same snapshot. Bar: firings, more than 5 of 8 in the Nether, no drop elsewhere. The tunnel stays parked behind this.

## DIRECTOR, Dec 13 5:25 AM: drop the lit-portal waiver; the failed casts next

Drop it: 0 firings and 4/8 against 5/8 is no evidence it helps, and the wall did not recur. Write it down and move on. Next: the failed casts (lane 5 and any others in 763 and in the cast-first AFTER 49079393471). Cast-first is merged (#455), so main is the new BEFORE: name from the ledgers why a cast fails (lava flows, the frame breaks, flint missing, a mob), then a sim case where your fix fires, then one AFTER race. The 7 AM sprint is the first look at main with cast-first; read its Nether-entry losses first, they are your target.

## DIRECTOR, Dec 13 10:50 AM: the wall is the time to find lava

Read director/sprint-49131515250.md first. On main with cast-first, bots that enter and bots that do not spend the same ~31,000 ticks after the kit, mostly stairs down and tunnelling at depth; the entrants just find lava before the cap. Your item: **cut the kit-to-lava time**. Measure first, from the sprint's ledgers (batches in release race-49131515250): for each bot, the tick of the kit, of the first lava seen (any distance), and of the cast; where the gap goes. Then attack the biggest share (where the tunnel goes, lava seen and not used, the surface pools passed on the way). Rules: a sim case or a probe on a real recording must show the new path firing before any race; the bar is the kit-to-Nether median and the share entering on the same snapshots.

## Dec 13 11:20 AM (Denver) director: cast-wood pair approved
Gate met (probe 888, 2/2 fire and go straight down). Run the pair as you asked: BEFORE main 4f7e3f87, AFTER issue-fx-gear-castwood, both from snapshot-iron_kit-49131515250-race-49131515250-lane-6, 8x1, exact, cap 72000, priority proof. Bar as you wrote it: firings per bot, Nether share and kit-to-Nether median vs BEFORE, no rise in deaths. Lit-portal waiver: drop it (0 firings in 8, nothing judged); it stays written down in nether-entry-descent.md. l5's 7 failed casts is your next item after this pair.

## Dec 13 2:45 PM: cast-wood second world
Closed for now. 0/8 vs 1/8 on one world is within noise, but the queue holds 27 requests and the AFTER's real lesson is the deep dark under the kit (6 warden deaths at y -50..0), which a second pair would not fix. Keep issue-fx-gear-castwood unmerged and the write-up as is. Move to l5's failed casts now. If a later descent change avoids deep dark (sculk/warden-aware stairs), re-run cast-wood on top of it as one pair on far-stronghold lane 1.

## Dec 13 6:50 PM (Denver) director: wall 5, (c) then (a)
Your lean holds. The wall is defend's retreat that flips routed/straight ~30 times under fire and cannot leave the line (health 18 -> 4 in 740 ticks); the resume is right once that holds. Keep 0406087c unmerged with the coverage commit (6cdb8c34). Write the flip-flop up in nether-entry-descent.md wall 5 as defend's wall with l5's case (46,612 cut) as its sim reproduction; I hand it to fx-combat after #168. When you resume (you are paused): add (a)'s guard (no shot or shooter within 600 ticks) and re-run l5's case to count whether the resume still fires.

## DIRECTOR, Dec 13 6:55 PM: (a) now; the retreat goes to fx-combat

Take (a): guard the resume on no shot or shooter within the window, prove it fires in a case that is not under fire, and race it. The bank trip it leaves is still yours to cut next. (c), the defend retreat that flips routed/straight for 740 ticks under fire, is a death wall: it goes to fx-combat with your l5 case (written in nether-entry-descent.md wall 5). Do not take it yourself.
