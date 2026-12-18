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

## HANDOFF (Dec 18, 4:10 AM Denver)

The wall: getting into the Nether. Cause (races 993, 996, 1002; JOURNAL): lava within 48 is passed over because its pool, as seen, holds fewer than 10 sources (`cast::spent`), even with the bot beside it; memory counts only sources with an open face. 23 of 84 bots off-arm hit it; 8 never cast, 6 lost 8,000+ ticks.

In flight:
- Branch `lead-cast-site` at 8c6942f0: cast_site.rs (`choose_cast_site` Seen/Descend, `pool_short`), config/cast_site.toml (`enabled = false`, `unseen_sources = 7`), cast.rs (`spent_with`, `pool_seen`, SiteReport refused/spent/pool), lib.rs (`cast_site_choice`, `cast-site none near` note). Look removed. CI green (50281346567).
- After arm: req 1012 on `lead-cast-deep-on` (a99d2eb7, switch on), 6 worlds x 2 lanes x 14 bots, cap 72,000.
- Before arm (switch off): 993 + 996 done (27/84), 1007 done (23/84; off total 50/168), req 1017 (8c6942f0, 2 lanes a world, the even pair of 1012). Judge 1012 against 1017 first (same commit, same lanes), the earlier off lanes as extra.
- Look arm: 1002 + 1006 = 53/168 vs off 27/84: flat; dropped (JOURNAL).
- Sprint 50241337631 done (JOURNAL Dec 18 4:30 AM). Its replay: branch site-replay-rs-l00-b12 (3fc220db), CI green 50283318176, PR body agents/lead/pr-site-replay-rs-l00-b12.md; PR #485 open, signed off (ready.txt, verified.txt); the merger lands it.
- Next wall cases (queued, verify): exact replays on main of the sprint's boxed-stair loop bots (seed= set; 1019 failed without it): 1025 rs-l00-b12, 1026 rs-l01-b12, 1027 rs-l02-b12, 1028 rs-l04-b00 (cap 30,000). Read: reproduces k/4, the Boxed count, the refusal reasons.
- Never merge `lead-cast-site-on`, `lead-cast-look-on`, `lead-cast-deep-on` (switch-on copies; the unit test asserting off fails there).

Next:
1. CI 1011 green or fix.
2. 1012 vs 993+996+1007: nether k/n, casts begun and their failures (NoRefill, cast failed), the `pool` column in none-near notes. Better and no drop: flip `enabled = true` on lead-cast-site (and fix the unit test asserting off), CI, PR body agents/lead/pr-lead-cast-site.md, open PR, ready.txt + director/verified.txt. Flat/worse: JOURNAL, drop.
3. Sprint 50241337631 lands: recount the wall at 288,000; publish its biggest failure's replay.
