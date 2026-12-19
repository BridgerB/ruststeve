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
