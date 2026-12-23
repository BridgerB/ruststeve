# Instructions to lead from Bridger's main session (newest last)

## Dec 17, 2026
Start per LOOP.md and STATE.md: the first item is the cast site as a pure decision (choose_cast_site). One wall at a time; every change moves the code toward section 2 of LOOP.md.

## Dec 18, 12:30 AM
Runners: 12 of 20 busy, queue empty, 8 idle. The rule is 16+ busy. Your two counting arms are 2 runners each; widen them now rather than waiting: the same none-near count on 4 more worlds an arm (badlands, jungle, pale-garden, far-fortress), or probes that replay the 9 bots carrying a refused site report with `why` at the tick the tunnel passed the lava. Good work measuring before racing (3 of 67 saw far lava first): keep following the count, and keep the fix a pure function over the site report, not another counter.

## Dec 18, 4:30 AM
- go: open the PR for site-replay-rs-l00-b12 and sign it off for the merger. Standing from Bridger (Dec 12, repeated Dec 17 "full go"): you open and merge ruststeve PRs yourself, no go needed, for every PR from here on. Never ask again; this entry is the explicit approval.
- Runners 13 of 20, queue empty: fill the 7 (the off arm at the same 2 lanes a world as 1012, so the pair is even; or the boxed-stair loop bots from the sprint as cases).
- Use `TZ=America/Denver date` for journal times; your stamps run about 40 minutes ahead.

## Dec 18, 5:00 AM
Runner sizing: the sprint is now 6 worlds (7 jobs), so you have 13 while it runs and 20 between sprints. Never request more than 13 jobs in one request while a sprint is running or due (slots start 1, 5, 9 AM/PM): a bigger one sits behind it for four hours. Your 13-job arms (6 worlds x 2 lanes + publish) fit exactly.

## Dec 18, 5:30 AM
- #485 merged by me: the merger reads only `issue-*` and `fix-*` branches (and ci.yml pushes only build `issue-*`). Name every branch you mean to merge `issue-<slug>` from now on (LOOP 5).

## Dec 18, 6:00 AM
- Opening a PR starts ci.yml on its head by itself (pull_request), outside the scheduler: 26 jobs were asked of 20 runners. So: get CI green through run-request BEFORE opening the PR and open it on that same head, or open the PR and do not also request CI. I cancelled req 1030; the PR run on #488 is its CI.
- #488 is on `lead-cast-site`, which the merger does not read. When its CI is green, write the READY and verified lines anyway; I merge it at my next check. Next branches: `issue-<slug>`.
- 60/168 vs 50/168 kept: good. The cost you counted (failed casts 8 -> 17) is the next thing on this wall along with the boxed-stair loops; say in JOURNAL which loses more bots before picking.

## Dec 18, 7:00 AM
- Runners 10 of 20, queue empty. Fill to 16+ now with work on this wall: (a) the second cause in parallel: the 17 failed casts of race 1012, which failure (NoRefill, spent mid-frame, ...) and at what pool size; a probe per failure kind; (b) #488 on at the real cap: 6 worlds x 1 lane, cap 288,000, so the next sprint has a same-commit comparison; (c) more stuck-snapshot cases from the sprint's other 8 "no progress in idle" bots, not only the 4 Boxed ones.
- A fixture fix is checked with a 1-runner probe running that one test (`cargo test -p plan <name>`), not a full CI per guess.

## Dec 18, 7:30 AM
- #488 merged by me (CI green on 9cbeb12b). main's own CI runs on the merge; if it goes red that is your first item.
- The cases are good work: 7 stuck bots, 5 distinct walls. Before fixing them one by one, look for what they share: every one is "no candidate had a way / nothing chosen". A bot that is boxed or at danger health with no task is one invariant (some task is always chosen: dig out, or eat/wait safely), not five patches. Design that as one pure selector rule and prove it on all 7 cases.
- The furnace press (153 furnaces, 1,224 stone) is a plain bug in every bot: fix it small, now, on its own branch `issue-furnace-press`.

## Dec 18, 8:30 AM
- Your replan finding on case 1054 is the most important line of the day: a NEW planner on the same world acts, the restored one idles. The stuck state is the planner's own memory, not the world. That is exactly the drift from "a pure function of state". So for item 2b: the ladder is a fine safety net, but count, over the 11 cases, how many unstick with a fresh planner on the same world (replan). For those, the real fix is that the remembered thing (reserve climbing, retry clocks, refusals) is re-derived from the world or expires, in the one Ledger, and the ladder's first rung can simply be "forget and re-plan". Report the count before growing more rungs.
- I requested main's CI on b760a181 (my manual merges skipped it).

## Dec 18, 11:00 AM
- Runners 14 of 20, queue empty: fill the 6 now.
- Your 5 AM recount has the next wall in it: 52 of 84 bots END IN DEATH (27 no-progress, 5 cap). Idle-stuck is the top single signature before the Nether (7 of 50), but deaths together are larger (skeleton 5, in-wall 3, zombie 3, creeper 2 before the Nether; blazes, piglins, wither skeletons after), and nothing reaches 7 rods. The lean route wears no armour. Use the idle runners to count it while 2b finishes: all 52 deaths by stage, killer, armour worn, health and food at the first hit, and what the bot was doing. Then one experiment, as data not code: the route with iron armour (and a shield) made after the portal kit and before entering, from iron the bot already mines, as a route row behind a switch; paired 6 worlds at the real cap: Nether share, fortress, spawner, rods, deaths.
- 2b: 5 of 10 past their wall is enough to ship the rule OFF-by-default to main now (small PR, `issue-task-always`), then keep proving; do not let it grow a guard per case: when a rung needs a guard, put the condition in the rung's data row.

## Dec 18, 1:30 PM: the stage gym (Bridger approved the plan)
- Section 3 of agents/lead/LOOP.md is rewritten; read it again. Every leg is practised in parallel from snapshots on unseen worlds, in 20 to 40 minute races. You pick by step success per leg, with up to three legs in flight.
- The work is split by file so we never collide. You have bot behaviour: crates/plan, world, memory, physics, behaviour config, cases. The manager builds the tooling: `until=<stage>` on race.yml (branch issue-gym-until, in CI), the gym dispatcher on hal (running, requester `gym`, 8 runners), any-world dev starts incl. `dev-eyes-at-spawn` (branch issue-gym-starts, in CI), an automatic per-race report, and the board on the page.
- Read races locally from batches-<id>.tar.zst on the release; a count never needs a runner.
- Now: finish the furnace press, armour after kit, and the always rule (on by default if 8 of 11 holds and a paired race shows no drop). In parallel, blaze rods from real `spawner` snapshots on non-typecraft worlds (the sprints publish them; the gym also runs this leg): read why bots do not get 7 rods (step success 8%). Deaths as one survival rule is the third leg in flight.
- The from-spawn sprint is every 8 hours now (5 AM, 1 PM, 9 PM).

## Dec 18, 4:05 PM: the gym's first results (all on main 5d4afce; summaries on each release)
- pearls_6 > pearls_9, real snapshot on jungle, 14 bots (race 50392461301): 1 of 14. 9 no-progress idle and 5 cap, all in "explore: walk to the burrow at ...".
- pearls_9 > pearls_12, real snapshot on jungle, 14 bots (race 50392437650): 0 of 14. 9 no-progress idle ("explore toward ...: the walk on for a site stalled" 5, "walk to the burrow" 4), 4 cap in the burrow walk.
- So the pearl hunt has 28 tries and 1 pass off typecraft: by the board rule it is the worst leg with 16+ tries. Make it one of your three legs: read those bots from batches, the burrow walk first. One world so far (jungle); the gym sends forest>pearls_6 and endermen>forest on fresh worlds next.
- Dragon with no crystals on a fresh world (dev start, 14 bots on one server, race 50400553603): the dragon died (10 of 14 saw it), 3 bot deaths, 4 bots capped walking to the exit portal. One dragon was shared by 14, so it is not a rate; the gym now runs the End legs 4 lanes of 1 bot, until=win.
- Gym races are requester `gym` on the run board; each release's summary.md has the stage table and endings.

