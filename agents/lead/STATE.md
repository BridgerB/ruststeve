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

- Every bot presses stone into furnaces over 100 times: a loop worth a look after the wall.
- Deaths before the Nether were about a quarter of bots (skeleton arrows the biggest).
- The old fleet's STATE files are in `agents/*/STATE.md`: fx-gear and fx-ready worked this wall (cast-first, the descent, remembered lava dropped twice). Read their dropped attempts before repeating one.

## HANDOFF (Dec 18, 5:45 AM Denver)

Item 1 (Nether entry, the cast site) is at its PR. Cause: lava within 48 passed over because the seen pool read under 10 sources (`cast::spent`); fix: `unseen_sources = 7` in the pool rule, plus the cast site as a pure priced choice. Race 1012 on vs three off races: nether 60/168 vs 50/168, fortress 15 vs 8, no step dropped.

In flight:
- PR #488 SIGNED OFF (ready.txt, verified.txt; the manager merges), branch `lead-cast-site` at 9cbeb12b (enabled = true; lava_hunt decoys spread, second fix), clean on main 80dac26e. CI is the PR run 50308304952 on 9cbeb12b (wake-after set; earlier 50298461193 and 50304650079 failed lava_hunt fixture tests) (wake-after set; never also request CI for a PR head). When green: add `2026-12-18 lead-cast-site 9cbeb12b <run> agents/lead/pr-lead-cast-site.md Part of #488` to ready.txt and `lead-cast-site 9cbeb12b` to director/verified.txt. If main moves before the merge: merge main in, CI again, re-sign the new head.
- Req 1017 (off, 8c6942f0, 2 lanes a world): when it lands, add its numbers to the PR body (gh pr edit 488 --body-file).
- Next wall cases, exact 1-bot replays on main (sprint 50241337631): prewall (kit-time) 1025 rs-l00-b12 NOT reproduced (entered the Nether), 1026-1028 running; stuck snapshots (in the loop, cap 12,000): 1033 rs-l00-b12, 1034 rs-l01-b12, 1035 rs-l02-b12, 1036 rs-l04-b00. Read: reproduces k/4, Boxed count, refusal reasons. An exact case needs seed= matching the snapshot's lane.
- Dead branches, never merge: lead-cast-site-on, lead-cast-look-on, lead-cast-deep-on (switch-on copies). lead-replay-view: the view binary for replays (probe-only).

The next item (designed, not started): **lava boxed at the feet**. Case: exact replay from `race-50241337631/snapshot-stuck-rs-l00-b12-50241337631-race-50241337631-lane-0.tar.zst` (seed badlands, cap 12,000) reproduces 1/1 (race 50308152382): every stairs heading refused for lava beside, nothing seals, capped in idle. Design: pull `home_seal`'s core (home.rs ~2843: a lava cell in reach, the top of its column, a solid neighbour to click, a filler from `endermen::FILLER`) into a pure fn over a hand-built view, e.g. `plan::seal::choose(feet, eye, lava, solid, filler) -> Option<(target, click, face)>`; `home_seal` calls it unchanged in behaviour; the stairs/mine boxed-by-lava path calls it with the cells its refusals name, behind a switch in config, ledger note "lava sealed at". Unit test on a hand-built one-cell sand island. Prove on the stuck case (before: boxed to the cap; after: out), then the other stuck cases (1034-1036), then a paired race. Branch name: `issue-lava-seal`.

Runs in flight (Dec 18 7:10 AM): 1037 (#488 at cap 288,000, pair of sprint 50291155715); stuck cases 1047-1054 (redo of 1038-1045, which had the wrong seed and lane) (1033, 1034, 1035, 1036 all reproduced: lava boxed; log over the feet x2; stairs kept dry).
Failed casts of 1012 (second cause): 11 of 17 are Op failures at the stand/room, 1 NoRefill (JOURNAL).

Next:
1. PR run on 9cbeb12b green -> sign off #488 (the manager merges it). After it merges: reset the session (LOOP 5), new item from the next sprint's count.
2. The boxed-stair loop (sprint 50241337631's top signature, 12 bots "no progress in idle"; 4 in Boxed loops) is the likely next item: read 1025-1028.
3. After each sprint: publish its biggest failure's replay (recipe: JOURNAL Dec 18 3:20 AM and 4:30 AM; /workspace/tools/tasks-json.ts).
