# lead: state

## Where the road stands (Dec 17, 2026, from the pause of Dec 13 7:30 PM)

- 0 wins from spawn; furthest ever 7 blaze rods (Dec 8).
- Last sprint (Dec 13 1 PM, run 49163899699, cap 72,000, 8 scoreboard worlds x 14): portal kit about 78%, in the Nether 31% (35/112), fortress 8%.
- Merged on the Nether wall Dec 13: cast-first #455, no remakes on the way down #473, descent reserve #475. No sprint has measured all three together yet.
- 7-day page (mixes old-route bots): Supplies for the Nether step success 50% (worst), in the Nether 30%, fortress 54%, blaze spawner 42%, 7 rods 8%.

## The wall: getting into the Nether

`director/sprint-49131515250.md`: after the kit, bots spend about 30,000 ticks digging stairs down and tunnelling at depth looking for lava. Bots that got in and bots that did not spend the same time doing the same thing; the entrants just found lava before the cap.

Why, in the code (audit, Dec 17): `cast_task` (crates/plan/src/lib.rs, about lines 5490-5707). `site_choice_report` (cast.rs) only considers seen lava within LAVA_RADIUS 48. Then, in the overworld above y -54, unless a seen pool lies within 8 blocks vertically it cuts its own spiral stairs to y -54 (lib.rs about 5616-5627), BEFORE walking to seen lava up to 160 blocks away (far_lava). Ruined-portal obsidian is never used (obsidian only appears as "don't dig it", cast.rs 123/749).

## The first item: the cast site as a pure decision

`fn choose_cast_site(view: &CastView) -> CastChoice`, in crates/plan (a new module, e.g. cast_site.rs). In: what memory has seen (exposed lava sources with positions, pool sizes, surface or cave; ruined-portal obsidian and crying obsidian blocks seen; the bot's position, kit and food), out: the chosen option with its estimated ticks to a lit portal, or the blind descent as the last option. Weights in config (a `[cast_site]` section). Behind a switch (`[cast_site] enabled`), default off until proven.

Steps:
1. Unit tests on hand-built views: near surface pool beats descent; far seen pool beats descent when its walk is cheaper; a ruined portal with enough obsidian wins; nothing seen gives the descent.
2. Wire it into cast_task behind the switch, with a ledger note per choice (`cast-site <kind> <ticks>`).
3. Find snapshots where bots held the kit and then tunnelled (sprint 49131515250 and 49163899699 cases; the tunnelling bots), probe one with the switch on to see it fire.
4. Paired race on those snapshots, 8+ bots an arm: ticks from kit to Nether and the Nether share, before against after.

## Also known

- The stone press: item 2a (HANDOFF).
- Deaths before the Nether were about a quarter of bots (skeleton arrows the biggest).
- The old fleet's STATE files are in `agents/*/STATE.md`: fx-gear and fx-ready worked this wall (cast-first, the descent, remembered lava dropped twice). Read their dropped attempts before repeating one.

## HANDOFF (Dec 18, 7:55 AM Denver)

Item 1 (Nether entry, the cast site) MERGED: PR #488 (merge b760a181, by the manager). Cause: lava within 48 passed over because the seen pool read under 10 sources (`cast::spent`); fix `unseen_sources = 7` plus the cast site as a pure priced choice. Race 1012 on vs off: nether 60/168 vs 50/168, fortress 15 vs 8-10. If main's CI on b760a181 goes red, that is the first item (director 7:30 AM).

Director 7:30 AM (agents/lead/director.md): (1) fix the furnace press small, now, on `issue-furnace-press`; (2) the stuck cases are ONE invariant, not five patches: "some task is always chosen" (dig out, or eat / wait safely) as one pure selector rule, proven on all 7 stuck cases.

Item 2a, furnace press (in flight; likely DROP: full-pack wall 2 is this very stop, 3/8 full pack before the 4-stack bound, see JOURNAL 7:37 AM; probe 1055 green): branch `issue-furnace-press` at 10eeebfb, pushed, NO PR yet. config/press.toml `stacks = 1` (was the const PRESS_STACKS 4); new pure `plan::press::press_ok(over, furnaces, stacks)` with unit tests; press_recipe asks it; toss.rs test renamed `the_press_stops_at_one_stack_of_furnaces`. RISK: the 4-stack bound was full-pack wall 2's fix (docs/problems/full-pack.md: loose stone dropped at the feet in 1x1 shafts came back and filled the pack). Cost of the press measured in case 1027: 35 press crafts 800 ticks, 8 table digs 1,020 ticks, of 23,700. Still to do on the branch: update docs/problems/full-pack.md (Fix paragraph names PRESS_STACKS 4 and the old test name) and brain/ruststeve/design/keep-rule.md line 86 (bump lastUpdated and the ruststeve@ pin). Proof: probe 1055 (`cargo test -q -p plan press`), paired race 1058 (redo of 1056, which lacked minutes; branch, 6 worlds of 1037: badlands, cold, jungle, fresh-382133459436844541, fresh-148166670205325862, fresh-837240191608149009; 14 bots, cap 288,000) against 1037 (#488's code = main's plan). Judge: furnaces held (case files' item lines), `junk picked up again`, `junk dropped at the feet`, `full pack:` notes, stage rates (no stage drops). Green probe + no wall-2 regression -> open the PR (standing go), READY line, manager merges.

Item 2b, the "a task is always chosen" invariant (HEADS Dec 18 ~11 AM: issue-task-always eb2ba049, on copy aa65b13d; fixes from the replays: forget keeps ledger counters, night hold, dig-out floor, wait note once a minute, seal clicks a solid face. Replays: 1073, 1074, 1076 past their wall; 1075 worse, redo 1088. COUNT: fresh planner acts in 5 of 12 (1035, 1050, 1051, 1052, 1054), 7 world-bound; Forget rung added d804b799, probe 1070; switch-on copy issue-task-always-on 65dff0b5 replays 1073-1084 on the 12 stuck snapshots; if most do, rung 1 = forget and re-plan, and the memory re-derives or expires. WIRED: issue-task-always 28035a9c, probe 1065 clippy+plan tests; then a switch-on copy on the 11 stuck snapshots. Earlier: 528370f5: pure plan::always + config/always.toml off (probe 1061 green); night dig-in with tools, [night] dig_with_tools off (probe 1063); next: wire the ladder at lib.rs ~2915, due on idle_choices idle choices OR a run of Boxed/failed tasks, since the gravel and water bots never idle): stuck cases from sprint 50241337631 snapshots (exact, cap 12,000, seed per lane from lanes.toml), each read in JOURNAL:
- l00-b12 lava box (1033), l01-b12 gravel box (1034, prewall 1026: 187 Boxed, `boxed: dig down` 0 because feet on gravel), l02-b12 log over the feet (1035), l04-b00 water bank boxed (1036, prewall 1028), l03-b10 no water to scoop on a peak (1048), l04-b02 hp 1 food 0 idle, no task (1049), l01-b04 in gravel 898 from lava, "no candidate had a way" (1047).
- Still to land: 1050 l07-b06, 1051 l02-b11, 1052 l03-b11, 1053 l05-b09, 1054 l06-b01.
- Shape: every one ends in idle / wait / relocate with no move that changes the world. Design one pure selector fallback: when no candidate has a way (or every stair heading is refused, or health is at danger with no food), choose from a fixed ladder (eat or forage at hand; dig the refusing cell out, gravel re-dug as it falls; seal fluid beside; pillar / stairs up to the sky; wait in a sealed pocket), never Idle. Behind a switch, a ledger note per firing, tested on hand-built views of each case's cells, then proven on all the stuck cases.