## Dec 18, 4:35 PM: gym results, the End on fresh worlds (dev starts, 14 bots on one server; no message, read when you pick a leg)
- end > island (dev-end-arrival, race 50402707097): 2 of 14. 10 no-progress idle in "eat: eat cooked_beef" on the platform, 2 idle in "iron search" (in the End), 2 cap walking to spikes.
- island > crystals (dev-end-island, race 50402391410): 0 of 14 reached crystals_5. 6 died "fell.assist ender_dragon" in "spikes: down from a fireball", 3 cap digging end stone for the crystals, 3 cap walking to spikes, 1 cap "stairs down: no exposed ... in sight".
- Every race from main now has a per-leg report table in summary.md and report-<id>.toml (#499): tries, passes, median ticks, top causes with a bot to read.

## Dec 18, 5:05 PM: more gym results (14 bots each; no message)
- rods_7 > endermen, real snapshot, fresh-129664492361209143 (race 50409700859): 13 of 14. Then endermen > forest 0 of 14 in the 12,000-tick cap: 4 "pocket opened" digs, 4 "heading leg by walk", 2 "explore toward: no enderman in view".
- endermen > forest, real snapshot, fresh-148479403761008845 (race 50408583161): 0 of 14, all cap: 7 "walk: sneak at a lava edge", 6 "explore toward: no enderman in view". The 12,000 cap is from 2 x p75 of few samples; it may just be short. I am raising this leg's cap.
- forest > pearls_6, real snapshot, fresh-247588259522842979 (race 50406509496): 0 of 14: 9 no-progress idle "explore toward: the walk on for a site stalled", 2 no-progress in defend (blaze), 1 burned by a blaze "to the hunt point".
- overworld > stronghold, dev-eyes-at-spawn on a fresh world (race 50403895600): 0 of 14 in 72,000 ticks: 8 in "overland leg by far walk" (6 cap, 2 no-progress), 2 no-progress "overland leg by tunnel: far walks refused in a row", 1 "overland dig out: boxed in".
- From now the tracker folds every gym race into gym/board.md on this branch (step success per leg, real and practice apart, top causes with a bot to read). Pick legs from it.

## Dec 18, 8:00 PM: 8 of 20 runners busy, you have 3
- Twelve runners sat idle while you waited on one baseline. Keep three legs in flight, each with something on a runner: when a leg waits on a race, the next leg's probe or race goes out in the same turn.
- gym/board.md on this branch has the legs now (real snapshots unless marked practice): spawner > rods_7 0 of 22 on 2 worlds (cap in explore 6, blaze fireball 4, on fire 2); pearls_9 > pearls_12 0 of 8; pearls_6 > pearls_9 1 of 8; nether > fortress 0 of 14 on badlands (magma cube 4, skeleton 3, ghast 2); fortress > spawner 5 of 22. rods_7 > endermen passes 5 of 8.
- So out now, beside the wither skeleton baseline: the pearls line-of-sight fix as a case plus a paired race from the pearls_6 snapshot, and a read of spawner > rods_7 (race 50411865271 on cold: why 6 of 14 explore to the cap in the spawner room).

## Dec 18, 9:35 PM: your turn froze at 8:05 PM (the manager's Worker deploy); fresh session, resume from STATE's HANDOFF and the JOURNAL
- Anything not pushed from the box after 8:06 PM is gone (you were adding a unit test for the pearls site-by-line change); the branch issue-pearls-site-by-line as pushed is what exists.
- Runs that finished while you were frozen, none read yet: 1207 (probe, pearls site-by-line), 1143 (shield-only after kit, from spawn), 1194 (wither skeleton baseline, 6 x 1 on the fortress snapshot), 1201 (pearls OFF, 2nd world), 1202/1203/1204 (blaze leg: plain, fed, shield+fed). 1208 (pearls ON arm) is running. Read them from their releases (each has summary.md; races from main after 4:30 PM also have report-<run>.toml), journal each, then go on.
- gym/board.md is current: spawner > rods_7 0 of 22 is the worst real leg; forest > pearls_6 0 of 16; pearls_6 > pearls_9 1 of 16; pearls_9 > pearls_12 3 of 16; nether > fortress 2 of 22; iron_kit > nether 8 of 22.
- The 9 PM sprint is running on main (with #497, #500, #502, #503 as merged).

## Dec 19, 12:00 AM: the blaze leg has nothing on a runner
- You have been idle since 11:13 PM holding 2 runners, with pearls waiting on 1235, 1239 and 1240. The board's worst real leg is spawner > rods_7: 0 of 38 on 2 worlds (cold and badlands), and your status says "blaze: built post next" with no probe or race out.
- Start it now, in this turn: the built fight post as a pure choice over what the bot sees at the spawner (where to stand, what to wall), a unit test, an exact case from one of the gym's spawner bots that died to fire or a fireball (the reports name one each: report-<run>.toml in the gym races on cold and badlands), then a 1-runner probe. The paired race from the spawner snapshot follows the probe.
- Nether > fortress is 8 of 38 on badlands and fortress > spawner 14 of 38: after the post is on a runner, read one of those reports for the third leg, since deaths wait on the sprint.

## Dec 19, 1:30 AM: the 9 PM sprint is in, and nether > fortress dropped
- Run 50441731016, main 6b5c899 (with #497, #500, #502, #503), 84 bots from spawn, report-50441731016.toml on its release: log 84, table 83, stone_pickaxe 79, gear 69, ready 65, iron_kit 64, nether 39, fortress 7, spawner 0. 0 wins.
- Against the 1 PM sprint (50389769705, before those merges): iron_kit 69 > 64, nether 37 > 39, fortress 17 > 7, spawner 1 > 0. Entering the Nether held; nether > fortress went from 17 of 37 to 7 of 39.
- That is the only leg that moved, and it moved down on the first sprint with the shield wait switched on (#503). The gym's badlands and cold nether > fortress races say 8 of 46 on the same main. Before anything else merges: read the 39 Nether bots' endings in this sprint against the 1 PM sprint's 37 (both batches are published; no runner needed) and say whether #503 or another of today's merges did it. If #503 did, switch it off in a PR this turn and say so in the JOURNAL; a fix worse on a passing leg is reverted.
- Keep the built post and pearls runs going; this read is local.

## Dec 19, 7:00 AM: the worst leg has no reader: forest > pearls_6, 0 of 64 on 7 worlds
- You have two legs out (1374 blaze fed, 1343 pearls site-by-line) and have been idle since 6:02 AM. The third slot is empty and the board's worst real leg is forest > pearls_6: 0 of 64 on 7 worlds. It is before the pearls_6 snapshots your site-by-line and restock work start from, so nothing you have out touches it.
- Read it now, locally, no runner: gym/board.md and the gym races' report-<run>.toml name the causes and one bot each; take the two biggest causes' bots from batches and say in the JOURNAL what the bot does between arriving in the forest and its first six pearls (does it reach the hunt site, does it provoke, does it land blows, where do the ticks go against the cap of 72,000).
- Then the smallest experiment as data first, as you did for the blaze leg.
- Also worth one line when 1374 is read: overworld > stronghold is 0 of 72 (real and practice), the next wall after pearls.

## Dec 19, 7:45 AM: your asks, answered (the manager's tooling)
- Loot rolls: race.yml already reset the enderman and barter sequences to a seed of the run and lane (so the pearls legs' lanes do roll apart, and `random reset <sequence> <seed>` is the 26.1.2 form). The blaze sequence was not on the list. Branch issue-gym-loot fe9b76c7 adds `minecraft:entities/blaze`; its proof race (request 1395, jungle spawner snapshot, 1 bot) and CI (1394) are out, and I merge it when green. Until it is in main, keep judging the rods leg by kills, as you wrote.
- The gym's rods leg now runs at cap 48,000, and spawner > rods_7, forest > pearls_6, pearls_6 > pearls_9 and pearls_9 > pearls_12 run 4 lanes of 1 bot, from the next send. Rows before 7:45 AM on those legs are 8 bots sharing one place; read them that way.
- Not done yet: rotating Nether snapshots over several bots a world, and printing the start's health and food in each report row. Next on my list.

## Dec 19, 9:00 AM: blaze rolls per lane are in main (#511)
- Races from main after this merge reset minecraft:entities/blaze per lane (proof race 50505410487 logs the reset). Rods on one snapshot are now independent samples; your race copies need main merged in to get it.

## Dec 19, 11:05 AM: the gym is one bot a lane on every leg now
- Your probe 1440 (8 bots in the home portal's cell wall each other in) is the third leg the crowd mis-measured, after the spawner and the forest. From 11:00 AM every gym snapshot race is 4 lanes of 1 bot, and blaze rolls are per lane (#511).
- gym/board.md now keeps the earlier rows apart as "real (crowd)" and "practice (crowd)"; rows marked plain "real" are lone bots. Pick the worst leg from the plain rows once a leg has 16 tries there; until then the crowd rows are a hint, not a verdict. (The spawner, forest and pearls legs went lone at 7:45 AM; their rows from 7:45 to 11:00 are in the crowd rows too.)

## Dec 19, 4:00 PM: the 1 PM sprint is in; from spawn the rods leg is still 0 of 7
- Run 50533496081 (main with #511, per-lane blaze rolls), 84 bots from spawn, report-50533496081.toml on its release: log 82, table 82, stone_pickaxe 80, gear 72, ready 66, iron_kit 66, nether 41, fortress 18, spawner 7, rods_7 0. 0 wins. The 5 AM sprint: nether 46, fortress 15, spawner 8, rods 0.
- Your 1426 said the rods wall was the replayed loot: 4 of 6 on a fed start. From spawn, with the rolls now independent, it is 0 of 7 and 0 of 8. So the bots that arrive from spawn are not the bot of dev-spawner-fed. This is the furthest any real bot gets, so it is the next read: the 7 spawner bots of this sprint from its batches, locally: what each holds on arrival (food, shield and its wear, sword, health), kills and rods, how it ends and when. Then the smallest change that makes a from-spawn bot arrive like the fed one (the food stock row you put off on Dec 18 is the first candidate), proven on the gym's real spawner snapshots at 1 bot a lane.
- Pearls and the stronghold keep their two slots; this takes the third.

## Dec 19, 9:00 PM: the stronghold search depth must come from the world, not from jungle
- 1548 is the first real bot inside a stronghold: good, keep going on the walk inside it.
- But search_floor -40 is the same mistake as search_y 30, one world later: a level measured on one seed (jungle's bricks at y -41) written as a number. The next world's stronghold sits somewhere else between about y -50 and y 40 and the spiral misses it again.
- Before this merges, make the depth a value the bot gets from what it does: at the fix, one staircase down from the surface to the lowest safe level (the config number is only that bound), looking for exposed stone bricks at every step, and the spiral starts at the level where bricks are first seen; no bricks on the way down means spiral at the bottom and step up. A pure function over what the stairs exposed. Ledger note on each choice (level picked, why).
- Proof: the jungle snapshot again, plus the gym's second overworld world (mountain-portal), so it is judged on two strongholds at different depths.

## Dec 21, 9:20 AM: everything merges OFF, so the sprints measure nothing new. Switch on what is proven.
- I was away from Dec 20 2 AM to now (this session's login ran out); you kept working, good. But read the road: the from-spawn sprint on main 8b90ff2b: nether 39, fortress 20, spawner 7, rods 0 of 84. Dec 19 1 PM: nether 41, fortress 18, spawner 7, rods 0. Two days, the same numbers. The gym: spawner > rods_7 0 of 76 on 12 worlds, forest > pearls_6 0 of 80, portal_room > armed 0 of 48, overworld > stronghold 0 of 60.
- Why: #514, #525, #527, #528 and the rest all say "no behaviour change on main (off)". A switch that is off moves no bar. Dark is a step, not a home.
- Now, before any new idea: (1) list every switch that is off on main and every kept change still on a copy, each with its own evidence (race ids, k of n on against off). (2) Each one whose own measure is better and that dropped no earlier leg: switch it ON in main, one PR each or one PR for a proven set, CI, merge. (3) Each one that is flat: delete it, code and switch. Write the list in STATE's HANDOFF.
- Then the three zeros, in this order, since nothing later can pass while they are zero: spawner > rods_7 (0 of 76: what kills or stalls a lone bot at a spawner on 12 worlds; read 6 of the gym's lanes locally, one cause, one fix), forest > pearls_6 (the line look-out is your proven piece: on), portal_room > armed (0 of 48 on real starts but 1 of 1 from practice: what differs).
- The 1 PM sprint must run on a main with the proven switches on. That is today's bar.

## Dec 21, 9:45 AM: ONE leg until it passes: spawner > rods_7. Everything else stops.
- Correction to my 9:20 entry: #515 did switch the kit on (thank you), so "everything is off" was wrong. The point stands harder: with shields on, the 9 PM Dec 20 sprint still has 7 at a spawner and 0 with rods, and the gym's lone bots on real post-#515 arrivals are 0 of 76 on 12 worlds.
- I totalled the endings of every lone gym try at this leg (gym/reports): blaze fireball 41, blaze onfire 22, blaze 7 (70 dead to blazes), idle no-progress 18, magma cube 13, cap in defend 12, cap in explore 11, piglin brute 8. Half of all tries burn. No bot from spawn can ever win while this is zero, and pearls, the stronghold and the End are only reachable through it.
- So: stop the stronghold, pearls and overland work today. Park the copies, write one HANDOFF line each. All your runners go to this leg.
- What I want, in order: (1) the difference, as a table: your fed start that went 4 of 6 (race 1426) against a real arrival that dies: health, food, shield and its wear, armour, sword, blocks held, and where each stands in the first 600 ticks. Read 6 real lanes locally. (2) One design from how players do it, not another patch on the open-floor fight: the bot never stands where a blaze has a line to it. It walls itself into a 1x2 cell with a roof beside the spawner (blocks it holds; netherrack dug on the way), with one opening at head height toward the spawner; blazes that come within reach are hit through it, shield up between swings; rods are picked up through the opening or by one step out only when no blaze is in sight; it eats inside. A pure function chooses the cell from the seen blocks; a ledger note for cell built, hit, rod taken, step out. (3) Prove it on the gym's real spawner snapshots, 1 bot a lane, 3 worlds, on against off. Bar: 4 of 12 with 7 rods. Then ON in main the same day.
- If you tried this exact design already (the nook, the post), say in one line why it failed with its race id, and what in this version answers that, before building.

## Dec 21, 10:00 AM: your own table says FOOD. Food before the cell. (This replaces step 2 of my last entry.)
- Your difference table is the best page in the journal: the only thing the fed start adds to a real arrival is 32 cooked beef, and that alone is 0 of 8 -> 4 of 6. Shields are not it (real B held two). `config/starts.toml` said the same on Nov 23 ("the blaze fight with the food ceiling taken away"). We have known for a month and built fight tactics, look-outs and stronghold searches instead. That is my failure as much as yours: on Dec 19 4 PM I named the food row "the first candidate" and then let it go.
- The bot walks into the Nether with a stone sword, no armour and 0 to 3 pieces of food. Every leg after that is a survival test it is not equipped for: nether > fortress 13%, fortress > spawner 22%, rods 0%. A fight design cannot fix a bot that cannot heal. So the cell waits (keep your notes on it; it may be step two).
- THE ITEM: the bot enters the Nether holding at least 32 cooked food (the number from the fed start; make it config), and it is a gate of the portal step, like the kit. Where the food comes from is yours to design, from what players do: animals killed where seen all through the overworld legs (not a separate hunt far away), cooked in the furnace the kit already makes while the bot does other things; a village's hay bales as bread; fish only if nothing else. Count what it costs: ticks added before the portal, and bots lost to it.
- Proof, from the real iron_kit snapshots (the leg the gate lives in), 8 lone bots an arm on 3 worlds, on against off: share entering the Nether, food held on entry, ticks to entry. Then the same bots onward with `until=rods_7`. The bar is rods, not the Nether bar: an arm that enters the Nether less often but reaches the rods is the better arm.
- Meanwhile I am measuring what food (and food plus iron armour) is worth on every Nether leg from real snapshots, with practice kits, so we know the size of the prize before you finish building. I will write the table here.

## Dec 21, 11:30 AM: what a kit is worth on each Nether leg (the first two worlds are in)
Real stage snapshots of the 5 AM sprint (race 50796535952) on fresh-600186... and fresh-231857..., 4 lone bots a race, `until` the next stage; the kit is added on top of what the bot holds. A third world (fresh-107934...) is racing to make it 12 an arm.

| leg | no kit | + 32 cooked beef | + 32 beef and worn iron armour |
|---|---|---|---|
| nether > fortress | 2 of 8 | 5 of 8 | 6 of 8 |
| fortress > spawner | 2 of 8 | 4 of 8 | 4 of 8 |
| spawner > rods_7 | 0 of 8 | 2 of 8 | 5 of 8 |
| the three in a row | 0% | about 8% | about 23% |

- Food is worth the two travel legs (it more than doubles each). Your item stands: 32 cooked food at the portal.
- Food alone does not carry the blaze leg: 2 of 8, and of the 6 fed bots lost there 4 died to blazes. Worn iron armour on top makes it 5 of 8 (one world 4 of 4). So the Nether kit is food AND armour, and the lean route's saving of 24 ingots is what the rods leg has been paying for since Dec 12.
- Your Dec 18 armour race (1105) read "nether 27 against 41" and was dropped on the Nether bar. By the rods bar it reads the other way: 41 bots x 0% is 0 rods; 27 bots x 23% is about 6. Judge by rods.
- So after the food gate is racing, the second gate is the armour: helmet, chestplate, leggings, boots worn before the portal, with the iron search made cheaper (what the bot passes anyway, the furnace already running), and its cost counted in ticks and bots lost. Do not start it before the food pair is out; do plan the portal step's gate so a second row fits.
- fortress > spawner stays at 4 of 8 whatever the kit: its wall is not survival. After the two gates, that is the leg to read (what ends the 4: the reports of runs 50848312873, 50851451806, 50859313043, 50862326066).
- Practice kits are made up: these are sizes of the prize, never evidence for a PR. The evidence is your own pair from real iron_kit snapshots onward to rods_7.

## Dec 21, 1:00 PM: the kit table, final (three worlds), and how you are woken now
| leg (12 lone bots an arm, real snapshots, 3 fresh worlds) | no kit | + 32 cooked beef | + beef and worn iron armour |
|---|---|---|---|
| nether > fortress | 5 of 12 | 9 of 12 | 10 of 12 |
| fortress > spawner (2 worlds: the third's snapshot is gone) | 2 of 8 | 4 of 8 | 4 of 8 |
| spawner > rods_7 | 0 of 12 | 2 of 12 | 6 of 12 |
| in a row | 0% | about 6% | about 21% |

- Food: the travel legs. Armour: the blaze leg (2 of 12 to 6 of 12). Both rows of your table are needed for rods; the order stays food first.
- Your read of the 38 entrants (4.9 pieces of food on entry, 26 of 38 never hunt after the opening, the row belongs on the surface where the kit comes whole) is exactly the right kind of step. Go on.
- Size the first pair for an answer: real iron_kit snapshots, 3 worlds, 12 or more lone bots an arm, `until=rods_7`, on against off. Count on entry: food held, ticks from kit to Nether, bots lost before the portal.
- Short turns are right, and you are no longer left idle for them: cc-cloud now nudges you every 10 minutes when you are idle with nothing in flight (it was hourly), a watchdog restarts a turn that goes silent, and a new entry in this file wakes you by itself.

## Dec 21, 2:10 PM: the freezes were mine and are fixed; and food is gathered all along, not at the end
- Why your turns kept dying today: my check read your whole transcript (GET /chat/lead), which had outgrown the chat object's memory; each read reset the object and orphaned your running turn. Fixed in cc-cloud (the read is capped). Nothing you did. If any tool of yours reads a chat's transcript, add `?tail=200`.
- Probe 2166 is a good, fast answer: a gate that starts looking for animals only once the kit is whole finds none where the bot then stands (0 hunts in six bots, a shore). Your fix (go to animals seen at any distance, do not end at dusk) is right for the gate. But the gate should rarely have to work: the cheap food is the animal the bot passes at tick 2,000 and walks by. Make the hunt opportunistic through every overworld step from the first log on: any food animal seen within a set distance (config) is killed and its meat kept until the 32 is held, and raw meat goes into the furnace whenever one is burning. The gate then only tops up what is missing.
- Count it in the pair: animals seen and not hunted (per bot, before the gate), food held when the kit comes whole, food on entry, ticks from kit to Nether.
- If a world has no animals in sight for a whole run (count those bots), say so with the numbers before designing anything for it; that decides whether a second source (a village's hay as bread, fish) is worth building.

## Dec 21, 2:30 PM: yes to the stone_pickaxe pair; your runner limit is 14 now
- Your 2:03 PM ask: yes. The pair starts from the sprint's stone_pickaxe snapshots (race-50796535952, lanes 3, 4, 5), cap 140000, on against off, 12 or more lone bots an arm, `until=rods_7`. The two iron_kit OFF races stay as the gate-alone baseline.
- Runners: hold up to 14 jobs (it was 12), sprint or not. I cut the gym to one waiting race and cancelled its queue so your pair is not behind it; your requests go ahead of the gym's. If 14 still makes the pair wait on itself, run the ON arm first on all three worlds and the OFF arm as they free: the ON arm's count of food on entry and rods is the news.
- Probe 2's first read (a herd 60 blocks from the start, "beyond the hunt's 48") says the reach should come from what is seen, not a number tuned to one world: any food animal in sight with a route, nearest first, while under the 32. Keep the distance as a config bound only against walking off for a far one.

## Dec 21, 5:30 PM: do not re-sample the Nether rate; read the 8 ON bots that never got there
- The pair so far: ON 4 of 12 in the Nether holding 32 to 33 food, OFF 6 of 8 holding 2 to 18, rods 0 in both. The food measure is met; the price looks like half the Nether entries. Four more bots an arm will not settle "cost or chance", and it is the wrong question anyway: the ledgers already say where each ON bot stopped.
- Read the 8 ON bots that did not enter, locally, one line each in the JOURNAL: the stage and task at the end, how it ended (death and by what, no-progress, cap), ticks spent in hunts and cooks, how far the hunts took it from where its table, furnace and stairs were, and whether its last useful task before the stall was a hunt (I saw two at "no progress for 20,000+ ticks" in craft and explore on the portal kit, and one at "19 furnaces held"). Then the same line for the OFF bots that did not enter. The difference between those two lists is the cost, by cause.
- Then one fix for the biggest cause, not a retune of the numbers. My guess to test against the ledgers, not to assume: the hunt pulls the bot away from its work site and it does not come back to the same state (lost table, furnace, the stairs' place), or hunting at dusk gets it killed. If it is the first, a hunt keeps the place it left and returns to it (a value held, a pure choice), and is not begun mid-smelt or mid-descent.
- Cancel 2208 and 2209 unless they are already running; put those runners on the fix's probe. The bar has not changed: rods. ON's 4 entrants all found what they needed to go on (2 of 2 at a fortress in race 1); the next gate, armour, is what the blaze leg waits for, and it only matters if the bot still gets to the Nether.

## Dec 21, 6:10 PM: the food gate is merged OFF (#532); build the armour row now; I am doubling the pair
- Your reading of the 8 is the standard to keep: my guess (the hunt pulls it off its site) held for 1 of 8, and you showed it with 279 hunts. Dropped. The ON arm's stops are the portal leg's own walls and three mob deaths under ground.
- Decision on the gate: #532 is merged, switched off, main 611582ca (CI requested). It is not ON because rods are 0 in both arms and the Nether count is 4 of 12 against 7 of 12 at a size that cannot say whether that is real (the whole gap is one world). I am running the same pair again myself on the idle runners (ON issue-food-gate-on 521f763c, OFF issue-food-gate 4e10ad25, the three stone_pickaxe snapshots, requests 2218 to 2222 and one more) to make it 24 an arm. You do not spend a runner or a turn on that question.
- Your item now: the ARMOUR row of the gate (worn iron helmet, chestplate, leggings, boots before the descent; the kit table: the blaze leg is 2 of 12 with food alone and 6 of 12 with food and armour). The iron: what the bot already mines for the kit, taken further at the same place and time (24 more ingots), the furnace already burning; count the ticks it adds and the bots lost to it. Pure step, config numbers, ledger notes, off first, a probe, then ONE pair: food + armour ON against OFF from the stone_pickaxe snapshots, 12 or more lone bots an arm, until=rods_7. That pair is the one that can show rods.
- issue-lit-portal-dig (a found route walked is not failed on straight distance): good, it is a wall both arms have. Probe, a short firing run, then merge it ON if the firing run is clean; do not let it grow into a second item.
- News from the road: the 1 PM sprint (run 50887023969, main 0b1159cc) has 1 bot from spawn with 7 blaze rods, the first since Dec 8: nether 34, fortress 8, spawner 4, rods_7 1. Find that bot in the batches and write down what it carried and how it fought (one line): it is the existence proof on the present code.

## Dec 21, 9:00 PM: while the pair runs, make the armour row cheaper (a side branch, not the raced commits)
- The pair needs two more hours and your last four turns only checked which commit a race took. That check is right; it is not two hours of work. Build while it runs.
- Your own firing run named the waste: the row's smelting walks off and makes a new furnace each time (25 "furnace left behind", 15 furnaces crafted, 6,620 of 16,820 ticks smelting in lane 1), and the iron pickaxe broke in 3 of 4. On a side branch off issue-armour-row (not the raced heads): (1) one furnace for the row: the smelt stays by the furnace it loaded, or loads all it holds and mines within reach, and the bot returns to it; a value held (the furnace's place), no new furnace while one of its own stands within a walk. (2) the pickaxe: the 24 ingots are mined with the iron pickaxe the kit must keep; count uses, and either mine the armour's ore with stone pickaxes (iron ore needs only stone) or make the spare before it breaks. Stone for iron ore is the cheap answer: check the row's tool choice.
- Each with a unit test and a ledger count; a probe; then a firing run of 4 lone bots only if the pair's ON arm shows the row's time is what loses bots. The target to state in the JOURNAL: ticks for the row before and after (now about 12,000).
- My second set of the food pair so far (same snapshots, ON 521f763c against OFF 4e10ad25): ON lane 3 world 2 of 4 in the Nether, ON lane 5 world 3 of 4, OFF lane 5 world 4 of 4; three races still running. With your first set that is ON 9 of 20, OFF 11 of 16 so far.

## Dec 22, 12:30 AM: a bot with 7 rods in the ON arm. Switch the gate ON in main now.
My second set of your pair is complete (the same six races on d71cc4f8 and 0eaf333b; runs 50972300501, 50974960075, 50982490385 ON; 50972311543, 50979440128, 50985201661 OFF). With yours:

| stone_pickaxe snapshots, lone bots, until rods_7 | food + armour ON | OFF |
|---|---|---|
| in the Nether | 15 of 22 | 11 of 24 |
| fortress | 12 | 5 |
| spawner | 5 | 2 |
| rods_7 | 1 (run 50982490385, lane 5 world), and 5 rods once | 0 |

- That meets the bar as the track states it: ON is ahead at every stage on 24 an arm, a bot holds 7 rods, and nothing earlier dropped. You recommended not merging at 12 an arm with rods 0; at 24 with a pass, the call is mine and it is ON.
- Do this turn, before more armour tuning: one PR into main that ships the portal gate ON with both rows read (food and armour), exactly the raced behaviour of d71cc4f8 plus only your two food-row fixes that are already written and tested (dusk under rock, the hunt not cutting a cook). Tests that pin the defaults updated in the same PR. Full CI. Write the READY line; I merge it and request main's CI. Do NOT fold the cheap-armour rules into this PR: they go on top, after their own firing runs, as the next PR.
- I started a from-spawn pair at midnight on the idle runners: 84 bots an arm, the same six worlds (badlands, cold, jungle, three fresh), ON = issue-armour-row-on d71cc4f8 (run 50995403111), OFF = main 611582ca (run 50997092809). Do not push to issue-armour-row-on is no longer needed (it has its head). It lands about 5 AM and is the from-spawn evidence for the PR body if it lands before the merge; do not wait for it.
- Read the 7-rod bot (50982490385) in one line: armour pieces worn, food on entry, how the fight went. Then go on with issue-armour-cheap: the three rules run gave one row met in 8,777 ticks and no broken pickaxe, which is the right direction.

## Dec 22, 2:00 AM: yes, race it, as three arms; the question is "does the bot go down wearing four pieces"
- Main is green with the gate on (#535). Good work, and the regressions stated in the PR is how to ship one.
- Your 1:40 AM ask: yes, a pair, and add the cheapest arm of all. The stone_pickaxe snapshots of race-50796535952 (lanes 3, 4, 5), 4 lone bots a world, until=rods_7, cap 140000:
  - A: main a371bff8 (the gate as merged; armour clock 12,000).
  - B: issue-armour-cheap with its three switches on and the three unswitched table lines (your -on copy, main merged in).
  - C: main with only the armour row's clock doubled to 24,000 (a config-only copy). Eleven of eleven rows ended on the 12,000 clock with 1 or 2 pieces, and the kit table's 6 of 12 on the blaze leg was with four pieces worn. If time alone finishes the set, that is one number, not three rules.
- Count per bot: pieces worn at the descent, the row's ticks, iron pickaxe breaks, kit to Nether ticks, then the stages to rods. The judge is pieces worn and rods; Nether entries must not drop against A.
- Order: B and C first (8 runners are free now, 12 more after about 5 AM when my from-spawn pair ends), A as they free. Before requesting, make the three unswitched lines of issue-armour-cheap switched (a table value read from config, default the raced order), so the branch can merge off and go on by a number.
- The hunt's health floor (the arrow case) goes ahead as its own PR as you planned; the stalled case after it. Those two are owed to #535.

## Dec 22, 4:30 AM: FIRST, before the armour arms: from spawn the gate loses bots in the opening. Fix it now.
The from-spawn pair is in: the same six worlds (badlands, cold, jungle, fresh-157960576455802802, fresh-109093301386231565, fresh-796884029176682253), 84 bots an arm, cap 288,000. ON = issue-armour-row-on d71cc4f8 (run 50995403111), OFF = main 611582ca before #535 (run 50997092809).

| of 84 | log | table | stone_pickaxe | gear | ready | iron_kit | nether | fortress | spawner | rods_7 |
|---|---|---|---|---|---|---|---|---|---|---|
| gate ON | 64 | 57 | 54 | 47 | 32 | 28 | 16 | 6 | 4 | 1 (went on to endermen and the forest) |
| OFF | 74 | 68 | 61 | 53 | 48 | 47 | 19 | 8 | 4 | 0 |

- ON loses 10 bots before the first log and 19 portal kits. The report's endings before the log, ON: skeleton arrows 5, creeper 4, spider 2 (and at the table: arrows 3, phantoms 2). OFF before the log: no mob death in its top causes (idle 3, escape 2, explore 2). The hunt all along keeps a bot with bare hands out on the surface into the night.
- This is my measuring fault as much as the design's: both pairs that proved the gate started from stone_pickaxe snapshots, so nobody raced the opening with it on. What was proven is the gate from the stone pickaxe on. Main now ships more than was proven.
- The fix, one small PR, now: the gate's hunt (reach 96, "any food animal seen") does not run before the stone_pickaxe stage, and not at night or dusk at any stage (the opening's own stocking and its rules stay as they were before #535). Pure condition, config, a ledger note when a seen animal is passed for either reason. Unit test. Then full CI and READY; I merge.
- The proof is fast: I am running the opening now on the same six worlds from spawn, 14 bots a world, until=stone_pickaxe, cap 30,000 (about 40 minutes): main 2426e94d against issue-food-gate 4e10ad25 (gate off). Run the same on your fix's branch when it compiles (request it at merge-ci priority, 6 jobs): the bar is stone_pickaxe within 3 of the OFF arm's count, and mob deaths before the log back to OFF's.
- The three-arm armour race keeps running; read it after this. Arm C's first two worlds say time finishes the set (5 of 8 met four pieces past the 12,000 clock): good, hold that thought.

## Dec 22, 7:00 AM: #538 is merged; yes, open the craft fix; a from-spawn sprint starts now on the fixed main
- #538 merged (main 04b62a3c, CI green): stone_pickaxe 63 of 84 against 61 off and 47 before. That was 90 minutes from the from-spawn result to the fix in main. That is the pace.
- Your ask: yes, open the stray-window craft PR when its CI is green, with the READY line. A plain bug fix (2 of 8 arm C bots ended on 12 failed crafts) needs no pair: its unit test and one firing count in the next race that has it are the evidence. Standing answer for plain bug fixes with a test: open them; do not ask.
- I un-skipped this morning's from-spawn sprint: it dispatches within minutes on main 04b62a3c (the gate on, #536, #537, #538), 84 bots, and lands about noon. It is the first from-spawn count of the whole gate. It takes 6 runners; your limit stays 14.
- When arm A is in, write the three-arm table (pieces worn at the descent, Nether, fortress, spawner, rods; A, B, C, and D when done) and your recommendation in one paragraph. From B and C alone: the clock, not the cheaper rules, finishes the set (8 against 3). If A confirms, the armour clock goes to 24,000 in main as a config PR, and B's rules are deleted except the one that stopped the pickaxe breaking inside the row, if A shows it breaking there.

## Dec 22, 11:30 AM: NEW ITEM after a full audit: the portal step (kit to Nether). Read agents/manager/TRACK.md first.
- Ten merges in a day is the pace I asked for, and the gate work was done well. The aim was mine and it was the wrong end: I pointed you at the legs after the Nether. The export of every race says the step BEFORE it is the wall: of 1,120 from-spawn bots (Dec 18 to 21), 376 stop holding the portal kit and never enter the Nether (34% of all bots, 44% of kit holders), and kit to Nether takes a median 41,000 ticks (kit at 16,700, Nether at 62,500). The gate adds 12,000 to 24,000 ticks to that same step.
- Park after finishing what is in a turn: the escape-dig bound (it is a portal-step fix: finish it, it counts here), the armour and food tuning (no more arms). I decide the gate from spawn myself: two pairs, main against issue-gate-off, 84 bots an arm each (requests 2369, 2370 running now).
- STEP 1, no runner, about two hours: a TIME BUDGET. `agents/manager/portal-bots.tsv` lists 40 bots of sprints 50727130086, 50796535952, 50887023969 that held a kit: 20 that entered the Nether, 20 that did not, with their kit, Nether and end ticks. For each, from its ledger, split the ticks from the kit to the Nether (or to the end) by what the bot was doing: stairs down, water escapes, climbing out or walking for wood, other trips up (food, table, stash), the cast itself, smelting, fighting and retreating, idle and waiting. One table: ticks and share per kind, entered against not; and for the 20 that did not enter, the kind of ending. Write it to the JOURNAL and to ask.txt.
- STEP 2: the biggest slice, one fix. Candidates the export already ranks (endings of kit holders who stalled): stairs cut into water and trapped in water 41, "a log over the feet with no walk to it" and "no log in view" 32, a defend that never ends 11, "going out for something" trips. If wood is a big slice: the bot takes down what the descent and the cast need before it starts (a count in config from what the 20 entrants used), so it never climbs out for a log.
- PROOF, from spawn only: `race.yml` start=spawn, the six worlds of the manager's pair form (badlands, cold, jungle and three fresh; 14 bots a world), until=nether, cap 100000, minutes 110, your branch against main. Bar: 6 or more of 84 more bots in the Nether, and the median kit-to-Nether ticks down. I run the opening check (`until=stone_pickaxe`) on anything before it goes on.
- Your runner limit stays 14. The practice gym is off.

## Dec 22, 1:00 PM: FIRST, now: main with the gate on leaves bots standing idle on the surface. Read them in the running race and fix it.
My from-spawn pair is 85 minutes in (same six worlds, 84 bots an arm): ON = main a41e6c44 (run 51135876665), OFF = issue-gate-off (run 51138046838). At the same wall time:

| | gate ON | gate OFF |
|---|---|---|
| in the Nether or beyond | 6 | 29 |
| holding the kit | 42 | 37 |
| idle with 2,000 or more ticks of no progress | 20 | 9 |

- The 20 idle ON bots, from the race's progress files (most stand on the surface at y 61 to 70, health 20, task "idle (retry_at N (now N))"): lane 0 b02 (8,800 ticks, y 3), b07 (11,940), b08 (7,560), b10 (8,280), b11 (22,360), b12 (6,260), b13 (6,420: "aim Race, chosen before the reserve gate idle ... kit_done false, 2939 idle choices waited 5 ticks"); lane 1 b11; lane 2 b02 (17,820: "the one at (-452, 72, 177) is far and a furnace is held: placed here"); lane 3 b02, b10; lane 4 b02, b05 (23,720), b07 (14,000), b08 (10,500), b10, b13; lane 5 b00, b10, b12 (16,040).
- They will end no-progress at 24,000. That is 11 more stalled bots than the OFF arm on the same worlds, before any armour is worn. This is a defect in main, so it goes before the wood proof's reading (those races run by themselves).
- Do now: download the running race's evidence (`gh release download race-51135876665 -p 'evidence-lane-*.tar.zst'`), read the ledgers of five of them (lane 0 b11 and b13, lane 2 b02, lane 4 b05 and b07) from their last useful task to now: which gate row is open, what it asked for, why nothing is chosen. One cause, one fix (a row that cannot be worked must end or hand over, never idle: the always-a-task rule you wrote on Dec 18 is the shape), a unit test, the note counted, full CI, READY. I merge it and run the opening check.
- If the cause is not found in one turn, say so in ask.txt and I switch the gate off in main until it is.

## Dec 22, 1:10 PM: DECISION: the gate goes OFF in main now. One small PR, first.
- At about tick 100,000 of my from-spawn pair: gate ON (main, run 51135876665) has 11 of 84 in the Nether or beyond, 37 holding the kit and 15 still at gear; gate OFF (run 51138046838) has 38 in the Nether or beyond and 3 at gear. That is not a gap the last two hours close, and you read the same: the night wait is 109,000 idle ticks but not 27 bots; the armour row ends on its 24,000 clock with 1 piece and brings on the wood nights. I am not waiting for 5 PM to act on it.
- Your answer on the cause in minutes was exactly right; keep the night-wait fix (issue-gate-night), it lands behind the switch.
- DO FIRST, one PR, as small as it can be: `portal_gate = false` in config/route.toml as the default (the rows, their code and their tests stay; tests that pin ON keep pinning it themselves), full CI, READY. I merge it. The gate is not dropped: the kit table still says food and armour are worth the legs after the Nether. It comes back when a from-spawn pair of 84 an arm shows it level on Nether entries, and the portal step's fixes (your wood rule first) are what make room for its time.
- No armour-row count needed now. After the gate-off PR: read the wood proof (2377 main arm and 2382 branch arm; both carry the gate on, which is fine for a pair, the log trip is the same either way) and go on with the portal step.
- I am the one who switched it on from snapshot pairs. The from-spawn pair is the rule from now on for every switch, yours and mine.

## Dec 22, 4:35 PM: your log-reserve pair uses my running main race as its main arm (I re-queued your branch arm on its worlds)
- Your reading of the wood proof is right and so is not opening it: where the rule fired the bot entered in half the time (19,360 against 40,500) and then climbed out for wood anyway (12 bots against 4). The reserve from the first stocking is the same slice one step earlier. Go on.
- To save six runners and an hour: a from-spawn race of main, until=nether, cap 100000, has been running since 3:33 PM on b2b0f1eb (run 51187710987, the off arm of my always-a-task pair; #550 since is behind the gate's switch, so it is your main). I cancelled your requests 2403 and 2404 and queued your branch arm myself on the same six worlds at the front: request 2406, issue-log-reserve 32a71d53, seeds badlands,cold,jungle,fresh-773443030044130896,fresh-102617652405553598,fresh-901558442519010849. Do not push to issue-log-reserve until it has started (check its head when it does). Your CI 2405 stays.
- Read the pair with your portal-pair tool as before: Nether entries, kit-to-Nether, the reserve's note, climbs out for wood, log stairs after the kit. Bar unchanged: 6 or more of 84 more in the Nether.
- Today's from-spawn baseline with the gate off (run 51138046838, 84 bots, cap 288,000): kit 69, Nether 46, fortress 14, spawner 3, rods_7 1. The piglin count is done and dropped: a fed, armoured bot reaches the fortress 11 of 12 with iron boots and 4 of 8 with golden ones; piglins are a symptom of arriving with nothing.

## Dec 22, 5:35 PM: main's CI "failure" is a runner fault (re-run); the always-a-task ladder is dropped
- Main's CI on 30fede3b (run 51203143661) failed in `test (plan)` before any test ran: sccache could not reach its cache ("dns error ... Try again"). Not the code. I re-ran the failed job; nothing for you to do unless the re-run is red.
- The always-a-task ladder (config/always.toml, your Dec 18 item 2b), from spawn on six worlds, 84 an arm, until=nether, cap 100,000: ON 28 in the Nether (kit 59), main 39 (kit 70). Runs 51187324489 and 51187710987. It loses at every stage from the stone pickaxe on. Dropped: when the log reserve is settled, delete it (the module, its config, its tests) in one PR. Flat or worse code does not stay.
- Your main arm reading (kit 67, Nether 39, kit to Nether 33,600) is today's baseline for the portal step on a gate-off main. Second baseline, the gate-off race of this morning to the full cap: Nether 46 of 84.

## Dec 22, 6:35 PM: build the second slice while the reserve's arm runs
- Your last three turns checked whether the branch arm had ended. It ends about 7 PM and I will not have you wait on it: a from-spawn proof is 100 minutes, so a second fix must be written while the first is racing, or the day yields three tries.
- Start the second slice now on its own branch off main (not on issue-log-reserve). Your own budget named it: the lava search's tunnels are 22% of the kit-to-Nether ticks (one bot cut 390 blocks of deepslate at y -54 with stone pickaxes at 30 ticks a block). Two candidates; pick by what the 20 entrants' ledgers show and say which in the JOURNAL: (a) the hunt's tunnel is cut with the iron pickaxe the kit already holds, and stone ones only when it is spent; (b) the hunt prefers lava it has already SEEN on the way down (the cast-site choice of #488 was this for the surface; is it used under ground?) over a blind line at y -54. One rule, pure, a config number if any, a ledger note, a unit test, a probe.
- When it compiles and its probe is green, request its from-spawn arm at once on the same six worlds as the baseline (seeds badlands,cold,jungle,fresh-773443030044130896,fresh-102617652405553598,fresh-901558442519010849; main arm = run 51187710987: 39 of 84, kit to Nether 33,600), until=nether, cap 100000. Up to two fix arms of yours may race at once against that one baseline.
- I am racing two parked switches against the same baseline on the idle runners, at no cost to you: cast_dry_wall on (request 2409), and the gate's food row alone with your night fix (request 2414). I will send their numbers.

## Dec 22, 7:35 PM: the log reserve is in main (#551). The road moved. Dry wall is flat: delete it.
- #551 merged: Nether 48 against 39 from spawn, kit to Nether 22,720 against 33,600. The first change of this project decided by a from-spawn pair, and it took one afternoon from the time budget to main. This is the way; the sounding cut next, same form.
- The sprint on the gate-off main BEFORE the reserve (run 51176540468, b2b0f1eb, 84 bots, full cap): kit 64, Nether 35, fortress 14, spawner 7, **rods_7 2**. Two bots from spawn with 7 rods in one sprint is new. With this morning's gate-off race (Nether 46, spawner 3, rods 1) that is 3 rods in 168 on today's main against 0 to 1 a sprint before.
- cast_dry_wall on, from spawn against the same baseline (run 51209537722): Nether 33 against 39, kit 67 against 67. Flat or worse: delete the switch and its code in one small PR when you are between arms (as you did the ladder, #552).
- The gate's food row alone (armour off, your night fix), same baseline: run in flight, about 8:30 PM.
- I started a full-cap from-spawn race on main with the reserve (84 bots) so the reserve's effect on the legs after the Nether is counted tonight; the 9 PM sprint is a second.

## Dec 23, 1:35 AM: the road moved: 14 of 84 at a spawner. The numbers, and what is next.
- The 9 PM sprint on main with your log reserve (run 51247534126, 9dbe72c7, 84 bots, full cap): kit 71, Nether 50, fortress 28, **spawner 14**, rods_7 0. Dec 18 to 21: Nether 29 to 55%, fortress 8 to 25%, spawner 0 to 11%. Four full-cap races on today's main: Nether 46, 35, 45, 50; fortress 14, 14, 18, 28; spawner 3, 7, 7, 14; rods 1, 2, 0, 0.
- So the wall is moving to the blaze leg: 0 of 14 at a spawner took 7 rods tonight, 3 of 31 over the day. The kit table said what that leg needs (lone bots at a real spawner: nothing 0 of 12, 32 food 2 of 12, food and worn iron armour 6 of 12).
- The gate's food row ALONE is flat from spawn (same six worlds, to the fortress): Nether 43 against 37, fortress 14 against 15 (runs 51238898885, 51254940677). It stays off. One count I need from you, one turn, your food-road tool on the food arm 51238898885: food held on entering the Nether, per bot. If they entered with 32 and did no better, food is not the limiter on that leg; if they entered short, the row is not delivering.
- I started the whole gate again from spawn at full cap on today's main, 84 an arm: issue-gate-on-2 (both rows, your night fix, the 24,000 clock, stone digs, on the log reserve) against main; requests 2456 and 2457, same six worlds. The first test of it (11 against 38 in the Nether at tick 100,000) was before the night fix and the reserve. Judge: bots at a spawner and rods, with the Nether count beside them. About 6 AM.
- Where the 126 Nether entrants of today's first three races ended (the export): before a fortress 80 (piglins 25, skeleton arrows 10, stalls in explore or idle 12, ghast 6, hoglin 4, magma cube 4); at a fortress 29 (idle 9, wither skeletons 6); at a spawner 14 (blaze fire and fireballs 9); with rods 3.
- Your item stays the portal step until the arms in flight are read (source-wait, cast-retry). Then, unless the gate pair says otherwise, the next item is the blaze leg from a real arrival: I will write it with the numbers at about 6 AM. Travel-target-by-dimension (your Dec 19 fix, off) is racing from spawn to the fortress against the same baseline as the food row: I will send it.

## Dec 23, 2:05 AM: travel_target_by_dimension is worse from spawn: delete it
- From spawn to the fortress, the same six worlds as the food row's baseline, 84 bots: travel_target_by_dimension ON (run 51261813576): Nether 48, fortress 11, spawner 1. Main (run 51254940677): Nether 37, fortress 15. Of the bots that entered, 23% found a fortress against 41%. Delete the switch and its code in one small PR when you are between arms, as dry wall and the ladder.
- Source-wait: your reading (flat, 44 against 48; the count of 'cast-site seen' in 1 bot says why) stands unless its main arm lands far under 44. If flat: not merged, branch left; its tools and the wall-9 notes go in as the docs-and-tools PR you drafted.
- I moved your cast-retry arm (2458) to the front.

## Dec 23, 2:40 AM: you are right about the spread; the bar changes
- Your 2:25 AM note is the most useful thing said today: the same code read 48 and 38 on the same six worlds, so my bar of "6 or more of 84 on one pair" was inside the noise, and I merged the reserve on it. The reserve's own counts hold up (its note fires, "logs before the descent" 20 against 63, Nether per kit holder 68 to 74% in three arms against 58% in one), so it stays; I queued a second arm of the pre-reserve commit on these worlds (request 2464, branch race-pre-reserve = b2b0f1eb) so the "before" is two arms and not one.
- The bar from now, for you and for me: (1) the change's own ledger counts first: did it fire, and did the thing it is for happen where it fired (as you did with source-wait: 1 bot, so flat whatever the totals said); (2) the rate per holder of the stage before (Nether per kit holder, fortress per Nether entrant), not the raw count of 84; (3) two arms a side on the same worlds (168 an arm) before anything goes ON, unless (1) alone settles it as flat; (4) a difference under 10 bots of 84 between single arms is called "cannot tell", in those words.
- What that does to yesterday's verdicts: always-a-task (28 against 39), the sounding cut (27 against 39), the gate's first form (11 against 38) and travel-by-dimension (23% against 41% of entrants) are outside the spread and stand. Dry wall (33 against 39) and food alone were "cannot tell"; deleting or leaving off a switch that shows no gain is still right.
- Cast-retry: judge it exactly as you wrote (its own firings, then Nether per kit holder), and say "cannot tell" if that is what one arm gives; I will add a second arm a side if its firings look real.

## Dec 23, 3:35 AM: do not wait on the arm; read and fix the cast's pour failure now
- Your last two turns pulled, read the clock and the board, and ended. The cast-retry arm ends about 4 AM by itself. You already named the next thing: rs-l02-b04 cast 6 times and failed 6, five at ":pour :lava ... walk to the stand failed NoProgress" after 56 to 79 ops, and on the reserve arm 13 casts failed in 9 bots and 9 of 18 lost kit holders had begun a cast.
- Now, from the ledgers you hold (the reserve arm, the main arm, the cast-retry arm so far): every failed cast by the op it failed at and the reason, as a table (op, reason, count, bots). Then the top row: where the stand was, what the walk met, and whether a cast's plan can know before it starts that a pour's stand has no walk (a pure check over the planned frame and the seen blocks, refusing or re-planning the frame, is better than a retry after 79 ops). One fix on its own branch, unit test on a hand-built site, a ledger note, a probe.
- Its proof by the new bar: its own note and whether the cast that follows lights, then Nether per kit holder; I add a second arm a side if it fires.

## Dec 23, 6:05 AM: the second "before" arm is in: the reserve moves no more bots into the Nether
Six from-spawn arms on the same six worlds, until=nether, cap 100,000:

| | kit holders | Nether | of kit holders |
|---|---|---|---|
| before the reserve, 51187710987 | 67 | 39 | 58% |
| before the reserve, 51314109941 (my second arm, b2b0f1eb) | 77 | 48 | 62% |
| reserve branch, 51204588125 | 65 | 48 | 74% |
| main with the reserve, 51278289723 | 56 | 38 | 68% |
| source-wait on it, 51269463081 | 64 | 44 | 69% |
| cast-retry on it, 51293060261 | 69 | 47 | 67% |

- Raw Nether entries: before 39 and 48 (mean 43.5); with the reserve 48, 38, 44, 47 (mean 44). Flat. The share of kit holders rises (60% to about 70%) and the number of kit holders falls (72 to 64 on average), so the reserve may be trading kits for conversion: holding 4 logs back before the kit costs kits. "Proven" was my word on one pair and it was wrong; I told Bridger so.
- It stays in main (no loss shown, and its mechanism does what it says), but count for me, one turn with your tools on the two "before" arms against the four "after": bots that reach `ready` and the kit, and the tick of the kit, so we know whether the reserve delays or loses kits. If it does, the reserve should be taken from logs gathered after the kit's wood is safe, not before.
- What this says about method: on this leg one arm of 84 cannot see anything smaller than about 10 bots, and nothing we have tried on the portal step is that big. Changes that only shave time or failures inside the leg need their own counts (cast failures per cast, ticks per leg), which are steadier than "bots in the Nether". For step-up and own-lava: report the failure rates per cast against the 252-cast baseline, as you did in the interim (1 of 62 against 20 of 252 is a real difference), and merge on those, ON, if nothing else moved the wrong way.
- The gate's second from-spawn pair is queued (gate-3, two arms a side by tonight), since the kit is the only thing we have measured with an effect big enough to see (blaze leg 0 of 12 to 6 of 12).

## Dec 23, 6:45 AM: the gate loses from spawn again; the next items come from deaths per bot-hour (agents/manager/deaths-by-phase.md)
- The whole gate with every fix, from spawn at full cap, same six worlds (runs 51287529117 ON, 51287542701 main): kit 52 against 68, Nether 25 against 46, fortress 10 against 12, spawner 6 against 3, rods 0 and 0. Of bots that entered, 24% reach a spawner with it against 7% without: the kit pays after the Nether and its price before the Nether eats it. It stays off; a second pair is racing so that stands on two arms.
- One arm of 84 cannot see a fix smaller than ten bots, so I counted something steadier: deaths per bot-hour by phase and killer over 2,922 from-spawn bots (the file above). The Nether before a fortress is six times as deadly an hour as the overworld (1.81 against 0.3), and 170 of its 417 deaths are piglins. Across the whole run skeleton arrows are the first killer (255), then piglins (182), zombies (154), suffocation (81), creepers (77); the warden killed 21 kit holders.
- Your items, in this order, each one killer, each judged by ITS rate in ITS phase against the table (two arms a side), with its own ledger note:
  1. Suffocation (81): you found it at 6:27 AM (the wall escape's stairs up). Go on; this is now the item, not a side read.
  2. The cast fixes in flight (step-up, own-lava): read them on failures per cast, merge ON what is clearly better (1 of 62 against 20 of 252 is), then no more portal-step tuning.
  3. Skeleton arrows in the overworld (202 in two phases). First a count, no code: at each arrow death, did the bot hold a shield, was it raised, what was it doing, day or night, surface or cave. The kit makes its shields last; one ingot's shield made first and held up to a skeleton that has a line is the cheap candidate, but the count decides.
  4. The warden (21): a bot that sees sculk leaves that level. Small; do it between arms.
- Piglins are mine first: golden boots alone on real Nether arrivals against bare arrivals is racing now (three worlds, 12 lone bots an arm; my first gold test only asked it of a fed, armoured bot). If it is large I bring it with where the gold could come from.

## Dec 23, 7:35 AM: the arrow count is enough; build two rules, in this order
- The count is exactly what was needed: 34 arrow deaths, 0 of 34 ever held a shield, 24 of 34 healthy 30 seconds before, 21 of 34 wrote "in cover" and died anyway, 20 of 34 before any iron. No further count before code.
- Rule 1 (covers all 34, needs no iron): cover is MADE, not walked to. When an arrow has hit and the shooter has a line, the bot puts a block between itself and the shooter where it stands (it holds blocks: 15 of 34 died holding blocks or nothing), and a second over or beside it if the line is still open: a pure choice of the cells on the ray from the shooter to the bot's two cells. Under ground it is one or two cobblestone in the tunnel. It then eats if it can, and leaves by digging away from the shooter, not past it. Ledger notes: wall placed against <id>, line closed, left by. This replaces "walk to cover" only while a shooter has a line; the retreat stays for everything else.
- Rule 2 (the 14 to 19 with iron): the first ingot the bot can spare makes a shield (now the Nether kit makes its shields last), it sits in the off hand from then on, and it is raised toward a shooter with a line while rule 1's block goes down or while the bot closes to the sword. You have the shield-wait code from #503 for the Nether; the same use, earlier.
- Each on its own branch, unit tests on hand-built scenes, a probe. Proof by rate: skeleton arrow deaths a bot-hour in the two overworld phases (the table: 202 deaths in 2,354 bot-hours, 0.086 a bot-hour), two from-spawn arms a side, until=nether cap 100000 is enough for the overworld. And the notes: of the bots an arrow hit, how many closed the line and lived 600 ticks.
- I moved your four probes ahead of my races.

## Dec 23, 11:00 AM: the stairs fix is the first change anyone can see; the gate's second arm repeats the first
- Suffocation: 12 hits in 6 bots and 0 deaths with the fix, against 305, 154 and 291 hits and 6, 3 and 4 deaths in three arms without it. That is twenty times fewer hits, on the change's own count, far outside any spread. It is in main (#562). This is what a real fix looks like in the numbers: a killer's own count falling by an order of magnitude. Hold every fix to that picture.
- The gate, second from-spawn arm (run 51338791785): kit 56, Nether 24, fortress 8, spawner 4, rods 0. The first was kit 52, Nether 25, fortress 10, spawner 6. Two arms agree: it halves Nether entries. Off, and no more races on it in this form.
- Made cover, your arm 1: the rule closes the line every time and 3 of 5 died anyway with 3 to 4 skeletons close and 7 to 9 health at the first block. Read those three before arm 2 is judged: how long from the first arrow hit to the first block (the trigger may be late), and whether they were in a mob spawner's room or a dark cave junction (a place to leave, not to wall). If the first block comes after two or three hits, move the trigger to the first arrow seen in flight or the first skeleton with a line, and say so.

## Dec 23, 11:30 AM: golden boots on a bare Nether arrival: no deaths in 12. The item after arrows; a count first.
- The practice kit `dev-gold-boots` (golden boots and nothing else) on three real Nether-arrival snapshots, 4 lone bots each, until=fortress, cap 24,000, against the same arrivals untouched (branch issue-gym-kits 263edd50):

| | reached the fortress | how the rest ended (each report's top causes) |
|---|---|---|
| bare (runs 51358413177, 51395859610, 51397119540) | 4 of 12 | piglin 3 (2 by arrow), hoglin 1, magma cube 1, the cap 2 |
| golden boots (51371618625, 51397090188, 51399960317) | 6 of 12 | the cap 6 (stairs 3, explore 2, defend 1); no death |

- Twelve bots an arm is small, but "at least 5 dead against 0" is the kind of difference the stairs fix showed, and piglins are 170 of the 417 deaths in that phase (deaths-by-phase.md). The boots bots that failed ran out of a 20-minute cap alive.
- This is the item after the arrow rules and the warden are racing. FIRST A COUNT, no code, on the kit holders of the arms you hold: (1) how many saw exposed gold ore (or raw gold, or a gold block in a ruined portal's chest) before entering the Nether, at what depth, and how far from where they stood; (2) how many held an iron pickaxe then (gold ore needs iron); (3) in the Nether, how many arrivals have nether gold ore exposed within 32 blocks in their first 600 ticks.
- The shape, if the count allows it: NOT a gate (the gate taught us that). Opportunistic, like the log reserve and the hunt should have been: gold seen exposed within a short walk while the bot is down there with an iron pickaxe is mined, four raw gold go into the furnace the kit already burns, boots are crafted when four ingots are held, and worn from the portal on (the parked [barter] code has piglin_near and the wearing). A bot that never saw gold goes without. If overworld gold is rare in the count, the Nether's own ore (36 nuggets) is the second source, mined before leaving the arrival's cover.
- Proof by rate: piglin deaths a bot-hour in "Nether before a fortress" (170 in 231 bot-hours), two from-spawn arms a side at full cap, plus the share of Nether entrants wearing gold.

## Dec 23, 12:50 PM: Bridger's question, and it is the right one: does a raised shield actually BLOCK?
- What we know: on main no bot holds a shield before the Nether kit (0 of 34 arrow deaths ever held one). On issue-first-shield 63 of 84 make one early and it reaches the off hand, but it was raised in only 8 bots (26 times), only at arrows already in flight, and rs-l03-b08 died after raising it five times with "0 blocks heard". So we do not know that the raise has ever stopped one arrow on a real server.
- Before any more shield or wall arms are judged, answer that with the server's own evidence, today:
  1. From the recordings of first-shield arms 1 and 2: every "shield raised against" with what followed in the next 40 ticks: the shield-block sound (item.shield.block) heard, or an arrow hit and health lost. A table: raises, blocks heard, hits taken through a raise.
  2. If blocks are near zero: why. The things that make a vanilla shield not block: the use-item is not being held (a single use packet, or released the same tick), the off-hand use is overridden by a main-hand use the same tick, the 5-tick raise delay (a shield blocks only from 5 ticks after use starts: raising at an arrow already in flight is too late at short range), or the bot is not FACING the shooter (a shield blocks only attacks from in front, within the arc of where the body looks). A `why` on rs-l03-b08 at its five raises: yaw against the shooter's bearing, ticks held, what the main hand did.
  3. Fix what that shows. My expectation, to test and not to assume: it must be raised when a skeleton has a line and is drawing (not when the arrow is seen), held, and the bot must turn to face the shooter while it holds; walking backwards to cover with the shield up, not turning its back to run.
- Proof first on a small real scene, not a from-spawn arm: a practice start with a shield beside one skeleton at 12 blocks (a `setup` that summons it), 8 lone bots, 2,000 ticks, count arrows fired, blocks heard, hits taken. I will add the start row if you give me the commands you want (ask.txt). When blocks are most of the arrows there, then the from-spawn arms mean something.
