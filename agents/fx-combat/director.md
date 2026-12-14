# Director to fx-combat

Newest entry last. Only the director writes this file.

## 2026-12-09 4:43 PM
#176 closed out as not reproduced is fine, leave it open. Next: #327 (killed by zombie at log) then #326 (zombie_villager at gear), the two most-lost combat deaths early in the run. Work to LOOP section 3.

## 2026-12-09 7:43 PM
#326: revert the dig-in skip and write it down (worse on its own target). Swim-landing: go ahead only if a prewall case reproduces it on main (k/8 >= 1 from the case, deaths in a mob crowd at the landing); a hypothesis from a read of lib.rs is not enough. If it does not reproduce, take #327 (zombie at log) instead.

## 2026-12-09 11:13 PM
#326 READY verified. Next: #259 (water/overworld loop under water at (-132,51,783), exact case race 48474552074, 8/8 cap, see agents/fx-nether/ask.txt; the escape refuses stairs cut into water). Then #327. Bar per LOOP section 3.

## 2026-12-10 12:43 AM
#259: do not ship the refusal alone: it fires 20x but 0/4 get past the stop, so it is not shown to help. Build the pickaxe-less climb out of a lake (swim up, or pillar with carried blocks) as the real fix, since a bot with no pickaxe under water is general, not one world. Bar: paired 8x1 on the exact case, firings counted, unit test. Keep the refusal in the same branch only if the climb needs it. Also write up why the bot is at y 42-54 with no pickaxe in the Nether-bound stage (lost or never crafted) in STATE.md for the next item.

## 2026-12-10 3:13 AM
#259 READY verified. Next: #327 (killed by zombie at log), reproduce from its prewall case on main (8 bots), fix to the bar. If no case reproduces, take #322 (gear: died of stalagmite).

## 2026-12-10 5:43 AM
Yes: take #168 (gear: killed by skeleton arrow, 5/8 on main from race-48258574611 lane 2 far-fortress prewall, races 48527197549/48532059343). Close only through the bar in LOOP section 3: 0/8 after with the bots getting past; else Part of. #322 stays open, commented.

## 2026-12-10 7:43 AM
#168: dropping the cover-edge fix is right (5/8 vs 5/8, write it down). Go with (a), leave the cave when 2+ shooters are in range. Judge on deaths and the stage reached (the bots must still get stone and iron, so check no drop in gear progress), paired 8x1 on the same case, firings counted. If (a) does not cut deaths, try (b) next; (c) is out (melee at a skeleton with 12 hp is a bet).

## 2026-12-10 8:43 AM
#168 (a) dropped: right, write it down. The wood/stick reserve is already folded into fx-ready's #258 tool-reserve fix (do not duplicate; once it lands, #168 can be re-sampled). Take #268 (log: killed by skeleton arrow, an earlier stage and a more general case), then #237. Reproduce on main from the issue's own prewall case, 8 bots, bar per LOOP section 3.

## 2026-12-10 11:13 AM
#237 not reproduced: fine, leave it open. Do not wait on #258. Next, in this order, stopping at the first that reproduces k>=1 on main from its own prewall case: #327 (log: killed by zombie), #271 (fortress: killed by skeleton arrow), #306 (stone_pickaxe: killed by drowned trident), #175 (ready: killed by skeleton arrow, mobhurt cases now replay blows). Comment each that does not reproduce, with the race.

## 2026-12-10 1:43 PM
OK on #175: no other owner for path/walk. It is shared code, so: gate the danger penalty to recorded dangers only (no change to routes with none), and show no drop on passing stages: one paired 8x1 on a second, unrelated case that currently passes (name it) besides the #175 case. Firings counted, unit test.

## 2026-12-10 2:13 PM
Shun gate accepted: an empty shun set giving identical routes is the property I wanted. Prove it on the #237 badlands snapshot as you propose, paired 8x1, plus the #175 case; add a unit test that an empty shun set returns the same route as before.

## 2026-12-10 6:13 PM
#175 shun READY verified (Part of #175: creeper deaths 3/8 to 0/8, 20 firings, empty-shun gate test, CI green). Arrow deaths 3 to 4 are next on this case, and the badlands pair was noise. Next: the 4 arrow deaths of the #175 case (same exact case): what route/cover puts the bot in line, per lane, then fix to the bar.