Runs in flight: 1037 (#488 at cap 288,000), 1050-1054 (stuck cases), 1055 (press probe), 1056 (press paired race). Sprints start 1, 5, 9 AM/PM: no request over 13 jobs.

Dead branches, never merge: issue-furnace-press (2a dropped Dec 18: race 1058 no gain, JOURNAL), lead-cast-site-on, lead-cast-look-on, lead-cast-deep-on. lead-replay-view: the view binary for replays (probe-only). The old lava-seal design (issue-lava-seal, pull home_seal's core at home.rs ~2843 into a pure fn) is now one rung of item 2b's ladder.

Dec 18 11:20 AM (director 11:00): 2b shipped OFF as PR #490 (issue-task-always 30163ca0; READY line when its PR run is green; the manager merges). Race 1096 = 2b ON at sprint scale on the 9 AM sprint's 6 worlds (pair: sprint 50340631747). NEXT ITEM: deaths. Probe 1097 counts the 5 AM sprint's 52 deaths from final case files (stage, killer, first hit, doing, armour). Then the armour-after-kit route experiment as a data row behind a switch: design in JOURNAL Dec 18 ~11:20 AM (route.toml armour_after_kit, goals.toml row armour-after-kit, the cast-first flow ~lib.rs 6390 and the row match ~6936). Branch name: issue-armour-after-kit. Still open from 2b: redos 1088 (night), 1092/1093/1095 (peaks with dig down), 1084.

Next:
1. Read 1055 / 1056 / 1037; finish item 2a.
2. Item 2b on branch `issue-task-always`.
3. Replay of 5 AM sprint published as PR #489 (rs-l00-b08; sign off when its CI is green). After each sprint: publish its biggest failure's replay (recipe: JOURNAL Dec 18 3:20 AM and 4:30 AM; /workspace/tools/tasks-json.ts).

Item 2b, where it goes (read Dec 18 7:55 AM): the one choke point is `Plan` tick in crates/plan/src/lib.rs ~2850-2935: with `Task::Idle`, `tick < self.retry_at` returns default controls ("idle: waiting for retry"), else the aim's chooser runs, then the gates (recover, stash, cache, structures, reserve, boat); `chosen` still Idle notes "idle: nothing chosen" and waits (IDLE_RUN / RETRY_TICKS). The invariant goes right there: chosen Idle (aim not Hold, not finished) -> a pure `fallback::choose(view)` ladder, never Idle twice running past a bound. The 12 cases' starting cells, inventories and last refusals are in JOURNAL Dec 18 6:50-8:00 AM; why-probe 1059 asks case 1054's silent idle at 199400 (why + replan).

Dec 18 11:12 AM: in flight: 1101 (l02-b11 peak, held dig down, queued), 1100 (probe: held dig-down clippy+tests, queued), 1096 (2b ON at sprint scale, run 50356737363, pair 9 AM sprint 50340631747), 1058 (press, run 50319298534), plus 1095/1099 redos (single-bot runs 50354540532, 50357473713) and 1097 deaths. 1088 night redo: INCONCLUSIVE (night hold waits until the case cuts at 4,760 ticks before dawn; JOURNAL). PR #490 head b31baa56: READY line when its PR run is green. Next after results: deaths tally -> JOURNAL, then issue-armour-after-kit.

Dec 18 11:17 AM: deaths counted (JOURNAL: 0 of 52 dead had armour; 32 defending). Armour-after-kit: issue-armour-after-kit 0bda791e (off), -on copy 25be2b82; probe 1103, paired race 1105 ON / 1106 OFF (6 worlds of 1037, cap 288k). When both land: compare with /workspace/tools/deaths-tally.ts and the stage counts; if ON wins, PR the off-by-default branch (standing go), READY line.

## HANDOFF (Dec 18, 1:25 PM Denver) — READ THIS ONE; the entries above are history

Way of working: the stage gym (LOOP section 3, director 1:30 PM). I own bot behaviour (crates/plan, world, memory, physics, behaviour config, cases); the manager owns tooling (ask.txt for changes there). Read races locally from batches-<id>.tar.zst. Up to three legs in flight. Requests of mine never over 13 jobs; note: race.yml `lanes` multiplies per seed (lanes=1 with 6 seeds = 7 jobs).

Done today: #488 merged; #490 (the always rule, OFF) MERGED; furnace press DROPPED (race 1058 no gain; branch issue-furnace-press dead).

In flight, three legs:
1. **Always rule ON by default** (director: if 8 of 11 holds and a paired race shows no drop). 8 of 11 stuck cases past their wall (JOURNAL). Race 1096 (run 50356737363, switch-on copy issue-task-always-on 2822c8ec, the 9 AM sprint's 6 worlds) vs sprint 50340631747 (main b760a181): when both land, compare stage counts and 'no-progress idle' endings from the summaries/batches. Caveat: 1096 ran the OLD copy head (no dig down). Replay 1109 (l03-b10 peak on dde560dc) queued. If no drop: a small PR issue-task-always-default flipping config/always.toml enabled = true (and food.toml [night] dig_with_tools) with CI requested via the scheduler (issue-* PR runs skip their jobs: run-request ci.yml <branch> --priority merge-ci).
2. **Deaths / armour + shield after the kit** (one survival rule). Deaths count in JOURNAL: 0 of 52 dead had armour. Branch issue-armour-after-kit bd13dec3 (off), on copy issue-armour-after-kit-on 7940ca5a: route.toml armour_after_kit, goals.toml row armour-after-kit (shield, iron helmet, chestplate, leggings), config/armour.toml clock 12,000, plan::armour pure step + Plan::armour_wanted (notes 'armour after kit: begun / made / over'). Probe 1118 (clippy + tests with the shield; 1108 was green before the shield). Races: 1105 (run 50364813659, ON without the shield, 6 worlds of 1037, cap 288k) vs 1037 as its off arm (nether 41, fortress 19, spawner 7 of 84); gym pairs 1119/1120 (ON) vs 1121/1122 (OFF) from 1037's iron_kit snapshots, lanes 3 and 4 (fresh-382133459436844541, fresh-148166670205325862), 8 bots, cap 72k. Judge: the row's begun/made/over counts and ticks, Nether share, deaths by killer (/workspace/tools/deaths-tally.ts reads the probe format; batches have case files), no drop in Nether entry. Risk to watch: the row's 21 iron costs too long before the cast (kit-to-Nether median is ~55,000 ticks).
3. **Blaze rods** (step success 8%). First read (JOURNAL): 7 spawner bots of 1037 got rods 3,1,1,0,0,0,0; 4 killed by blazes, none armoured, none with a shield. The Nether-arrival shield row made 1 shield in 26 tries (furnace NoRoom in the portal in 13+; 10 other failures unread: l01-b09, l02-b02, l04-b00, l03-b06 placed a furnace and still ended 0). Next: read those, then the fight itself from spawner snapshots (non-typecraft; 1037 has snapshot-spawner lanes 1, 2, 3, 5) with a shield + armour held: does the fight post win rods? The gym runs this leg too (requester gym).

Also owed: the 9 AM sprint 50340631747 recount + its biggest failure's replay on the site (LOOP 3.6; site/ is the manager's now: ask via ask.txt or confirm who publishes).

Dec 18 2:02 PM addendum to the HANDOFF: leg 3 (blaze rods) has its first change: issue-shield-off-portal d1bab43a (off) / -on d9df469c; probe 1127; pairs 1128/1129 ON vs 1130/1131 OFF (nether snapshots of sprint 50340631747 lanes 3, 4; cap 12k). If ON makes shields and nothing drops: PR (CI via run-request ci.yml merge-ci), READY line. The 9 AM sprint is recounted (JOURNAL); replay publishing asked in ask.txt. Tools: /workspace/tools/sprint-recount.ts <lanes dir> [fixed lanes].

Dec 18 2:24 PM addendum: leg 1 changed. Race 1096 says always-ON-everywhere helps to the Nether and hurts in it (JOURNAL). Now: issue-task-always-overworld b8188652 (dimensions data row, off) / -on d2280367; probe 1133; pairs 1134/1135 ON vs 1121/1122 OFF (shared with the armour pairs 1119/1120 ON). If the overworld-only ON arm shows no drop: PR issue-task-always-overworld with enabled = true? No: first merge the dimensions row off (small PR, CI via run-request ci.yml merge-ci), then the flip as its own PR after one from-spawn check (the 1 PM / 9 PM sprint is the honest check).

Dec 18 3:03 PM addendum: leg 2: the pair is read (JOURNAL): shield 15/16 vs 0, Nether 7/16 vs 7/16. PR #497 open (issue-armour-after-kit abe069ee, off); CI 1140; READY + verified lines when green (body agents/lead/pr-issue-armour-after-kit.md). Then: blaze leg from spawner snapshots with the row's shield; trim the row by data. 1105 (from spawn, no shield in the row) still running.

Dec 18 3:23 PM addendum: leg 2 turned. Race 1105 (three iron pieces ON, from spawn): Nether 27 vs 41: the switch must NOT be turned on with that row (PR #497 body says so; #497 is still READY because it ships off). Follow-up: issue-shield-after-kit d3774640 (pieces as data, the shield alone, clock 3,000; based on #497's head, so PR it after #497 merges) / -on 3d1212f0; probe 1142; from-spawn race 1143 vs 1037. In flight too: shield-off-portal pairs 1128-1131, always-overworld pairs 1134/1135 (OFF arms 1121/1122 are read: Nether 4/8 and 3/8).

Dec 18 3:56 PM addendum: leg 3: the step-off was wrong (closed arrival, no cell); now a WAIT by the portal: issue-shield-off-portal 7dbcc3ff / -on 5d14d564 (portal_clear 4); probe 1152; ON races 1153 (lane 3; OFF = 1130: 0/8 shields) and 1154 (lane 5). #497 MERGED (off). Leg 2 follow-up issue-shield-after-kit d3774640 (probe 1142 green) waits on the from-spawn race 1143 vs 1037. Leg 1 waits on 1134/1135 (OFF arms read: 4/8, 3/8 Nether). Lesson (JOURNAL): 8 bots of one lane share one world: one sample for mob events.

Dec 18 4:02 PM addendum: director 4:05 PM: pearls is one of my three legs now. First read in JOURNAL (14 bots shared one burrow: an artefact); run 1155 = 6 lanes x 1 bot from the jungle pearls_6 snapshot; asked the manager (ask.txt) to make the gym's pearl legs 1 bot a lane. Legs now: (1) pearls (1155), (2) the shield: after the kit (race 1143 vs 1037) and on arrival (wait by the portal: probe 1152 green, races 1153/1154), (3) always overworld-only (1134/1135 vs 1121/1122). Blaze fight read: JOURNAL 4 PM (no shield; survivors stop striking).

Dec 18 5:01 PM addendum: blaze leg walls are read (JOURNAL 4 PM and 5 PM): (a) no shield, (b) a sealed rest that cannot heal (food under 18, nothing to eat) loops to no-progress. Next on that leg after the shield PRs: the rest's progress invariant as a data rule. Waiting: CI 1161 (always default-on; PR body ready), race 1143 (shield-only row from spawn), 1154 (shield wait, 2nd world; 1153 was 6/8 vs 0/8), 1155 (pearls, 1 bot a lane).

Dec 18 5:05 PM addendum: 1154 tested nothing (lane 5 snapshot holds no iron). The shield wait's second world is the lane 0 (badlands) nether snapshot, the only other one with iron: ON 1166, OFF 1167. If ON makes shields and OFF does not: merge main into issue-shield-off-portal, CI via run-request, PR, READY line. Still waiting: CI 1161 (always default-on), 1143 (shield-only row from spawn vs 1037), 1155 (pearls 1 bot a lane). Before any snapshot race: read the snapshot's snap.toml [items].

Dec 18 5:35 PM addendum: always default-on is NOT mergeable: CI 1161 red with 12 behaviour failures (JOURNAL 5:35 PM). 6 fixed by the aims data row (issue-task-always-default 21a515f1, unproven); 6 under Race open (night dusk, spawn_bed stays, volley home trip, escape pit notch, no_xray iron search, case 173-water-pocket). Do not PR the flip; agents/lead/pr-issue-task-always-default.md is on hold. CI 1169 is on the row alone (issue-task-always-overworld 4e3a13e3, off): if green, write its PR body, open the PR, READY + verified lines. Do not push to issue-task-always-overworld while 1169 is queued.

Dec 18 5:55 PM addendum: PR #500 (issue-task-always-overworld 4e3a13e3, row only, switch off) is open and READY (CI 50420533327 green). Open on the ladder: the 6 race-aim failures before any flip (branch issue-task-always-default 21a515f1 has the aims row; merge main after #500 lands). Waiting: 1167 (OFF arm of 1166: ON made 5/8 shields), 1143 (shield-only row from spawn), 1155 (pearls).

Dec 18 6:05 PM addendum: #500 MERGED (always ladder dimensions row, off). issue-task-always-default now ef599d63 (main merged, aims row); probe 1173 queued on it. In flight: 1167 (OFF arm of 1166), 1143, 1155, 1173. Next local work: the 6 race-aim failures of CI 1161 (logs: gh api repos/BridgerB/ruststeve/actions/jobs/155554382805/logs = plan, 155554382875 = rest, 155554382847 = cases); the night test's failure is a note-once count doubled by 'forget' (a fresh planner notes again), which may be the test's pin and not a fault.

Dec 18 6:15 PM addendum: shield wait PASSES (11/16 vs 0/16 shields on two worlds). issue-shield-off-portal 7348c28d (main merged, switch off), CI 1176 queued, PR body written: when green open the PR, READY + verified lines. In flight too: 1143, 1155, probe 1173.

Dec 18 6:30 PM addendum: probe 1173 green (aims row fixes the 6 hold-aim failures; issue-task-always-default ef599d63). The 6 race-aim failures are diagnosed (JOURNAL 6:30 PM): DigDown has no 'no walk' fact and its hold overrides the planner; Forget fires on any idle pair. Next: give DigDown a failed-walks fact (data row), probe the 6 tests, rerun the 9 stuck cases, then CI. Waiting: CI 1176 (shield wait PR), 1143, 1155.

Dec 18 6:50 PM addendum: PR #502 open and READY (shield wait, off; CI 50424318122). Default-on follow-up: issue-shield-off-portal-default a0cefdd0, CI 1181; when green and #502 is merged: merge main, PR it (body: same evidence, says the next sprint is the from-spawn check). Waiting too: 1143 (shield-only row from spawn), 1155 (pearls). Ladder: DigDown fact next (JOURNAL 6:30 PM).

Dec 18 6:33 PM addendum: pearls leg read (race 1155, JOURNAL 6:33 PM): 1 of 6 to pearls_9; the wall is the wait at the burrow: 286 of 337 waits are 'no line from M or O' with a calm enderman 6-35 off; the look-out finds none. Next: read the hunt's line test + look-out in crates/plan (pearls), design one data rule. Waiting: CI 1181 (shield wait default-on), 1143 (shield-only from spawn). PRs: #502 READY.

Dec 18 7:01 PM addendum: #502 MERGED. 1 PM sprint recounted (JOURNAL): fortress > spawner 1 of 17, 7 of 16 stops are wither skeletons in 'defend': the deaths leg's next read (rs-l04-b09 and the 6 others; batches of race 50389769705). Waiting: CI 1181 (run 50428629344, shield wait default-on; when green merge main, write body, PR, READY), 1143 (shield-only from spawn). Pearls: the gym's mountain-portal pearls_6 race 50426323393 (8 bots) to read for the 'no line from M or O' count on a second world; then the hunt's line test in the code. Ladder: DigDown fact (JOURNAL).

Dec 18 7:25 PM addendum: PR #503 open and READY (shield wait ON, a0cefdd0, CI 50428629344). After the next sprint on a main that holds it: count 'item shield 0 -> 1' in the Nether, 'shield waits: by the portal', and the fortress/spawner steps against the 1 PM sprint. Still in flight: 1143. Next reads (local): wither skeleton deaths in 'defend' (1 PM sprint 50389769705: rs-l04-b09, b03, b11, rs-l02-b01, b07, b12), pearls line test, ladder DigDown fact.

Dec 18 7:25 PM addendum: wither skeleton deaths read (JOURNAL): first reaction at 4 blocks, 100 ticks after a trio is seen at 32; no armour, 2 hits kill. Next on the deaths leg: read defend's trigger distance in crates/plan (per kind or one number), then a keep-off row per mob kind in data + unit test; practice from a real 'fortress' snapshot, 1 bot a lane on 2+ worlds. Other open reads: pearls line test, ladder DigDown fact. In flight: 1143. PR #503 READY. Baseline 1194 queued (fortress snapshot lane 4, 6x1, cap 36k): the OFF arm for the keep-off rule.

Dec 18 8:03 PM addendum (director 8:00 PM: keep three legs on runners). In flight: 1194 (deaths baseline, fortress snapshot lane 4, 6x1), 1201 (pearls OFF arm, mountain-portal, 6x1), 1202/1203/1204 (blaze leg: plain / +32 beef / shield + beef, same spawner snapshot, 6x1, cap 24k), 1143 (shield-only row from spawn). PR #503 READY (shield wait on). NEXT CODE, in order: (a) pearls: move the burrow sooner when calm endermen stay within provoke range with no line (data row in goals.toml pearls rules + pure check in plan/pearls.rs + unit test; then ON arm against 1155 and 1201); (b) deaths: keep-off row per mob kind (read defend's trigger first); (c) blaze: decide from 1202-1204 between a lean meat stock row and the rest's exit; (d) ladder DigDown fact. JOURNAL 8:03 PM has the reads.

Dec 18 8:06 PM addendum: pearls change out: issue-pearls-site-by-line 85249e01 (off) / -on 1b247ce8; probe 1207; ON arm 1208 (jungle, vs 1155). When 1207 is green: request the mountain-portal ON arm (same inputs as 1201 on the -on branch). If 1207 is red: fix, push both branches (the race copy = branch + 'site_by_line = true'). Other in flight: 1194, 1201, 1202-1204, 1143. Next code after this: deaths keep-off row; ladder DigDown fact.

## HANDOFF (Dec 18, 9:38 PM Denver) — READ THIS ONE; everything above is history

Fresh session after the 8:05 PM freeze; the seven unread runs are read and journalled (JOURNAL 9:35 PM). Clone: /workspace/ruststeve (no worktrees now; it is on branch issue-shut-out-on). Scratch downloads are gone each turn.

Merged today: #488, #490, #497, #500, #502, #503 (shield wait ON: the 9 PM sprint, run 50441731016 on main 6b5c899, is its from-spawn check: count 'item shield 0 -> 1' in the Nether, 'shield waits: by the portal', and nether / fortress / spawner against the 1 PM sprint's 37 / 17 / 1). Dead branches, never merge: issue-furnace-press, issue-shield-after-kit (+ -on; race 1143: Nether 29 vs 41), issue-armour-after-kit-on, every -on race copy.

Three legs in flight:
1. **Pearls** (site by line, issue-pearls-site-by-line 85249e01 off / -on 1b247ce8; probe 1207 green). ON arms: 1208 (jungle, run 50442883891, running; OFF = 1155: pearls_9 1 of 6, 286 of 337 waits 'no line from M or O') and 1220 (mountain-portal, queued; OFF = 1201: 0 of 6, a DIFFERENT wall: 'no way to the burrow' 433, 'no burrow site' 161, no bot ever settles). Judge on jungle: the 'no line' share of the waits, kills a 10,000 ticks, pearls_9, deaths at M. If it wins on jungle and does not drop on mountain-portal: CI via run-request ci.yml issue-pearls-site-by-line --priority merge-ci, PR body, PR, READY + verified lines. Next read on this leg either way: mountain-portal's wall (a chosen site with no way is chosen again; batches of race 50435183072).
2. **Deaths: wither skeletons** (top killer in three reads: 1 PM sprint 7 of 16 fortress stops, 1194 3 of 6, fed blaze arm 3 of 6). issue-shut-out 822da416 (off) / -on c2fb4356; probe 1223 queued. WHEN 1223 IS GREEN request the ON race: `run-request race.yml issue-shut-out-on --priority proof --note "shut out ON (OFF = 1194)" goal=race cap=36000 minutes=50 bots=1 lanes=6 start=snapshot snapshot=race-50389769705/snapshot-fortress-50389769705-race-50389769705-lane-4.tar.zst seed=fresh-120596541294748845`. If red: fix on issue-shut-out, re-make the copy (branch + `shut_out = true`; the copy fails its own 'ships off' test, so probe the off branch only). OFF = 1194 (run 50433227806): wither deaths 3 of 6, spawner 1 of 6. Then a second fortress world before any PR (read its snap.toml first). Gaps listed in JOURNAL 9:38 PM.
3. **Blaze rods** (spawner > rods_7 0 of 22 on the board). Races 1202-1204 say neither food nor a shield buys a second rod (rods 4 / 5 / 4 over 6 bots an arm; fed bots all die, unfed hide). The wall is where the bot fights: 'fight post refused: 3 shooters or more see every cell of the deck' 161 times in the fed arm, blows 'in passing' at the edge of reach. NEXT (not started): read the fight post (plan::defend `post`, 'fight post at / refused', plan lib.rs spawner task) and design a covered post as data: a cell beside the spawner with a roof and walls the bot builds from its netherrack (it holds 636), blazes coming to its opening one at a time. A case first: a 1203 bot's first 'fight post refused' tick. Asked in ask.txt: dev-shield's beef never arrives; gym spawner races 1 bot a lane.

Also open: the ladder's DigDown fact + the 6 race-aim failures before any always default-on flip (JOURNAL Dec 18 6:30 PM; branch issue-task-always-default ef599d63); the 9 PM sprint's recount and its biggest failure's replay when it lands (tools/sprint-recount.ts; replay publishing is the manager's, ask.txt).

Tools (/workspace/tools, TypeScript, `node x.ts <batches dir>`): gym-read.ts (stages, shields, endings), spawner-fights.ts (per spawner bot: hits, blows, rods), sprint-recount.ts, deaths-tally.ts, patch-shut-out.ts (this change). Run ids for a request: `gh run list -R BridgerB/ruststeve --branch <branch>`; releases are `race-<run id>` (summary.md, report-<id>.toml, batches-<id>.tar.zst).

Dec 18 10:01 PM addendum: probe 1223 green; in flight now: 1208 (pearls ON jungle, running), 1220 (pearls ON mountain-portal, queued), 1224 (shut out ON vs 1194, queued), 1230 (probe: why + replan on race 1201 lane 1's stuck spot: is it a pit the restock dug? JOURNAL). Blaze leg: fight post read, built-post design noted in JOURNAL 9:45 PM, not started: it is the next code while the three wait.

Dec 18 10:11 PM addendum: pearls leg has a second change: issue-restock-floor 03fb07c0 (off) / -on 6ad33698 (restock_floor_reach 8), probe 1234 queued. WHEN GREEN: `run-request race.yml issue-restock-floor-on --priority proof --note "restock floor ON (OFF = 1201)" goal=race cap=72000 until=pearls_9 minutes=85 bots=1 lanes=6 start=snapshot snapshot=race-49137903024/snapshot-pearls_6-49137903024-race-49137903024-lane-0.tar.zst seed=mountain-portal`. 1220 cancelled (JOURNAL). In flight: 1208 (site by line ON, jungle), 1224 (shut out ON vs 1194), 1234 (probe). Blaze built post: not started.

Dec 18 10:16 PM addendum: probe 1234 green; 1235 requested (restock floor ON vs 1201). In flight: 1208 (site by line ON, jungle; 1 lane left), 1224 (shut out ON vs 1194), 1235. If 1235 passes its target (no pocket, burrows built): CI via run-request ci.yml issue-restock-floor --priority merge-ci, PR body agents/lead/pr-issue-restock-floor.md, PR, READY + verified lines; a default-on head (reach 8) needs its own CI. Then site by line ON on mountain-portal on top of it. Next code while waiting: the blaze built post (JOURNAL 9:45 PM).

Dec 18 10:41 PM addendum: 1208 read (JOURNAL): site by line 3 of 6 vs 1 of 6 to pearls_9 but its target (the 'no line' share) is flat and enderman blows rose: not proven; second six an arm out: ON 1239, OFF 1240 (jungle snapshot race-48557079803/snapshot-pearls_6-48557079803-race-48557079803-lane-9.tar.zst). Count with the one-liner's fields: waits, 'no line from M or O', 'note provoked enderman', pearls_9, 'hit mob_attack by enderman'. In flight: 1224 (shut out ON vs 1194, started), 1235 (restock floor ON vs 1201), 1239, 1240.

Dec 18 11:01 PM addendum: 1224 read: shut out DROPPED (fired 23 times, the shaft finished 0 times on fortress brick; JOURNAL). Dead: issue-shut-out, issue-shut-out-on. Deaths leg next = a count from the 9 PM sprint (run 50441731016, still running; batches on release race-50441731016 when done): fortress bots with a shield vs their endings, and 'shield raised against' on wither skeletons. In flight: 1235 (restock floor ON vs 1201), 1239/1240 (pearls site by line second six, ON/OFF). Blaze built post: not started, the next code.

## HANDOFF (Dec 18, 11:01 PM Denver) — READ THIS ONE; everything above is history

Way of working: LOOP section 3 (the gym). Clone /workspace/ruststeve (no worktrees; check out what you need from origin). Scratch is empty each turn. Read a race from its release: `gh release download race-<run> -R BridgerB/ruststeve -D /workspace/scratch/<dir> -p summary.md -p 'batches-*'`, untar, then /workspace/tools/gym-read.ts or spawner-fights.ts on the dir. Read a snapshot race's lanes.toml (in its summary.md) for the exact snapshot name BEFORE copying it into a request. Six bots an arm on one snapshot do not carry a deaths verdict (the mob mix differs run to run).

Merged today: #488, #490, #497, #500, #502, #503. Dead branches, never merge: issue-furnace-press, issue-shield-after-kit(+on), issue-armour-after-kit-on, issue-shut-out(+on), every -on race copy.

In flight (all mine, queued behind the gym):
1. **1235**: restock floor ON (issue-restock-floor-on 6ad33698) on the mountain-portal pearls_6 snapshot, vs OFF 1201 (run 50435183072: 0 of 6, 405 floor digs, 6 of 6 no-progress in a closed pocket). Judge: 'restock floor read again' count, 'restock: dig the floor' a bot, NoPaths, 'burrow built at', pearls_9. If the pocket is gone: `run-request ci.yml issue-restock-floor --priority merge-ci` (head 03fb07c0, switch off), body agents/lead/pr-issue-restock-floor.md, open the PR on that head, READY + verified lines. Default-on (reach 8) is its own head and CI after.
2. **1239 (ON) / 1240 (OFF main)**: pearls site by line, second six an arm on the jungle snapshot (first six: 1208 3 of 6 vs 1155 1 of 6, target 'no line' share flat 80% vs 85%, enderman blows 10 vs 3). With 12 an arm: pearls_9 clearly up -> keep (CI, PR off-by-default); flat -> drop, and write that the score counts sightings, not standing endermen.

Legs and their next step:
- **Pearls**: the two above. Then the first walk's climb on mountain-portal (104 filler in 460 ticks to y 87, 'NoProgress') and the missing way out of a closed pocket in the Nether.
- **Deaths**: no change in flight. Next is a count, no runner: when the 9 PM sprint (run 50441731016, main 6b5c899, the first with the arrival shield on) is done, recount it (tools/sprint-recount.ts), then for bots that reached the fortress: shield held or not against the ending, and whether 'shield raised against' fires on wither skeletons (footwork Move::Guard). Also owed from that sprint: nether / fortress / spawner against the 1 PM sprint's 37 / 17 / 1, 'item shield 0 -> 1' in the Nether, and its biggest failure for the replay page (ask.txt: the manager publishes).
- **Blaze rods** (0 of 22 on the board): NEXT CODE, not started: a built fight post. Read in JOURNAL Dec 18 9:35 PM (5) and 9:45 PM: neither food nor a shield buys a second rod; the open deck is refused whenever 3 blazes see it (plan::defend ~2991-3045, POST_EYES 2), so the bot trades in the open. Design: pure choice of a cell beside the spawner, walled and roofed from held netherrack, one opening; rows in config behind a switch; notes counted; judge on 1203's inputs (start=dev-spawner-fed, snapshot race-50364813659/snapshot-spawner-50364813659-race-50364813659-lane-1.tar.zst, seed cold, 6 x 1, cap 24000, until rods_7): rods a bot (5 over 6 today), deaths 6 of 6.
- Also open: the always ladder's DigDown fact and the 6 race-aim failures before any default-on flip (JOURNAL Dec 18 6:30 PM; issue-task-always-default ef599d63).

Asked of the manager (ask.txt): dev-shield's beef never arrives; gym spawner races 1 bot a lane; free runners behind a queue head that does not start.

Dec 19 12:03 AM addendum: blaze leg is out: issue-built-post d11f1dfe (off) / -on 96dbb77e, probe 1255 queued. WHEN GREEN: firing run `run-request race.yml issue-built-post-on --priority proof --note "built post firing run" goal=race cap=6000 until=rods_7 minutes=20 bots=1 lanes=1 start=dev-spawner-fed snapshot=race-50364813659/snapshot-spawner-50364813659-race-50364813659-lane-1.tar.zst seed=cold`, count 'post nook' notes; then the pair at lanes=6 cap=24000 minutes=45 (OFF = 1203, run 50439302046: rods 5 over 6, 6 of 6 dead). If the nook never starts: open the deck walk for the switch (spawner_task's 'hurt' hold and defend's POST_EYES refusal). Third leg read (JOURNAL): badlands nether > fortress is a 3-health arrival; next there is a count of health and food at 'stage nether' over the 1 PM (50389769705) and 9 PM (50441731016) sprints. In flight: 1235, 1239, 1240, 1255.

### Addendum (Dec 19, 12:10 AM Denver)
In flight: 1235 (restock floor ON, running), 1258 (built post firing run), 1260 (probe: cut case blaze-fire-b11 from gym race 50411865271), 1239/1240 (site by line second six). Probe 1255 green.
- 1258 reports: count 'post nook: block' / 'post nook: built' / 'fight post refused' / 'no fight post'. Firing: request the 6x1 pair leg on issue-built-post-on (inputs in the HANDOFF; OFF = 1203). Not firing: open the deck walk for the switch.
- 1260 reports: `gh run download <run> -n probe-<run> -D /workspace/scratch/case`; read probe.log's sim ledger. Stops as the bot did: add cases/<NNN>-blaze-fire-b11 (status fails) on issue-built-post, with costs.toml. Does not: write it as 'diverges' with the gap named, or say so and leave it out.
- 1235, 1239/1240: as in the HANDOFF.

### Addendum (Dec 19, 12:15 AM Denver)
1235 read: KEEP restock floor (journal). CI 1262 on issue-restock-floor 03fb07c0: when green write agents/lead/pr-issue-restock-floor.md, open the PR on that head, READY line in ready.txt, '<branch> <head>' in director/verified.txt, merge. Next pearls wall after it: lane 1 of 1235 (rs-l01-b00, 'no way to the burrow' from tick 17,400 then 'no burrow site'): why+replan probe at ~17,400.

### Addendum (Dec 19, 12:20 AM Denver)
1258 and 1260 both failed on my request mistakes (minutes under cap/1200+20; missing --bin replay); replaced by 1266 (firing run) and 1263 (case cut). Read 1266 and 1263 where the earlier addenda say 1258 and 1260. Also out: 1262 (CI issue-restock-floor), 1239/1240.

### Addendum (Dec 19, 12:29 AM Denver)
issue-built-post is now a98a4223 (adds cases/218-blaze-fire-b11, status fails). issue-built-post-on 96dbb77e is one commit behind (no case): before the pair, merge issue-built-post into it and push. Out: 1266, 1262, 1239/1240. Finding from the case: b11 dies on the cover walk 20 blocks off the deck, not on the post; if 1266 shows the nook built but bots still leave the deck to 'take cover'/'leave the spawner to heal', the next change is to hold the nook instead of walking (heal behind the wall).

### Addendum (Dec 19, 12:35 AM Denver)
#506 merged (main 8363a151). Out: 1266 (built post firing run), 1269 (why/replan, 1235 lane 1 at 17,340: stranded on a fungus cap at (649, 68, 125), no path to the floor (647, 57, 117)), 1239/1240. When 1269 reports: read 'gh run view <run> --log' for the block view and the replan result; the fix is likely in the 'down off the fungus cap' walk (pillar down / dig the stem with filler held), a pure choice with a unit test, behind a switch.

### Addendum (Dec 19, 12:46 AM Denver)
issue-hole-cells 1a7e8a23 (switch off, hole_cells = 1) pushed; probe 1271 out. WHEN GREEN: make issue-hole-cells-on (hole_cells = 4 in config/goals.toml; the copy fails 'the_rules_load_from_the_goal_table', never merge), then one race on it: goal=race cap=72000 until=pearls_9 minutes=80 bots=1 lanes=6 start=snapshot, the mountain-portal pearls_6 snapshot (read the exact name from run 50452247639's lanes.toml in its summary.md), seed=mountain-portal; compare with 1235 (but 1235 ran restock floor ON, which main now ships OFF: the -on copy must set restock_floor_reach = 8 too so the arms differ only by hole_cells). Count 'out of the hole' notes and whether lane 1's wall is gone. Out too: 1266, 1239/1240. Open: cap_down's route_now says yes then the walk NoPaths at once (24 tries wasted).

### Addendum (Dec 19, 12:53 AM Denver)
Out: 1266 (running), 1275 (hole_cells ON race vs 1235), 1239 (site by line ON, 2nd six). OWED: the OFF arm of the site-by-line second six (was 1240, cancelled to stay at 13 jobs): run-request race.yml main --priority other with 1239's inputs (read them from 1208's lanes.toml: race-48557079803/snapshot-pearls_6-48557079803-race-48557079803-lane-9.tar.zst, jungle) once 1275 or 1239 finishes. 1275 judge: 'out of the hole' count, 'no way to the burrow', NoPath, pearls picked, pearls_9, against 1235 (22 / 141 / 6 pearls / 0 of 6); green and firing: CI on issue-hole-cells 1a7e8a23 then PR (off).

### Addendum (Dec 19, 1:04 AM Denver) — CURRENT
Out: 1279 (probe, issue-built-post f49a1e80), 1275 (hole_cells ON race vs 1235). Nothing else of mine is queued.
- 1279 green: merge origin/issue-built-post into issue-built-post-on, push, then the firing run again: run-request race.yml issue-built-post-on --priority proof goal=race cap=6000 until=rods_7 minutes=25 bots=1 lanes=1 start=dev-spawner-fed snapshot=race-50364813659/snapshot-spawner-50364813659-race-50364813659-lane-1.tar.zst seed=cold. Count 'post nook: back to', 'held to heal', 'out to fight at', swings after 'built', rods. If it swings: the pair leg, same inputs at cap=24000 minutes=45 lanes=6 (OFF = 1203, run 50439302046: rods 5 over 6, 6 of 6 dead).
- 1279 red: read the log (gh run download <run>), fix, re-probe.
- OWED when jobs allow (13 max): site by line second six, ON (issue-pearls-site-by-line-on) and OFF (main): goal=race cap=72000 until=pearls_9 minutes=80 bots=1 lanes=6 start=snapshot snapshot=race-48557079803/snapshot-pearls_6-48557079803-race-48557079803-lane-9.tar.zst seed=jungle (check against 1208's lanes.toml first).
- Third leg: arrival count DONE for the 1 PM sprint (journal); the 9 PM sprint (50441731016) the same way when published: node /workspace/tools/nether-arrival.ts <unpacked lanes dir>. Then the piglin choice (gold piece or never close on a piglin; bastion arrival).

### Addendum (Dec 19, 1:16 AM Denver)
1279 green. Out: 1283 (firing run 2 on issue-built-post-on a1ab3232), 1275. 1283 reads as the CURRENT addendum says for the firing run (the release has the evidence as soon as the lane and publish jobs end, before the run reports: gh release download race-<run> -p 'batches-*').

### Addendum (Dec 19, 1:36 AM Denver)
Director 1:30 AM read DONE (journal, five points): #503 NOT switched off. The stale-target fix is WRITTEN: issue-travel-dimension 1de06759 (switch travel_target_by_dimension, off), probe 1289 out (1286 failed clippy on the test). When green: a from-spawn check is the only place it fires (a bot needs an overworld string tunnel behind it), so ask the director whether it rides the next sprint switched on via a copy branch, or make issue-travel-dimension-on and run one lane of 14 from spawn on jungle (cap 100000) counting "travel target dropped". Out: 1283, 1275, 1289.

### Addendum (Dec 19, 1:46 AM Denver) — CURRENT for the blaze leg
issue-built-post is 13b1ece4 (open side that is open, kept open). Probe 1292 out. GREEN: merge origin/issue-built-post into issue-built-post-on, push, firing run 3 (same request as 1283: cap=6000 minutes=25 bots=1 lanes=1 start=dev-spawner-fed, the cold spawner snapshot). Count 'out to fight at', 'back to', 'held to heal', swings and rods after 'built', hits taken. If the bot fights from the nook: the 6 x 1 pair leg (cap=24000 minutes=45) against 1203. If the defend row still holds it in ('close in held: a wall ahead' back to back, the planner never idle for the sally): the sally has to be asked from where the planner starts a defend (no defend on a blaze with no line from the nook; step out first).
1292 GREEN; firing run 3 is 1294 on issue-built-post-on 49f64017. Out: 1294, 1293, 1275.

### Addendum (Dec 19, 1:48 AM Denver)
1289 green. 1293 out: from spawn, jungle, 14 bots, issue-travel-dimension-on c290a344. Read with: node /workspace/tools/stale-target.ts <lanes dir> (0 carried-over targets expected), grep 'travel target dropped' counts, node /workspace/tools/nether-compare.ts <lanes dir>. Firing and no harm: CI on issue-travel-dimension 1de06759 (run-request ci.yml issue-travel-dimension --priority merge-ci), PR off. Out too: 1292, 1275.

### Addendum (Dec 19, 2:07 AM Denver) — CURRENT for the blaze leg (replaces the earlier one)
issue-built-post is 9d4117b9: two switches in config/post.toml, built (the nook, unproven as a fighting place) and heal_fight (the heal pocket in the fight, new). Probe 1299 out. GREEN: make the copy issue-heal-fight-on from issue-built-post with ONLY heal_fight = true (built stays false; the copy fails post.rs's ships-off test), push, firing run: race.yml cap=6000 minutes=25 bots=1 lanes=1 start=dev-spawner-fed, the cold spawner snapshot, seed=cold. Count 'heal pocket: begun / sealed / rest over / out / given up', hits taken while sealed, swings and rods after the first 'out', and whether 'leave the spawner to heal' / 'take cover at' still walk it off. Firing: the pair leg at lanes=6 cap=24000 minutes=45 against 1203 (rods 5 over 6, 6 of 6 dead). issue-built-post-on (49f64017, built = true) is behind and parked.
1299 GREEN; the copy is issue-heal-fight-on 812211cd; firing run is 1300. Out: 1300, 1293, 1275.

### Addendum (Dec 19, 2:35 AM Denver)
1275 read: KEEP hole_cells (journal). CI 1309 on issue-hole-cells 1a7e8a23: green -> write agents/lead/pr-issue-hole-cells.md (evidence: runs 50464835833 vs 50452247639, probe 50460844179 for the cause, probe 50461726452), gh pr create on that head, merge, READY line in ready.txt and 'issue-hole-cells 1a7e8a23' in director/verified.txt. If main moved under it and the PR is not CLEAN: merge origin/main into the branch, CI again. Follow-up: restock digs the pillar's own block under the feet (lane 4 of 1275, 28 loops). Out: 1309, 1300, 1293.

### Addendum (Dec 19, 2:37 AM Denver) — CURRENT for the blaze leg
issue-built-post is f47476eb (walled in, a wall ahead is no way). Probe 1310 out. GREEN: git checkout issue-heal-fight-on; git merge origin/issue-built-post (config stays heal_fight = true, built = false); push; firing run again (same request as 1300). Count 'heal pocket: out', 'shooter fight given up: no way', swings and rods after the first 'out', hits, pockets begun. If it comes out and fights: the 6 x 1 pair leg, cap=24000 minutes=45, against 1203. If it comes out and stands unfought for the 600-tick no-way hold: shorten that hold for a bot that has just left its own pocket.
1310 GREEN; issue-heal-fight-on is e92d085e; firing run 2 is 1312. Out: 1312, 1309, 1293.

### Addendum (Dec 19, 2:53 AM Denver) — CURRENT for the blaze leg
1312 read (dead at 280, nothing of the change ran). Pair leg OUT: 1316 on issue-heal-fight-on e92d085e, 6 x 1, against 1203 (run 50439302046). Read with gym-read.ts and grep the notes named in the journal. Better (deaths clearly down or rods up): CI on issue-built-post f47476eb (both switches off there), PR off. Flat or worse: write why; the gap to close first is the pocket inside the defend's retreat (the retreat at 'shooter fight given up: health' should end the defend so the planner pockets). Out: 1316, 1309, 1293.

### Addendum (Dec 19, 3:01 AM Denver) — CURRENT for the blaze leg
issue-built-post is 88eda0e7; probe 1317 GREEN; the pair leg is OUT: 1319 on issue-heal-fight-on a0ac0938, 6 x 1, against 1203 (run 50439302046: rods 5 over 6, 6 of 6 dead). Read with gym-read.ts plus the heal pocket notes, swings after an out, no-way give-ups. Better: CI on issue-built-post 88eda0e7 then PR (both switches off there). Flat or worse: write why. Out: 1319, 1309, 1293.

### Addendum (Dec 19, 3:07 AM Denver)
#509 merged (main 4c53ec21). Out: 1319 (heal pocket pair leg), 1293 (travel switch from spawn). Next pearls code, not started: restock must not dig the cell under the feet the pillar just filled (pearls.rs restock_task candidates vs pearls.pillar / the feet's column); then a second world for hole_cells and restock_floor_reach before default-on.

### Addendum (Dec 19, 3:31 AM Denver)
1293 read: KEEP travel_target_by_dimension (journal). CI 1330 on issue-travel-dimension 1de06759 (cut from main 8363a151; main is 4c53ec21 now): green -> write agents/lead/pr-issue-travel-dimension.md (evidence: sprints 50389769705 / 50441731016 for the cause, run 50467358763 for the firing, probe 50466840163), gh pr create, check CLEAN, merge, READY + verified lines. gh pr edit fails here (classic projects GraphQL error): change a PR body with 'gh api -X PATCH repos/BridgerB/ruststeve/pulls/<n> -F body=@file'. Out: 1330, 1319.

### Addendum (Dec 19, 3:59 AM Denver) CURRENT for the blaze leg
1319 was spoiled by my bug (journal). Heads: issue-built-post 8ceb1e3e (both switches off), issue-heal-fight-on a7adf86d. Out: probe 1335, race 1336 (6 x 1, the pair leg against 1203 run 50439302046), CI 1330 (travel-dimension; green -> PR and merge as the addendum above says).
Read 1336 by: count 'heal pocket: begun / the defend ends / sealed / rest over / out / given up', the health at begun and at sealed, rods and swings after an 'out', deaths and their ticks. Known from 1319 lane 5: the build takes 175 ticks and cost 11 health (begun 12.2, sealed 1.3). If bots die while building: build the side of the nearest shooter first is already the order, so try heal_below 16 (begin sooner) or fewer cells (a 1-wide pocket against a wall); if 'a pocket cell clicked 3 times stays open' repeats (a blaze in the cell), strike the blaze in the cell before giving up. Better than 1203 -> CI on issue-built-post, PR with both switches off. Flat or worse with the bug gone -> drop heal_fight and write why.

### Addendum (Dec 19, 4:13 AM Denver)
#510 merged (main d7e36bff); the travel-dimension item is closed but for default-on (needs a paired from-spawn arm or a sprint with it on: ask the manager). Out: 1335 (probe), 1336 (heal pocket six). Blaze leg addendum above is still CURRENT.

### Addendum (Dec 19, 4:18 AM Denver)
Out: 1336 (blaze, read as the CURRENT addendum says), 1343 (site by line ON second arm, 5 x 1; read with 1208 run 50442883891 as 11 ON bots against OFF 1155's 6; the OFF second arm is still owed: same inputs on main, after the 5 AM sprint).

### Addendum (Dec 19, 4:37 AM Denver) CURRENT for the blaze leg (replaces the one before)
heal_fight DROPPED (1336: rods 2 over 6 against 1203's 5, 6 of 6 dead both; journal). Heads: issue-built-post 8ceb1e3e (off), issue-built-post-on d7ca9420 (built + heal_fight on), issue-heal-fight-on a7adf86d (dead).
Out: 1350 (firing, both on, 1 bot cap 6000). Read: 'post nook: / block <n> at / built / given up', whether a side stayed open (swings and blows from the nook), 'heal pocket' notes, death tick.
The wall is that the bot does not kill, not that it dies: 46 blows in 25,000 bot-ticks, 57 'no way', 57 'fight post refused: 3 shooters or more see every cell of the deck', shooters 5 -> 15 over a run. Next ideas if the nook does not fight either, in order: (a) count in 1203 and 1336 what ends each defend with 0 swings and fix the commonest (the fight post refusal with 3 or more shooters leaves the bot nowhere to stand: 57 times); (b) stop the spawner making more: light or blocks round it is vanilla play (check brain/ and clojurecraft for how cc got its rods before writing anything); (c) a window in the sealed pocket toward the spawner instead of digging out.
Known defect left in issue-built-post: a pocket begun while a stairs ('fight post: dig to the deck') runs is not built (lanes 0 and 4 of 1336).

### Addendum (Dec 19, 4:56 AM Denver) CURRENT for the blaze leg (replaces the ones before)
Parked, off, not for merge: issue-built-post 8ceb1e3e (built nook cannot begin in the fight, 1350; heal_fight dropped, 1336). Numbers: tools/blaze-fight.ts <lanes dir>; 1203 = 101 blows, 5 rods, 21,280 bot-ticks, 41 of 97 defends with 0 swings.
NEXT (local, a design before any run): read brain/ (blaze notes, docs/problems for the rods stage) and clojurecraft for how cc fought blazes; then one change that raises blows a life: fight under a 2-high ceiling beside the spawner (a blaze cannot be over the eye), one blaze struck until dead. Unit test, a firing run of 1 bot, then 6 x 1 against 1203.
Out: 1343 (site by line ON, 5 x 1), 1356 (OFF, main, 5 x 1). Read both with 1208 (ON first six, run 50442883891) and 1155 (OFF first six): pearls_9 over 11 an arm; clearly up -> CI on issue-pearls-site-by-line (merge main in first) and PR; flat -> drop and write why.

### Addendum (Dec 19, 5:01 AM Denver) CURRENT for the blaze leg (adds to the one before)
Out: 1359 (issue-post-eyes-on 1dcd9ce7, POST_EYES 16, 6 x 1 vs 1203), 1343 (site by line ON). 1356 cancelled by me (OFF second arm owed again; request when under 13 jobs).
Read 1359: node /workspace/tools/blaze-fight.ts <lanes dir> (1203's line: ticks 21,280, rods 5, strikes 118, blows 101, fireball 49, fire 192, touch 0, defends 97, 0-swing 41). Also 'fight post at' count, deaths by cause. Better -> POST_EYES to config/post.toml behind a number (default 2), unit test, CI, PR; then the same arm from dev-shield. Worse -> #219 stands; next idea is fewer blazes: kill inside the 60-tick wind-up one at a time from a cell that 1 or 2 see (count how many deck cells that is in the snapshot with why), or stop the spawner (light: check mc facts first).

### Addendum (Dec 19, 5:53 AM Denver) CURRENT for the blaze leg (replaces the ones before)
Dead: issue-post-eyes-on (1359 worse), heal_fight (1336), built nook (1350), shut-out. Parked off: issue-built-post 8ceb1e3e.
NEXT (local): find and read the 4 bots of 76 that passed spawner > rods_7 in the gym (gym/board.md row; board.json has no race list, so find the races from the scheduler notes 'gym spawner>rods_7 <world>' in 'gh run list --workflow race.yml' or ask the manager in ask.txt for the run ids). Per passer: world, shooters at arrival, shield, blows and rods a 1,000 ticks (tools/blaze-fight.ts), where it stood, how long. Then one change from the difference to the losers. No new blaze run before that read.
Out: 1343 (site by line ON second arm). Owed: its OFF arm (same inputs on main, 5 x 1).

### Addendum (Dec 19, 6:02 AM Denver) CURRENT for the blaze leg (replaces the ones before)
Finding: race 50481641415 (gym, fresh-364516313489075146, 8 bots, shield held, no food): 20 rods over 8, 1 passer, 5 fireball hits in the race, all die or cap at health 1 to 5 with 'no rest: nothing to heal with'. The wall there is food, not the fight.
Out: 1374 (main, dev-spawner-fed on snapshot race-50469372449/snapshot-spawner-50469372449-race-50469372449-lane-0.tar.zst, seed fresh-364516313489075146, 6 x 1, cap 24000). Read: gym-read.ts + blaze-fight.ts; rods a bot, rods_7 k of 6, deaths, meals eaten, health over time. Baseline: the unfed 8 (1 of 8; a lane of 8 shares the blazes, so not a clean pair: if 1374 passes 3 or more of 6 the direction is clear, else run the unfed 6 x 1 too).
If food is it -> the change is upstream: how much food does a sprint bot hold at 'spawner' (count from the 9 PM sprint batches: cooked/raw meat at the stage line) and a food stock rule before the portal (config number, behind a switch). If not -> read where the fed bots die.
Also out: 1343. Owed: site by line OFF second arm.

### Addendum (Dec 19, 7:01 AM Denver) third leg: forest > pearls_6
Read is in the JOURNAL (7:01 AM). Out: 1383 (main, forest snapshot race-48481289227/snapshot-forest-48481289227-race-48481289227-lane-1.tar.zst, seed fresh-581639776401207150, 6 x 1, cap 72000, until pearls_6). Read with: node /workspace/tools/pearls-leg.ts <lanes dir> (the 8-in-a-lane line: bots 8, ticks 435,360, pearls 2, kills with swings 9, provokes 11, waits 214, no line 203, at O 90,004). Passes -> ask.txt: gym forest/pearls legs 1 bot a lane. Still no line -> design the provoke walk (pearls.rs has look-out and hunt point code: read it first; config [pearls] look_out_*, provoke_*), unit test, firing run, 6 x 1 pair from this snapshot.
Also when 1374 is read: one line on overworld > stronghold (0 of 72, real and practice), the next wall after pearls (director 7:00 AM).

### Addendum (Dec 19, 7:11 AM Denver) CURRENT for the blaze leg (replaces the ones before)
Food is NOT the wall (1374: fed + shield, 6 x 1, 0 of 6, 8 rods). The finding to chase: about 60 blazes killed for 8 rods in 1374 (64 'gone', 69 struck 3+ times): rods lost or not fetched. Out: probe 1388 (why at 5 ticks after a kill without a rod, lane 1 of run 50494277572; output: gh run download <probe run> -D dir, probe.log). Read: is a blaze_rod item entity near, where (on the deck, under it, over lava), how far from the bot.
Then: if rods lie in reach unfetched -> the pickup: fetch a rod seen within N blocks before the next fight when health allows, by a route (config number; pure choice; unit test; ledger note 'rod seen at' as a fact so it can be counted); if they fall off the deck -> fight so the blaze dies over floor (strike only a blaze whose column has floor within 3 under it), or fetch under the deck. Judge on the fresh-364516 spawner snapshot fed, 6 x 1, against 1374 (rods 8 in 75,380 bot-ticks).
ask.txt: cap 48000 for the leg and 1 bot a lane (manager).

### Addendum (Dec 19, 7:20 AM Denver) CURRENT for the blaze leg (adds to the one before)
1388 read: kills are real, beside the bot, on the deck; no rod item after 4 of 5; 54 kills -> 8 rods in 1374. Out: probe 1390 (the jar's blaze loot table; output gh run download <run> -D dir, probe.log; look for blaze.json: the rod's count range and conditions).
Table says 0 to 1 a player kill -> rods vanish: probe one kill tick by tick (why at the kill tick +1, +5, +10, +20 with --blocks on the death cell: fire under it?), then keep fire off the deck or kill off fire. Table says less (or needs something the bot lacks) -> write the director a line in the JOURNAL and STATE: 7 rods = about 50 kills; ask for cap and decide what raises kills (blows are 4 a 1,000 ticks).

### Addendum (Dec 19, 7:25 AM Denver) CURRENT for the blaze leg (replaces the ones before)
FINDING (journal 7:25 AM): rods = f(kills), f fixed by the world's random sequence 'minecraft:entities/blaze'; lanes of a snapshot replay it. fresh-364516 world: rods after about kill 6, 11, 14, 15; cold world: 1 rod early then a long blank. Judge this leg by kills and ticks alive, never rods, on one snapshot. Same for pearls (entities/enderman) on the pearls legs: re-read 1343 and 1383 with that in mind (count kills as well as pearls; compare where pearls come by kill number across lanes).
ask.txt: per-lane 'random reset * <seed>' after restore; cap 48000; 1 bot a lane.
State of the leg by kills: fed + shield alone (1374): 19, 15, 11, 9, 5, 3 kills; 2 alive at the cap, 4 dead (2,620 to 11,940). 14 kills = 7 rods on an average world. So the next change is survival to 14 kills and kills a 1,000 ticks, for a bot with a shield: read the four deaths of 1374 (wither skeleton 1, blaze fire/fireball 3) and the 1,205 post refusals; a paired race judged on kills, 6 x 1, vs 1374 (kills 62 in 75,380 bot-ticks).
No blaze run is out. Out: 1383, 1343.

### Addendum (Dec 19, 8:01 AM Denver) CURRENT for the blaze leg (adds to the one before)
Shield wears out at 2,080 to 3,640 ticks; blows 6.2 a 1,000 ticks with it, 3.0 without (1374). Out: 1401 (main, dev-shield = 3 shields, unfed, fresh-364516 spawner snapshot, 6 x 1, cap 24000). Read by kills (fourth blows), blows a 1,000 ticks, 'item shield N -> M' lines (does a spare go to the off hand), deaths. tools/blaze-fight.ts for the totals; the per-kill and shield split scripts were inline node (rewrite as a tool if used again).
If it holds -> count of shields carried: how many does a sprint bot hold entering the Nether (count 'item shield' at the nether stage line in a sprint's batches), then kit_shields / the shield row (config/goals.toml 229-240, 496) to 3 or 4 behind a number, unit test on the needs planner, from-spawn lane to see it made.
Director 7:45 AM: enderman and barter sequences already reset per lane; blaze being added (issue-gym-loot); rods leg cap 48,000; rods and pearls legs 4 x 1.

### Addendum (Dec 19, 8:02 AM Denver) pearls: site by line
ON = 5 of 11 at pearls_9 (1208 3 of 6, 1343 2 of 5). OFF = 1 of 6 (1155) + 1403 (out, main, 5 x 1). Read 1403 with tools/pearls-leg.ts (1343's line: pearls gained 11, kills 18, provokes 30, waits 244, no line 188, at O 116,867 of 262,780 ticks). OFF 2 or fewer of 11 -> keep: merge main into issue-pearls-site-by-line (85249e01, switch off), CI, PR. OFF 4 or more -> drop, write why. Between -> say not proven and leave it parked; the 'no line' share did not move in either ON arm, so the mechanism is unshown whatever the count.

### Addendum (Dec 19, 8:47 AM Denver) third leg: forest > pearls_6 (replaces the 7 AM one)
1383: 0 of 6 alone; 4 of 6 never build a burrow ('no way to the burrow' x1,419; lane 1 stands at (122, 63, 167) all race, 151 sites refused). Out: probe 1413 (why at 560 + replan to (179,48,176) at 560, (149,85,154) at 9,860, (176,61,214) at 54,080; lane 1 of run 50500168537). Read: where each route search ends and what the ground at the feet is (a fungus cap? an island of its own bridge blocks?).
Then the change, in crates/plan (pearls.rs / burrow.rs site_toward_skipping): a site is offered only if a route reaches its B (route_now at choice, nearest reachable first), or the walk gets the means (stairs down off a cap / a bridge). Unit test on a hand-built cap; case from lane 1 at 560; firing probe; then 6 x 1 from this snapshot against 1383 (built 2 of 6, pearls 4, no-way 1,419).

### Addendum (Dec 19, 9:04 AM Denver) third leg: forest > pearls_6 CURRENT (replaces the ones before)
Cause found (journal 9:04 AM): marooned on high ground / its own bridge stub; route_now true on a None route; nothing goes down. NEXT (code, branch issue-pearls-descend from main 51442cfa):
 1. read how spawner_task / tunnel.rs starts the travel tunnel toward a cell with no route (grep 'tunnel toward', fn tunnel in crates/plan/src/tunnel.rs, Travel) and whether it can aim at a cell BELOW (stairs down); read walk_to_forest_floor (pearls.rs ~3662 and its fn) since it already claims this job when no site is found (fired twice in lane 1).
 2. pearls.rs 3740-3815: with the switch on, a site whose plain route is enclosed_short is not walked to; the hunt calls the descent (tunnel or walk_to_forest_floor) held on one target; notes as in the journal.
 3. config/goals.toml [pearls] descend = false (sourced comment: race 50500168537 lane 1, probe 50507843754); PearlRules field; ships-off test; unit test on a hand-built ledge.
 4. case: cargo run -q --release -p replay --bin replay -- case lane/rs-l01-b00.rsr --at 300 --out cases/<n>-pearls-marooned --stop 800 --signature '...' --force (lane artifact: gh run download 50500168537 -n race-50500168537-lane-1 -D lane), cases/costs.toml line.
 5. probe (clippy plan, plan tests, the case) -> firing 1 bot -> 6 x 1 vs 1383 (built 2 of 6, no-way 1,419, pearls 4; lanes roll apart for pearls).
Out: 1401, 1403.

### Addendum (Dec 19, 9:20 AM Denver) third leg: forest > pearls_6 CURRENT (replaces the 9:04 one)
Branch issue-pearls-descend dfe6c7d8 (switch [pearls] descend = false), pushed, nothing compiled yet. Out: probe 1421 (clippy -p plan + plan tests).
 - 1421 red -> fix from probe.log (gh run download <run> -R BridgerB/ruststeve -D /workspace/scratch/p1421). Likely spots: tests/pearls.rs a_hunter_over_the_forest_floor_tunnels_down (the panic prints the notes: a site taken on the block's top? no nylium indexed? no tunnel route?), the let-chains in pearls_task.
 - 1421 green -> (a) cut the case: probe "gh run download 50500168537 -n race-50500168537-lane-1 -D lane && cargo run -q --release -p replay --bin replay -- case lane/rs-l01-b00.rsr --at 300 --out cases/<next n>-pearls-marooned --stop 800 --signature '<from the case's own output>' --force" (see how cases/ and cases/costs.toml name the last one first), commit the case; (b) race copy issue-pearls-descend-on (descend = true, never merge), 1 lane x 1 bot from the forest snapshot race-48481289227/snapshot-forest-48481289227-race-48481289227-lane-1.tar.zst, world fresh-581639776401207150, cap 12000 minutes 30: count 'enclosed:', 'tunnel ... toward the forest floor', 'down to the forest floor', and does the bot reach y 48; (c) then 6 x 1 cap 72000 against 1383 (built 2 of 6, no-way 1,419, pearls 4).
 - Known gaps: a bot on a fungus cap or over an open drop gets no tunnel (given up, noted); the descent digs with whatever stairs uses (pickaxe reserve not checked: 63 uses held in lane 1, reserve 40) - read the firing bot's pickaxe uses.
 - Second wall after this: the wait with no line of sight (203 of 214 waits in the gym race, 41 of 66 in 1383's builders).
Also out: 1401 (blaze three shields), 1403 (site by line OFF, running as run 50508462835).

### Addendum (Dec 19, 9:27 AM Denver) forest leg (adds to the 9:20 one)
1421 green. Out: 1423 (firing run, issue-pearls-descend-on 251ae88e, 1 x 1, cap 12000). Read lane 0's ledger: does 'enclosed:' fire, does the tunnel find a route (or 'no tunnel route toward the forest floor' -> given up), does the bot reach y 48 and build. Fires and descends -> 6 x 1: same inputs with lanes=6 cap=72000 minutes=85 against 1383. No tunnel route -> read where the search ends (why/replan probe on this run's lane) before any other change.
Also out: 1401, 1403.

### Addendum (Dec 19, 9:43 AM Denver) blaze leg CURRENT (replaces the 8:01 one)
1401 = 4 of 6 at rods_7 (three shields, unfed, per-lane blaze rolls): rods 36, blows 9.0 a 1,000 ticks. Confounded with #511. Out: 1426 (one shield fed, 1374's inputs, on main 51442cf). Read with tools/blaze-fight.ts + summary.md: passes, rods, blows a 1,000 ticks, rods a kill (blows / 4), deaths. Decision rule in the journal. The gym's own next spawner > rods_7 rows (4 x 1, cap 48,000, after 9 AM) are a second look at one shield.
Out in all: 1403 (site by line OFF), 1423 (pearls descent firing run), 1426.

### Addendum (Dec 19, 10:01 AM Denver) forest leg CURRENT (replaces the ones before)
Firing shown (1423: enclosed -> 118-step tunnel -> ground route 3,080 -> built 4,020; pickaxe broke at 1,440). Out: 1431 (ON 6 x 1 cap 72000 vs 1383). Read with tools/pearls-leg.ts + grep 'enclosed:|forest floor|tool broke' per lane.
 - Better (more built, pearls up) -> fix the pickaxe gap first (by-hand digs at the reserve: crates/plan/src/dig.rs prefer / stairs.rs), rename the notes ('to the forest floor', not 'down'), cut the case from 1383 lane 1 (300 to 800), CI, PR switch off.
 - Flat on pearls but built up -> the next wall is the wait with no line (8 of 8 in 1423; 203 of 214 in the gym race): read pearls.rs provoke row: why no provoke from M/O when an enderman is 18 off at its level (line test? provoke_min/max 6 to 36?) and write that change next; keep descent parked behind its switch.
Out in all: 1403 (site by line OFF), 1426 (blaze one shield, main), 1431, probe 1432 (why at 6,320 of run 50511370195: what blocks the line from the burrow at (133,85,158) to enderman 29; read with the entity list: is the enderman in a pocket, behind a wall, or in plain view = a line test bug).

### Addendum (Dec 19, 10:09 AM Denver) forest leg, second wall (adds to the one before)
1432 read: the built burrow sits in a pit (netherrack wall west to y 90, fungus ring 4 east), the endermen stand on caps and the hill top 4 to 7 up; the line test is right, the site has no view. With 1431's lanes: (a) count 'no line' waits by the enderman's up-offset and distance (pearls-leg.ts), (b) grep 'pearls row provoke' / 'provoke enderman .* from the look-out' and fix the tool if look-out provokes are not counted, (c) for site by line, read an ON bot's site notes against its waits (1343 lanes: gh release download race-50495220623) before its verdict. Candidate change after the counts: a look-out that goes up (roof of the burrow / pillar at O). Not started.
Out: 1403, 1426, 1431.

### Addendum (Dec 19, 10:15 AM Denver) pearls: site by line CLOSED (replaces the 8:02 one)
OFF 2 of 11, ON 5 of 11, but the second pair is flat on pearls, kills, provokes and the no-line share: not merged, parked unproven (85249e01, -on 1b247ce8). Reopen only with a moved mechanism number.
Second wall evidence so far: 1432 (site in a pit, endermen on caps 4 up), 1403 (184 of 384 waits have the enderman over +5 up). (pearls-leg.ts provoke count is right: 35 begun, 13 of the 48 notes are 'no anger' results.)
Out: 1426 (blaze one shield), 1431 (descent ON 6 x 1).

### Addendum (Dec 19, 10:24 AM Denver) blaze leg CLOSED for now (replaces the ones before)
1426 (one shield, fed, per-lane rolls) = 4 of 6; 1401 (three shields) = 4 of 6; 1374 (before #511) = 0 of 6. The wall was the replayed loot. No kit change, no blaze run out. Reopen only if the gym's spawner > rods_7 rows after 9 AM (4 x 1, cap 48,000) stay low on cold or jungle; then read deaths first. issue-built-post 8ceb1e3e stays parked.
Out: 1431 (pearls descent ON 6 x 1). Third leg slot is free: next read is overworld > stronghold (0 of 72), locally, as the director asked (gym report-<run>.toml for the causes, two bots from batches, what the bot does between arriving in the overworld and the stronghold).

### Addendum (Dec 19, 10:26 AM Denver) third leg slot: overworld > stronghold, reading (local)
Read so far (journal): race 50455969384 jungle real: portal at y -51; 4 of 8 loop 744 x on 'home: out of the portal' NoPath (home.rs home_out_of_portal 3075 to 3157: forced one-waypoint walk, no fallback); the other 4 take 16,000 ticks and every pickaxe to reach the surface, first eye throw 18,360, cap about 36,000.
Out: probe 1440 (why/replan b04 at 200, b00 at 60: why the step out has no path; is it the crowd). NEXT: read 1440; read the practice cause (gh release download race-50423846116, rs-l00-b02 case + ledger: where do the ticks go, how many eye throws, how far from the stronghold at the cap); then the smallest experiment as data: the same snapshot at 1 bot a lane (is the portal loop there with one bot) and a longer cap (does a bot that reaches the surface find the stronghold given 72,000). Candidate change if the loop is real with one bot: after N NoPaths from a portal block, the climb's own stairs from the portal cell (the row yields to 'home: the climb') behind a switch.
Practice arm read too (journal): fix 1,808 blocks south across an ocean; shore-following turns the bot away (to 2,737 off at tick 49,000); 37 boat trips then none after 23,780 (why: not read; lanes: gh release download race-50423846116, rs-l00-b02, grep 'boat:' and 'overland ocean ahead' after 23,780).
Out in all: 1431 (pearls descent ON 6 x 1), 1440.

### Addendum (Dec 19, 10:33 AM Denver) stronghold leg CURRENT (replaces the one before)
1440 read: the portal loop is the crowd (first leavers wall the exit) over a row bug (home_out_of_portal's landing can be a chest cell; no fallback). Out: 1445 (jungle overworld snapshot, main, 5 x 1, cap 72000, until stronghold). Read per bot: 'home: out of the portal' count, 'home: on the surface' tick and pickaxe uses, eye throws, 'fix (' lines and distance, nearest approach, ending. Then: if lone bots get caught in the portal -> write the row fix (landing open at feet and head; no exit -> yield to the climb) behind a switch with a unit test (hand-built portal with a chest west of it). If they get out -> the wall is the climb (pickaxes, 16,000 ticks) and what follows on the surface; read that before any change.
Practice arm (ocean, shore-following): why the boat row stops after 23,780 is still unread (race 50423846116, rs-l00-b02).
Boat inlet bug (practice arm): branch issue-boat-cross-min 3835e2f8, [boats] cross_min = 0; probe out (see the board for its id). Green -> race copy issue-boat-cross-min-on (cross_min = 8, never merge) -> run-request race.yml issue-boat-cross-min-on goal=race cap=36000 until=stronghold minutes=50 bots=1 lanes=4 start=dev-eyes-at-spawn seed=fresh-962738373137980218 (check the gym race 50423846116's inputs first: gh release download race-50423846116 -p 'race-inputs-*').
1450 green; race copy issue-boat-cross-min-on 50357d29 (cross_min 8); firing run 1453 out (4 x 1, cap 36000). Read: grep -c 'overland boat refused', 'boat: ashore' afloat distances, 'to the fix' distances over time, vs b02 of 50423846116.
Out in all: 1431 (pearls descent ON 6 x 1), 1445 (stronghold jungle 5 x 1), 1453.

### Addendum (Dec 19, 11:42 AM Denver) stronghold leg CURRENT (replaces the ones before)
Real arm (jungle snapshot), lone bots: climb out by 13,760, hut for the night, way home ends inside it, 'eye throw 1 waits (no open sky)' for a day -> no-progress; 5 of 5 (1445). Fix written: issue-eyes-roof ee495143, [eyes] roof_digs = 0. Out: probe 1456.
 - 1456 green -> race copy issue-eyes-roof-on (roof_digs = 4, never merge) -> run-request race.yml issue-eyes-roof-on --priority proof goal=race cap=72000 until=stronghold minutes=85 bots=1 lanes=5 start=snapshot snapshot=race-50446019020/snapshot-overworld-50446019020-race-50446019020-lane-0.tar.zst seed=jungle. Read: 'the roof over the head opened' count, eye throws, 'fix (' lines, nearest the fix, stronghold passes; OFF = 1445 (0 throws, 0 of 5).
 - 1456 red -> fix from the log.
 - The row bug in home_out_of_portal (landing can be a chest) is real but did not catch a lone bot: left, noted.
Practice arm: boat inlet fix issue-boat-cross-min 3835e2f8, firing run 1453 out (cross_min 8, 4 x 1, cap 36000).
1456 green; ON arm out (issue-eyes-roof-on 184b8113, see the board for its id).
Out in all: 1431 (pearls descent ON 6 x 1), 1453 (boat inlet firing), the eyes roof ON race.

### Addendum (Dec 19, 11:57 AM Denver) forest > pearls_6 CURRENT (replaces the ones before)
Descent (issue-pearls-descend dfe6c7d8, off; -on 251ae88e): 1431 = built 6 of 6 (OFF 2 of 6), no-way 4 (1,419), pearls 5 (4), 0 of 6 both. Not merged (flat on the leg), parked as the base for the next pearls experiment on this snapshot. Owed on it before any merge: by-hand tunnel digs at the pickaxe reserve (stairs.rs / dig.rs: Dig::prefer names a tool; needs a 'no pickaxe' form), rename the notes.
Second wall (the real one): 77% of waits no line; the nearest enderman is a level away in half of them (1431: 133 of 319 more than 5 below; 1403: 184 of 384 more than 5 above). NEXT: read burrow::site_toward_skipping + supply_score / side_score (crates/plan/src/burrow.rs, pearls.rs ~3560 to 3600): what a site's score counts; candidate = score a site by endermen seen within N blocks of ITS OWN level (|dy| <= 4) and in line from M, sightings off-level count for nothing; and the descent's target = the floor cell nearest the level most sightings stand on. Count first from 1431's lanes (per burrow: y, sightings by dy band at the build tick, kills).
Count done (journal, tools/pearls-waits.ts): same-level waits are still 83 to 96% 'no line' at 13 to 21 off, so level alone is not it. Probe 1461 out (why at 13,900, lane 0 of 1431, burrow [131, 92, 174], enderman 13 off 1 below): read what cells block the ray from M and O; is it a stem, a 1-block rise, or an enderman parked behind a wall while others pass.
Out: 1453 (boat inlet firing run), 1458 (eyes roof ON vs 1445), 1461.

### Addendum (Dec 19, 12:13 PM Denver) forest > pearls_6 CURRENT (adds to 11:57 AM)
- Probe 1461 read: the near enderman stood in a hollow behind a ridge 2 high; line test right. Look-out in 1431: 79 for 1 provoke (targets only 30 to 36 off from 4 out). Provokes are the bottleneck (17 in 371,000 ticks; 12 kills from them).
- Data-first step: wait note now carries "in line from O raised 0 to 3: a b c d". issue-pearls-descend 45e9df90 (note only), race copy issue-pearls-descend-on f29d5425.
- OUT: probe 1463 (plan clippy + tests on 45e9df90). 1453 (boat inlet, run 50524120722, pending), 1458 (eyes roof ON, run 50528246690, running).
- NEXT: once 1463 is green and 1453 or 1458 has finished (13-job limit), request: `run-request race.yml issue-pearls-descend-on --priority proof goal=race cap=36000 until=pearls_6 minutes=50 bots=1 lanes=4 start=snapshot snapshot=race-48481289227/snapshot-forest-48481289227-race-48481289227-lane-1.tar.zst` (check the exact inputs against request 1431 in the journal). Read with a count of the wait notes' four numbers (extend /workspace/tools/pearls-waits.ts). Under a quarter of no-line waits seeing one from raised 2: no pillar look-out.
- If over: build the pillar look-out behind a switch (pillar 2 at O, provoke, dig down, into B), min distance from the retreat time.

### Addendum (Dec 19, 12:27 PM Denver) CURRENT hand-off (adds to 12:13 PM)
- OUT: 1458 eyes roof ON (run 50528246690); 1463 probe (pearls note, 45e9df90); 1464 pearls raised-eye count race (issue-pearls-descend-on f29d5425, 4 x 1, cap 36000); 1465 probe (issue-eyes-stale-line 6bac6780).
- 1453 read: boat cross_min fires (20 refusals), leg unmoved, parked, no OFF arm. Practice stronghold wall on seed fresh-962738373137980218: shore-following north for 26,000 ticks, then the stale first eye line refuses every fix (bot now nearer another stronghold).
- NEXT on 1465 green: `run-request race.yml issue-eyes-stale-line-on --priority proof goal=race cap=48000 until=stronghold minutes=60 bots=1 lanes=4 start=dev-eyes-at-spawn seed=fresh-962738373137980218`; read with `node /workspace/tools/fix-dist.ts <lanes>` plus grep "eye lines dropped" and "note fix (". Keep total jobs at 13 or under during a sprint.
- NEXT on 1464: extend tools/pearls-waits.ts to count "in line from O raised 0 to 3: a b c d" over no-line waits; rule in the 12:13 PM addendum.
- NEXT on 1458: as in the stronghold addendum (roof opened count, throws, fix lines, passes against 1445).
- Untouched and real: the shore-following itself (222 "overland ocean ahead" in 4 bots; boats cross 70 to 87 blocks when taken, yet 104 to 128 blocks of water turn the bot along the shore). Read overland.rs's ocean rule next when a runner slot is not the limit.

### Addendum (Dec 19, 12:31 PM Denver) CURRENT hand-off (adds to 12:27 PM)
- 1463 green. OUT: 1458 eyes roof ON; 1464 pearls raised-eye count; 1465 probe (stale eye line, issue-eyes-stale-line 6bac6780); 1466 probe (open-water boat, issue-boat-open-water 10568bf8). 13 jobs.
- Stronghold practice arm now has three switches, all off, none merged: boat cross_min (fires, parked), eyes drop_behind (unrun), boats open_water (unrun).
- NEXT on 1466 green: `run-request race.yml issue-boat-open-water-on --priority proof goal=race cap=48000 until=stronghold minutes=60 bots=1 lanes=4 start=dev-eyes-at-spawn seed=fresh-962738373137980218`; read "by boat over open water", "boat: open water, on to", "boat: ashore" (afloat blocks), "boat: trip ended", throws and "note fix (" with tools/fix-dist.ts. Compare with 1453 (no fix, 0 of 4). Run it before the stale-line race if only one fits: it is the earlier wall.
- NEXT on 1465 green: the stale-line firing race as written at 12:27 PM.
- (12:31 PM) 1464 was mis-requested (no start=snapshot), cancelled by me; 1467 replaces it. Every snapshot race needs start=snapshot.

### Addendum (Dec 19, 12:40 PM Denver) CURRENT hand-off (adds to the ones above)
- 1466 green. OUT: 1458 eyes roof ON (run 50528246690); 1467 pearls count (run 50531092066, snapshot start confirmed on the board); 1465 probe (stale eye line); 1468 open-water boat firing run (1 x 1, cap 12000).
- NEXT on 1468: read as in the journal line; if it crosses and fixes, 4 x 1 at cap 48000 (same start and seed) once jobs allow. If the boat is left afloat at the view's edge or the throw never comes, fix that on issue-boat-open-water first.

### Addendum (Dec 19, 1:01 PM Denver) CURRENT hand-off (adds to the ones above)
- 1468 read: no ocean met, bot stranded near (261, 70, -116) from tick 1,080 (main's behaviour; probe 1472 out to see the blocks). OUT: 1458 eyes roof ON; 1467 pearls count; 1472 why probe; 1473 open-water firing 4 x 1 cap 12000.
- NEXT on 1472: name the strand (bridge end short of filler? a pillar?), fix in plan behind a switch if it is a rule, journal.
- NEXT on 1473: as for 1468. Then the stale-line race (command in the 12:27 PM addendum).

### Addendum (Dec 19, 1:08 PM Denver) CURRENT hand-off (adds to the ones above)
- 1472 read: strand = bridge begun that the blocks over bridge_keep cannot finish. Fix on issue-bridge-fits 73cc08d0 (off), copy -on 834b4650, probe 1474 out.
- Stronghold practice switches now, all off, none merged: [boats] cross_min (fires, parked), [eyes] drop_behind (probe green, unrun), [boats] open_water (probe green, firing 1473 out), [overland] bridge_fits (probe 1474 out).
- OUT: 1458 eyes roof ON; 1467 pearls count; 1473 open-water firing 4 x 1; 1474 probe.
- NEXT on 1474 green: no race of its own yet; its firing is seen for free if it is merged into a combined copy. Plan: once 1473 shows the open-water boat firing, make one copy with open_water + bridge_fits + drop_behind on (issue-stronghold-practice-on, never merge) for a 4 x 1 cap 48000 arm against 1453, and judge each switch by its own note count.
- (1:20 PM) 1474 green. Combined copy issue-stronghold-practice-on c3a3c77e is pushed (three switches on). NEXT after 1473 is read: `run-request race.yml issue-stronghold-practice-on --priority proof goal=race cap=48000 until=stronghold minutes=60 bots=1 lanes=4 start=dev-eyes-at-spawn seed=fresh-962738373137980218`; count "by boat over open water", "boat: open water, on to", "bridge refused: too few blocks", "eye lines dropped", "note fix (", passes; against 1453.

### Addendum (Dec 19, 1:22 PM Denver) CURRENT hand-off (adds to the ones above)
- 1458 read (journal 1:22 PM): roof dig fires (13), 2 of 5 bots get a fix (OFF 0 of 5), leg 0 of 5. Faults: lane 3 four digs and still no open sky (probe 1477 out); digs underground at y 43 near the fix (add a surface rule). Not merged.
- Real arm's next wall = water near the stronghold (lane 4: boat NoStart, 43 to bridge refused, then wanders 950 off; lane 2: 83 off, then underground waiting on a refine throw). Same family as the practice arm's.
- OUT: 1467 pearls count (publishing); 1473 open-water firing 4 x 1 (queued); 1477 why probe. READY: issue-stronghold-practice-on c3a3c77e (combined copy) after 1473.
- NEXT: read 1467 (tools/pearls-waits.ts), 1477, 1473 as their messages come.

### Addendum (Dec 19, 1:23 PM Denver) forest > pearls_6 CURRENT (adds to 12:13 PM)
- 1467 read: raised 0/1/2/3 sees one in 0/4/10/11 of 113 no-line waits. No pillar look-out. Note extended (6, 10, 16 up; calm within provoke_max) on issue-pearls-descend 2c0b6817 / -on c6514110; race 1478 out. Read with `node /workspace/tools/pearls-waits.ts <lanes>`; decision table in the journal 1:23 PM.
- OUT now: 1473 open-water firing 4 x 1; 1477 why probe (roof, lane 3 of 1458); 1478 pearls count 2. 11 jobs. READY: issue-stronghold-practice-on c3a3c77e after 1473.

### Addendum (Dec 19, 1:30 PM Denver) CURRENT hand-off (adds to the ones above)
- 1477 read: vines under a jungle canopy took the digs. Roof rule v2 on issue-eyes-roof 0a9419ba (off) / -on 19023a6f; probe 1480 out.
- OUT: 1473 open-water firing 4 x 1; 1478 pearls count 2; 1480 probe. 11 jobs.
- NEXT on 1480 green and room: `run-request race.yml issue-eyes-roof-on --priority proof goal=race cap=72000 until=stronghold minutes=85 bots=1 lanes=5 start=snapshot snapshot=race-50446019020/snapshot-overworld-50446019020-race-50446019020-lane-0.tar.zst seed=jungle`.
- Queue of my races waiting for room, in order: combined practice copy (after 1473), roof v2 arm, stale-line alone only if the combined one cannot tell.
- (1:44 PM) 1480 green. OUT: 1473 open-water firing 4 x 1; 1478 pearls count 2; 1482 roof v2 firing 2 x 1 cap 36000. 13 jobs. Waiting for room: the combined practice copy (issue-stronghold-practice-on c3a3c77e) after 1473.

### Addendum (Dec 19, 2:02 PM Denver) CURRENT hand-off (adds to the ones above)
- 1473 read: open water fires 36 times in 4 lanes; two faults fixed on issue-boat-open-water ce78ea49 / -on 41a6f656 (no turning back; wider hull search). Plan probe on ce78ea49 OWED before any merge.
- The combined copy issue-stronghold-practice-on c3a3c77e is STALE (has bc64824e's open water): re-merge origin/issue-boat-open-water into it before use.
- OUT: 1478 pearls count 2; 1482 roof v2 firing 2 x 1; 1485 open-water firing 3 (4 x 1, cap 24000). 13 jobs.
- place_cell's line-only search is main's fault too (non-open trips still use it): if 1485 shows the wide search launching, propose it for all trips behind the same or its own switch.
- (2:04 PM) issue-stronghold-practice-on re-merged with issue-boat-open-water ce78ea49: head 4bb1c26c. No longer stale. Goes out after 1485 shows a launch and a crossing.

### Addendum (Dec 19, 2:47 PM Denver) forest > pearls_6 CURRENT (replaces the pearls NEXT lines above)
- 1478 read: no-line waits have a median of 3 calm endermen in range, unseen; 10 up sees one in 49%; they stand more than 5 above the burrow in 76 of 125 waits (below in 1431). Half of all waits have 0 in range. VERDICT: the wall is the forest's two floors; no look-out, no tower.
- NEXT (local, no runner): read burrow.rs 360 to 465 and pearls.rs site search + move_burrow; write the level rule behind [pearls] site_level (off) on top of issue-pearls-descend 2c0b6817: sightings' y, a site within 3 of the level most sightings in reach stand on, a move to their level after waits with the calm ones 5 or more off level. Unit test, plan probe, 1-lane firing run on the forest snapshot (start=snapshot!), then 6 x 1 cap 72000 against 1431.
- OUT: 1482 roof v2 firing 2 x 1; 1485 open-water firing 3. 8 jobs. READY: issue-stronghold-practice-on 4bb1c26c after 1485.

### Addendum (Dec 19, 2:49 PM Denver) forest > pearls_6 CURRENT (adds to the one above)
- Level rule written: issue-pearls-descend 52cc18c0 ([pearls] site_level, off), race copy -on 42e92044 (descend + site_level on). OUT: probe 1491, firing run 1492 (1 x 1, cap 24000).
- NEXT on 1492: bands by `node /workspace/tools/pearls-waits.ts <lanes>`, count "site search on the endermen's level", provokes with pearls-leg.ts. If the burrows land on their level and provokes rise: 6 x 1 cap 72000 against 1431 (same snapshot, descend only). If sites on the other floor are chosen but never reached: look at the take hook (pearls.rs about 3880) and the descent's give-ups.
- Still owed on this branch before any merge: by-hand tunnel digs at the pickaxe reserve; note names ("to the forest floor").
- OUT also: 1482 roof v2 firing 2 x 1; 1485 open-water firing 3. 11 jobs.

### Addendum (Dec 19, 3:27 PM Denver) overworld > stronghold CURRENT (replaces the stronghold NEXT lines above)
- 1482 read: roof v2 gives 2 of 2 a fix; stopped by water 186 off and by the cap. Roof rule kept (issue-eyes-roof 0a9419ba, off; probe 1480 green).
- OUT: 1499 = the real arm, all four switches on (issue-stronghold-practice-on 80cb59d1), jungle overworld snapshot 5 x 1 cap 72000. 1485 = open water alone on the practice seed (4 x 1, cap 24000). Probes green: 1465 stale line, 1474 bridge fits, 1480 roof v2, 1494 open water.
- NEXT on 1485: launches (NoStart count), afloat blocks, throw 2, fix. NEXT on 1499: per-switch note counts, bots within 64 of the fix, passes. If a bot passes stronghold: CI on each branch whose switch fired in the passing bot, PRs with switches off (standing approval), then ask the manager for the gym row with the switches on, or flip in a second PR after a paired arm of 8.
- Pearls: 1492 (site_level firing, 1 x 1) running. 13 jobs out.

### Addendum (Dec 19, 3:27 PM Denver) forest > pearls_6 CURRENT (adds to the ones above)
- 1492 read: site_level fires; 1 bot 4 provokes / 3 kills / 2 pearls in 24,000 (a provoke per 6,000 against per 21,000). Faults: the level flips as sightings grow (90 then 47), and the burrow lands on a terrace 4 over the endermen's floor.
- NEXT when 1485 reports (room): `run-request race.yml issue-pearls-descend-on --priority proof goal=race cap=72000 until=pearls_6 minutes=85 bots=1 lanes=6 start=snapshot snapshot=race-48481289227/snapshot-forest-48481289227-race-48481289227-lane-1.tar.zst seed=fresh-581639776401207150` (head 42e92044), against 1431. Judge: provokes, kills, pearls per bot, pearls_6 passes, deaths, pickaxes.
- Then the second cut (latest sightings for the level; score within 2 of O's height).

### Addendum (Dec 19, 3:34 PM Denver) CURRENT hand-off for both legs (adds to the ones above)
- 1485 read: open water alone gives 4 of 4 a crossing and the fix (640, 1536) on the practice seed; none arrived in 24,000 (609 to 1335 off). Guard for the trip back to a stale throw spot: issue-boat-open-water f56df4ce (probe 1501 out).
- Combined copy issue-stronghold-practice-on is edbe38da (pushed): main + open water f56df4ce + bridge fits + stale line + roof v2 + cross-min 8, five switches on. Never compiled: if 1499 fails at build, read the build log first (overland.rs merge, boat_leg.rs, tests/boat_trip.rs).
- QUEUED: 1499 real stronghold arm on that branch (5 x 1, cap 72000, vs 1445 and 1458); 1500 pearls site_level arm (issue-pearls-descend-on 42e92044, 6 x 1, cap 72000, vs 1431); 1501 plan probe on f56df4ce. 14 jobs, no sprint running.
- NEXT on 1499: per switch count "walk to open sky", "by boat over open water", "overland boat refused: water under", "bridge refused: too few blocks", "eye lines dropped"; `node /workspace/tools/fix-dist.ts <lanes>`; passes. NEXT on 1500: pearls-leg.ts and pearls-waits.ts, then the second cut (level from the latest sightings; score within 2 of O's height).
- After 1499: the practice-seed rerun of the combined copy (start=dev-eyes-at-spawn seed=fresh-962738373137980218, 4 x 1, cap 48000, minutes 60) for arrivals. Follow-ups noted: wide hull search for plain trips; the boat item lost in lane 1.
- ruststeve checkout is on issue-stronghold-practice-on; switch to the branch you edit.

### Addendum (Dec 19, 4:05 PM Denver) THIRD LEG spawner > rods_7 from spawn CURRENT
- Reading done (JOURNAL 4:05 PM): 0 of 41 bots enter the Nether with a shield; the Nether kit's 16 tasks go to stone presses (20 of 28 give-ups) and a table place/dig loop (6). 5 of 7 spawner bots fight with no shield.
- Change: issue-shield-table-stays ca4dcec0 (config/shield.toml [kit] press_free, table_stays; off), race copy -on 869a3984. OUT: probe 1510, firing run 1511 (iron_kit snapshot of sprint 50533496081 lane 3, 2 x 1, until nether).
- NEXT on 1511: `node /workspace/tools/nether-kit.ts <lanes>` (shield at the Nether stage), count the notes "nether kit: a stone press, not counted" and "the table stays for the shield", and "nether kit given up". If shields are held: the paired arm from spawner-side is too far; pair on the same iron_kit snapshots, 8 x 1 ON vs 8 x 1 OFF (main), until nether, judged by shields held and iron_kit>nether passes not dropping; then CI and PR with the switches ON only after that pair (a default flip needs it). If no shield: read why (iron? "shields skipped"?).
- Second candidate after it: the food stock row (2 of 7 arrive with none). Tools: /workspace/tools/rods-arrival.ts <lanes>, nether-kit.ts, kit-budget.ts.
- Owed on the branch before merge: brain note / docs/problems line for the kit budget (brain-check in CI will say which).

### Addendum (Dec 19, 5:01 PM Denver) overworld > stronghold CURRENT (replaces the 3:34 PM stronghold lines)
- 1499 read: 0 of 5, 3 with a fix; wall = water 41 to 60 wide about 200 to 240 off the fix: over bridge_max 40, under ocean_wide 64, so neither bridge nor boat. bridge_fits is off in the copy (worse without a filler restock).
- OUT: 1520 = copy f063d665 (ocean_wide 41, bridge_fits off, open_walks_max 12; lanes 0 and 3 of 1499 read, JOURNAL 5:09 PM), same jungle snapshot, 4 x 1, cap 72000. NEXT on it: boats at the band, bots within 64 of the fix, passes; lane-1-style shore loops by the portal. If boats cross the band: make it a real switch on issue-boat-open-water (a boats-own minimum width instead of ocean_wide), unit test, probe, paired arm.
- Unread: 1499 lane 3 (61 eye-throw notes, no fix, ended at y 2) and lane 0 (no open sky after 3 walks). Read them when 1520 is in: scratch is wiped, re-download race-50550106866.
- Also OUT: 1500 pearls arm (running), 1511 kit budget firing run (running). 15 jobs; the 9 PM sprint needs me at 13 or under.

### Addendum (Dec 19, 5:50 PM Denver) CURRENT for pearls and rods (adds to the ones above)
- Pearls: 1500 read: 25 provokes / 16 kills / 7 pearls in 6 bots, 0 passes; a lean (1.7 times 1431's provoke rate), one bot lost to an unreachable level. Guard bb879fd3 on issue-pearls-descend (copy 22e52d51), probe 1526 out. NEXT (local): the second cut: level from the latest sightings (PearlState.sightings is Vec<(tick, pos)>), score counting endermen within 2 of O's height; unit tests; probe; then one 6 x 1 arm against 1500.
- Rods: 1511 read: press_free fires (10) and the kit ends whole; no shield because no iron was held. OUT: 1527 (jungle iron_kit snapshot, 4 x 1, until nether). NEXT on it: `node /workspace/tools/nether-kit.ts <lanes>`; count both notes and "shields skipped"; if a bot with iron makes none, read why; if bots lack iron, write the iron want for the shield.
- Stronghold: 1520 running (copy f063d665). 11 jobs out.

### Addendum (Dec 19, 5:55 PM Denver) pearls CURRENT (replaces the 5:50 PM pearls NEXT)
- Second cut written: issue-pearls-descend 84c3cebd, copy -on c84a357e. OUT: probe 1530 (and 1526 on the guard).
- NEXT when 1530 is green: `run-request race.yml issue-pearls-descend-on --priority proof goal=race cap=72000 until=pearls_6 minutes=85 bots=1 lanes=6 start=snapshot snapshot=race-48481289227/snapshot-forest-48481289227-race-48481289227-lane-1.tar.zst seed=fresh-581639776401207150`, against 1500 and 1431; watch the 13-job limit at the 9 PM sprint. Read with pearls-leg.ts and pearls-waits.ts (bands: "level +-2" should grow from 54 of 270), "site search back on the feet's level" count.

### Addendum (Dec 19, 6:59 PM Denver) overworld > stronghold CURRENT (replaces the 5:01 PM lines)
- 1520 read: lane 2 ARRIVED at the fix at 51,040 (shore followed with ocean_wide 41) and searched 21,000 ticks with no stone brick seen; lanes 1 and 3 idled after 12 open-ground walks into a pool; lane 0 shore loop. 0 of 4 pass.
- NEXT (local): on issue-eyes-roof: open-ground/open-sky walk target must be dry (no swum cells on its route) and a spent walk budget must not idle (throw where it stands / go on). Then a why probe on 1520 lane 2: `gh run download 50560223331 -n race-50560223331-lane-2 -D lane && cargo build -q --release -p replay --bin why && ./target/release/why lane/rs-l02-b00.rsr --at 71000 --blocks 96,30,-1632 --radius 48 --ys 0,60 --force` to see where the stone bricks are against the spiral at y 30.
- The copy for the next arm: ocean_wide 41 kept, open_walks_max back to 4, bridge_fits off.
- OUT now: 1534 pearls arm 2 (running), 1527 kit budget firing run 2 (running), 1541 why probe on 1520 lane 2 (requested already; do not request again). 13 jobs.

### Addendum (Dec 19, 7:01 PM Denver) stronghold (adds to 6:59 PM)
- issue-eyes-roof ac9de21e: [eyes] open_dry (off). Probe 1542 out. Still to read: why the planner chooses nothing after a cut first throw with open_walks spent (1520 lanes 1, 3 from 21,520): eyes.rs eyes_task / throw_step around the blocked branch and `eyes.thrown` vs eyes lost.
- 1541 read: no stone brick within 48 of the fix at y 0 to 60 (search_y 30 is the wrong depth here); 1543 (why, y -60 to 0) out. If bricks are under y 0: write [stronghold] search levels (stairs down 30 more and spiral again) before the next arm.
- Next copy for an arm: merge issue-eyes-roof into issue-stronghold-practice-on, open_dry true, open_walks_max 4, ocean_wide 41, bridge_fits off. Wait for 1541 (why) and 1542 first. 14 jobs out until 1527/1534 end (before 9 PM).

### Addendum (Dec 19, 7:16 PM Denver) overworld > stronghold CURRENT (replaces 6:59 and 7:01 PM NEXT lines)
- 1541 + 1543 read: the stronghold (with its 12 frames) is under y 0 within 64 of the fix; the search at y 30 could not see it.
- Branches: issue-stronghold-search-floor c863574a ([stronghold] search_floor, off; probe 1545 out); issue-eyes-roof ac9de21e (open_dry, off; probe 1542 green). Copy issue-stronghold-practice-on 385e5c5a (open_dry on, walks 4, search_floor -40, ocean_wide 41, bridge_fits off; clippy 1546 out).
- NEXT when 1545 and 1546 are green: `run-request race.yml issue-stronghold-practice-on --priority proof goal=race cap=72000 until=stronghold minutes=85 bots=1 lanes=4 start=snapshot snapshot=race-50446019020/snapshot-overworld-50446019020-race-50446019020-lane-0.tar.zst seed=jungle` (5 jobs). Read: lanes that throw twice (no pool loop), arrivals at the fix, "stronghold search stairs down ... down to y -40", "stronghold search at depth y N", "stone bricks seen", stage stronghold passes.
- The dead idle is explained (max_throws reached by cut throws with no fix): issue-eyes-roof 1e27e799 [eyes] cap_needs_fix (off), probe 1552 out; the copy is 8bb067c3 with it on. OUT: 1548 = arm 3 on that head (requested; do not request again).

### Addendum (Dec 19, 7:34 PM Denver) rods leg CURRENT (replaces the 5:50 PM rods lines)
- 1527 read: 2 of 3 Nether entrants carry a shield with the switches on (sprint on main: 0 of 41); 0 kits given up.
- DONE: PR #514 merged (main c689f060), switches off. verified.txt and ready.txt written.
- OUT: 1557 = OFF arm (main, lane 2 iron_kit snapshot, 4 x 1) pairing 1527. After the 9 PM sprint: the second pair on the lane 3 snapshot (ON issue-shield-table-stays-on, merge main in first; OFF main), 4 x 1 each, to make 8 an arm. Then the iron want for the shield.

### Addendum (Dec 19, 7:55 PM Denver) pearls CURRENT (replaces all earlier pearls NEXT lines)
- 1534 read: second cut FLAT (17 provokes, 12 kills, 5 pearls, 0 passes in 6 bots). site_level dropped: off, not merged, no more arms. issue-pearls-descend 84c3cebd stays parked.
- OUT: probe 1558 and count race 1559 (issue-pearls-descend-on f638005a; the wait note now ends "; walk-up of T: R routed to within 8, L with a line from the end"). NEXT on 1559: share of no-line waits with R >= 1 and L >= 1 (extend tools/pearls-waits.ts to parse it). Then the walk-up provoke behind a switch, or drop the idea.

### Addendum (Dec 19, 8:51 PM Denver) overworld > stronghold CURRENT (replaces earlier stronghold NEXT lines)
- 1548 read: 4 of 4 hold the fix; lane 2 is INSIDE the stronghold (search floor works) and never sees a frame; lanes 0, 1, 3 turned away by the shore rule (3,066, 689, 363 off).
- NEXT 1 (merge, after the sprint frees runners): CI on issue-stronghold-search-floor c863574a and on issue-eyes-roof 1e27e799 (both off by default; merge main c689f060 into each first if CI needs it), PR bodies agents/lead/pr-<branch>.md, verified.txt, ready.txt, merge (standing approval).
- NEXT 2 (local): inside the stronghold: read stronghold.rs after the wall breaks (what "seen exposed" needs, why "none with a way or in reach") and write the corridor walk: toward the nearest unexplored open cell inside brick walls, frames looked for every 100 ticks as now. Data first: a why at 1548 lane 2 tick 60,600 round (92, -41, -1615) radius 24 ys -48,-30 to see the corridor it broke into and where the bot stood.
- NEXT 3 (local): the overland's turns by water: read overland.rs "overland turned" and the shore rule; lane 0 of 1548 (1,704 turns) is the case. A bound: never a turn that loses more than N blocks to the fix; a failed heading remembered.

Dec 19 9:00 PM addendum: why 1568 read (bot idle at an open corridor junction; the search only tunnels). issue-stronghold-corridors eeec8d41 (off; from search-floor c863574a) adds `[stronghold] corridor_walks`; probe 1570 queued. On green: merge it into issue-stronghold-practice-on (8bb067c3) with corridor_walks = 60, race jungle overworld snapshot 4 x 1 cap 72000 minutes 85, count "stronghold corridor walk" and "portal room found". Still out: 1557 (kit budget OFF arm; read with nether-kit.ts, kit-budget.ts), 1559 (pearls walk-up count; pearls-walkup.ts). Still owed: CI + PR (off) for issue-stronghold-search-floor c863574a and issue-eyes-roof 1e27e799 once a race is off the runners (13-job limit); rods second pair on the lane-3 iron_kit snapshot.

Dec 19 9:04 PM addendum (director 9:00 PM: depth from the world, two worlds): issue-stronghold-search-floor 7c5cb9d4 (bricks seen from the stairs pick the level; bound only; step up), issue-stronghold-corridors 4bd31876 (both), race copy issue-stronghold-practice-on 3a5785c1 (search_floor -40, corridor_walks 60). Probes 1570 (eeec8d41), 1574 (4bd31876). On 1574 green and with jobs under 13: `run-request race.yml issue-stronghold-practice-on --priority proof goal=race cap=72000 minutes=85 bots=1 lanes=4 start=snapshot snapshot=<s> seed=<seed>` twice: jungle (race-50446019020/snapshot-overworld-50446019020-race-50446019020-lane-0.tar.zst, seed jungle) and mountain-portal (race-50520696051/snapshot-overworld-50520696051-race-50520696051-lane-0.tar.zst, seed mountain-portal). Count: "level picked", "steps up", "stronghold corridor walk", "portal room found". No merge of search_floor before both worlds are read.

Dec 19 9:13 PM addendum: 1570 green. 1576 = jungle race on copy 3a5785c1 (queued). 1574 probe running. 1559 read: walk-up stare from 8 off dropped (14 of 73 waits lined); next pearls read (local, batches of run 50576303984): the 7 fights (place, damage, armour) to judge a hit-provoke at the enderman (route in 81% of waits). Then mountain-portal arm on the copy once jobs allow (gym's 1575 on main is that world's OFF arm). 1557 (kit OFF arm) still to read.

Dec 19 9:20 PM addendum: out: 1557 (kit OFF arm), 1574 (probe 4bd31876), 1576 (jungle), 1577 (mountain-portal) = 13 jobs. Pearls: issue-pearls-descend d626d815 / -on 926c7c62 add the "line from the way" count; NEXT when a job frees: `run-request probe.yml issue-pearls-descend-on --priority proof "command=cargo clippy -p plan --all-targets -- -D warnings && cargo test -q --release -p plan"`, then the 4 x 1 forest count race (snapshot race-48481289227/snapshot-forest-48481289227-race-48481289227-lane-1.tar.zst seed fresh-581639776401207150 cap 36000 minutes 50); update /workspace/tools/pearls-walkup.ts to parse "with a line from the way (nearest after K waypoints, D from O)". If the way has a line in half or more of no-line waits at D <= 12 from O: write the routed look-out behind a switch.

Dec 19 9:35 PM addendum: 1579 failed only on the -on copy's two ship-off tests (by design; probe the off branch next time). 1557 early: OFF 2 of 4 in the Nether, 0 shields (ON 1527: 3 of 4, 2 shields). Shield race copy issue-shield-table-stays-on is now 119fd567 (main c689f060 merged in, both switches on). NEXT as jobs free (13 limit): (a) pearls count race: `run-request race.yml issue-pearls-descend-on --priority proof goal=race cap=36000 minutes=50 bots=1 lanes=4 start=snapshot snapshot=race-48481289227/snapshot-forest-48481289227-race-48481289227-lane-1.tar.zst seed=fresh-581639776401207150`; (b) rods second pair on the lane-3 iron_kit snapshot (race-50533496081/snapshot-iron_kit-50533496081-race-50533496081-lane-3.tar.zst seed fresh-162821630687084281, until=nether, 4 x 1, cap 72000 minutes 85): ON issue-shield-table-stays-on, OFF main. Out: 1557 (one lane), 1576, 1577.

Dec 19 9:37 PM addendum: 1557 final: OFF 2 of 4 Nether, 0 shields (ON 1527: 3 of 4, 2 shields). Out (13 jobs): 1576 (jungle), 1577 (mountain-portal), 1582 (pearls line-from-the-way count, 2 x 1; read with pearls-walkup.ts). NEXT when 10 jobs free: rods second pair on the lane-3 iron_kit snapshot (inputs in the 9:35 PM addendum), ON issue-shield-table-stays-on 119fd567 and OFF main.

Dec 19 11:01 PM addendum: running: 1576 (jungle, run 50583617050), 1577 (mountain-portal, run 50584521107), 1582 (pearls count, run 50586088913); queued 1589 (rods ON arm, lane-3 snapshot 2 x 1). issue-stronghold-corridors is 08b003ae (corridor walk only with bricks in sight; NOT yet in the copy 3a5785c1, not yet probed). Next stronghold code after the two reads: hold the search stairs near the fix (1576 lane 0 drifted 43 off in 27 legs and saw no brick), then merge 08b003ae into the copy and probe. Read at finish: counts of "level picked" by why, "steps up", "corridor walk", "portal room found" on both worlds; the gym's 1575 is mountain-portal's OFF arm.

Dec 19 11:02 PM addendum: issue-stronghold-search-floor febb2d94 (stairs hold), issue-stronghold-corridors b3a9bef0 (hold + sight gate), probe 1590 queued. After 1576/1577 are read and 1590 is green: merge b3a9bef0 into issue-stronghold-practice-on (keep search_floor -40, corridor_walks 60) and race both worlds again.

Dec 19 11:18 PM addendum: pearls: issue-pearls-look-line ef4acdf6 (off), copy issue-pearls-descend-on 273b21e9 (look_line on). Out: 1593 (probe), 1594 (pearls ON, 4 x 1; read with pearls-leg.ts and grep "line look-out at", "from the line look-out", "the line is gone", health lines in fights; OFF = 1559 + 1582: 6 bots, 18 provokes, 6 pearls), 1595 (rods OFF, lane-3 world 2 x 1), 1589 (rods ON, same world), 1576 (jungle, last lane). 1577 and 1590 look finished: read when their messages come (1577: run 50584521107).

Dec 19 11:20 PM addendum: stronghold heads: issue-stronghold-search-floor a2d96d61, issue-stronghold-corridors 65699082, copy issue-stronghold-practice-on e98d8df2. Out: 1598 (probe 65699082), 1599 (jungle 3 x 1 on e98d8df2), 1576 (old copy, last lane), 1593/1594 (pearls look-line probe/race), 1589/1595 (rods ON/OFF lane-3 world). NEXT when jobs free: mountain-portal arm on e98d8df2 (`... lanes=4 snapshot=race-50520696051/snapshot-overworld-50520696051-race-50520696051-lane-0.tar.zst seed=mountain-portal`). Read for: "level picked: stone bricks seen" (the proof wanted), "steps up", "corridor walk N to", "portal room found". Open wall on both worlds: the overland's turns (3 of 4 never arrive).

Dec 19 11:23 PM addendum: 1576: jungle 1 of 4 passes overworld>stronghold>portal_room (corridor walk fired 16 times). Next wall on both worlds: the overland's turns (3 of 4 never arrive; "turned 150", 1,100+ off at the cap) -> read overland.rs's turn rule against 1576 lanes 1-3 (run 50583617050) locally and bound the turns by water. Next leg seen: portal_room > armed ended "the cap in eat" with 9,400 ticks left (one bot; read its last 9,000 ticks).

Dec 19 11:27 PM addendum: issue-overland-hold-near 12e01113 (off; probe 1600). Copy issue-stronghold-practice-on a6708495 = main + all stronghold changes + hold_near 256; 1599 (jungle 3 x 1) runs it. Read 1599 for: arrivals (of 3), "overland held: the turn dropped" counts and what follows each, "level picked: stone bricks seen", corridor walks, portal room. Then the mountain-portal arm on the same head. Merge order once two worlds show a brick-picked level: search-floor a2d96d61 + corridors 65699082 as one PR (CI first), overland hold separately after its own pair.

Dec 19 11:49 PM addendum: why 1604: overland walks refused because the bot is OUT OF FILLER (keep 32). issue-overland-filler 2e1fe2c2 (off; probe 1606). Copy issue-stronghold-practice-on bb7fdd61 = main + stronghold (sighted level, hold, spiral level, corridor walk + gate) + hold_near 256 + filler_min 72. Out: 1599 (jungle 3 x 1), 1607 (mountain-portal 2 x 1), 1606 probe, 1594 (pearls look-line ON, run 50591810550), 1589/1595 (rods ON/OFF, runs 50590023461 / 50592349159). Read 1599/1607 for: "overland filler restock N begun/over" (filler gained per dig), "overland held", arrivals, "level picked: stone bricks seen", corridor walks, portal room.

Dec 20 12:23 AM addendum: 1594 (look-line ON): 15 provokes, 8 kills, 4 pearls over 4 bots (lane 1: 4 pearls, 10 look-outs all provoked, no hit; lane 0 died early to zombified piglins; lane 3 never built a burrow). Second ON arm 1612 queued. Next pearls read: the burrow's move rule (seen_near 40, burrow_idle_ticks) against lane 1's drought from 14,440 (run 50591810550). Out: 1589/1595 (rods pair, lane-3 world), 1599 (jungle), 1607 (mountain-portal), 1612.

Dec 20 12:47 AM addendum: rods kit pair at 6 an arm (ON 4 Nether / 3 shield / 0 given up; OFF 3 / 0 / 2). 1617 (ON) + 1618 (OFF) on the lane-4 snapshot make 8. If the sign holds: branch issue-shield-kit-on from main with config/shield.toml press_free = true, table_stays = true (and the shipped-off test in shield_arrival.rs updated), `run-request ci.yml <branch> --priority merge-ci`, then PR under the standing approval (pr body, ready.txt, verified.txt). Out: 1599 (jungle, running), 1607 (mountain-portal), 1612 (pearls ON second arm), 1617, 1618 = 13 jobs.

Dec 20 12:49 AM addendum: issue-overland-filler dd7c5854 (pit fix; probe 1620); copy issue-stronghold-practice-on 13727d03 carries it (not yet raced: 1599 and 1607 run bb7fdd61). After 1599/1607 are read: race both worlds again on 13727d03. Branch heads: search-floor a2d96d61, corridors 65699082, overland-hold-near 12e01113, overland-filler dd7c5854, pearls-look-line e460e994 (copy issue-pearls-descend-on 504bb397), shield copy 119fd567.

- HANDOFF addendum (1:03 AM Dec 20): stronghold copy issue-stronghold-practice-on is now b259770b (13727d03 + netherrack junk keep 256). After 1599/1607 finish, race jungle and mountain-portal on b259770b (pit fix + keep 256). If keep 256 ends the out-of-filler stalls, the merge form is the one number in config/goals.toml [stronghold] junk with its comment, after a pair.
- (1:06 AM Dec 20) probe 1620 green; 1622 = jungle 2x1 on b259770b out.
- (1:15 AM Dec 20) HANDOFF addendum: stronghold copy head is de8308b8 (keep.toml netherrack 256; the goals.toml edit alone did nothing). Pearls: 1612 read, look-line flat on pearls (not merged). New branch issue-pearls-room 65c262da (off), probe 1625 out. NEXT pearls: on probe green, merge issue-pearls-room into issue-pearls-descend-on, set room_kinds = ["furnace", "dripstone_block", "pointed_dripstone", "nether_brick_fence", "ladder", "leather", "nether_bricks"] there, race forest 4x1 cap 36000 when I am under 10 jobs; count "room for a pearl" notes and pearls picked vs dropped.
- (1:20 AM Dec 20) copy head cf4c457b (adds eyes-roof ecc88d27 tried sides). 1599 read: 0 of 3, no depth evidence. Probes 1625, 1627 out; races 1607, 1617, 1618 running, 1622 queued.
- (1:30 AM Dec 20) pearls copy 77b55b2a (room on); 1629 out. Read: room notes, pearls picked vs dropped, 'no slot for a pearl' count.
- (1:34 AM Dec 20) probe 1627 green; 1630 = mountain-portal 2x1 on cf4c457b out.
- (1:40 AM Dec 20) copy head eca5e283 (adds pocket_expansions 64). 1607 read: 0 of 2. Probe 1634 out. Open worry: the filler restock digs beside/under the feet on a slope and helped make lane 1's pocket; watch restock + pocket notes in 1622/1630 and drop the restock if pockets follow it.
- (1:52 AM Dec 20) probe 1634 green.
- (1:55 AM Dec 20) NEXT on CI 1637 green: gh pr create for issue-shield-kit-on (body agents/lead/pr-issue-shield-kit-on.md), merge, ready.txt line, director/verified.txt line 'issue-shield-kit-on 6d04b8a5'. Then merge main into the race copies.
- (2:00 AM Dec 20) 1622 in flight read; at its finish read lane 1's open-sky walks first.
- (2:02 AM Dec 20) 1618 final confirmed; 1630 running as run 50604551487.
- (2:26 AM Dec 20) main = cad0ecfd (#515, kit switches on). Rods leg NEXT: read the 5 AM sprint's shield-at-entry and kit-given-up counts; next rods candidate is the food stock row.
- (2:49 AM Dec 20) copy head be4b0987. Branch heads: issue-stronghold-corridors 08ab0c80, issue-eyes-roof a67598c7, issue-overland-pocket d18886d8, issue-pearls-room 65c262da. Depth proof still open: both jungle arrivals ended at the bound; read 1630 for a brick-picked level, else bound -50 on the copy.
- (3:02 AM Dec 20) copy head 242eea60; issue-eyes-roof ebcc6073 (probe 1650 out). Probes 1645, 1646 green. Mountain-portal's wall is the overland (ridge at z -1400, water 48-88 wide treated as ocean, turns of 150 walking away); next local step there: read why the 48-88 wide water is not bridged/boated (boat craft began at 26,980) and whether hold_near should cap the turn at 90.
- (3:02 AM Dec 20) copy head 67393c7f (bridge_max 96, ocean_wide 97, bridge_fits on). Read 1651 for bridges over 40 laid, arrival, and a brick-picked level.
- (3:03 AM Dec 20) 1630, 1645, 1646 closed.
- (3:17 AM Dec 20) NEXT on CI 1656 green: gh pr create for issue-pearls-room (body agents/lead/pr-issue-pearls-room.md), merge, ready.txt + verified.txt (issue-pearls-room 0ba749cc). Pearls leg's wall after that: kill rate (3.75 a bot); lane 3's late burrow (site search no-way) is the next read.
- (3:18 AM Dec 20) probe 1650 green (eyes-roof ebcc6073).
- (3:33 AM Dec 20) issue-pearls-room head de81e1ff; CI 1658 out; on green PR + merge, ready.txt/verified.txt with de81e1ff. Rule: new state fields need serde(default); run the bot cases in the probe when state changes.
- (3:33 AM Dec 20) pearls copy head 94768471.
- (3:48 AM Dec 20) main = c2928940 (#517). Pearls NEXT: the kill rate (3.75 a bot); lane 3's late first burrow (site search no-way); branches issue-pearls-descend / look-line are on main as code (off), their remote branches are stale.
- (Dec 20) 1662 = jungle 3x1 on copy 67393c7f out.
- (4:02 AM Dec 20) copy head fa2cde2a; issue-stronghold-corridors 4dc8fd35 (probe 1666 out). READ FIRST at 1651's finish: lane 1's 'stronghold search at depth' note (level picked: bricks or bottom) on mountain-portal.
- (4:06 AM Dec 20) 1647 closed.
- (4:12 AM Dec 20) probe 1666 green; 1669 out on fa2cde2a.
- (4:30 AM Dec 20) copy head e0b4a4b3 (tools_wood_reach 64); corridors 1eb2bd97. Depth proof still open on both worlds: no bot has yet reached the level with pickaxes left on mountain-portal. After a merge into the copy ALWAYS grep for conflict markers before commit.
- (4:40 AM Dec 20) probe 1674 green (corridors 1eb2bd97).
- (4:58 AM Dec 20) 1662 read: brick-picked levels shown on jungle twice; 2 passes of 14 jungle bots. Merge of search-floor + corridors waits only on a mountain-portal level note (1675). Next walls on jungle: the canopy wait (1 of 3 bots each race), frames not seen from the corridors (lane 0), portal_room > armed needs time (cap).
- (5:00 AM Dec 20) 1681 = mountain-portal 3x1 on e0b4a4b3 out.
- (5:39 AM Dec 20) copy head ca2ad643. why probe 1686 out: read its block view of (-189,64,-188) before touching the open-sky walk again. Output: gh run download <run> -R BridgerB/ruststeve -D <dir> (probe.log).
- (5:44 AM Dec 20) copy head 5e6f9edd; corridors 9bfb75fa (probe 1688 out). 1681 runs head e0b4a4b3 (without the stairs turn). If 1681 shows no level note either, race mountain-portal again on 5e6f9edd with a longer cap (the arrival is at ~50,000 of 72,000; minutes >= cap/1200 + 20).
- (5:44 AM Dec 20) 1689 = mountain-portal 2x1, 5e6f9edd, cap 96000 out.
- (5:48 AM Dec 20) copy head 001e18c8; eyes-roof 568d4008 (probe 1690 out). Read in 1691: 'shut in, a wall dug' notes and eye 1 thrown on every lane. Open: which rule builds the hut at the portal and why it is not opened at dawn.
- (5:54 AM Dec 20) probe 1688 green (corridors 9bfb75fa).
- (6:00 AM Dec 20) hut cause read (Home's hut_step; hut_exit's open-side test). Follow-up candidate after 1691: tighten hut_exit.
- (6:06 AM Dec 20) probe 1690 green (eyes-roof 568d4008).

## HANDOFF Dec 20, 6:40 AM
- Runs out: 1689 (mountain-portal 2x1, copy 5e6f9edd, run 50630269640, running), 1691 (jungle 3x1, copy 001e18c8, run 50630698473, running), 1699 (probe, corridors 1bdb5151, leg left).
- 1681 read and journalled: level picked from bricks on mountain-portal (y -16), so the two-world condition is met with 1662 (jungle y -26, y -38).
- Next: at probe 1699 green, merge 1bdb5151 into the copy (grep conflict markers), then merge main c2928940 into issue-stronghold-corridors, CI (merge-ci), PR body agents/lead/pr-issue-stronghold-corridors.md (ships off; evidence 50615546019 and 50623928562).
- Then: wall breaks "Uncollected" inside the stronghold; wall-left refusals that expire; read 1689 and 1691 (shut in dig-out notes, eye 1 on every lane).

## HANDOFF Dec 20, 6:45 AM
- Runs out: 1689 (mountain-portal 2x1, copy 5e6f9edd), 1691 (jungle 3x1, copy 001e18c8), 1701 (CI, issue-stronghold-corridors 2f6f9f6c).
- At CI 1701 green: open the PR from agents/lead/pr-issue-stronghold-corridors.md (standing approval, director Dec 18 4:30 AM), ready.txt line, director/verified.txt `issue-stronghold-corridors 2f6f9f6c`, merge.
- At 1689 or 1691 finishing: read them, then one mountain-portal race on copy 2dd307ab (cap 96000, minutes 100, 2 or 3 lanes) to count "stronghold search leg left" notes.
- Open: wall-left refusals expire and repeat; "corridor walk has no way" on mountain-portal; wall break waits 300 ticks for its drop; hut_exit open-side test; pearls kill rate; rods: read the 5 AM sprint.

## HANDOFF Dec 20, 7:01 AM
- Runs out: 1689, 1691 (races on older copies), 1701 (CI corridors 2f6f9f6c), 1704 (mountain-portal 3x1, copy 2dd307ab), 1705 (probe issue-stronghold-left-kept 714456c7).
- At 1701 green: PR for issue-stronghold-corridors (body drafted), ready.txt, verified.txt, merge. At 1705 green: merge left-kept into the copy for the next race; it goes to main with its own CI after a race counts it.

## HANDOFF Dec 20, 7:02 AM
- main 08f7729c (PR #518 merged; stronghold search level from bricks + corridors, off).
- Runs out: 1689, 1691, 1704 (races on the copy), 1705 (probe left-kept 714456c7).
- Next: read 1689/1691/1704 at their messages; at 1705 green merge left-kept into the copy; next branches toward main, each with its own CI: issue-stronghold-left-kept, issue-eyes-roof 568d4008, issue-overland-pocket d18886d8 (all off).

## HANDOFF Dec 20, 7:23 AM
- main 08f7729c. Race copy 4991d31d (leg left + left bricks kept). Runs out: 1689, 1691 (older copies), 1704 (mountain-portal 3x1, queued, will run 4991d31d; check head_sha when read).
- Next: read 1689/1691/1704; then CI for issue-stronghold-left-kept (merge main first) once a race counts it and my jobs fit under 13.

## HANDOFF Dec 20, 7:41 AM
- main 08f7729c. Race copy 4991d31d. Runs out: 1689 (mountain-portal 2x1, older copy), 1704 (mountain-portal 3x1, running, run 50637112185), 1714 (why probe: 1691 lane 1 at (-249,62,-233), tick 30000).
- 1691 read. Next fixes: (a) the pocket in a river (seagrass cell): act on the pocket, from the why probe's view; (b) lane 0's fix with err 61 after a lost eye 2 (read the eyes code: is a 2-line fix with one lost eye trusted?); (c) lane 2 never entered the masonry: 14 corridor walks with no way.

## HANDOFF Dec 20, 7:48 AM
- main 08f7729c. Race copy 4991d31d (does not hold the restock reach fix yet). Runs out: 1704 (mountain-portal 3x1, running), 1714 (why: river pocket, 1691 lane 1), 1716 (why: no stairs up, 1689 lane 1), 1717 (probe issue-overland-filler 2b482f9d).
- At 1717 green: merge issue-overland-filler into the copy (grep conflict markers).
- Next fixes from the why probes: the river pocket (act, not only note); Home's stairs up from a cave ledge at y -30.
- Also open: 1691 lane 0's fix with err 61 after a lost eye; corridor walk with no way (1691 lane 2).

## HANDOFF Dec 20, 7:50 AM
- main 08f7729c. Race copy 4991d31d. Runs out: 1704 (mountain-portal 3x1), 1716 (why: 1689 lane 1 no stairs up), 1717 (probe issue-overland-filler 2b482f9d, restock reach), 1719 (probe issue-overland-wet-plants 31f7e004).
- At 1717 and 1719 green: merge both into the copy (grep conflict markers), set wet_plants = true on the copy only, then a jungle race 3x1 (cap 72000 minutes 85) when jobs fit.

## HANDOFF Dec 20, 7:53 AM
- main 08f7729c. Race copy 4991d31d. Runs out: 1704 (mountain-portal 3x1), 1717 (probe issue-overland-filler 2b482f9d), 1719 (probe issue-overland-wet-plants 31f7e004).
- At 1717 and 1719 green: merge both into the copy, wet_plants = true on the copy only, jungle race 3x1.
- Queued fix (not written): stairs direct step from an edge (why 1716; stairs.rs near "the walk from ... failed", `direct` is only used with a route).

## HANDOFF Dec 20, 8:00 AM
- main 08f7729c. Race copy 897b5607 (wet_plants on). Runs out: 1704 (mountain-portal 3x1), 1717 (probe issue-overland-filler 2b482f9d), 1721 (jungle 3x1 on the copy).
- At 1717 green: merge issue-overland-filler into the copy. Queued fix: stairs direct step from an edge (why 1716).

## HANDOFF Dec 20, 8:03 AM
- main 08f7729c. Race copy e9733912 (wet_plants on, restock reach, leg left, left kept). Runs out: 1704 (mountain-portal 3x1, running), 1721 (jungle 3x1, run 50641114749, running 897b5607: no restock reach fix), 1723 (probe issue-stairs-edge-step d1b9070a).
- At 1723 green: merge into the copy with stairs_edge_step = true in the copy's goals.toml only; next mountain-portal race counts "a step steered straight from an edge".
- Toward main, each needing CI and a race count: issue-stronghold-left-kept 714456c7, issue-overland-filler 2b482f9d, issue-overland-wet-plants 31f7e004, issue-eyes-roof 568d4008, issue-overland-pocket d18886d8.

## HANDOFF Dec 20, 8:28 AM
- main 08f7729c. Race copy 4c83c5d1 (edge step on, wet_plants on, restock reach, leg left, left kept). Runs out: 1704 (mountain-portal 3x1, copy 4991d31d), 1721 (jungle 3x1, copy 897b5607), 1728 (mountain-portal 2x1, queued; check head_sha when read).
- Next when read: branches toward main with their counts (each its own CI, off): left-kept 714456c7, filler 2b482f9d, wet-plants 31f7e004, edge-step d1b9070a, eyes-roof 568d4008, pocket d18886d8.

## HANDOFF Dec 20, 8:49 AM
- main 08f7729c. Race copy 4c83c5d1. Runs out: 1721 (jungle 3x1, copy 897b5607, no reach fix: expect the same restock stalls), 1728 (mountain-portal 2x1, run 50644162901, has the reach fix).
- 1704 read: 3 of 3 ended on the restock's out-of-reach dig (fixed in 2b482f9d). Read 1728 for "overland filler restock over" counts and no "failed: Refused" runs.

## HANDOFF Dec 20, 9:01 AM
- main 08f7729c. Race copy 4c83c5d1. Runs out: 1721 (jungle 3x1, copy 897b5607), 1728 (mountain-portal 2x1, copy 4c83c5d1), 1736 (CI issue-eyes-roof 96c948fd).
- At 1736 green: open the PR from agents/lead/pr-issue-eyes-roof.md, ready.txt, director/verified.txt `issue-eyes-roof 96c948fd`, merge.
- Rods leg, next local read: the 8 "no progress in idle" bots at iron_kit > nether in sprint 50622495641 (does the shield kit's time or the food look strand them), and the 11 bots with no kit task.

## HANDOFF Dec 20, 9:25 AM
- main 08f7729c. Race copy 4c83c5d1. Runs out: 1728 (mountain-portal 2x1, copy 4c83c5d1), 1736 (CI issue-eyes-roof 96c948fd), 1737 and 1738 (probes issue-stronghold-left-kept, head 23caabfc).
- At 1738 green: merge issue-stronghold-left-kept into the copy, set search_down = 8 in the copy's goals.toml only, jungle race 3x1 (cap 72000 minutes 85). Count: "steps down to y", "stairs stalled at", portal room notes, stronghold passes.
- At 1736 green: PR for issue-eyes-roof (body drafted), ready.txt, verified.txt, merge.
- Rods leg next local read: the 8 idle bots at iron_kit > nether in sprint 50622495641.

## HANDOFF Dec 20, 9:28 AM
- main ddba926e (PR #519 merged). Race copy 4c83c5d1. Runs out: 1728 (mountain-portal 2x1), 1737 and 1738 (probes issue-stronghold-left-kept 23caabfc).
- At 1738 green: merge left-kept into the copy with search_down = 8 there only; jungle race 3x1.
- Next toward main (each its own CI, off): left-kept 23caabfc after its race, filler 2b482f9d, wet-plants 31f7e004, edge-step d1b9070a, pocket d18886d8.

## HANDOFF Dec 20, 9:39 AM
- main ddba926e. Race copy 64be9d9b (search_down 8, stalled stairs, edge step, wet_plants, restock reach, leg left, left kept). Runs out: 1728 (mountain-portal 2x1, copy 4c83c5d1), 1743 (jungle 3x1, queued; check head_sha when read).
- Next toward main (each its own CI, off): left-kept 23caabfc after 1743, filler 2b482f9d, wet-plants 31f7e004 (1721: 3 of 3 arrived), edge-step d1b9070a, pocket d18886d8. Each needs main ddba926e merged in first.
- Rods leg next local read: the 8 idle bots at iron_kit > nether in sprint 50622495641.

## HANDOFF Dec 20, 9:40 AM
- main ddba926e. Race copy 64be9d9b. Runs out: 1728 (mountain-portal 2x1), 1743 (jungle 3x1, queued).
- Rods leg: the 32 stops at iron_kit > nether are read (journal). Next: why rs-l04-b01 (sprint 50622495641 lane 4) chose nothing from tick 100,640 with the kit held: read the planner's idle path for kit_done bots in crates/plan/src/lib.rs ("chosen before the reserve gate idle"); a why probe on that bot at tick 101,000 if the code does not say.

## HANDOFF Dec 20, 9:41 AM
- main ddba926e. Race copy 64be9d9b. Runs out: 1728 (mountain-portal 2x1), 1743 (jungle 3x1).
- Rods leg next: the dead idle after "nether kit held" on the surface (rs-l04-b01, sprint 50622495641 lane 4, from tick 100,640): read lib.rs near "chosen before the reserve gate" and the cast's site choice; a why probe on that bot at tick 101,000 if needed (`gh run download 50622495641 -n race-50622495641-lane-4`).

## HANDOFF Dec 20, 10:02 AM
- main ddba926e. Race copy 64be9d9b. Runs out: 1728 (mountain-portal 2x1), 1743 (jungle 3x1, run 50652761986), 1750 (CI issue-overland-wet-plants c56c0e52), 1752 (probe issue-portal-way-back 6ace72c5).
- At 1750 green: PR from agents/lead/pr-issue-overland-wet-plants.md, ready.txt, verified.txt `issue-overland-wet-plants c56c0e52`, merge.
- Rods leg: portal_back written (off); its race needs a prewall snapshot start (asked in ask.txt). Next read on that leg: the food stock before the descent (3 of 8 idle bots starving underground).

## HANDOFF Dec 20, 10:09 AM
- main ddba926e. Race copy a2006ea4. Runs out: 1743 (jungle 3x1, copy 64be9d9b), 1750 (CI issue-overland-wet-plants c56c0e52), 1752 (probe issue-portal-way-back 6ace72c5), 1754 (mountain-portal 3x1, copy a2006ea4).
- To do on issue-overland-filler before its CI: the dirt keep row (keep.toml, when stronghold_aim, to filler_to) so the restock's dirt is not dropped.

## HANDOFF Dec 20, 10:16 AM
- main ddba926e. Race copy a2006ea4 (its dirt keep row is dead, see journal). Runs out: 1743 (jungle 3x1), 1750 (CI issue-overland-wet-plants c56c0e52), 1754 (mountain-portal 3x1), 1756 (probe issue-overland-filler 0a61c70d).
- At 1756 green: on the copy delete the "RACE COPY ... dirt" row in config/keep.toml, merge issue-overland-filler in (grep conflict markers), next race counts dirt drops against restock digs.
- issue-portal-way-back 6ace72c5: probe green; waits on the manager (prewall snapshot start).

## HANDOFF Dec 20, 10:26 AM
- main e17c1caf (PR #523 merged). Race copy a2006ea4. Runs out: 1743 (jungle 3x1), 1754 (mountain-portal 3x1), 1756 (probe issue-overland-filler 0a61c70d).
- Next toward main (each: merge main e17c1caf in, CI, off): left-kept 23caabfc (after 1743), filler 0a61c70d (after 1756 and a race), edge-step d1b9070a, pocket d18886d8, portal-way-back 6ace72c5 (waits on a snapshot start).

## HANDOFF Dec 20, 10:42 AM
- main e17c1caf. Race copy 5395f9a7 (the restock's dirt kept by the filler_restock context). Runs out: 1743 (jungle 3x1, copy 64be9d9b), 1754 (mountain-portal 3x1, copy a2006ea4), 1759 (jungle 2x1, copy 5395f9a7; check head_sha when read).
- Next toward main (each: merge main e17c1caf in, CI, off): left-kept 23caabfc (after 1743), filler 0a61c70d (after 1759), edge-step d1b9070a, pocket d18886d8, portal-way-back 6ace72c5 (waits on the manager's answer in ask.txt).
- Rods leg next local read: the food stock before the descent (3 of 8 idle bots starving underground in sprint 50622495641).

## HANDOFF Dec 20, 11:01 AM
- main e17c1caf. Race copy 5395f9a7. Runs out: 1754 (mountain-portal 3x1, copy a2006ea4), 1759 (jungle 2x1, cap 72000), 1762 (jungle 3x1, cap 96000). 1743 is read (its finish message may still come: nothing more to do on it).
- The time question for the jungle leg: arrival takes 45,000 to 53,000 of 72,000. Where it goes (the night in Home's hut to about 19,000, the throws, 1,450 blocks of legs) is the next read if 1762 shows the search finishing after 72,000.

## HANDOFF Dec 20, 11:06 AM
- main e17c1caf. Race copy 5395f9a7. Runs out: 1754 (mountain-portal 3x1), 1759 (jungle 2x1), 1762 (jungle 3x1 at cap 96000), 1765 (probe issue-overland-night-push 1b651888).
- At 1765 green: merge into the copy with night_push = 192.0 there only; the next jungle race counts "no hut tonight" notes and arrival ticks (44,820 to 52,800 now).
- Next read: Home's climb (13,700 ticks from y -51 to the surface on the jungle snapshot).

## HANDOFF Dec 20, 11:15 AM
- main e17c1caf. Race copy 98f8190b (night_push 192 + everything before). Runs out: 1754 (mountain-portal 3x1, copy a2006ea4), 1759 (jungle 2x1, copy 5395f9a7), 1762 (jungle 3x1 at cap 96000, copy 5395f9a7), 1767 (jungle 2x1, copy 98f8190b; check head_sha when read). 13 jobs: nothing more before one finishes; the sprint is at 1 PM.
- Next read (local): Home's climb, 13,700 ticks from y -51 to the surface on the jungle snapshot.

## HANDOFF Dec 20, 11:57 AM
- main e17c1caf. Race copy 98f8190b. Runs out: 1759 (jungle 2x1, copy 5395f9a7, finishing), 1762 (jungle 3x1 at cap 96000), 1767 (jungle 2x1, night push). 1754 read.
- Mountain-portal next (data first): read OverlandRules hold_near and the progress turn in crates/plan/src/overland.rs ("the fix came N nearer in 1200 walking ticks (under 32)"); candidate: a tighter hold inside ~512 of the fix. Then lane 2's start country (286 walks refused).
- Keep under 13 jobs through the 1 PM sprint.

## HANDOFF Dec 20, 12:01 PM
- main e17c1caf. Race copy 98f8190b. Runs out: 1762 (jungle 3x1 at cap 96000), 1767 (jungle 2x1, night push), 1776 (CI issue-overland-filler 3162e96c). 15 jobs until CI ends: nothing more before then; the sprint is at 1 PM.
- At 1776 green: PR from agents/lead/pr-issue-overland-filler.md, ready.txt, verified.txt `issue-overland-filler 3162e96c`, merge.
- Merges: one command a step (merge, read the result, then push, then request).

## HANDOFF Dec 20, 12:05 PM
- Out: races 1762 (jungle 3x1 cap 96000, copy 5395f9a7), 1767 (jungle 2x1, copy 98f8190b, night_push count); CI 1776 (issue-overland-filler 3162e96c, run 50667114081); probe 1778 (issue-overland-hold-near e3533330, hold_share off).
- At 1776 green: PR from agents/lead/pr-issue-overland-filler.md, ready.txt, director/verified.txt, merge.
- At 1778 green: merge issue-overland-hold-near into the copy issue-stronghold-practice-on with hold_share = 0.5, race mountain-portal 3x1 cap 96000; count turns dropped by the hold and the ticks from 512 off to arrival (1754 lane 0: about 49,000).
- Then: lane 2's start country on mountain-portal (286 walks refused).

## HANDOFF Dec 20, 12:31 PM
- Out: races 1762 (jungle cap 96000, copy 5395f9a7), 1767 (jungle, copy 98f8190b, night_push), 1783 (mountain-portal 3x1 cap 96000, copy b7470160, hold_share 0.5); CI 1776 (issue-overland-filler 3162e96c, run 50667114081).
- At 1776 green: PR from agents/lead/pr-issue-overland-filler.md, ready.txt, director/verified.txt, merge.
- 1783: if the build fails it is the b7470160 merge (uncompiled); fix and re-request.
- Next local read while they run: mountain-portal lane 2's start country (1754: 286 walks refused, 245 "no tunnel route").

## HANDOFF Dec 20, 12:34 PM
- Out: races 1762 (jungle cap 96000, copy 5395f9a7), 1767 (jungle, copy 98f8190b, night_push), 1783 (mountain-portal 3x1 cap 96000, copy b7470160, hold_share 0.5); CI 1776 (issue-overland-filler 3162e96c, run 50667114081); probe 1784 (issue-overland-bridge-air 7d6f8e8d).
- At 1776 green: PR from agents/lead/pr-issue-overland-filler.md, ready.txt, director/verified.txt, merge.
- At 1784 green: merge issue-overland-bridge-air into the copy with bridge_air_drop = 3, race mountain-portal 3x1 cap 96000 (after 1783 is read, so the two changes are judged apart if runners allow; else together). Count "bridge block laid at" by height, filler at each leg, legs refused "too few blocks", arrivals.
- Next change to write (cause 2 of 1754 lane 2): a leg refused "a pocket: out of ground where it stands" while the feet are in water must not add a turn (118 turns in 500 ticks at (-6, 62, -724)).

## HANDOFF Dec 20, 12:36 PM
- Out: race 1767 (jungle, copy 98f8190b, night_push), race 1783 (mountain-portal 3x1 cap 96000, copy b7470160, hold_share 0.5), CI 1776 (issue-overland-filler 3162e96c, run 50667114081, running), probes 1784 (issue-overland-bridge-air 7d6f8e8d) and 1786 (issue-overland-afloat-turn a26eba0a).
- 1762 is read and journalled (its message will still come: nothing more to do on it).
- At 1776 green: PR from agents/lead/pr-issue-overland-filler.md, ready.txt, director/verified.txt, merge.
- At 1784 and 1786 green: merge both into the copy issue-stronghold-practice-on (bridge_air_drop = 3, afloat_no_turn = true), one command a step, no markers; race mountain-portal 3x1 cap 96000 and jungle 2x1. Count: "bridge block laid at" by height, "overland: no turn while afloat", the turn at the first leg after the water, filler at each leg, arrivals.
- Not fixed yet: the eye throw's wait with no end once its 12 walks are spent under trees (1762 lane 0, 24,000 ticks); the search inside the stronghold's level (1762 lane 1: 24,000 ticks at the level, 50 corridor walks with no way, 72 walls left).

## HANDOFF Dec 20, 12:49 PM
- main = e21f3c7e (PR #524, filler restock off).
- Out: race 1767 (jungle, copy 98f8190b, night_push), race 1783 (mountain-portal 3x1 cap 96000, copy b7470160, hold_share 0.5), probes 1784 (issue-overland-bridge-air 7d6f8e8d) and 1786 (issue-overland-afloat-turn a26eba0a).
- At 1784 and 1786 green: merge both into the copy (bridge_air_drop = 3, afloat_no_turn = true), one command a step, no markers; race mountain-portal 3x1 cap 96000 and jungle 2x1. Counts as in the 12:3x PM handoff.
- Not fixed yet: the eye throw's endless wait once its walks are spent under trees (1762 lane 0); the search inside the stronghold's level (1762 lane 1).

## HANDOFF Dec 20, 12:54 PM
- main = e21f3c7e.
- Out: race 1783 (mountain-portal 3x1 cap 96000, copy b7470160, hold_share 0.5); probes 1784 (issue-overland-bridge-air 7d6f8e8d), 1786 (issue-overland-afloat-turn a26eba0a), 1790 (issue-eyes-sky-wait 648c3658).
- At the three probes green: merge all three into the copy issue-stronghold-practice-on (bridge_air_drop = 3, afloat_no_turn = true, sky_wait_max = 1200), one command a step, no markers; race jungle 3x1 and mountain-portal 3x1 (cap 96000). Counts: "bridge block laid at" by height, "overland: no turn while afloat", "under cover, the wait for open sky is over" and whether that throw gives a line, arrivals.
- night_push: flat on 1 bot (1767 lane 0); one more jungle count, then drop.
- Not fixed yet: the search inside the stronghold's level (1762 lane 1).

## HANDOFF Dec 20, 12:56 PM
- main = e21f3c7e. Copy issue-stronghold-practice-on = e3f09e91 (bridge_air_drop 3, afloat_no_turn true, sky_wait_max 1200, hold_share 0.5, night_push 192 and the earlier switches).
- Out: race 1783 (mountain-portal 3x1 cap 96000, copy b7470160: hold_share only); probes 1790 (issue-eyes-sky-wait 648c3658), 1793 (the copy e3f09e91). Messages for 1784 and 1786 (both green, already acted on) are still to come.
- At 1793 green (and 1790 green): race the copy: jungle 3x1 cap 72000 and mountain-portal 3x1 cap 96000 (6 jobs; under 13 with the sprint). Counts: "bridge block laid at" by height, "overland: no turn while afloat", "under cover, the wait for open sky is over" and whether that throw gives a line, arrivals, levels.
- 1793 red: fix the merge on the copy, push, probe again.
- night_push: flat on 1 bot (1767 lane 0); one more jungle count, then drop.
- Not fixed yet: the search inside the stronghold's level (1762 lane 1).

## HANDOFF Dec 20, 1:01 PM
- main = e21f3c7e. Copy issue-stronghold-practice-on = b1244dce (e3f09e91 + wall_breaks 24).
- Out: race 1783 (mountain-portal 3x1 cap 96000, copy b7470160: hold_share only); probes 1790 (issue-eyes-sky-wait 648c3658), 1793 (the copy, runs its head at start: b1244dce).
- At 1793 green (and 1790 green): race the copy: jungle 3x1 cap 72000 and mountain-portal 3x1 cap 96000. Counts: "bridge block laid at" by height, "overland: no turn while afloat", "under cover, the wait for open sky is over" (and whether that throw gives a line), "stronghold wall broken" (and columns), corridor walks, arrivals, levels.
- 1793 red: fix the merge on the copy, push, probe again.
- night_push: flat on 1 bot; one more jungle count, then drop.

## HANDOFF Dec 20, 1:28 PM
- main = e21f3c7e. Copy issue-stronghold-practice-on = b1244dce.
- Out: races 1783 (mountain-portal, copy b7470160: hold_share only), 1797 (jungle 3x1 cap 72000, copy b1244dce), 1798 (mountain-portal 3x1 cap 96000, copy b1244dce).
- Counts for 1797/1798: "bridge block laid at" by height, "overland: no turn while afloat", "under cover, the wait for open sky is over" (and whether that throw gives a line), "stronghold wall broken" (and columns), corridor walks, arrivals, levels, "no hut tonight".
- Branches green on probes, off, waiting on a race count before CI: issue-overland-bridge-air 7d6f8e8d, issue-overland-afloat-turn a26eba0a, issue-eyes-sky-wait 648c3658, issue-overland-hold-near e3533330 (all need main e21f3c7e merged in before CI).
- A probe on the copy fails 2 keep tests by design (its keep.toml numbers): read clippy's result only.

## HANDOFF Dec 20, 2:01 PM
- main = e21f3c7e. Copy issue-stronghold-practice-on = b1244dce.
- Out: races 1783 (mountain-portal, copy b7470160: hold_share only), 1797 (jungle 3x1, copy b1244dce), 1798 (mountain-portal 3x1 cap 96000, copy b1244dce), 1804 (main, 4 lone bots from spawn, seed fresh-133717247670192304, cap 60000: food). 12 jobs.
- 1804: per bot the case's "food: gained" line and hungry rows, the stage reached, "food look over" notes; compare with sprint 50622495641 lane 3 (6 of 14 hungry over 40% of rows, 5 gained none).
- Counts for 1797/1798 as in the 1:2x PM handoff.
- Branches green on probes, off, waiting on a race count before CI: issue-overland-bridge-air 7d6f8e8d, issue-overland-afloat-turn a26eba0a, issue-eyes-sky-wait 648c3658, issue-overland-hold-near e3533330 (each needs main e21f3c7e merged in before CI).

## HANDOFF Dec 20, 2:17 PM
- main = e21f3c7e. Copy issue-stronghold-practice-on = b1244dce.
- Out: races 1797 (jungle 3x1, copy b1244dce), 1798 (mountain-portal 3x1 cap 96000, copy b1244dce), 1804 (main, 4 lone bots from spawn, seed fresh-133717247670192304, cap 60000: food); probes 1806 (issue-overland-restock-mark b16b1eff), 1810 (issue-arrival-shaft-sky 5e7d1ab5; 1808 was red on a missing initializer). 12 jobs.
- At 1806 and 1808 green: merge both into the copy (shaft_sky_rises = 4), push; they ride in the next copy races after 1797/1798 are read. restock-mark is a plain fix to merged code: main merged in is not needed (it is off e21f3c7e): CI via run-request ci.yml issue-overland-restock-mark --priority merge-ci, then PR and merge.
- 1797/1798 counts as before; in 1798 also read whether a restock's dig was cut by a turn (this copy has not the fix) before reading hold_share.
- Branches green on probes, off, waiting on a race count before CI: issue-overland-bridge-air 7d6f8e8d, issue-overland-afloat-turn a26eba0a, issue-eyes-sky-wait 648c3658, issue-overland-hold-near e3533330.
- Time sinks seen and not touched: three night huts of about 11,900 ticks a run on mountain-portal; restocks before every leg with filler_min 104.

## HANDOFF Dec 20, 2:37 PM
- main = e21f3c7e. Copy issue-stronghold-practice-on = 24155f8f (b1244dce + restock-mark).
- Out: races 1797 (jungle 3x1, ran b1244dce), 1798 (mountain-portal 3x1 cap 96000, ran b1244dce), 1804 (main, 4 lone bots from spawn, seed fresh-133717247670192304, cap 60000: food); probe 1810 (issue-arrival-shaft-sky 5e7d1ab5). 11 jobs.
- When a race ends (jobs free): run-request ci.yml issue-overland-restock-mark --priority merge-ci; green: PR (body to agents/lead/pr-issue-overland-restock-mark.md), ready.txt, director/verified.txt, merge.
- At 1810 green: merge issue-arrival-shaft-sky into the copy with shaft_sky_rises = 4.
- 1797/1798 counts as before; in 1798 check for turns that cut a restock's dig before reading hold_share.
- Branches green on probes, off, waiting on a race count before CI: issue-overland-bridge-air 7d6f8e8d, issue-overland-afloat-turn a26eba0a, issue-eyes-sky-wait 648c3658, issue-overland-hold-near e3533330.

## HANDOFF Dec 20, 2:43 PM
- main = e21f3c7e. Copy issue-stronghold-practice-on = 7f20d27b (b1244dce + restock-mark + shaft_sky_rises 4).
- Out: races 1797 (jungle 3x1, ran b1244dce), 1798 (mountain-portal 3x1 cap 96000, ran b1244dce), 1804 (main, 4 lone bots from spawn, seed fresh-133717247670192304, cap 60000: food). 10 jobs.
- When a race ends (jobs free): run-request ci.yml issue-overland-restock-mark --priority merge-ci; green: PR (body to agents/lead/pr-issue-overland-restock-mark.md), ready.txt, director/verified.txt, merge.
- After 1797/1798 are read: the next copy races on 7f20d27b (mountain-portal first: count "arrival: shaft over ... out: the sky over the head since", turns that cut a restock's dig (should be 0), then hold_share).
- Branches green on probes, off, waiting on a race count before CI: issue-overland-bridge-air 7d6f8e8d, issue-overland-afloat-turn a26eba0a, issue-eyes-sky-wait 648c3658, issue-overland-hold-near e3533330, issue-arrival-shaft-sky 5e7d1ab5.

## HANDOFF Dec 20, 3:23 PM
- main = e21f3c7e. Copy issue-stronghold-practice-on = 7f20d27b. OFF arm branch issue-stronghold-practice-wall4 = e4da0b80 (same, wall_breaks 4; never merge).
- 1797: 2 of 3 passed overworld > stronghold and reached the portal room (wall_breaks 24).
- Out: races 1798 (mountain-portal 3x1 cap 96000, ran b1244dce), 1804 (main, lone bots from spawn, food), 1817 (pair ON arm: jungle 6x1, copy 7f20d27b). 13 jobs.
- When jobs free, in this order: (1) the OFF arm: run-request race.yml issue-stronghold-practice-wall4 ... lanes=8 jungle cap=72000 minutes=85 (8 jobs); (2) run-request ci.yml issue-overland-restock-mark --priority merge-ci.
- Pair verdict: passes overworld > stronghold an arm, "stronghold wall broken" counts, ticks from the level to the frame. ON better: wall_breaks 24 goes to main with corridor_walks and the level switches it needs (decide which of search_floor / corridor_walks / search_down go on with it; they were proven together).
- Branches green on probes, off, waiting on counts: issue-overland-bridge-air 7d6f8e8d, issue-overland-afloat-turn a26eba0a (0 firings in 1797), issue-eyes-sky-wait 648c3658 (0 firings), issue-overland-hold-near e3533330, issue-arrival-shaft-sky 5e7d1ab5, issue-overland-night-push 1b651888 (2 of 3 bots with no hut in 1797).

## HANDOFF Dec 20, 3:43 PM
- main = e21f3c7e. Copy issue-stronghold-practice-on = 7f20d27b. OFF arm issue-stronghold-practice-wall4 = e4da0b80.
- 1797 (jungle): 2 of 3 passed; 1798 (mountain-portal): 1 of 3 passed. Both worlds now have a bot in the portal room from a level picked off bricks.
- Out: races 1804 (main, lone bots from spawn, food), 1817 (pair ON: jungle 6x1, copy 7f20d27b), 1821 (pair OFF first half: jungle 4x1, e4da0b80). 13 jobs.
- When jobs free, in order: (1) OFF arm second half: same request as 1821 (4 lanes); (2) run-request ci.yml issue-overland-restock-mark --priority merge-ci; (3) mountain-portal 3x1 cap 96000 on copy 7f20d27b (restock-mark, shaft_sky_rises).
- Pair verdict: passes overworld > stronghold an arm (ON has 2 of 3 from 1797 on b1244dce), wall breaks, ticks level to frame.
- 1798 lane 1 read (journal): why probe 1825 out for the stall at (-511, 14, -2404), tick 61,200.
- Toward main after counts: bridge-air 7d6f8e8d (counted on mountain-portal in 1798: no pier), night-push 1b651888 (2 of 3 no hut in 1797), hold-near e3533330, shaft-sky 5e7d1ab5, afloat-turn a26eba0a and sky-wait 648c3658 (0 firings so far).

## HANDOFF Dec 20, 4:01 PM
- As the 3:4x PM handoff, plus: probe 1825 (why, 1798 lane 1 at 61,200) out. Output: gh run download <run> -R BridgerB/ruststeve -D <dir> -> probe-<run>/probe.log. Read what blocks the stairs at (-511, 14, -2404) and the tunnel at (-511, 14, -2403); then write the change (the plain log walk's stairs up held off during the search; the stall by what the blocks show).
- Out: races 1804, 1817, 1821; probe 1825. 13 jobs.

## HANDOFF Dec 20, 4:10 PM
- main = e21f3c7e. Copy issue-stronghold-practice-on = 7f20d27b. OFF arm issue-stronghold-practice-wall4 = e4da0b80.
- Out: races 1804 (main, lone bots from spawn, food), 1817 (pair ON: jungle 6x1), 1821 (pair OFF first half: jungle 4x1); probe 1828 (issue-stronghold-left-kept 372a776e: search_sidestep, off). 12 jobs.
- At 1828 green: merge issue-stronghold-left-kept into the copy with search_sidestep = 12 (after 1817 has started: a queued race runs the head at its start, and the pair's arms must stay the same head but for wall_breaks; check 1817's head_sha first).
- When jobs free, in order: (1) OFF arm second half (4 lanes, same as 1821); (2) run-request ci.yml issue-overland-restock-mark --priority merge-ci; (3) mountain-portal 3x1 cap 96000 on the copy.
- Pair verdict and the branch list: as the 3:4x PM handoff.

## HANDOFF Dec 20, 4:29 PM
- 1804 read (JOURNAL): 4 lone bots from spawn on fresh-133717247670192304 all held food; the food stock row is dropped for rods_7. Next for that leg: count in the sprint's bots (a) "furnace left behind" loops (39 furnaces on 1804 lane 2), (b) "no scoop routes ... stands round them unreachable or blind" and scoop NoWay, (c) pickaxes broken on "stairs up toward the log".
- Out: 1817 (pair ON, jungle 6x1, copy 7f20d27b) and 1821 (pair OFF first 4, wall4 e4da0b80), both queued: 10 jobs held. The copy stays 7f20d27b until both have started.
- ci.yml holds 8 jobs (1832 asked and cancelled: 18 with the pair while the sprint runs). Order when jobs free: (1) once 1817 has finished (4 held): run-request ci.yml issue-overland-restock-mark --priority merge-ci, then PR, ready.txt, verified.txt, merge; (2) OFF arm second half (same as 1821); (3) mountain-portal 3x1 cap 96000 on the copy.
- After 1817 and 1821 have started: merge issue-stronghold-left-kept 372a776e into the copy with search_sidestep = 12.

## HANDOFF Dec 20, 5:05 PM
- Rods leg: the food stock row is live again (JOURNAL 5:05 PM): cast first sends bots down with 0 food. issue-cast-first-food 282cc912 (off), probe 1837 out. On green: a race copy issue-cast-first-food-on (the branch + cast_food = 36), then the pair from spawn, 4x1 an arm twice (8 an arm), seed fresh-133717247670192304 and one more, cap 60000, minutes 70: ON = the copy, OFF = main. Count: "cast first: food before the descent", "the food look is over" (food held), "into the Nether short of food" provisions, bots in the Nether, rest notes.
- Stronghold: pair arms running: 1817 (run 50695237505, ON, 7f20d27b) and 1821 (run 50697594882, OFF first 4). Copy now c2bd1efc (sidestep 12), probe 1836 out (2 keep tests fail by design; read clippy).
- Jobs: 10 held by the pair + 2 probes. ci.yml is 8 jobs: restock-mark's CI after 1817 finishes; then OFF arm second half; then mountain-portal 3x1 cap 96000 on copy c2bd1efc.

## HANDOFF Dec 20, 5:21 PM
- Rods leg: probe 1837 green. ON copy issue-cast-first-food-on 6e892cd0 (cast_food 36). Out: 1840 (3x1 from spawn, seed fresh-133717247670192304, cap 60000). OFF so far = 1804 (main, 4 bots). If the look fires and bots still reach the Nether: 5 more ON and 4 more OFF (a second seed too) for 8 an arm.
- Stronghold: pair 1817 (ON) / 1821 (OFF first 4) running. Copy c2bd1efc fit to race (probe 1836).
- Jobs: 13 held. After 1817 finishes: restock-mark CI (8 jobs), OFF arm second half, mountain-portal 3x1 cap 96000 on c2bd1efc.

## HANDOFF Dec 20, 5:59 PM
- Stronghold pair: ON arm read: 1817 1 of 6 (7f20d27b), with 1797 3 of 9. OFF arm: 1821 running, 1847 queued (4 + 4 on e4da0b80). Verdict when both are read: passes, "wall left" counts, ticks level to frame.
- New cause from 1817 lanes 2, 5: arrived with worn wooden pickaxes, no wood, no stone pickaxe made: one stood 18,000 ticks, one dug by hand. Read the "stronghold pickaxes" rows (stronghold.rs) and what the snapshot bot holds before changing anything.
- Rods: 1840 out (cast-first food ON, 3 lone bots).
- Jobs 11. When 1821 finishes: run-request ci.yml issue-overland-restock-mark --priority merge-ci (8 jobs). Then mountain-portal 3x1 cap 96000 on copy c2bd1efc.

## HANDOFF Dec 20, 6:04 PM
- Stronghold: new branch issue-reserve-full-pack d1aa250a (off), probe 1850 out. On green: merge into copy issue-stronghold-practice-on (now c2bd1efc) with [tool_reserve] full_spill = true, probe the copy, then jungle 4x1 cap 72000 + mountain-portal 3x1 cap 96000 on it. Count "tool reserve step", "stone pickaxe made", "a full pack, a stack dropped".
- Pair (wall_breaks): ON read (3 of 9). OFF: 1821 running, 1847 queued.
- Rods: 1840 running (cast-first food ON). CI 1848 queued for restock-mark (PR on green).

## HANDOFF Dec 20, 6:15 PM
- main 8b90ff2b (PR #525 restock-mark merged). Branches off e21f3c7e need main merged in before their CI.
- Out: 1847 (pair OFF second half, queued), 1840 (cast-first food ON, running), 1850 (probe, reserve full-pack).
- Next: on 1850 green, merge issue-reserve-full-pack into the copy (c2bd1efc) with full_spill = true, probe, then mountain-portal 3x1 cap 96000 (also owes the restock-mark count) and jungle 4x1 cap 72000 on it.

## HANDOFF Dec 20, 6:16 PM
- Copy a26ac11b (sidestep 12, full_spill true). Out: 1854 (probe on it), 1855 (mountain-portal 3x1 cap 96000), 1847 (pair OFF second half, running), 1840 (cast-first food ON, running). 11 jobs.
- If 1854 is a compile break: tools/run-mine cancel 1855, fix, probe again. Expected failures on the copy: 2 keep tests + the reserve defaults test.
- Then: jungle 4x1 cap 72000 on the copy when jobs free (13 bound from the 9 PM sprint).

## HANDOFF Dec 20, 6:26 PM
- Copy a26ac11b builds (probe 1854). Out: 1855 (mountain-portal 3x1 cap 96000), 1857 (jungle 3x1 cap 72000), both on the copy; 1847 (pair OFF second half); 1840 (cast-first food ON). 13 jobs.
- Read each as it lands (counts listed in the JOURNAL entries that requested them).

## HANDOFF Dec 20, 6:55 PM
- Rods: 1840 read: the cast-first food look fires and fills the pack (5,700 ticks each); no Nether by cap 60000 on either arm's terms. Out: 1863 (ON, cap 96000, 3x1 from spawn). Then OFF (main) 3x1 or 4x1 at cap 96000 same seed. Mend owed on issue-cast-first-food: no look when the pack is within a few points of the floor (34 of 36 went hunting).
- New cause seen 3 times (rods leg): a bot boxed beside water / falling blocks standing to no-progress ("boxed at ... after 0 level steps"). Not read.
- Stronghold out: 1855 (mountain-portal), 1857 (jungle) on copy a26ac11b; 1847 (pair OFF second half).

## HANDOFF Dec 20, 7:02 PM
- New (off): issue-relocate-pit 8dc4de11 (pit_stairs_up), probe 1864 out. On green: merge into the rods copy issue-cast-first-food-on with pit_stairs_up = true (after 1863 has started: check its head_sha is 6e892cd0 first).
- Out: 1855 (mountain-portal, copy a26ac11b), 1857 (jungle, copy), 1847 (pair OFF second half), 1863 (cast-first food ON cap 96000), 1864 (probe).

## HANDOFF Dec 20, 7:13 PM
- Rods copy issue-cast-first-food-on 32f5311c (cast_food 36, pit_stairs_up true), probe 1867 out. 1863 runs the older 6e892cd0 (cast_food only), cap 96000.
- Owed when jobs free: OFF arm from spawn on main, seed fresh-133717247670192304, cap 96000, minutes 100, 3 or 4 lanes.
- Stronghold out: 1855 (mountain-portal), 1857 (jungle) on copy a26ac11b; 1847 (pair OFF second half).
- Note for merges: resolve-both.ts can drop a closing brace when both sides add a function at one anchor; cargo fmt --all catches it.

## HANDOFF Dec 20, 7:23 PM
- Pair verdict (JOURNAL 7:23 PM): wall_breaks 24 better than 4 on the copy (3 of 9 against 0 of 8); kept on the copy; to main only as part of the stronghold set (level from bricks + corridor walks + wall breaks), copy against main on jungle and mountain-portal. issue-stronghold-practice-wall4 is done with (leave the branch).
- Out: 1855 (mountain-portal, copy a26ac11b), 1857 (jungle, copy), 1863 (rods ON cap 96000, 6e892cd0), 1871 (rods OFF cap 96000, main), 1867 (probe, rods copy 32f5311c). 13 jobs.

## HANDOFF Dec 20, 7:44 PM
- Stronghold: 1857 read (0 of 3, late arrivals). full_spill counted: 1 firing, pickaxe made. New cause: the climb reserve holds the search's digs under the fix. issue-reserve-search-descent 5745eb59 (off), probe 1877 out. On green: merge into copy (a26ac11b) with search_digs = 131 (after 1855 finishes or check it started: it did, on a26ac11b), probe, jungle 3x1 + mountain-portal 3x1.
- Count in old races when there is time: "tool reserve: climb out for wood" after "overland arrived at the fix" (how many of the 35 jungle bots were held this way).
- Out: 1855 (mountain-portal, a26ac11b), 1863 (rods ON), 1871 (rods OFF), 1877 (probe).

## HANDOFF Dec 20, 7:57 PM
- Copy 9fe03ee8 (search_digs 131 + full_spill + sidestep 12 + wall_breaks 24). Out: 1880 (probe on it), 1881 (jungle 3x1), 1855 (mountain-portal on a26ac11b), 1863 (rods ON), 1871 (rods OFF). 13 jobs.
- If 1880 is a compile break: tools/run-mine cancel 1881, fix, probe again.

## HANDOFF Dec 20, 8:05 PM
- 1855 read: mountain-portal 1 of 3 (second pass there). restock-mark counted (0 turns over 5 restocks). Owed on issue-reserve-full-pack: a note when the full pack has nothing the spill may drop (4 silent rounds on 1855 lane 1); read why spill_kind was None there (what the keep rule's least needed stack was).
- Out: 1880 (probe, copy 9fe03ee8), 1881 (jungle 3x1 on it), 1863 (rods ON), 1871 (rods OFF). 10 jobs. Next request when the sprint allows: mountain-portal 3x1 cap 96000 on 9fe03ee8.

## HANDOFF Dec 20, 8:27 PM
- Copy d97a1cfd (search_digs 131, full_spill + note, sidestep 12, wall_breaks 24). Out: 1881 (jungle 3x1 on 9fe03ee8), 1886 (mountain-portal 3x1 on d97a1cfd), 1863 (rods ON cap 96000), 1871 (rods OFF cap 96000). 12 jobs; the 9 PM sprint brings the 13 bound.
- Then: rods pair verdict from 1863 / 1871 (Nether entries, provisions, ticks); the cast_food margin mend; the stronghold set's form for main.

## HANDOFF Dec 20, 8:49 PM
- Rods: 1863 read: no firing (bots held food). 1892 out: 14 bots in 1 lane from spawn on rods copy 32f5311c (the crowd is where packs are empty). 1871 (OFF, main, 3 lone bots) still running: read it for the cast (lava portal) failures, the largest loss for lone bots before the Nether (3 of 11 reached it).
- Stronghold: 1881 (jungle, 9fe03ee8), 1886 (mountain-portal, d97a1cfd) out.
- Jobs: 3 + 3 + 3 + 1 = 10.

## HANDOFF Dec 20, 9:01 PM
- Out: 1881 (jungle, copy 9fe03ee8), 1886 (mountain-portal, copy d97a1cfd), 1871 (rods OFF, main, 3 lone bots cap 96000), 1892 (rods copy 32f5311c, 14 bots in 1 lane), 1895 (why probe, pearls race 50555717422 lane 0). 11 jobs.
- Pearls: read in JOURNAL (9 PM entry): the provoke is missing (no line from the burrow). 1895 shows the blocks round the look-out; read the endermen's positions at 68,880 in the lane's senses beside it.
- Rods: read 1871 for the cast failures (Exposed at the water pour, scoop NoWay at the lava); 1892 for cast-first entries by food held.
- Stronghold: 1881 / 1886 counts listed in the JOURNAL entries that requested them; sidestep dropped if it never moves a bot.

## HANDOFF Dec 20, 9:07 PM
- Rods: 1871 read (JOURNAL). Lone bots cannot judge cast_food (they hold food); 1892 (14 bots, 1 lane, copy 32f5311c) is its test. New reads: surface cast "Exposed" at the first water pour (6 of 7 casts at the spawn's lava pool on seed fresh-133717247670192304): why probe 1898 out. And: 1871 lane 0 lit its portal at 69,300 and left for the nether kit's wood (never entered): read the nether-kit rows' gate after a lit portal.
- Out: 1881, 1886 (stronghold copy), 1892 (rods crowd), 1895 (pearls why), 1898 (cast why).

## HANDOFF Dec 20, 9:19 PM
- Rods, the surface cast: 1898 read (no lava in view 20 ticks before Exposed; both buckets poured inside those ticks). 1900 out (why at 20,720 and 20,760). Then read cast.rs exposed() / footprint / cast_cells and the ledger of race 50715672268 lane 2 from 20,235 to 20,720 (ops in order).
- Out: 1881, 1886 (stronghold copy), 1892 (rods crowd), 1900 (probe).

## HANDOFF Dec 20, 9:34 PM
- Rods, the surface cast: cause read (1900): the water pour's wall was spruce leaves and the water went into the leaf block; lava ran to the door, "Exposed". Fix issue-cast-dry-wall c27b66fe (off, `[survival] cast_dry_wall`), probe 1903 out. On green: merge into issue-cast-first-food-on (head 32f5311c) with cast_dry_wall = true, probe (2 cast_first tests fail there by design), then race 3x1 from spawn seed fresh-133717247670192304 cap 60000 minutes 70; count "cast: a wall that takes water" and "cast failed: Exposed" (1871: 6 of 7 casts). If 1903 fails on tests/dry_wall.rs's third test, the likely reason is the hand-built view not seeing the wall (body position / look_round), not the code.
- Out: 1881 (jungle, copy 9fe03ee8; not on the board at 9:32 PM and no message yet), 1886 (mountain-portal, copy d97a1cfd), 1892 (14 bots from spawn, rods copy 32f5311c), 1903. What to count in each: the 9:19 PM HANDOFF's list stands.
- I hold about 4 jobs; the 13-job bound is on (sprint e2).

## HANDOFF Dec 20, 9:33 PM
- 1881 read (0 of 3; search_digs works: keep it in the stronghold set; sidestep never fired: drop search_sidestep and issue-stronghold-left-kept from the set). Next stronghold step is the room after the level: why probe 1904 (1881 lane 1 at 59,880). On its result read stronghold.rs's corridor walk ("none of the nearest 3 with a route") and the wall-break rule ("stone bricks in reach, the tunnel at its end"): candidates are (a) a break only where air is seen behind or the brick is on the search's line, not every brick in reach; (b) the corridor walk trying more than the nearest 3 or digging one block to join a standing cell. Compare with the passes 1817 lane 0 and 1855 lane 1 first.
- Rods: probe 1903 (issue-cast-dry-wall c27b66fe) out; steps on green are in the 9:34 PM handoff.
- Out: 1886, 1892, 1903, 1904. About 6 jobs held.

## HANDOFF Dec 20, 9:34 PM
- 1881's message came after its read (journalled 9:4x PM). Code read done for the room step: see the journal's last entry (marks before routes; breaks not aimed). Write the change after 1904's view: branch issue-stronghold-break-toward off main (needs the copy's corridor code: check what of corridor_walk is on main first; if it is copy-only, branch off the copy's parent branch that carries it).
- Out: 1886, 1892, 1903, 1904.

## HANDOFF Dec 20, 9:46 PM
- Stronghold room step: issue-stronghold-corridor-tunnel 291a8e59 (off), probe 1905 out. On green: merge into issue-stronghold-practice-on (d97a1cfd), set corridor_tunnels = 8 in config/goals.toml there, drop nothing else, probe (2 keep tests fail by design), then race jungle 3x1 cap 72000 minutes 85 (snapshot and seed in the summary lines above). Count: "stronghold corridor tunnel", "corridor tunnel to … over", "stronghold corridor walk N to", "wall broken", passes.
- Rods: probe 1903 (issue-cast-dry-wall c27b66fe) out; steps in the 9:34 PM handoff.
- Out: 1886, 1892, 1903, 1905.

## HANDOFF Dec 20, 9:48 PM
- Rods: 1903 green. Copy issue-cast-first-food-on is 2df86667 (cast_food 36, pit_stairs_up, cast_dry_wall on). Out: probe 1906 (copy builds? 2 cast_first tests fail by design), race 1907 (3x1 from spawn, cap 60000). Cancel 1907 if 1906 breaks on compile. Counts for 1907 are in the journal's last entry.
- Stronghold: probe 1905 (corridor tunnel 291a8e59) out; steps in the handoff before this one.
- Out: 1886, 1892, 1905, 1906, 1907. About 8 jobs.

## HANDOFF Dec 20, 10:01 PM
- 1905 green, 1906 as expected: both read; their messages will come late and need no action.
- Stronghold copy is 76cc6f46 (corridor_tunnels 8, sidestep 0). Out: probe 1911 (2 keep tests fail by design), race 1912 (jungle 3x1). Cancel 1912 if 1911 breaks on compile. Counts in the journal's last entry.
- Rods: race 1907 queued on 2df86667 (dry wall on).
- Out: 1886, 1892, 1907, 1911, 1912. 9 jobs.
- Toward main when the races say so: issue-cast-dry-wall c27b66fe, issue-stronghold-corridor-tunnel 291a8e59, issue-reserve-search-descent 5745eb59, issue-reserve-full-pack fb5f8117 (each off; each needs main merged in and CI).

## HANDOFF Dec 20, 10:09 PM
- 1886 read (1 of 3; journal). Out: 1892 (rods, 14 bots), 1907 (rods, dry wall), 1911 probe, 1912 (jungle, corridor tunnel). After 1912: the same copy on mountain-portal 3x1 cap 96000 minutes 100.

## HANDOFF Dec 20, 10:29 PM
- 1892 read (journal). Rods next: why probe 1916 (river stall of b04/b09 at (36, 57, -51)); on its view read escape.rs 1685-1760 (rise / jump rule) and Traps::tick's SWIM_PACE (lib.rs 3557, escape.rs 114): candidate is a progress bound on "swimming on" that counts distance gained, not speed. Unit test on a hand-built river, off by default.
- cast_food: fires, gains nothing in a 14-bot crowd (0 of 6 looks); lone bots +56/+96 (2 of 2). No verdict; next evidence is 1907's 3 lone bots (the copy has it on).
- Out: 1907 (rods, dry wall), 1912 (jungle, corridor tunnel), 1916.

## HANDOFF Dec 20, 10:38 PM
- Rods: river stall cause read (1916: air pocket under a river, own lid). Fix issue-escape-pocket-lid 87f8c199 (off), probe 1918 out. On green: merge into issue-cast-first-food-on (2df86667) with escape_pocket_lid = true (expect the same both-sides conflicts in goals.toml and make.rs at the portal_food anchor: resolve-both.ts, then flip the switch), probe, and after 1907 is read a 1 lane x 14 bots from-spawn race cap 60000 (6 jobs? check: 1892 held 1 job as 1x14) on seed fresh-133717247670192304.
- Out: 1907 (rods 3x1, dry wall), 1912 (jungle, corridor tunnel), 1918.
- Branches off main waiting on race evidence: cast-dry-wall c27b66fe, stronghold-corridor-tunnel 291a8e59, escape-pocket-lid 87f8c199, reserve-search-descent 5745eb59 (evidence in: 1881, 0 climbs after arrival in 3 lanes vs 5 of 15 before; candidate for CI + PR as an off switch), reserve-full-pack fb5f8117 (fired 4 times across 1857/1886, made a pickaxe each time it dropped).

## HANDOFF Dec 20, 10:51 PM
- Rods copy is 4e8f6840 (cast_food 36, pit_stairs_up, cast_dry_wall, escape_pocket_lid all on). Out: 1907 (3x1 on 2df86667), probe 1922, race 1923 (1x14 on 4e8f6840; cancel if 1922 breaks on compile). Counts in the journal's last entry; read drownings after a pocket lid first.
- Stronghold: 1912 queued (jungle, corridor tunnel).

## HANDOFF Dec 20, 11:01 PM
- Next free 8 jobs: run-request ci.yml issue-reserve-search-descent --priority merge-ci (head 5745eb59, off main 8b90ff2b). On green: verified.txt line, READY line, gh pr create with the drafted body (agents/lead/pr-issue-reserve-search-descent.md), merge. The switch stays 0 on main.
- Out: 1907, 1912, 1922, 1923.

## HANDOFF Dec 20, 11:03 PM
- CI 1924 out on issue-reserve-search-descent 5745eb59. On green: director/verified.txt line "issue-reserve-search-descent 5745eb59", READY line in agents/lead/ready.txt, gh pr create -R BridgerB/ruststeve --base main --head issue-reserve-search-descent with agents/lead/pr-issue-reserve-search-descent.md (put the CI run id in), gh pr merge N --merge. No more requests until something ends: 13 jobs held.
- Out: 1907, 1912, 1923, 1924.

## HANDOFF Dec 20, 11:15 PM
- 1907 read: dry wall fired 3 times in lane 2 and the surface portal was lit (first at this spawn). Next for it: (1) CI + PR for issue-cast-dry-wall c27b66fe (off) when 8 jobs are free; (2) the ON pair: 8 lone bots an arm from spawn seed fresh-133717247670192304, cap 36000 minutes 50, ON = a copy of main + c27b66fe with cast_dry_wall true and nothing else (new branch issue-cast-dry-wall-on), OFF = main. Count casts begun at the surface, "portal lit", "Exposed", the wall note.
- Out: 1912 (3), 1923 (1), 1924 (8): 12 jobs.
- (11:15 PM) ON arm ready: issue-cast-dry-wall-on 18a8c0c3 (c27b66fe + cast_dry_wall true; never merge; not probed on its own, the parent is green and the change is one config value). Pair requests when jobs free: "run-request race.yml issue-cast-dry-wall-on --priority proof goal=race cap=36000 minutes=50 bots=1 lanes=4 start=spawn seed=fresh-133717247670192304" twice, and the same on main twice.

## HANDOFF Dec 20, 11:41 PM
- main = 8cf52407 (#527 merged, search_digs off). Branches off 8b90ff2b that go to main next need main merged in first: issue-cast-dry-wall c27b66fe (then CI + PR, 8 jobs, when the bound allows), issue-escape-pocket-lid, issue-stronghold-corridor-tunnel, issue-reserve-full-pack.
- Dry-wall pair: 1930 (ON) and 1931 (OFF) out; second half of each after. 8 an arm is the bar for turning it on.
- Out: 1912, 1923, 1930, 1931. 12 jobs.

## HANDOFF Dec 20, 11:57 PM
- 1912 read (journal): tunnel works, budget 8 too small, spiral pulls back up. Copy f9f3c558 (corridor_tunnels 60), race 1937 out (jungle 3x1). In 1937 count: tunnels begun, walks begun, the lowest y walked and how near (101, -38, -1581) the feet came, "stronghold search leg N toward (…, y, …)" with y over the feet's by 6 or more (the pull back up), passes.
- Out: 1923 (1x14 pocket lid), 1930/1931 (dry-wall pair), 1937. 12 jobs.

## HANDOFF Dec 21, 12:01 AM
- 1923 read (its message will come later; no action). Dry wall: 2 of 2 surface casts lit where it fired (1907 lane 2, 1923 b09). Pair in flight: 1930 (ON, running), 1931 (OFF, running). Second half of each when they end.
- New item for rods: b03 of 50738531703 escape-wall on a ladder at (95, 16, -35) to no-progress; why probe: "gh run download 50738531703 -n race-50738531703-lane-0 -D lane … why lane/rs-l00-b03.rsr --at 40000 --blocks 95,16,-35 --radius 3 --ys 13,20 --force".
- Out: 1930, 1931, 1937 (queued). 11 jobs.
- (12:01 AM) why probe 1938 asked for the ladder stall (b03 at 40,000). Out: 1930, 1931, 1937, 1938: 12 jobs.

## HANDOFF Dec 21, 12:02 AM
- issue-cast-dry-wall 2c28911a (main merged in): run-request ci.yml issue-cast-dry-wall --priority merge-ci when 8 jobs fit; PR body to write then from the journal entries of 9:34 PM, 1907 and 1923 (and the pair if read).
- Stronghold (b) "level follows the feet": write on the copy's stack after 1937. The stronghold set for main will need one clean branch built from: corridor walks (on main, off), wall_breaks 24, level from bricks + search_down, search_digs (merged), full_spill, corridor tunnel; the sidestep left out.
- Out: 1930, 1931, 1937, 1938. 12 jobs.

## HANDOFF Dec 21, 12:12 AM
- Rods: issue-escape-wall-clears 3591f2cc (off), probe 1940 out. On green: merge into the rods copy (issue-cast-first-food-on 4e8f6840) with the switch on (same both-sides conflicts at the portal_food anchor), for the next crowd lane. It is rare (1 of 28 crowd bots), so it rides along with other switches; its count is the note.
- Out: 1930, 1931 (dry-wall pair), 1937 (queued), 1940. 12 jobs.

## HANDOFF Dec 21, 12:27 AM
- Dry-wall pair is now from the cause's snapshot: ON = 1943 (out). OFF to ask when 12 jobs allow: run-request race.yml main --priority proof goal=race cap=24000 minutes=40 bots=1 lanes=4 start=snapshot snapshot=race-50715672268/snapshot-iron_kit-50715672268-race-50715672268-lane-2.tar.zst seed=fresh-133717247670192304. Then a second 4 each. Count: casts begun at the surface, the wall note, "portal lit", "Exposed" and its op.
- 1931 (OFF from spawn) will be thin like 1930; read it for the early deaths only.
- Out: 1931, 1937, 1940, 1943. 12 jobs.

## HANDOFF Dec 21, 12:28 AM
- Rods copy 92624ca5 (five switches on), probe 1945 out (2 cast_first tests fail by design; anything else is mine to fix).
- Out: 1931, 1937, 1943, 1945. 12 jobs. Next asks in order as jobs free: dry-wall OFF arm from the iron_kit snapshot (4), CI for issue-cast-dry-wall 2c28911a (8), a crowd lane on the rods copy (1).

## HANDOFF Dec 21, 12:37 AM
- Dry-wall pair from the snapshot: 1943 (ON) and 1946 (OFF) out. Tally so far outside the pair: OFF 0 of 8 surface casts lit (7 Exposed at the water pour); ON 2 of 2 lit where the note fired.
- Out: 1937, 1943, 1945, 1946. 12 jobs. Next when jobs free: CI for issue-cast-dry-wall 2c28911a (8).

## HANDOFF Dec 21, 12:42 AM
- Out: 1937 (stronghold, tunnels 60), 1943 / 1946 (dry-wall pair from the snapshot), 1947 (crowd lane, rods copy 92624ca5). 12 jobs. Next when 8 free: CI for issue-cast-dry-wall 2c28911a.
- (1:00 AM) PR body for the dry wall drafted (agents/lead/pr-issue-cast-dry-wall.md; replace CI_LINE with the run id). CI when 8 jobs fit: run-request ci.yml issue-cast-dry-wall --priority merge-ci (head 2c28911a; check main has not moved past 8cf52407 first, else merge main in again).

## HANDOFF Dec 21, 1:09 AM
- Dry wall: the snapshot pair cannot judge it (bots cast under ground from that snapshot). Plan: merge off (CI when 1946 ends: 8 jobs), then ON is judged on surface casts counted across crowd lanes on the rods copy vs main's sprints; tally now ON 2 of 2 lit, OFF 0 of 8.
- Out: 1937, 1946, 1947. 8 jobs.
- (1:09 AM) Two crowd lanes asked for the surface-cast count: 1951 (main, OFF) and 1952 (rods copy 92624ca5, ON, second lane beside 1947). In each count surface casts (y over 55) begun, the wall note, lit, Exposed and its op. Out: 1937, 1946, 1947, 1951, 1952. 10 jobs.

## HANDOFF Dec 21, 1:23 AM
- CI 1954 out on issue-cast-dry-wall 2c28911a (main 8cf52407 merged in; main unmoved at request time). On green: check the run's head is 2c28911a and main is still 8cf52407; put the run id in agents/lead/pr-issue-cast-dry-wall.md (CI_LINE); verified.txt and READY lines; gh pr create --base main --head issue-cast-dry-wall --title "feat: a cast digs a leaf wall behind its water pour before the lava (off)"; merge.
- Out: 1937, 1947, 1951, 1952, 1954. 13 jobs: ask nothing more until one ends.

## HANDOFF Dec 21, 1:39 AM
- main = 0b1159cc (#528 merged: cast_dry_wall off). Out: 1937, 1947, 1951, 1952 (5 jobs).
- Free jobs: 8. Next candidates, in order: (1) after 1937: stronghold (b) "level follows the feet" on the copy, or tunnels' merge; (2) nether > fortress read from the iron_kit snapshot's bots (1943/1946: "no fortress in view" at the cap, deaths to piglins) - the rods leg's next wall after the cast.
- (1:39 AM) 1957 out (rods copy from the iron_kit snapshot, 4x1, cap 72000): the rods leg past the portal. Out: 1937, 1947, 1951, 1952, 1957. 9 jobs.

## HANDOFF Dec 21, 1:48 AM
- Stronghold: 1937 read. New: wall breaks leave their drops (issue-stronghold-wall-no-collect bae31011, default as before; copy 327047f2 has it false). Out: probes 1961, 1962, race 1963 (jungle 3x1). In 1963 count: ticks from the first to the last wall break, "failed: Uncollected" on wall breaks (expect 0), walks, tunnels, how near (101, -38, -1581), passes. (b) "level follows the feet" still unwritten: 1937's one lane stayed at y -40 to -46 on its own, so no evidence for it yet.
- Owed read: 1937 lane 0 (NoProgress idle at (-177, 56, -163) from the jungle snapshot) and lane 2 (cap 500 blocks short): the overland leg.
- Out: 1947, 1951, 1952, 1957, 1961, 1962, 1963. 12 jobs.

## HANDOFF Dec 21, 2:00 AM
- 1947 read and journalled. Out: 1951 (main 1x14, OFF surface-cast count), 1952 (rods copy 1x14, ON count), 1957 (rods copy from the iron_kit snapshot 4x1: nether > fortress > spawner reads), 1961 (probe, wall no-collect bae31011), 1963 (jungle 3x1 on copy 327047f2; 1962 was fine), 1966 (why: 1947 b01 at 31,400, the surface cast that stood with the water bucket), 1967 (why: 1947 b10 at 41,000, the frozen river cell).
- On 1966: name the op the cast stood on and what blocked it; if it is a cast fault, unit test + switch as for the dry wall. On 1967: if ice is the lid over the head, see why pocket_lid did not ask (head water?) and whether a lid of ice over water needs its own arm.
- Dry-wall ON count: 2 surface casts in crowd lanes so far (1 note + lit, 1 not asked + stalled); judge at 8.
- Wall clears: 1 firing, worked. Pocket lid: 0 firings in 2 lanes.
- All else as in the 1:48 AM HANDOFF.

## HANDOFF Dec 21, 2:03 AM
- New: issue-eyes-walks-hold 7e4965c6 (off; `[eyes] walks_hold`), probe 1968 out. On green: merge it into the stronghold copy (issue-stronghold-practice-on 327047f2), set walks_hold = true there and use `on_surface(...)` in the copy's sky-wait waive too (eyes.rs, the `waive` line with roof_min_y); build probe; it rides the next jungle race. Count "under the roof line, still a surface throw" and what follows (a walk, a dig-out, a waive, or the wait again).
- 1962 read (fails only by design). Out: 1951, 1952, 1957, 1961, 1963, 1966, 1967, 1968. 13 jobs held: ask nothing until one ends.
- Still owed: 1937 lane 2 (cap on the surface 500 short).

## HANDOFF Dec 21, 2:05 AM
- 1961 green. Stronghold copy head is now 03d026ab (walks_hold on); probe 1969 out on it, 1968 on the branch. 1963 runs 327047f2 (no walks hold). The next jungle race is on 03d026ab once 1969 shows only the 2 keep failures and 1963 is read.
- Out: 1951, 1952, 1957, 1963, 1966, 1967, 1968, 1969. 13 jobs held.

## HANDOFF Dec 21, 2:08 AM
- 1966 read: the stalled surface cast's op is not readable from the files. issue-cast-stall-says-where d5588e24 (note only, off main 0b1159cc), probe 1970 out. On green: merge it into the rods copy (issue-cast-first-food-on 92624ca5) too; for main it needs CI (8 jobs, when I hold 5 or fewer) then PR + merge as usual.
- Out: 1951, 1952, 1957, 1963, 1967, 1968, 1969, 1970. 13 jobs held.

## HANDOFF Dec 21, 2:09 AM
- 1951 and 1967 read. Out: 1952 (rods copy 1x14), 1957 (rods copy, iron_kit snapshot 4x1), 1963 (jungle, copy 327047f2), 1968 (probe walks hold), 1969 (probe copy 03d026ab), 1970 (probe cast stall note), 1971 (why: column over b10's lid, y 58 to 65: is ice the top?). 12 jobs held.
- On 1971: if ice caps the column, pocket_lid's fourth test wants "water up to air or ice" (a new pure test + unit test on issue-escape-pocket-lid, then the rods copy); if not ice, read why the stuck branch was not reached (the loop is "sink to the bank" / "swim up to the lift's height", maybe never 'stuck').
- 1951 still owes: the two NoProgress endings (defend, escape) and the in-wall death.

## HANDOFF Dec 21, 2:12 AM
- 1952 read. Out: 1957, 1963, 1968, 1969, 1970, 1971. 11 jobs held.
- Next rods read: 1952 b04's spawner fight, 54,240 to 57,940 (scratch/r1952 is gone next turn: `gh release download race-50757860238 -R BridgerB/ruststeve -p 'batches-*'`, lanes/rs-l00-b04.*). One rod at 57,720, killed by a fireball at 57,940, six shooters in range.
- When 1970 is green: merge issue-cast-stall-says-where into the rods copy, build probe, then two more 1x14 lanes on the copy (dry wall asked-casts: 3 of 8).

## HANDOFF Dec 21, 2:17 AM
- 1952 b04's fight read and journalled (nothing to turn on). In 1957 count: "fight post refused", defends begun "fight post at" after a refusal, health at each defend's start, "shooter fight given up", rods.
- Out: 1957, 1963, 1968, 1969, 1970, 1971. 11 jobs held. Rest as the 2:12 AM HANDOFF.

## HANDOFF Dec 21, 2:18 AM
- 1968 green, 1971 read (ice). issue-escape-pocket-lid is 08a8d579 (ice cap); rods copy head ceef16a7 (+ ice cap, + stall note). Probes out: 1969 (stronghold copy 03d026ab), 1970 (stall note branch), 1974 (pocket lid branch), 1975 (rods copy). Races out: 1957 (rods copy 92624ca5, iron_kit snapshot), 1963 (jungle, 327047f2). 10 jobs held.
- On 1975 showing only the 2 cast_first failures: ask two 1x14 lanes from spawn on the rods copy (cap 60000, minutes 70, seed fresh-133717247670192304): count "pocket lid dug … under one cell of ice" and the 400 ticks after, "cast stalled … stood:", "cast: a wall that takes water" with the cast's end (3 of 8 so far), "escape: out of the wall".

## HANDOFF Dec 21, 2:19 AM
- 1969 read (fine), 1971 read. Out: races 1957, 1963, 1976 (jungle, copy 03d026ab); probes 1970, 1974, 1975. 12 jobs held. Rest as the 2:18 AM HANDOFF.

## HANDOFF Dec 21, 2:20 AM
- 1970 green. issue-cast-stall-says-where d5588e24 waits for CI: `run-request ci.yml issue-cast-stall-says-where --priority merge-ci` when I hold 5 or fewer; then pr body, READY line, verified.txt, PR, merge. Out: races 1957, 1963, 1976; probes 1974, 1975.

## HANDOFF Dec 21, 2:30 AM
- 1974 green. Out: races 1957, 1963, 1976, 1980, 1981 (rods copy ceef16a7, 1x14 each); probe 1975 (rods copy; a compile break there means cancel 1980/1981). 12 jobs held. Stall-note CI still waits for 5 or fewer held.

## HANDOFF Dec 21, 2:42 AM
- 1975 read (fine). Out: races 1957, 1963, 1976, 1980, 1981. 11 jobs held. Stall-note CI (issue-cast-stall-says-where d5588e24) when I hold 5 or fewer.

## HANDOFF Dec 21, 2:55 AM
- 1957 read. New: issue-place-stand-cell 913cbeb7 (off; `[survival] place_stand_cell`), probe 1985 out. On green: merge into the rods copy (ceef16a7), set it true there, build probe; it rides the next lone-bot race from the iron_kit snapshot (4x1, cap 72000, minutes 85, snapshot race-50715672268/snapshot-iron_kit-50715672268-race-50715672268-lane-2.tar.zst, seed fresh-133717247670192304). Count "tool reserve step" places that end placed vs NoRoom, picks at the fortress.
- Owed reads from 1957: the later nether entries on the copy vs main from this snapshot; the nether > fortress search itself (30,000 ticks a bot) is the rods leg's widest loss for lone bots.
- Out: races 1963, 1976, 1980, 1981; probe 1985. 9 jobs held: the stall-note CI (8 jobs) fits when I hold 5 or fewer.

## HANDOFF Dec 21, 3:02 AM
- issue-place-stand-cell is 58fa9338 (compile fix); probe 1987 out. Out: races 1963, 1976, 1980, 1981. 8 jobs held. Rest as the 2:55 AM HANDOFF.

## HANDOFF Dec 21, 3:13 AM
- 1987 green. Rods copy head 90140070 (place_stand_cell on). Out: probe 1991 (copy; a break means cancel 1992), races 1963, 1976, 1980, 1981 (both on ceef16a7), 1992 (copy 90140070, iron_kit snapshot 4x1). 12 jobs held.
- Off branches green and waiting for counted firings: issue-place-stand-cell 58fa9338, issue-escape-pocket-lid 08a8d579, issue-escape-wall-clears 3591f2cc (1 firing, worked), issue-eyes-walks-hold 7e4965c6, issue-stronghold-wall-no-collect bae31011, issue-stronghold-corridor-tunnel 291a8e59. Note-only, waiting for CI: issue-cast-stall-says-where d5588e24.

## HANDOFF Dec 21, 3:17 AM
- 1963 read. Stronghold copy head 4362d020 (wall_breaks 96). Out: races 1976 (03d026ab, cap 72000), 1994 (4362d020, cap 96000), 1980, 1981 (rods copy ceef16a7), 1992 (rods copy 90140070, iron_kit snapshot); probe 1991 (rods copy; a break means cancel 1992). 13 jobs held: ask nothing.
- In 1976 / 1994 count: level tick, ticks of search, walks, "wall broken" count and "wall left", nearest point to (101, -38, -1581), "under the roof line, still a surface throw", deaths under ground (lane 1 of 1963 died in a dungeon).
- Wall no-collect is counted and works: issue-stronghold-wall-no-collect bae31011 is ready for CI + PR (default unchanged) when 8 jobs fit; so is the note-only issue-cast-stall-says-where d5588e24.

## HANDOFF Dec 21, 3:24 AM
- 1991 read (fine). Out: races 1976, 1980, 1981, 1992, 1994. 12 jobs held. Rest as the 3:17 AM HANDOFF.

## HANDOFF Dec 21, 3:45 AM
- 1980 read. Out: races 1976, 1981, 1992, 1994. 11 jobs held. Stall-note CI and wall-no-collect CI (8 jobs each) wait for 5 or fewer held.
- Owed read: 1980 b12's fortress time 45,840 to 60,000 (one rod, no spawner seen: what it walked, picks, health) — `gh release download race-50770915883 -R BridgerB/ruststeve -p 'batches-*'`, lanes/rs-l00-b12.*.

## HANDOFF Dec 21, 3:46 AM
- 1980's b12 read. NEXT for the rods leg (fortress > spawner): why probe on race 50770915883 b12 at 50,000: `run-request probe.yml main --priority proof "command=gh run download 50770915883 -n race-50770915883-lane-0 -D lane && cargo build -q --release -p replay --bin why && ./target/release/why lane/rs-l00-b12.rsr --at 50000 --blocks 238,62,-105 --radius 24 --ys 36,90 --force"` (the view is large: read the legend and the decks' levels, not every row). Question: is a deck or a floor brick in view from inside the pillars, and would a tick-bound on the floors-first rule (beside CORRIDOR_FLOOR_WALKS = 48) have sent it there.
- Out: races 1976, 1981, 1992, 1994. 11 jobs held.
- (3:46 AM) The why probe above is asked: 1998. Out: races 1976, 1981, 1992, 1994; probe 1998. 12 jobs held.

## HANDOFF Dec 21, 3:52 AM
- 1981 read. Dry wall asked-casts: 4 of 4 lit; bar is 8. Out: races 1976, 1992, 1994, 2000 (rods copy 90140070, 1x14); probe 1998 (why: 1980 b12 in the fortress pillars). 12 jobs held.
- Owed: the room-dig Exposed at the spawn pool (1951 b07 at (12, 62, -5), 1981 b08 at (12, 62, -4)): which room cell touches the lava and why the site was taken.

## HANDOFF Dec 21, 4:00 AM
- 1976 read. New: issue-stronghold-wall-not-floor b241b8d3 (default as before). Stronghold copy head 8fa9f601 (wall_floors false, wall_breaks 96, wall_collect false, walks_hold true).
- Out: races 1992 (rods copy 90140070, iron_kit snapshot), 1994 (jungle cap 96000, copy 4362d020), 2000 (rods copy 1x14), 2004 (jungle cap 96000, copy 8fa9f601); probes 1998 (why b12; off the board, unread), 2002, 2003 (a compile break means cancel 2004). 13 jobs held: ask nothing.
- In 1994 / 2004 count: deaths at (50, -52, -1628); "stronghold floor bricks passed over" and the walks after; wall breaks used of 96; search ticks; nearest point to (101, -38, -1581).

## HANDOFF Dec 21, 4:02 AM
- 1998 read: NEXT for the rods leg (fortress > spawner), ahead of the spawner fight: the search marks a spawner platform's bricks "visited" from 8 blocks off and under them (VISITED_NEAR 8.0, 3-D, lib.rs ~6026) and leaves for the pillars; b12 of race 50770915883 stood at (229, 84, -105) with the spawner at (230, 86, -110) behind its ring. Read docs/problems/fortress-search.md walls 7 and 23 first; then branch issue-fortress-visited-level off main: pure `visited_from(brick, mark, near, level_on)` (with the switch a mark under the brick's level does not visit it), the walk to a brick over the feet ends on it; unit test on a hand-built platform; `[fortress]`-style switch off by default; probe; then a race from a fortress snapshot (ask the gym's nether>fortress / fortress>spawner snapshot names: config/starts.toml).
- Also to check on 1957 lane 0: `why` at 62,000 round its feet for a spawner in the loaded world (race 50762252670 lane 0, rs-l00-b00.rsr, artifact race-50762252670-lane-0).
- Out: races 1992, 1994, 2000, 2004; probes 2002, 2003. 13 jobs held.

## HANDOFF Dec 21, 4:06 AM
- New: issue-fortress-raised-floors 6e40bd16 (off; `[survival] fortress_raised_floors`). NOT probed yet (13 jobs held). When a job frees: `run-request probe.yml issue-fortress-raised-floors --priority proof "command=cargo clippy -p plan --all-targets -- -D warnings && cargo test -q --release -p plan"`. On green: merge into the rods copy (90140070) with the switch true; build probe; race from a fortress snapshot (the gym's fortress>spawner start: see config/starts.toml in ruststeve for its snapshot asset and seed) 4x1, and the iron_kit snapshot lone bots. Count "a raised floor not yet stood on", spawner stage, ticks fortress→spawner. Write fortress-search.md wall 38 with the numbers.
- Out: races 1992, 1994, 2000, 2004; probes 2002, 2003.

## HANDOFF Dec 21, 4:16 AM
- 2002 green. Probe 2008 out on issue-fortress-raised-floors 6e40bd16 (next steps on green: the 4:06 AM HANDOFF). Out: races 1992, 1994, 2000, 2004; probes 2003, 2008. 13 jobs held.

## HANDOFF Dec 21, 4:46 AM
- 1992 read. FIRST NEXT (rods): the rods copy is worse than main at the first cast from the iron_kit snapshot (2 of 8 lit by 30,000 against 6 of 8 by 22,400). Read what the copy's bots do between tick 20 and their first cast in 1957 (race-50762252670) and 1992 (race-50779840419) against main's 1946 (race-50755772238): first cast site, its end, and the tasks before it. Suspects: cast_food/cast-first (issue-cast-first-food 282cc912), pit_stairs_up. If one switch is the cause, turn it off in the copy and say so; the copy's crowd lanes from spawn may carry the same loss.
- issue-cast-stall-says-where is 70a705a1 (walk state in the note); rods copy head 36dc2836. Probes 2014, 2015 out. In the next stalled cast read "work walk to … route … waypoint …": if the walk ends Done short of reach each tick, the fix is a count of such rounds that spends a try (cast.rs `reach`, after `there`).
- Out: races 1994, 2000 (rods copy 90140070), 2004; probes 2003, 2008 (fortress branch), 2014, 2015. 11 jobs held.

## HANDOFF Dec 21, 4:47 AM
- The copy-vs-main first-cast question is half read (JOURNAL 4:47 AM): no switch named; the lava search's straight tunnel heading is the large term. Next on it: find where "tunnel (no exposed None in sight, at its depth)" picks its heading (grep "at its depth" in crates/plan/src), and list the first heading of each late bot in 1957 / 1992 and of main's in 1943 / 1946.
- Out: races 1994, 2000, 2004; probes 2003, 2008, 2014, 2015. 11 jobs held.

## HANDOFF Dec 21, 4:50 AM
- 2003 read (fine). The copy-vs-main first-cast question is closed as chance + ~9,000 ticks of order (JOURNAL 4:47 and 4:50 AM); reopen only on a third bad race.
- Out: races 1994, 2000, 2004; probes 2008 (fortress branch), 2014, 2015. 10 jobs held.
- Waiting for 5 or fewer held: CI for issue-cast-stall-says-where 70a705a1 (after 2014 green) and issue-stronghold-wall-no-collect bae31011.

## HANDOFF Dec 21, 4:53 AM
- 2008 green. Fortress pair: OFF = gym run 50770876459 (main, 0 of 4, read). ON = race 2016 on issue-fortress-raised-floors-on 6ec13edb, snapshot race-50727130086/snapshot-fortress-50727130086-race-50727130086-lane-3.tar.zst seed fresh-137458625616272612 4x1 cap 24000 minutes 40. If the note fires: a second 4 ON and a second 4 OFF on main (same inputs) for 8 an arm; then fortress-search.md wall 38, CI, PR.
- Out: races 1994, 2000, 2004, 2016; probes 2014, 2015. 13 jobs held: ask nothing.

## HANDOFF Dec 21, 4:54 AM
- 2015 read (fine). Out: races 1994, 2000, 2004, 2016; probe 2014. 12 jobs held. Rest as the 4:53 AM HANDOFF.

## HANDOFF Dec 21, 5:00 AM
- 1994 read: 1 of 3 passed (jungle copies 5 of 62). Stronghold NEXT: (1) read 2004 (wall_floors false, cap 96000) when it lands; (2) the climb home at 0 pickaxe uses: grep "no stairs up from here" and "stairs held back" in crates/plan/src (arrival.rs, reserve.rs `climb_reserve`): race 50783191345 lane 1 stood 24 blocks under the surface from 12,400 to no-progress. Candidate: with no pickaxe and none makeable, the climb digs by hand (a switch, off by default; unit test on a hand-built shaft; note when it fires).
- Out: races 2000, 2004, 2016; probe 2014. 9 jobs held. With 5 or fewer held: CI for issue-stronghold-wall-no-collect bae31011 and issue-cast-stall-says-where 70a705a1 (after 2014).

## HANDOFF Dec 21, 5:03 AM
- New: issue-reserve-climb-not-wait bda7cabf (off main 0b1159cc; `[tool_reserve] climb_not_wait = false`), probe 2018 out. When green: merge it into the stronghold copy (issue-stronghold-practice-on 8fa9f601) with the switch true for the race after 2004; count "tool reserve: the stairs up go on" and the stairs' ends after it (a stall by hand would show as "stairs … no progress").
- Out: races 2000 (rods copy from spawn), 2004 (jungle, wall_floors false), 2016 (fortress raised floors ON arm); probes 2014 (stall note), 2018. 10 jobs held.
- Still owed: wall 38 in docs/problems/fortress-search.md; CI for issue-stronghold-wall-no-collect bae31011 and issue-cast-stall-says-where 70a705a1 once 5 or fewer jobs are held; `why` on race 50762252670 lane 0 at 62,000.

## HANDOFF Dec 21, 5:04 AM
- 2000 read (0 rods, nothing counted for any switch; creepers cut surface casts 65 times in the crowd). 2014 green.
- Out: races 2004 (jungle, wall_floors false), 2016 (fortress ON arm), 2020 (rods copy 36dc2836, 4x1 from spawn cap 72000: count dry wall asked, "cast stalled … stood:", "defend Creeper … cut cast" per cast, nether ticks, rods); probe 2018 (climb-not-wait). 11 jobs held.
- When 5 or fewer held: CI for issue-cast-stall-says-where 70a705a1 (probe green), then issue-stronghold-wall-no-collect bae31011.
- When 2018 is green: merge issue-reserve-climb-not-wait into the stronghold copy, switch true, for the race after 2004.

## HANDOFF Dec 21, 5:19 AM
- Stronghold copy head 6b3c8b58 (+climb_not_wait true). Probe 2023 out on it: expected failures are the 2 keep tests only (cargo stops at the first failing binary); anything else is mine to fix.
- Out: races 2004, 2016, 2020; probe 2023. 12 jobs held. After 2004 ends: jungle 3x1 cap 96000 on 6b3c8b58, and CI for issue-cast-stall-says-where 70a705a1 when 5 or fewer held.

## HANDOFF Dec 21, 5:28 AM
- Out: races 2004 (jungle, 8fa9f601), 2016 (fortress ON arm, 1 lane left), 2020 (rods copy 4x1 from spawn), 2024 (jungle, 6b3c8b58 with climb_not_wait). 11 jobs held.
- When 5 or fewer held: CI for issue-cast-stall-says-where 70a705a1, then issue-stronghold-wall-no-collect bae31011. Wall 38 (fortress raised floors) is written after 2016 is read.

## HANDOFF Dec 21, 5:33 AM
- 2016 read: raised floors flat (0 of 4 both arms; note fired 7 times). issue-fortress-raised-floors 6e40bd16 stays off, unmerged; no second arm.
- Fortress NEXT: read gym race 50727130086 lane 3 (the fortress snapshot's source; `gh release download race-50727130086 -p 'batches-*'`, lanes/race-50727130086-lane-3/rs-l03-b00.ledger.txt) from "portal lit" to "stage fortress": pickaxes held at entry, the nether-kit row's notes ("want StonePickaxe", "into the Nether short of food"), and what spent the pickaxes. That names whether the wall is the kit gate before the portal or the spend inside the Nether.
- Out: races 2004 (jungle 8fa9f601), 2020 (rods copy 4x1 from spawn), 2024 (jungle 6b3c8b58). 10 jobs held. CI for issue-cast-stall-says-where 70a705a1 and issue-stronghold-wall-no-collect bae31011 when 5 or fewer held.

## HANDOFF Dec 21, 5:34 AM
- Fortress leg: the snapshot's poverty is the heading tunnels' spend plus no sticks in the nether-kit (journal 5:34 AM). NEXT reading: over race 50727130086 (84 bots; re-download, `-p 'batches-*'`), for every bot with "stage fortress": pickaxes and uses at that tick, sticks/planks held (item lines summed to that tick), ticks to its last "tool broke", and whether it saw a spawner. If most arrive with stone and no wood: build `nether-kit` sticks behind a switch (make.rs kit row / goals.toml `spares`; see how portal-kit's `spares` is honoured: lib.rs ~7416 `spares_need`).
- Out: races 2004 (jungle 8fa9f601), 2020 (rods copy 4x1 from spawn), 2024 (jungle 6b3c8b58). 10 jobs held. CI for issue-cast-stall-says-where 70a705a1 and issue-stronghold-wall-no-collect bae31011 when 5 or fewer held.

## HANDOFF Dec 21, 5:35 AM
- Fortress NEXT (replaces the 5:34 AM next): read race 50727130086's rs-l04-b07 (fortress 78,280 to end 147,900, 4 pickaxes, no spawner) and rs-l05-b06 (72,420 to 107,100): what the search did for 30,000+ ticks with tools and food (count "walk the fortress", "no walk to its bricks", stairs ticks, "floors first", deaths). Ask for a second fortress snapshot is in ask.txt.
- Out: races 2004, 2020, 2024. 10 jobs held. CI for issue-cast-stall-says-where 70a705a1 and issue-stronghold-wall-no-collect bae31011 when 5 or fewer held.

## HANDOFF Dec 21, 5:36 AM
- Fortress: probe 2026 out (why on race 50727130086 lane 4 rs-l04-b07 at 95,700 round (-190, 61, -230)). Read probe-<run>/probe.log for a `spawner` cell. If one is within ~8 of the 7-blaze cluster: build the cue in `Plan::spawner_task` (lib.rs ~5870): 3 or more blazes in view within 8 of each other and no spawner seen → walk to the brick nearest their centre; pure function over entity positions; note "no spawner seen; N blazes together at …"; `[survival]` switch off. Also the other cost in that bot: 17,000 ticks of stairs under the bridge before floors first (CORRIDOR_FLOOR_WALKS 48).
- Out: races 2004 (jungle 8fa9f601), 2020 (rods copy 4x1 from spawn), 2024 (jungle 6b3c8b58); probe 2026. 11 jobs held. CI for issue-cast-stall-says-where 70a705a1 and issue-stronghold-wall-no-collect bae31011 when 5 or fewer held.

## HANDOFF Dec 21, 5:50 AM
- New: issue-fortress-blaze-cue b0378eeb (off main 0b1159cc; `[survival] fortress_blaze_cue = false`; wall 39 written), probe 2031 out. When green: merge into the rods copy issue-cast-first-food-on (36dc2836) with the switch true (make.rs conflicts at the cast_dry_wall anchor: keep both; check goals.toml for a duplicate key), probe the copy, and the next rods race counts "walk to the blazes at" / "dig to the blazes at" and the spawner stage after.
- issue-fortress-raised-floors 6e40bd16: flat on the gym snapshot, unmerged.
- Out: races 2004 (jungle 8fa9f601), 2020 (rods copy 36dc2836 4x1 from spawn), 2024 (jungle 6b3c8b58); probe 2031. 11 jobs held. CI for issue-cast-stall-says-where 70a705a1 and issue-stronghold-wall-no-collect bae31011 when 5 or fewer held.

## HANDOFF Dec 21, 6:01 AM
- Rods copy head f2585086 (+fortress_blaze_cue true); probe 2032 out on it (expected failures: the 2 cast_first tests only). Blaze cue branch probe 2031 running.
- When 2031 and 2032 are read and 9 or fewer jobs held: `run-request race.yml issue-cast-first-food-on --priority proof goal=race cap=72000 minutes=85 bots=1 lanes=4 start=snapshot snapshot=race-50715672268/snapshot-iron_kit-50715672268-race-50715672268-lane-2.tar.zst seed=fresh-133717247670192304`; count the blaze notes and the spawner stage.
- Out: races 2004, 2020 (on 36dc2836), 2024; probes 2031, 2032. 12 jobs held. CI for issue-cast-stall-says-where 70a705a1 and issue-stronghold-wall-no-collect bae31011 when 5 or fewer held.

## HANDOFF Dec 21, 6:08 AM
- 2031 green. Unchanged otherwise: out are races 2004, 2020, 2024 and probe 2032 (rods copy f2585086); 11 jobs held. Next steps as in the 6:01 AM block (iron_kit snapshot race on the copy once 2032 is read and 9 or fewer held; the two CI runs at 5 or fewer).

## HANDOFF Dec 21, 6:20 AM
- Out: races 2004 (jungle 8fa9f601, 1 lane left), 2024 (jungle 6b3c8b58, running), 2020 (rods copy 36dc2836 from spawn), 2036 (rods copy f2585086 from the iron_kit snapshot, blaze cue on). 12 jobs held.
- CI for issue-cast-stall-says-where 70a705a1 and issue-stronghold-wall-no-collect bae31011 when 5 or fewer held. issue-fortress-blaze-cue b0378eeb and issue-reserve-climb-not-wait bda7cabf wait for their notes to be counted in a race.

## HANDOFF Dec 21, 6:26 AM
- 2004 read: 0 of 3, pickaxe supply in all three (journal 6:26 AM). New: issue-stronghold-tools-tries 77fc88d6 (off main; tools_tries 1, tools_uses_a_block 2 = as before; "pickaxes short" note), probe 2037 out.
- When 2037 is green: merge it into the stronghold copy (issue-stronghold-practice-on 6b3c8b58); in the copy's goals.toml set tools_tries = 8, tools_uses_a_block = 3, search_digs = 1; probe; then jungle 3x1 cap 96000 AND the mountain-portal snapshot (race-50520696051/snapshot-overworld-50520696051-race-50520696051-lane-0.tar.zst seed mountain-portal), jobs allowing.
- Out: races 2020 (rods copy 36dc2836 from spawn), 2024 (jungle 6b3c8b58, climb_not_wait), 2036 (rods copy f2585086 iron_kit snapshot, blaze cue); probe 2037. 12 jobs held.
- CI owed (5 or fewer held): issue-cast-stall-says-where 70a705a1, issue-stronghold-wall-no-collect bae31011.

## HANDOFF Dec 21, 6:39 AM
- Stronghold copy head c42cdb9c (+tools tries 8, uses a block 3, search_digs 1). Probe 2039 out (expected: only the 2 keep failures in the lib tests).
- After 2039 and with jobs free: jungle 3x1 cap 96000 and mountain-portal 3x1 cap 96000 on c42cdb9c. Count: "pickaxes first" / "pickaxes short", uses at the level, "no climb out for wood", "climb out for wood" (should be 0 during the search), walls of 96, passes.
- Out: races 2020, 2024 (6b3c8b58), 2036; probe 2039. 12 jobs held. CI owed at 5 or fewer: issue-cast-stall-says-where 70a705a1, issue-stronghold-wall-no-collect bae31011.

## HANDOFF Dec 21, 6:52 AM
- Out: races 2020 (rods copy from spawn, 1 lane left), 2024 (jungle 6b3c8b58), 2036 (rods copy f2585086, iron_kit snapshot, blaze cue), 2043 (mountain-portal, copy c42cdb9c). 11 jobs held.
- Next request when 10 or fewer held: jungle 3x1 cap 96000 on c42cdb9c (`snapshot=race-50446019020/snapshot-overworld-50446019020-race-50446019020-lane-0.tar.zst seed=jungle`).
- CI owed at 5 or fewer: issue-cast-stall-says-where 70a705a1, issue-stronghold-wall-no-collect bae31011. Waiting on race counts: issue-fortress-blaze-cue b0378eeb, issue-reserve-climb-not-wait bda7cabf, issue-stronghold-tools-tries 77fc88d6.

## HANDOFF Dec 21, 7:00 AM
- Out: races 2020 (rods copy 36dc2836 from spawn), 2024 (jungle 6b3c8b58), 2036 (rods copy f2585086 iron_kit snapshot, blaze cue), 2043 (mountain-portal c42cdb9c), 2045 (jungle c42cdb9c, 2 lanes). 13 jobs held: no new request until a race ends.
- CI owed at 5 or fewer: issue-cast-stall-says-where 70a705a1, issue-stronghold-wall-no-collect bae31011.

## HANDOFF Dec 21, 7:03 AM
- 2020 read. Rods NEXT (no runner): cast.rs, the `:dig :fall-clear` op (grep "fall-clear" / FallClear): how it can sit with work Idle and no try for 1,200 ticks when its cell is under the feet (race 50803444095 lane 3 at 58,780 to 59,980, feet (234, -54, -11), cell (234, -55, -11)); the watchdog's note is all that ends it. A unit test on a hand-built view, then a count that spends a try.
- Also unread from 2020: where lanes 0 and 3 spent ticks 11,000 to 56,000 before their casts (188 stairs, 156 crafts, 28 log walks in lane 0).
- Out: races 2024 (jungle 6b3c8b58), 2036 (rods copy f2585086 iron_kit snapshot, blaze cue), 2043 (mountain-portal c42cdb9c), 2045 (jungle c42cdb9c 2 lanes). 12 jobs held. CI owed at 5 or fewer: issue-cast-stall-says-where 70a705a1, issue-stronghold-wall-no-collect bae31011.

## HANDOFF Dec 21, 7:06 AM
- New: issue-cast-step-off-level 1030b9d8 (off main 0b1159cc; `[survival] cast_step_off = false`). Probe 2048 out (asked 7:07 AM once 2046 had left the board). When green: merge into the rods copy (issue-cast-first-food-on f2585086) with the switch true.
- Why probe 2046 out: in probe.log read the player's x at tick 59,000 (expect 233.70 to 233.75, box edge over 234.0) and the block at (234, -55, -11) (expect gravel or another falling block).
- Out: races 2024 (jungle 6b3c8b58), 2036 (rods copy f2585086, iron_kit snapshot, blaze cue), 2043 (mountain-portal c42cdb9c), 2045 (jungle c42cdb9c, 2 lanes); probe 2046. 13 jobs held.
- CI owed at 5 or fewer: issue-cast-stall-says-where 70a705a1, issue-stronghold-wall-no-collect bae31011. Waiting on race counts: issue-fortress-blaze-cue b0378eeb, issue-reserve-climb-not-wait bda7cabf, issue-stronghold-tools-tries 77fc88d6.

## HANDOFF Dec 21, 7:12 AM
- 2046 read: confirms the step-off cause (x 233.74, gravel at (234, -55, -11)). Probe 2048 out on issue-cast-step-off-level 1030b9d8; when green merge into the rods copy (f2585086) with cast_step_off = true.
- Out: races 2024, 2036, 2043, 2045; probe 2048. 13 jobs held. CI owed at 5 or fewer: issue-cast-stall-says-where 70a705a1, issue-stronghold-wall-no-collect bae31011.

## HANDOFF Dec 21, 7:27 AM
- Rods copy head 17842740 (+cast_step_off true). Probe 2051 out (expected: only the 2 cast_first failures). Then, jobs allowing (9 or fewer): `run-request race.yml issue-cast-first-food-on --priority proof goal=race cap=72000 minutes=85 bots=1 lanes=4 start=spawn seed=fresh-133717247670192304`.
- Out: races 2024 (jungle 6b3c8b58), 2036 (rods copy f2585086 iron_kit snapshot, blaze cue), 2043 (mountain-portal c42cdb9c, running), 2045 (jungle c42cdb9c 2 lanes); probe 2051. 12 jobs held.
- CI owed at 5 or fewer: issue-cast-stall-says-where 70a705a1, issue-stronghold-wall-no-collect bae31011. Off branches waiting on race counts: issue-fortress-blaze-cue b0378eeb, issue-reserve-climb-not-wait bda7cabf, issue-stronghold-tools-tries 77fc88d6, issue-cast-step-off-level 1030b9d8.

## HANDOFF Dec 21, 7:40 AM
- Out: races 2024 (jungle 6b3c8b58), 2036 (rods copy f2585086 iron_kit snapshot, blaze cue), 2043 (mountain-portal c42cdb9c), 2045 (jungle c42cdb9c 2 lanes), 2053 (rods copy 17842740 from spawn 2 lanes, step off). 13 jobs held: nothing more until a race ends.
- CI owed at 5 or fewer: issue-cast-stall-says-where 70a705a1, issue-stronghold-wall-no-collect bae31011. Off branches waiting on race counts: issue-fortress-blaze-cue b0378eeb, issue-reserve-climb-not-wait bda7cabf, issue-stronghold-tools-tries 77fc88d6, issue-cast-step-off-level 1030b9d8.

## HANDOFF Dec 21, 7:51 AM
- 2024 read: 0 of 3; the search covers south and east of the fix and never north of z -1602; the frame is at z -1581 (journal 7:51 AM). Probe 2056 out (why, lane 0 at 75,000, blocks round (110, -38, -1592) radius 24, y -40..-36): read whether stone-brick corridors lie between z -1602 and z -1585 and where they join the walked part (the bot's walked region is x 81..142, z -1688..-1602).
- Out: races 2036 (rods copy f2585086 iron_kit snapshot, blaze cue), 2043 (mountain-portal c42cdb9c), 2045 (jungle c42cdb9c 2 lanes), 2053 (rods copy 17842740 from spawn 2 lanes); probe 2056. 11 jobs held.
- CI owed at 5 or fewer: issue-cast-stall-says-where 70a705a1, issue-stronghold-wall-no-collect bae31011. Off branches waiting on race counts: issue-fortress-blaze-cue b0378eeb, issue-reserve-climb-not-wait bda7cabf (0 firings in 2024), issue-stronghold-tools-tries 77fc88d6, issue-cast-step-off-level 1030b9d8.

## HANDOFF Dec 21, 8:03 AM
- Out: probe 2061 (issue-stronghold-doors 1f97eda6, clippy + plan tests); race 2036 (rods copy f2585086, iron_kit snapshot 4x1 cap 72000, run 50816611770); race 2043 (mountain-portal 3x1 cap 96000, copy c42cdb9c, run 50820861034); race 2045 (jungle 2 lanes, c42cdb9c, run 50824717222); race 2053 queued (rods copy 17842740 from spawn, 2 lanes cap 72000).
- 2061 green → merge issue-stronghold-doors into issue-stronghold-practice-on (c42cdb9c) with `doors = true` in goals.toml, probe the copy (only the 2 keep failures expected), race jungle 3x1 cap 96000. Count "stronghold door dug at", "stronghold door walk to", "…: no walk", walk targets north of z -1602 (tools/walk-extent.ts), passes. If the door is dug and the bot still stops at z -1590, the iron bars' one-cell gap (also awkward in path.rs) is next.
- 2056's map of the jungle stronghold is in the journal (Dec 21 8:03 AM).
- 2036: count "walk to the blazes at" / "dig to the blazes at", spawner stage after, blaze deaths, "cast stalled … stood:". 2043 / 2045: "pickaxes first" / "pickaxes short", uses at the level, "climb out for wood" during the search, walls of 96, passes, start deaths on mountain-portal. 2053: "cast: step off the floor to be dug", "cast stalled", lit ticks.
- Ready for CI (8 jobs, when I hold 5 or fewer) then PR + merge: issue-cast-stall-says-where 70a705a1, issue-stronghold-wall-no-collect bae31011.
- Waiting on race counts: issue-fortress-blaze-cue b0378eeb, issue-reserve-climb-not-wait bda7cabf, issue-stronghold-tools-tries 77fc88d6, issue-cast-step-off-level 1030b9d8, issue-stronghold-doors 1f97eda6.
- Still owed: the director's depth-from-the-world for the stronghold search; the manager's answer on a second fortress snapshot (ask.txt Dec 21 5:35 / 5:50 AM); a why on 1957 lane 0; pearls ON arms 1594 / 1612 "line look-out".

## HANDOFF Dec 21, 8:15 AM
- Out: probe 2064 (stronghold copy ee6d08e5 = c42cdb9c + doors on); races 2036 (run 50816611770), 2043 (50820861034), 2045 (50824717222), 2053 (50829793889, rods copy 17842740 from spawn).
- 2064 with only the 2 keep failures → `run-request race.yml issue-stronghold-practice-on --priority proof goal=race cap=96000 minutes=100 bots=1 lanes=3 start=snapshot snapshot=race-50446019020/snapshot-overworld-50446019020-race-50446019020-lane-0.tar.zst seed=jungle` (check the earlier jungle request's exact form in the journal first; keep under 13 jobs). Count "stronghold door dug at", "stronghold door walk to", "…: no walk", targets north of z -1602, passes.
- The rest as in the 8:03 AM handoff.

## HANDOFF Dec 21, 8:20 AM
- Out: probe 2064 (stronghold copy ee6d08e5, doors on); races 2043 (run 50820861034, mountain-portal), 2045 (50824717222, jungle), 2053 (50829793889, rods copy 17842740 from spawn).
- 2064 with only the 2 keep failures → jungle race on the copy, 3x1 cap 96000 minutes 100 (form in the 8:15 AM handoff).
- 2036 read (journal 8:20 AM). Two things from it:
  1. Blaze cue b0378eeb finds the spawner (1 of 1) but walks the bot into 7 blazes at health 13. Change before any merge: heal first, approach by dig. Also read why "stage spawner" was not written with the spawner known.
  2. The lava search: with cast_first the copy descends at once and tunnels blind at y -54 for 40,000+ ticks (2 of 4 here, 2 of 4 in 2020) with a 13-source pool 45 blocks off on the surface. Read main's behaviour at the same point (gym iron_kit > nether rows, seed fresh-133717247670192304) before building; candidates: a surface look-round before the descent, or cave-following at the lava level. Lane 0's cast at 48,520 (405, -54, 55): unread what became of it.
- 2053: also count "tunnel (no exposed None in sight" and the tick of the first "note cast at".
- The rest as in the 8:03 AM handoff.

## HANDOFF Dec 21, 8:27 AM
- Out: race 2067 (jungle 4x1 cap 96000, stronghold copy ee6d08e5 with doors on); races 2043 (run 50820861034, mountain-portal, c42cdb9c), 2045 (50824717222, jungle, c42cdb9c), 2053 (50829793889, rods copy 17842740 from spawn). 11 jobs.
- 2067 counts: door notes, targets north of z -1602, passes. The other reads and next steps as in the 8:20 AM and 8:03 AM handoffs (blaze cue approach; the lava search read on main; CI for issue-cast-stall-says-where and issue-stronghold-wall-no-collect when 5 or fewer jobs are held).

## HANDOFF Dec 21, 8:55 AM
- Out: race 2067 (jungle 4x1, stronghold copy ee6d08e5, doors on, run 50838677972); race 2045 (jungle 2 lanes, c42cdb9c, run 50824717222); race 2053 (rods copy 17842740 from spawn, run 50829793889). 8 jobs by lanes.
- 2043 read: mountain-portal 2 of 3 to the portal room on c42cdb9c (journal 8:55 AM). The stronghold set that did it: search_floor from the bricks, corridor walks + tunnels, wall_floors false, search_digs 1, climb_not_wait, tools tries. Next for the leg: 2067's door result on jungle, then assemble ONE clean branch of that set for main (each switch on in goals.toml needs its paired evidence written in the PR body: jungle + mountain-portal rows), CI, PR. tools_tries: ship 2, not 8.
- Free capacity now: CI for issue-cast-stall-says-where 70a705a1 (8 jobs) fits only when I hold 5 or fewer.
- The rest as in the 8:20 AM handoff (blaze cue approach; the lava search read on main).

## HANDOFF Dec 21, 8:59 AM
- Out: probe 2076 (why on race 50829793889 lane 0 at 30,000, blocks round (-23, 60, -30)); race 2067 (jungle 4x1, copy ee6d08e5 doors on, run 50838677972); race 2045 (jungle 2 lanes c42cdb9c, run 50824717222). 7 jobs.
- 2076: says what holds the bot at feet 59.20 in the pond over its own stairs (a lid at y 61, or a one-cell hole with no step). Then the fix in the escape (dig the lid / lay a block under the feet / climb the hole's side), with a unit test on that hand-built view.
- 2053 gave no count for step-off, the stall note or the blaze cue. They need another rods race; hold it until the blaze cue's approach is changed (heal first, dig) so one race counts both.
- The rest as in the 8:55 AM and 8:20 AM handoffs.

## HANDOFF Dec 21, 9:00 AM
- Out: race 2077 (rods copy 17842740, gym fortress snapshot 4x1 cap 24000: the blaze cue's count; OFF rows are 2008 and 2016, 0 of 8 to the spawner); probe 2076 (why, pond); race 2067 (jungle, doors); race 2045 (jungle, c42cdb9c). 11 jobs.
- The blaze cue is not changed (journal 9:00 AM): the death in 2036 was the yard fight. 2077 better than 0 of 4 to the spawner → CI + PR for issue-fortress-blaze-cue b0378eeb (off by default; the PR turns nothing on without 8 an arm: ask a second 4 then).
- The rest as in the 8:59 AM handoff.

## HANDOFF Dec 21, 9:07 AM
- Out: race 2067 (jungle 4x1, copy ee6d08e5 doors on, run 50838677972); race 2077 queued (rods copy, gym fortress snapshot 4x1, blaze cue count); probe 2076 (why, pond; not on the board at 9:05, no message yet: if no message comes, `tools/run-mine list`).
- 2045 read: jungle 0 of 2 on c42cdb9c, the door as in 2024. New dead end: "stronghold search over" → "eye throw 3 (refine) waits (no open sky over the feet)" forever; needs a climb to the sky in that state (build after 2067 is read; unit test: under rock with the search over, the task is stairs up, not idle).
- The rest as in the 9:00 AM handoff.

## HANDOFF Dec 21, 9:08 AM
- Out: probe 2081 (issue-eyes-throw-climb dcf538ce); race 2067 (jungle 4x1, copy ee6d08e5 doors on); race 2077 (rods copy, gym fortress snapshot 4x1, blaze cue count); probe 2076 (why, pond: no message yet).
- 2081 green → merge issue-eyes-throw-climb into the stronghold copy with `throw_climb = true` (after 2067 is read, so the copy's head changes once), probe, and it rides the next jungle race: count "stairs up to the sky".
- The rest as in the 9:07 AM handoff.

## HANDOFF Dec 21, 9:11 AM
- Out: probes 2081 (issue-eyes-throw-climb dcf538ce) and 2082 (issue-escape-pocket-lid ce90ca29); race 2067 (jungle 4x1, copy ee6d08e5 doors on); race 2077 (rods copy 17842740, gym fortress snapshot 4x1, blaze cue count).
- 2082 green → merge issue-escape-pocket-lid into issue-cast-first-food-on (the switch is already true there), probe the copy (2 cast_first failures expected). 2081 green → throw_climb into the stronghold copy after 2067 is read.
- The rest as in the 9:08 AM and 9:07 AM handoffs.

## HANDOFF Dec 21, 9:20 AM (the director's inventory: every off switch and kept copy, its evidence, its fate)
Out: probes 2087 (issue-switches-on 97f58cdd) and 2088 (issue-stronghold-set-on e3fcc3c7), both "clippy --workspace + cargo test -p plan -p world --no-fail-fast"; probes 2081, 2082; race 2067 (jungle 4x1, copy ee6d08e5, doors on). 2077 cancelled.
NEXT: read each probe's failing tests, fix on the branch, `run-request ci.yml <branch> --priority merge-ci`, PR (body in agents/lead/pr-<branch>.md, ready.txt, director/verified.txt), merge; switches first, then rebase the set on the new main (merge main in; goals.toml will conflict at the five keys) and its own CI. Both in main before 1 PM.

A. ON in main via issue-switches-on (proven by their own measure):
- [pearls] restock_floor_reach 8: race 50452247639 on (6 lone bots) against 50435183072 off (6): pearls picked 6 against 0, floor digs 103 against 405, no-progress ends 1 against 6.
- [pearls] hole_cells 4: race 50464835833 (5 bots) against 50452247639 (6): pearls_9 2 of 5 against 0 of 6, NoPaths 69 against 317.
- [survival] cast_dry_wall true: surface casts that asked for it lit 5 of 5 (1907, 1923, 1952, 1981, 2053); off, 6 of 7 casts at that spawn ended Exposed (1871); under ground no difference (1943 against 1946, 3 of 3 both).
- route.toml travel_target_by_dimension true: race 50467358763: fired in 2 of 9 Nether bots, both reached the fortress; the cause was 10 of 39 Nether bots in the Dec 18 9 PM sprint.
- [pearls] look_line true: FLAT by my count (1594 + 1612 on, 8 bots; 1559 + 1582 off, 6: pearls a bot 1.0 against 1.0; provokes 3.75 against 3.0 in the first four). On because the director's entry names it. Flat on the gym's forest rows after the sprint → delete code and switch.

B. ON in main via issue-stronghold-set-on (proven as a set, copy against main: jungle 5 of 70, mountain-portal 5 of 34, main's gym rows 0 of 60; 2043: 2 of 3 to the portal room, levels y -17 / -15 from the bricks against jungle's -40):
- [stronghold] search_floor -40 as the bound with the level from exposed bricks, search_down 8, corridor_walks 60, corridor_tunnels 60, wall_breaks 96 (pair 24 against 4: 3 of 9 against 0 of 8), wall_floors false, wall_collect false, tools_wood_reach 64, tools_tries 2, tools_uses_a_block 3, search_sidestep 0 (code in, off: 0 firings counted).
- [tool_reserve] search_digs 1 (2043 lane 2 passed by it; 2045 lane 1 ended with no pickaxe by it: issue-eyes-throw-climb is its mend), climb_not_wait true (2043: 3 of 3 at the start, all left alive; 2 of 6 died there before), full_spill true (fired once, made its pickaxe).
- [overland] hold_near/hold_share, ocean_wide 97, bridge_max 96, bridge_fits, filler_min 104 / filler_to 160, pocket_expansions 64, wet_plants, bridge_air_drop 3, afloat_no_turn, stairs_edge_step, shaft_sky_rises 4, night_push 192 (flat on 1 bot, helped 2 of 3 in 1797: stays in the set as raced; first to delete if the gym says flat); [boat] open_water 2000, cross_min 8.
- [eyes] roof_digs 4, open_walks_max 12, drop_behind, walks_hold, open_dry, sky_wait_max 1200, cap_needs_fix.
- keep.toml netherrack 256 at stronghold_aim.
- Not proven piece by piece: only as the set. The risk to earlier legs is climb_not_wait and full_spill (they act before the overworld return too); the sprint is their check.
- doors: OFF in the set until 2067 is read. On if a door is dug and a bot passes north of z -1602.

C. Stays off / on a copy, not proven yet (keep, with what each waits for):
- issue-fortress-blaze-cue b0378eeb: found the spawner 1 of 1 (2036 lane 1); needs 4+ arrivals (2077 to be asked again after CI).
- issue-escape-pocket-lid ce90ca29: the case seen on 3 worlds, 0 firings (the rule missed each time for a different reason: ice, then water in the head's cell).
- issue-escape-wall-clears 3591f2cc: fired once and worked (1947).
- issue-cast-step-off-level 1030b9d8, issue-cast-stall-says-where 70a705a1 (a note only: merge), issue-place-stand-cell 58fa9338, issue-relocate-pit 8dc4de11 (0 firings), issue-eyes-throw-climb dcf538ce, issue-stronghold-doors 1f97eda6, issue-stronghold-left-kept 372a776e.
- Older switches on main never judged by me: [survival] bow_answer, [eyes] night_throws, [end_kit] dragon_helmet / whom_behaviour, [barter] enabled / stand, route armour_after_kit, the always ladder (race 1096 on against the 9 AM Dec 18 sprint: nether 44 against 40, fortress 15 against 20, spawner 5 against 9, deaths 57 against 47: mixed, stays off).

D. FLAT or worse → delete (after the two ON PRs; code and switch):
- [pearls] site_level (1534: flat, 0 passes in 6) and [pearls] descend (parked with it): on main as code, off.
- cast_food 36 / issue-cast-first-food 282cc912 (1863: the look did not fire; 1892: gained nothing; the copy is worse than main at the first cast, 2 of 8 lit by 30,000 against 6 of 8 by 22,400, and sends bots down to tunnel blind for lava: 2 of 4 in 2020 and 2036): branch only; the rods copy issue-cast-first-food-on is retired with it.
- issue-fortress-raised-floors 6e40bd16 and its -on copy (2016: 0 of 4 against 0 of 4): branch only.
- night_push if the gym row says flat.

E. Then the three zeros in the director's order: spawner > rods_7 (read 6 gym lanes locally: one cause, one fix), forest > pearls_6, portal_room > armed (0 of 48 real, 1 of 1 practice: what differs; 2043's two bots both ended at the cap in "end kit": start there).

## HANDOFF Dec 21, 9:23 AM box clock (after the director's 9:45 AM entry: ONE leg, spawner > rods_7)
PARKED, one line each (do not work these today):
- issue-switches-on 97f58cdd: five proven switches on in config; probe 2087 out; needs its failing tests fixed, CI, PR.
- issue-stronghold-set-on e3fcc3c7: the stronghold copy made mergeable (doors off, tools_tries 2); probe 2088 out; needs CI, PR.
- issue-stronghold-practice-on ee6d08e5 (copy, doors on): race 2067 running on jungle; read after this leg.
- issue-cast-first-food-on 17842740 (rods copy): retire (cast-first is worse than main at the first cast); its good parts are separate branches.
- issue-eyes-throw-climb dcf538ce (probe 2081), issue-escape-pocket-lid ce90ca29 (probe 2082), issue-stronghold-doors 1f97eda6, issue-fortress-blaze-cue b0378eeb: built, off, unraced.
- The full inventory with evidence: HANDOFF Dec 21, 9:20 AM above.
THE LEG: spawner > rods_7.
- Table done (journal, this time): fed 4 of 6 against real 0 of 8. Causes in order: arrival at health 15 with no shield beside a blaze (real A: dead in 160 ticks); food (3 beef against 32: no healing, rest to no-progress); the fight on the open deck. Shields are not the difference.
- Design (director): a walled 1x2 cell with a roof beside the spawner, one opening at head height toward it; hit through it, shield up between swings, eat inside, rods through the opening or one step out with no blaze in sight; a pure chooser; notes for cell built, hit, rod taken, step out. Prior nook (issue-built-post) failed: 0 swings from a cell on the deck's edge, and it could not begin under the defend row. Answers: built before the fight from the tunnel's end, beside the spawner block (blazes appear within 4 of it), the defend row does not pull the bot out.
- NEXT: `git show origin/issue-built-post:crates/plan/src/post.rs`, cover::nook_block, defend's Stance::Fight entry and the spawner task (lib.rs ~5663 spawner_task; "fight post" in defend.rs); write `crates/plan/src/cell.rs` + config switch (off), unit tests, probe, then a 1-bot firing run on real B's snapshot (find its name in /workspace/scratch/rods/b/report-50565980035.toml: re-download with `gh release download race-50565980035 -R BridgerB/ruststeve -p 'report-*'`), cap 6000. Then the proof: 3 worlds, 4 lanes of 1, on against off (the gym's main rows are OFF). Bar: 4 of 12 with 7 rods, then ON in main.
- Tools: /workspace/tools/arrival-table.ts <lanes dir>, blaze-fight.ts, spawner-fights.ts.

## HANDOFF Dec 21, 12:20 PM (after the director's 10:30 and 11:30 AM entries: ONE item, the food gate; the cell above waits)
- THE ITEM: the bot enters the Nether with 32 cooked food, as a gate of the portal step built as rows so armour fits second.
- Step 1 done: issue-food-gate bbb51dab (worktree /workspace/wt/issue-food-gate, off main 0b1159cc). plan::portal_gate: pure step(view, tick, rules) -> Off / Make(row) / Over(row) over config/portal_gate.toml's rows (food: want 32, clock 12,000, read; armour: want 4, read = false); each row's `since` is in the view and kept once set, so a row over its clock stays over and does not hold the next. Switch config/route.toml portal_gate = false, world::stage::ROUTE_PORTAL_GATE. Nothing reads it yet. CI request 2144 out on that head.
- Step 2 (next turn): wire it. Plan fields `portal_gate: bool` (serde default from the const, as armour_after_kit at lib.rs 1036 / 11289) and the food row's since (use the Ledger if a (what, until) entry fits, not a new *_since field); call the step at lib.rs ~5060 ahead of the nether-kit row; Make(Food): animals hunted where seen stay on past `readied` (lib.rs 4747 provisioning, 6478 clean_flow), raw meat cooked in the kit's furnace at the portal; notes "portal gate: food" on start, "portal gate: food met <n>", "portal gate: food over <n> of 32". Count of cooked pieces: see plan::food for which kinds count.
- Step 3: probe on a real iron_kit snapshot for the notes firing; then the pair, 8 lone bots an arm on 3 worlds from real iron_kit snapshots, on against off: share entering the Nether, food on entry, ticks to entry; then the same bots with until=rods_7. The bar is rods.
- Parked list and the cell design: the 9:23 AM HANDOFF above.

## HANDOFF Dec 21, 12:50 PM (the food gate; replaces step 2 of the 12:20 PM HANDOFF)
- issue-food-gate bbb51dab: CI green (run 50877757700). Pure step and table only; nothing wired.
- Read (journal 12:50 PM, tool /workspace/tools/food-road.ts <lanes dir>; batches of sprint 50796535952 re-download into /workspace/scratch/s5am): 38 entrants, mean 4.9 pieces on entry, 26 of 38 with 0 hunts after the opening stocking, 35 of 38 at y 60+ when the kit came whole. The row runs THERE, before the descent, not at the lit portal.
- Step 2 (next turn), in order:
  1. Read 3 bots with 0 later hunts and 20,000+ ticks kit-to-Nether (rs-l01-b13, rs-l05-b00, rs-l02-b07): senses rows for animals in view after the kit note; is it "none seen" or "seen, not hunted"?
  2. Wire in clean_flow's cast_first branch (lib.rs 6505), after the logs: with self.portal_gate on, call portal_gate::step (view.at_portal = kit whole, not yet readied; rename the field's doc, not the field). Make(Food): `animal_look` (lib.rs 6687's call) while it gives a task, Flow::Cook when raw meat is held (cook_goal_with already asks for it), else Flow::Task(Idle)/fall through; Over or Off: readied = true as today. Food held = cooked pieces (shield::COOKED). Plan fields: portal_gate (serde default from world::stage::ROUTE_PORTAL_GATE) and the food row's since. `provisioning` (4748) must count against the row's 32 while the gate is on (meat_stock is 30: check config/goals.toml [survival]).
  3. Notes: "portal gate: food begun", "portal gate: food met", "portal gate: food over" with pieces, raw, ticks.
- Step 3: probe on a real iron_kit snapshot of 50796535952 (snapshot-iron_kit-50796535952-race-50796535952-lane-N), then the pair on 3 worlds, on against off, until=nether then until=rods_7. The bar is rods.

## HANDOFF Dec 21, 1:03 PM (the food gate; newest)
- issue-food-gate b245eee8 (worktree /workspace/wt/issue-food-gate): step 1 (pure step, table, switch off; CI green on bbb51dab, run 50877757700) + step 2 (wired in clean_flow's cast_first branch, `Plan::food_gate`, lib.rs ~8650; Plan fields portal_gate and gate). CI request 2164 out on b245eee8.
- On 2164 green: branch issue-food-gate-on off it with config/route.toml portal_gate = true (the constant's test in portal_gate.rs asserts off: change that assert on the copy only), push, then ONE firing probe: a 1-lane race from a real iron_kit snapshot of sprint 50796535952 (snapshot-iron_kit-50796535952-race-50796535952-lane-N; find the race.yml inputs of an earlier snapshot race in JOURNAL, e.g. the 2:18 AM entries, or `gh release view race-<id>` race-inputs toml), 8 bots, until=nether, short cap. Count with /workspace/tools/count-notes.ts: "portal gate: food begun / met / held / over" and read 2 ledgers: does animal_look walk, does the hunt row take prey, does Flow::Cook cook at a furnace (or stall), ticks spent.
- 2164 red: fix the compile or test, push, request again.
- Then the pair (director 1:00 PM): real iron_kit snapshots, 3 worlds, 12+ lone bots an arm, until=rods_7, on against off. Count on entry: food held, ticks kit to Nether, bots lost before the portal. /workspace/tools/food-road.ts gives food on entry and the ticks.
- Open choices to judge in the pair: dusk ends the row (no night wait); cooked pieces only count as met (shield::COOKED; bread does not); clock 12,000.
- Parked list and the cell design: the 9:23 AM HANDOFF.

## HANDOFF Dec 21, 1:20 PM (the food gate; newest)
- issue-food-gate b245eee8 (off): CI request 2164 = run 50888900954, in progress at 1:18 PM. Red: fix on issue-food-gate, merge into issue-food-gate-on, push both, request CI again.
- issue-food-gate-on 8e734f92 (race copy, never merge; worktree /workspace/wt/issue-food-gate-on). Firing probe 2166 out: `run-request race.yml issue-food-gate-on --priority proof goal=race cap=60000 until=nether minutes=70 bots=8 lanes=1 start=snapshot snapshot=race-50796535952/snapshot-iron_kit-50796535952-race-50796535952-lane-4.tar.zst seed=fresh-107934366490280132`.
- When 2166 ends: download its batches into /workspace/scratch, `node /workspace/tools/count-notes.ts` for the four "portal gate: food" notes, `node /workspace/tools/food-road.ts <lanes dir>` for food on entry and ticks, read 2 ledgers from the begin note on. Firing and cooking: request the pair. Not firing, or the cook stalls: fix first.
- The pair (director 1:00 PM): iron_kit snapshots of 50796535952 lanes 3, 4, 5 (fresh-231857702983618108, fresh-107934366490280132, fresh-600186174023674798), lone bots, 12+ an arm = lanes=4 bots=1 per world per arm, and it runs past the Nether: until=rods_7, cap ~120000 (check minutes against the workflow's limit), ON = issue-food-gate-on, OFF = main. 24 jobs in all against my cap of 12: ON arm first (12 jobs), OFF when it frees, or ask whether the gym's main rows from these snapshots serve as OFF.
- Open choices to judge: dusk ends the row; only shield::COOKED counts; clock 12,000.

## HANDOFF Dec 21, 1:35 PM (the food gate; newest; the 1:20 PM entry's steps stand)
- issue-food-gate b245eee8: CI green (run 50888900954). issue-food-gate-on 8e734f92: race copy.
- Out: probe 2166 = run 50890782682 (ON, lane 4 world, 8 bots, until=nether). Pair OFF on main: 2168 (lane 3 world), 2169 (lane 5 world), 4 x 1, until=rods_7, cap 120000, minutes 115. 9 jobs held.
- Owed: OFF lane 4 world (same inputs, snapshot ...-lane-4.tar.zst seed=fresh-107934366490280132) when 3 jobs free under my 12; the three ON races on issue-food-gate-on (same inputs as the OFF ones) once 2166 shows the row firing and cooking.

## HANDOFF Dec 21, 1:43 PM (the food gate; newest; the 1:20 PM entry's steps stand)
- Out: probe 2166 = run 50890782682 (ON, lane 4 world, 8 bots, until=nether; interim evidence on release race-50890782682). Pair OFF on main: 2173 (lane 3 world), 2174 (lane 5 world), 4 x 1, until=rods_7, cap 120000, minutes=125. 2168/2169 failed the pre-flight (minutes 115): ignore their messages.
- race.yml pre-flight: minutes >= cap / 1200 + 20. Every cap 120000 request carries minutes=125.
- Owed: OFF on lane 4's world and the three ON races (issue-food-gate-on), same inputs, after the probe shows the row firing and cooking.

## HANDOFF Dec 21, 2:00 PM (the food gate; newest)
- Probe 2166 (run 50890782682, still running to until=nether) says: the row fires (6 of 8 began on the surface) and gains 0 food on fresh-107934366490280132: 0 hunts, 5 ended at dusk with 0 of 32 after 1,136 to 10,054 ticks. Journal 2:00 PM has the numbers.
- DO NOT request the ON arm yet. Fix the look first, on issue-food-gate (then merge into issue-food-gate-on):
  1. Read `opening_food` (lib.rs, called at clean_flow's first stocking), food::covers / food::plan / food::Look (food.rs 277-420): the opening look walks toward an animal seen far off. Give Make(Food) that look in place of bare animal_look; the begin note counts animals in view at any distance, not only within hunt_radius.
  2. Dusk: do not end the row; choose between waiting the night as stock_waits_night does (lib.rs ~6660, Idle + retry, clock paused) and going down. A player sleeps or waits; the clock must not run at night if it waits.
  3. Unit test what is pure; CI; a second firing probe on a world with land near (lane 3 or 5's iron_kit snapshot), 8 bots, until=nether.
- When 2166 ends: its final report for b00/b01's ends (lost in the row's walk through water, or before it?), share entering the Nether and ticks to entry against the sprint's lane 4 on main (tools/food-road.ts).
- Running/queued besides: pair OFF on main 2173 (lane 3 world), 2174 (lane 5 world): keep, they are the baseline whatever the row becomes. Owed later: OFF lane 4 world, three ON races.
- race.yml pre-flight: minutes >= cap / 1200 + 20.

## HANDOFF Dec 21, 2:03 PM (the food gate; newest)
- issue-food-gate 3620aa51 (off): step, table, wiring at the kit, reach 48 for the hunt on every overworld step while the gate runs, the seen-not-hunted count in both arms. Copy issue-food-gate-on df8d0915. CI request 2180 out (red: fix, merge into the copy, push both, request again).
- Running: probe 2166 = run 50890782682 (ON at b245eee8's logic, lane 4 world; read its final report for b00/b01's ends and entry numbers). Pair OFF from iron_kit on main: 2173 = run 50897572485 (lane 3 world), 2174 = run 50897596509 (lane 5 world), until=rods_7.
- Queued: probe 2 = 2181 (ON df8d0915, stone_pickaxe snapshot lane 3, 8 bots, until=nether, cap 72000). Read: hunts after the start, "food animal seen, not hunted" count and distances (tools/count-notes.ts), food at "portal gate: food begun", food on entry (tools/food-road.ts).
- Still to build on issue-food-gate: (1) the gate's own look goes toward animals seen (opening_food / food::covers), (2) dusk does not end the row (wait the night as stock_waits_night, clock paused, or go down), (3) raw meat into a furnace whenever one burns (director 2:10 PM; see travel.cook_due / cook_held, lib.rs ~8119 and 2411).
- The pair: ask.txt 2:03 PM proposes stone_pickaxe snapshots (lanes 3, 4, 5), cap 140000, minutes 140, 4 x 1 a world an arm; counts (director): animals seen and not hunted before the gate, food when the kit comes whole, food on entry, ticks kit to Nether, bots lost before the portal, then rods. Bots on a world with no animal in sight all run: count them before designing a second source.
- race.yml pre-flight: minutes >= cap / 1200 + 20.

## HANDOFF Dec 21, 2:16 PM (the food gate; newest)
- issue-food-gate 8b0358f1 (off): + the row's look toward covers seen, one night waited with the clock stopped. Copy issue-food-gate-on edc0b360. CI request 2180 queued (check which head it ran: `gh api "repos/BridgerB/ruststeve/actions/runs?branch=issue-food-gate&per_page=3"`; if it ran 3620aa51, request CI again for 8b0358f1).
- Running: probe 1 = run 50890782682 (b245eee8 logic, iron_kit, lane 4 world). Probe 2 = 2181 = run 50898735777 (df8d0915: reach 48 + count, OLD gate look; stone_pickaxe, lane 3 world, until=nether, cap 72000). Pair OFF from iron_kit on main: 2173 = run 50897572485, 2174 = run 50897596509, until=rods_7.
- Read in probe 2: hunts after the start and their prey distances, "food animal seen, not hunted" count and distances (is 48 the right reach?), food at "portal gate: food begun", food on entry, bots lost in hunts.
- Then: a probe 3 on edc0b360 only if probe 2's bots still reach the kit short (the new look and the night wait are unproven: no run has fired them); else straight to the pair from stone_pickaxe snapshots (ask.txt 2:03 PM), lanes 3, 4, 5, 4 x 1 a world an arm, cap 140000, minutes 140, ON = issue-food-gate-on, OFF = issue-food-gate (so the OFF arm writes the seen-not-hunted count too), my cap of 12 jobs: one arm at a time or 2 worlds each.
- Still to build: raw meat into a furnace whenever one burns (travel.cook_due / cook_held, lib.rs ~8119 and 2411).
- race.yml pre-flight: minutes >= cap / 1200 + 20.

## HANDOFF Dec 21, 2:25 PM (addendum to 2:16 PM)
- CI 2180 cancelled (8 jobs do not fit under my cap while the OFF arm runs). Out instead: probe 2183 (plan clippy + tests on issue-food-gate 8b0358f1, 1 job). Full ci.yml before any READY line.
- Probe 2 interim: animals stand 59 to 128 blocks from the start on lane 3's world; reach 48 took none of them at tick 60. At its end: per bot, the nearest "seen, not hunted" distances while short, hunts, food at the kit. Likely change: reach 64 (one number in config/portal_gate.toml), judged on those distances.

## HANDOFF Dec 21, 2:32 PM (the food gate; newest)
- Heads: issue-food-gate da1b8119 (off; reach 96 as a bound, look toward covers, one night waited, seen-not-hunted count). Copy issue-food-gate-on 96d05b4e. My job limit is 14 (director 2:30 PM).
- THE PAIR (stone_pickaxe snapshots of race-50796535952 lanes 3, 4, 5 = fresh-231857702983618108, fresh-107934366490280132, fresh-600186174023674798; 4 x 1, until=rods_7, cap 140000, minutes 140): ON 2185, 2186, 2187 (issue-food-gate-on); OFF 2188, 2189, 2190 (issue-food-gate). Queued in that order.
- FIRST THING next turn: probe 2183 (run 50903760468, plan clippy + tests): red = fix on issue-food-gate, merge into the copy, push; a compile error means the six races fail fast: request them again after the fix. Then, once the first ON race is ~15 minutes in, its evidence-lane-N: hunts and their distances, "food animal seen, not hunted", any "food: walk toward" / "portal gate:" notes, deaths in hunts. Misbehaving (hunts that never end, bots lost chasing): `run-mine cancel` the queued ones, `gh run cancel` my running ones, fix, request again.
- Also to read: probe 1's final report (run 50890782682: b00/b01's ends, Nether entries, ticks); probe 2 (run 50898735777) at its end; the iron_kit OFF baseline 2173 = run 50897572485, 2174 = run 50897596509.
- The pair's counts (director): animals seen and not hunted before the gate (per bot), food when the kit comes whole, food on entry, ticks kit to Nether, bots lost before the portal, rods. Bots that see no animal all run: count them before any second source. Tools: /workspace/tools/food-road.ts, count-notes.ts; extend food-road.ts with the seen-not-hunted count and food at "portal gate: food begun".
- Still to build: raw meat into a furnace whenever one burns.
- race.yml pre-flight: minutes >= cap / 1200 + 20.

## HANDOFF Dec 21, 2:45 PM (addendum to 2:32 PM, which stands)
- Probe 1 final read (journal 2:45 PM): 1 of 8 to the Nether, 0 food; rs-l00-b00 lost in the row's walk at health 6. To build with the furnace step: the row does not walk out hurt (a health floor from config, eat/heal first).
- At 2:40 PM the six pair requests were still queued with 4 runners free and 8 of my 14 jobs held; probe 2183 (run 50903760468, head 8b0358f1) in progress. If the pair has not started by the next turn, write it in ask.txt (the scheduler's limit for lead may still read 12).

## HANDOFF Dec 21, 2:50 PM (the food gate; newest; 2:32 PM's pair details stand)
- HOLD: do NOT push to issue-food-gate or issue-food-gate-on until 2186, 2187, 2188, 2189, 2190 have all started (check run-board): a queued race takes the branch head at dispatch; the ON arm is 96d05b4e, the OFF arm da1b8119. Verify each run's head_sha when it starts (`gh api repos/BridgerB/ruststeve/actions/runs/<id> --jq .head_sha`).
- Running: pair ON 2185 = run 50904511014 (lane 3 world). Probe 2 = run 50898735777. iron_kit OFF baseline 2173 = run 50897572485, 2174 = run 50897596509.
- Next build, on a NEW branch issue-food-gate-next (off issue-food-gate; push that, not the pair's branches):
  1. Over with raw meat held: cook first (Flow::Cook) for an allowance past the clock: a row field `cook_ticks` (32 pieces x a furnace's 200 ticks = 6,400), note "portal gate: food cooked" at its end. Probe 2's b05 left with 24 cooked + 8 raw.
  2. The row does not walk out hurt (probe 1's b00 shot at health 6 in the row's walk): a health floor from config (see what `eat::eat_to_heal` / heal rules give), eat first.
  3. Raw meat into a furnace whenever one burns (director 2:10 PM): travel.cook_due / cook_held (lib.rs ~8119, 2411).
  4. The bow kit stays open while the row holds `readied` false (b05 was making arrows at 36,000 after the row): check clean_flow's cast_first branch order: bow_kit_close runs only at "cast first: no second stocking". Decide whether that is wanted (it was closed on purpose on the lean route).
- Reads owed: run 50904511014's evidence (new look, night wait: have they fired?), probe 2's final report, the baseline.

## HANDOFF Dec 21, 3:05 PM (addendum; the 2:50 PM HOLD and build list stand)
- Pair: ON 2185 = run 50904511014 (lane 3 world), ON 2186 = run 50908278621 (lane 4 world), both on 96d05b4e. Queued: ON 2187, OFF 2188, 2189, 2190.
- issue-food-gate-next 7a99a5c3 (worktree /workspace/wt/issue-food-gate-next): build step 1 done (cook past the clock). Steps 2 to 4 of the 2:50 PM list remain. Then one probe: `run-request probe.yml issue-food-gate-next --priority proof "command=cargo clippy -p plan --all-targets -- -D warnings && cargo test -q --release -p plan"`, when the pair's races have all started.
