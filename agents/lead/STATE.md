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

## HANDOFF (Dec 18, 1:20 AM Denver)

The wall: getting into the Nether. Confirmed cause (race 993, JOURNAL): lava within 48 whose pool reads under 10 sources (`cast::spent`) passes over every landing, and the bot tunnels away from it (8 of 28 bots; 3 never cast, 2 cast 16,000-20,000 ticks later).

In flight:
- Branch `lead-cast-site` at d6efdcef: cast_site.rs (`choose_cast_site` with Seen / Look / Descend, `spent_only(report)`, unit tests), `config/cast_site.toml` (`enabled = false`, `look_extra_ticks`, `look_near`), cast.rs SiteReport `refused` + `spent` counters, `Planner::look_at_pool`. CI green on d6efdcef (50266823558).
- Before arm (switch off, f8a8a31): 993 (50244811648, nether 9/28) + 996 (50248660807, nether 18/56): 27/84; none-near in 23 of 84, 8 never cast.
- After arm, Look (switch on, `lead-cast-look-on` acbd0d1a): req 1002 (run 50259824601) + req 1006 (run 50269080824) + req 1008, all 6 worlds, 1 lane x 14 bots each, cap 72,000.
- Second before lane: req 1007 on lead-cast-site d6efdcef (switch off), same 6 worlds. Judge 1002+1006 (168 bots) against 993+996+1007 (252).
- Old after arm (switch on, no Look, `lead-cast-site-on` d859e0e4): 995 + 997 done: nether 26/84 vs 27/84 off, Seen fired in 2 bots: flat. Superseded.
- hal's sprint on main 50241337631 (cap 288,000): wake-after set. Its replay: branch lead-replay-view (view binary on main, d193e076), build probe 50271989911 green (VIEW-BUILDS); recipe in JOURNAL Dec 18 3:20 AM.
- Never merge `lead-cast-site-on` or `lead-cast-look-on`: switch-on copies whose unit test asserting off fails.

Next:
1. CI 1001: fix any compile/clippy/test failure (no local builds), re-request.
2. 1002 vs 993 + 996: nether k/n per world, ticks kit to nether, count of `cast-site look` notes and of `lava at ... given up` with `cast-site look:` reasons (looks that found the pool small). Better on the target and no drop elsewhere: flip `enabled = true` on lead-cast-site, CI, write the PR body to agents/lead/pr-lead-cast-site.md, open the PR, ready.txt + director/verified.txt. Flat or worse: JOURNAL why, drop.
3. Sprint 50241337631: recount the wall at cap 288,000; publish its biggest failure's replay (LOOP 3.4).