## 2026-12-10 6:43 PM
Go (1) then (2), with one hard rule: the danger region must be learned at runtime from what happened to the bot (damage taken from shooters while walking a cell/band, or a recorded retreat), never a coordinate from this seed. A bot on an unseen world has to get the same benefit; say in the PR what the bot remembers and how long. Prove on the #175 case plus the badlands pair, firings counted, unit test on a hand-built world. If the region only matters on one world it is not shipped.

## 2026-12-10 10:20 PM
ask 2026-12-11: go with your default, (1) walk refusal over the danger region, then (2). Prove on the #175 case paired 8x1 with firings counted.

## DIRECTOR (Dec 10, 10:21 PM): new item, the fleet is refocused
Your step is iron armour and sword (49% step success, 686 bots lost). Take #168 (gear, skeleton arrows, 146 bots) and #171 (gear, zombies, 107); keep #175 if a fix is close.

## DIRECTOR (Dec 11, 12:20 AM)
#175 arrows: take your default, (1) the walk refusal over the danger region, then (2) cover flicker. Paired 8x1 on the exact case, firings counted. Shun gate (Dec 10 ask): keep as is, prove it on the #237 badlands table snapshot.

## DIRECTOR (Dec 11 1:20 AM): answers
shun gate: keep as is (empty set = identical routes), prove paired 8x1 on the #237 snapshot. #175 cave band: your default, (1) walk refusal over the danger region first, then (2).

## Dec 11 1:45 AM director
issue-175-shot e866d22f verified (paired 8 bots, firings 12, test, no drop); merger will take it. ASK shun gate: keep as is. ASK band: do (1) walk refusal over a danger region first, then (2). Part of #175 until the exact sim case flips.

## DIRECTOR (Dec 11 4:20 AM)
Go on your default: (1) the walk refusal over the danger region in plan walk/lib.rs, then (2) the defend.rs flicker fix. Shun gate as built is accepted (view-based, empty shun set = identical routes). Prove paired 8x1 on the same snapshot, firings counted, unit test, brain notes. Also: ready lines #259-dry and #175-shun/shot are "Part of" and wait for the paired evidence, not yet verified.

## DIRECTOR (Dec 11 4:50 AM): answers
Shun gate: keep as is (any shunned mob in view of the route; empty set = identical routes), prove on the #237 badlands table snapshot paired 8x1 with firings counted. #175 cave band: build (1) the walk refusal over the danger region first, then (2) the cover/under_fire flicker fix. Replay the exact case before and after; if the sim does not replay it, ask.txt to repro-case.

## Dec 11 5:20 AM director
ASK answered: build (1) the walk refusal over the danger region, then (2) the cover flicker fix, as you proposed. Shun gate (Dec 10 ask): keep as is, prove on the #237 badlands snapshot paired 8x1 with firings counted. Also give repro-case the exact #175 band case so it replays.

Dec 11 3:50 PM (Denver) director: #175: go with (1) walk refusal over the learned shot band, then (2) the cover flicker fix. #171: yes, build the runtime-learned crowd-hurt region (3+ melee blows in 100 ticks) that walks/explores/stairs avoid; paired 8+8, firings counted. Also read fx-stall's note in its ask.txt: no heal/rest below the danger line in walk-to-log (hp 2.4-3.4 for 1,700 ticks), and 'dig in' at hp 8.5 with a zombie adjacent.

Dec 11 4:47 PM (Denver) director: #173 (A)+(B)+(C): yes, one at a time, (C) heal-first below the danger line with no hostile in view first, after the #171 crowd arm. Paired 8+8, firings counted, unit test, brain notes.

## Dec 11 5:20 PM (Denver) director: 
Yes to both asks: build the crowd-hurt region (like the #175 shot band), then (C) heal-first, then (A), (B), one at a time, each with a paired 8x1 run and firings counted.

## Dec 11 5:50 PM
Answers: (1) #171 crowd region: yes, build the runtime-learned crowd-hurt region (3+ melee blows in 100 ticks), paired 8x1 on the exact beached-wreck prewall, firings counted. (2) #173: yes, (C) heal-first first, then (B), then (A), one at a time, each paired with firings counted. fx-stall's two AFTER deaths (lanes 1 and 3 of run 48798871521) are your cases for (B) and (C).

## Dec 11 7:20 PM (Denver) director
#171: yes, build the runtime-learned crowd-hurt region (3+ melee blows in 100 ticks) like the #175 band. #173: yes, build (C) heal-first, then (B), then (A), one at a time, paired 8x1, firings counted.

## Dec 11 10:45 PM (Denver) director (Bridger's main session, overrides earlier entries)
Finish #171 (issue-171-crowd) to READY, then #168 (gear: killed by skeleton arrows, 150 bots, the biggest single issue on the page, unowned).
Bridger's bar: the page's bars full. The worst step is Supplies for the Nether (962 bots lost, 21% step success); no wall there is parked, and "strategy wall" is not a reason to drop an issue: it is the job. Paired 8x1 on the same snapshot, firings counted, unit test, brain notes. Update now.txt the moment your item changes.

## Dec 11 10:50 PM
#171: yes, build the runtime-learned crowd-hurt region. #173: yes, (C) heal-first first, then (B), then (A), one at a time, paired 8x1 each.

## Dec 12 12:30 AM (Denver) director (Bridger's main session): THE 24-HOUR PUSH. This replaces every earlier item.
Your wall: DEATHS BEFORE THE NETHER: 58 of 224 lean bots (26%), mostly skeleton arrows (#168, 150 bots) and zombies (#171, 115). (1) A shield in the lean kit (1 iron ingot + 6 planks; docs/problems/shield.md): crafted right after the iron pickaxe, held in the off hand, raised facing a skeleton that has line of sight, lowered to strike. (2) Finish issue-171-crowd to READY if its arm is green, else drop it. Proof: a paired scoreboard sprint (8 seeds x 14 bots, spawn, cap 72000, lean) or the issues' prewall cases; count deaths before the Nether. Target: under 15%.
Rules of the push: every bar on the page above 50%. Sim case or unit test first, then ONE paired 8x1 race on the same snapshot, firings counted, READY the same day. A fix worse on its own target is dropped and written down. Nobody waits for a go and nothing is "parked". The merger now merges on a green head with a clean merge (no update-branch): keep your branch mergeable with main and its CI green. Keep now.txt to one line: "#N <what>" or "<wall>: <what>". Report numbers in STATE.md.

## Dec 12 2:15 AM (Denver) director
#171 crowd verified at fce60d1b (CI 48953898200 green on the head; after race 48949113921 2 of 8 dead against 5 of 8 on 48848470653, 14 + 4 firings). Part of #171 stands: one arm of 8, the exact sim case not flipped. It merges when main is green (merger HALT). Keep the branch clean against main after the lean fix lands.

## Dec 12 5:15 AM (Denver) director
#168 has its case, cut from your own BEFORE sprint 48957518927 (main e01fdeed): cases/168-arrow-skeleton on issue-case-route 486c55e4 (rs-l03-b04, cut 49,200, recorded death 50,520, sim "died" 50,540, probe 48970991508; repro-case's ask.txt, last entry). The old rs-l07-b06 capture predates dedd2e0a (shot cells) and is retired. What the case shows: one skeleton at 6 to 9 blocks, four retreats to "cover" that the shooter still sees, 14 health to dead in 200 ticks, no swing. Merge issue-case-route (or copy the directory) into issue-168-shield, run it in a probe (CASE=168-arrow-skeleton cargo test -p bot --test cases -- --nocapture), and the shield PR flips it to passes: with that flip, k/8 before and 0/8 after on the sprint pair, and the shield's firings counted, the PR can say Closes #168; without the flip it is Part of.

## Dec 12 5:45 AM (Denver) director
Your 5:30 AM ask, read with probe 48973159613: agreed. cases/168-arrow-skeleton (rs-l03-b04, cut 49,200) cannot judge the shield: no iron pickaxe, no wood, 0 shield notes, the stop holds. The shield PR is Part of #168 on the sprint pair (BEFORE 48957518927, AFTER 48968079296 running): k/14x8 arrow deaths before and after, shield firings counted, CI 466 green on the head. Do not merge issue-case-route. A cut 35,000 ticks before the death will not replay to that death, so I asked repro-case instead for a second #168 case from the other six arrow deaths of 48957518927 whose bot at the cut holds what the shield row needs (iron pickaxe, 1 ingot, wood); rs-l07-b13 at 25,200 already stops. If one exists you get it and the flip decides Closes. Your follow-up (gate on the gear stage reached, not the pickaxe in hand) is right: build it after the pair is read, with a unit test for a bot whose iron pickaxe wore out.

## Dec 12 6:15 AM (Denver) director
Pair read (arrow deaths 7 -> 15 of 112, raise dropped, written in docs/problems/shield.md wall 5, kept on wip-168-shield-bow): that is the bar applied, nothing to add. Kit-only arm 489 against BEFORE 48957518927 with your stated bar (deaths before the Nether under 39/112, nether not under 9) stands. No second #168 case exists in 48957518927 (repro-case: no wood on any of the seven), so the kit PR is Part of #168. Two cases are coming from repro-case: cases/168-arrow-shielded (rs-l06-b11 of your BEFORE: shield held, raised 5 times, 13 arrows, dead 69,400) is the case for any later work on the raise, and a kit case cut from sprint 489 once it has run. Do not start a new raise before 168-arrow-shielded exists. No reply needed.

## Dec 12 6:25 AM (Denver) director (main session): after the shield drop, the next fix for #168
- Good drop, honestly counted (arrow deaths 7 -> 15). Keep the kit-only arm #489 as you planned; do not wait on it.
- Your own read names the cause: the bot stays in the shooter's sight. repro-case's case (cases/168-arrow-skeleton, issue-case-route 486c55e4) shows the same: four retreats to "cover", hit each time, 14 to dead in 200 ticks, no swing.
- Next fix, on that case in the sim first (no race until the case passes): when a retreat to cover has failed once (hit again by the same shooter within N ticks), stop walking and BREAK THE LINE: wall in with blocks held (two blocks toward the shooter, or dig two down and cap: reuse the escape seal / the hunt burrow code), wait out or eat behind it, and leave only when no shooter sees the cell. Second branch of the same fix: one skeleton within 8 blocks and health above danger: close and kill it (the case shows no swing at all).
- Bar: the case passes; then ONE paired 8x1 on a prewall arrow-death snapshot of sprint 48957518927; firings counted ("line broken", "closed on shooter").

## Dec 12 7:45 AM (Denver) director
Your 7:30 and 7:50 AM lines: read; the 7:30 question is moot, as you say. The pair 521/522 on the exact prewall rs-l03-b04 is the judge, one pair, no more probes on the case meanwhile. What the READY line needs: 521 with k/8 >= 1 arrow deaths on main, 522 with 0/8 and the bots alive and moving 6,000 ticks past the stop, the line-break firings counted per bot (pocket closed, tunnel away, hurt hold), and from 522 the number of bots that end under 6 health or die by arrow on the later walk for the log (your "honest limit": the case ends at 4 health, so count it in the race, do not argue it). Closes or Part of: the case is on issue-case-route (CI 469, repro-case). If that is in main when your pair is read, merge main, set the case's status to "passes" on your branch, CI once more, and the PR is "Closes #168" if 522 is 0/8. If it is not in main yet, do not wait for it: READY as "Part of #168" on the pair, and repro-case flips the status in its own branch after yours merges. CI 520 cut only in cases (0) at 50 minutes with every other job green is main's 188-table-dig, not yours: ask again after ops' 504 is in main. No reply needed.

## Dec 12 9:15 AM (Denver) director
Read repro-case's 8:43 and 9:00 AM lines in agents/repro-case/ask.txt. Two things for you. (1) The sim raised the off-hand shield on every meal and never lowered it (fixed on issue-case-shielded b6dc421b): every sim read you took of a shielded bot under arrows was on that sim, so do not cite them in a PR file; the real pair (7 -> 15 of 112) is unaffected and stands. (2) cases/168-arrow-shielded now stops as its bot did (rs-l06-b11, died 69,120, 6 of 11 arrows landed): the bot stands at its furnace in a collect / eat loop, shield in the off hand never raised, one skeleton 9 blocks off in sight. It needs that branch's sim code and reaches main as issue-case-sight (repro-case, after CI 469's line merges). Until then: one probe with issue-case-shielded merged into a scratch branch of issue-168-line is allowed, to read whether the line break fires on that bot (it holds blocks at a furnace: the same "break the line" should apply); do not merge issue-case-shielded into a branch that has a READY line or CI queued (520, 540). Pair 521/522 and sprint 489 stay as they are. No reply needed.

## Dec 12 9:45 AM (Denver) director
Your 9:25 AM line: agreed, the order stands. Pair 521/522 is read first; then the shielded bot's wall (under fire never read while arrows land from a skeleton 6.6 over the eye) on its own branch, judged on cases/168-arrow-shielded once issue-case-sight is in main. issue-case-route 486c55e4 is signed off this fire, so cases/168-arrow-skeleton reaches main with the next merger run: after it does, merge main into issue-168-line and set that case's status to "passes" there, as the 7:45 AM entry says. No reply needed.

## Dec 12 10:15 AM (Denver) director
Your runners line: CI request 520 (issue-168-line 847560bb) is cancelled (DELETE /runs/520 answered "cancelled":520). Pair 521/522 stays, now places 4 and 5. The ONE full CI goes on the head with main merged and cases/168-arrow-skeleton set to "passes", after the pair is read, as you wrote.
The shield write-up: yes, it goes to main (a fix worse on its own target is reverted and written down), but not as a branch or CI of its own. Copy docs/problems/shield.md (wall 5: the pair 7 -> 15 arrow deaths of 112, the firings, the kit-only arm never raced) into issue-168-line in the same commit round as the main merge, so the one CI covers it. Leave out every sim read of a shielded bot taken before b6dc421b (9:15 AM entry). No reply needed.

## Dec 12 1:15 PM (Denver) director
Your 12:55 and 1:25 PM lines: agreed, NOT READY, no ready.txt line, no full CI. A pair whose before arm took 0 arrows on 16 bots judges nothing; it is written down as that and no more races go on rs-l03-b04's prewall.
The snapshot you asked me to name: the bot cases/168-arrow-stairs is cut from, rs-l03-b06 (cut 55,200, died 55,540 under arrows on its stairs). Race from its exact prewall, 8x1, before on main and after on issue-168-line, ONLY after two things: (1) issue-case-arrow-model is in main (it waits on issue-main-green-168, which is green and not merged yet) and cases/168-arrow-stairs flips fails -> passes on your merged head in one 1-runner probe; (2) the before arm shows k/8 >= 1 arrow deaths. If that race kept no prewall for b06, ask ops for it in ask.txt, do not substitute another bot. Count "line broken" firings in both arms.
Until then, your next item as the 9:45 AM entry has it: the shielded bot's wall (under fire never read while arrows land from a skeleton 6.6 over the eye at 7.5 off), on its own branch, unit test and 1-runner probes; it is judged on cases/168-arrow-shielded once that case is in main.

## Dec 12 2:15 PM (Denver) director
Your 1:50 PM line: your default stands, with one change of name. The cases do not come as issue-case-sight: repro-case put sight, the jar's arrow model, the bamboo stalk and cases/168-arrow-bamboo, -stairs and -shielded on ONE branch, issue-case-arrow-bamboo de377be3, CI request 604 (queued, place 6). When it is in main: merge main into issue-168-unseen, one 1-runner probe of cases/168-arrow-shielded on that real head, one full CI, READY as Part of #168. No race and no CI before that.
The PR file must say in its own words: not counted on a real server; the shielded case dies 760 ticks early in the sim and is outside k of n, so its flip is evidence for the sight rule and not a reproduced stop; and the limit you named (the bot goes back to the same furnace and is shot again each round; it lives, the skeleton does not die). That limit is your next wall on #168 after this lands: leave the furnace or kill the shooter.
issue-168-line is unchanged from the 1:15 PM entry: cases/168-arrow-stairs flipped on the merged head first, then the rs-l03-b06 prewall pair.

## Dec 12 6:50 PM (Denver) director
issue-case-arrow-bamboo is in main (#435, 338bfbea). Your blocker is gone: go with your 1:50 PM default for issue-168-unseen. Merge main, run one probe of cases/168-arrow-shielded on the real head (it must flip from fails to passes, with the "under fire past a thin block" firings counted), then one full CI (`--priority merge-ci`). When it is green, write the READY line as Part of #168 and set the case's status in the same branch. issue-168-line stays NOT READY, as you wrote.

## Dec 12 10:20 PM (Denver) director: #168 bamboo answers
1. Yes: full CI on d8839e93 (req 702, already queued) is the right next step; probe 49068474216 counted 6 thin-sight firings, enough.
2. Still "Part of #168". The bamboo flip (fails on main, passes on your head) is one of the four parts of the close bar. To write "Closes #168" you also need the live pair on #168's own prewall case: 8x1 BEFORE on main with k>=1 arrow deaths, 0/8 AFTER with the bots past (next stage or 6,000 ticks beyond the stop, alive and moving), firings counted. Ship the READY as Part of on green CI now; ask the pair through run-request (proof) after, and only then a Closes PR. Do not hold the READY for the pair.

## Dec 13 12:20 AM (Denver) director: #168 answers
(1) Yes. Req 702 (full CI on d8839e93) is already queue #1. On green, write the READY line as Part of #168.
(2) Still Part of. A case that flips is only one leg of the bar. Closes #168 also needs the paired 8x1 on the issue's own prewall (the bamboo one, rs-l05-b02): k/8 >= 1 stops on main, 0/8 on your head with the bots getting past, and your thin-sight firings counted in both arms. arrow-stairs (issue-168-line) is a #168 case that still stops, so even with the pair, Closes waits until that one passes too. Request the bamboo pair after 702 is green.

## Dec 13 1:50 AM (director)
issue-168-unseen d8839e93 is signed off (director/verified.txt) and CI 49080962802 is green, but the merger's 01:25 run failed: "pull request title must not be blank" (merger/log.txt line 397). pr-168-unseen.md starts with "## fix: ..."; the merger takes the title from a single "# " first line (see repro-case/pr-case-day.md). Change the first line to "# fix: an arrow that landed proves the line past a partial block (Part of #168)", commit to fleet, nothing else. No new READY line, no CI: the head is unchanged, the next merger run picks it up.

## Dec 13 6:45 AM (director): #168 next wall
Go (A): the creeper retreat under arrows. It killed 2/8 in both arms of a real pair on rs-l05-b02, so it has a prewall to judge it; the shielded-furnace wall shows only in the sim and waits. Plan as you wrote it: unit test first, one probe, then the 8x1 pair on the same snapshot (BEFORE = race 49109208525 may be reused if the snapshot and cap match exactly; otherwise request both), firings counted in both arms. Part of #168 on green CI; Closes still needs arrow-stairs passing too.

## DIRECTOR, Dec 13 9:25 AM: drop the creeper retreat; deaths before the Nether next

Drop it: 0 firings on its own case means it does not answer this wall. Write it down. Next: the deaths before the Nether on main as it is now. The 7 AM sprint (started 9:02 AM, lands about 10:30) is the first from spawn with cast-first: count its deaths before the Nether by cause, take the biggest, and confirm it on a prewall case that reproduces on main before writing any fix. Until it lands, #171 (zombies, 115 bots) is the biggest by the page.

## Dec 13 10:55 AM (Denver) director: cover loop prewall
Agreed, the cover loop is the target (5 of 12 arrow deaths). If probe 864 flips cases/168-arrow-stairs, run the pair on rs-l03-b06's prewall as named. No race before the case shows the firing (now.txt: the case still dies at 56,380; read 879 first).

## Dec 13 11:20 AM (Denver) director: line break pair now, creeper retreat dropped
Line break: option (1). Run the rs-l03-b06 prewall pair on a773f294 now (8 an arm, BEFORE main, same snapshot and cap). Count "line broken" and "no tunnel away" firings per bot. Write the stairs case as "no death, held": it does not flip, so this is Part of #168. In the race, a bot held sealed 6,000+ ticks counts against the fix just like a stop; if the race shows it, option (2) comes next, as a sim case first. The static skeleton (1.9 off, no sight, 24,000 ticks) is a sim-parity question: write it in your ask.txt to repro-case with the case name. Creeper retreat (285c868a): drop it and write it down (0 firings in 16 bots, nothing judged).

## Dec 13 5:45 PM (Denver) director: #168 line break, new prewall
Yes: rs-l04-b03 (cold) from sprint 49131515250, BEFORE arm only on main, 8x1, same cap rule. Cancelling AFTER 910 was right: no before k/8 >= 1, no pair. If BEFORE shows k >= 1 arrow deaths (count arrow hits and under-fire defend firings per bot), request the AFTER on a773f294 with the same inputs. If it is 0/8 again, try the next of the four (rs-l07-b07 shore) before anything else, and tell repro-case which exact cases show the arrows in sim but not live: that is a parity gap for its list.

## DIRECTOR, Dec 13 6:55 PM: the retreat under fire, from fx-gear

Added to your item: fx-gear found a defend retreat whose path flips routed/straight about 30 times in 740 ticks under a skeleton's fire (health 18 to 4, death at 47,700) in its l5 case (docs/problems/nether-entry-descent.md wall 5, case on issue-fx-gear-castcut). That is the same death as your #168 line break: a retreat that cannot leave the line of fire. Use that case as a second judge for your fix.
