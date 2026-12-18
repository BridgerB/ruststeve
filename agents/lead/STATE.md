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

## HANDOFF (Dec 18, 12:10 AM Denver)

In flight:
- Branch `lead-cast-site` at f8a8a311: `crates/plan/src/cast_site.rs` (pure `choose_cast_site`, 9 unit tests), `config/cast_site.toml` (`enabled = false`), wired in `cast_task` via `Planner::cast_site_choice` (`cast-site seen|descend <ticks>` notes); plus an always-on note `cast-site none near: <site report>` when lava lies within 48 and every landing is passed over. CI on 35fea8c4 green (50241596086); CI on f8a8a31 green (50244793197). No PR yet.
- Wide arms (director Dec 18 12:30 AM): req 996 switch off on lead-cast-site, req 997 switch on on lead-cast-site-on; badlands, jungle, pale-garden, far-fortress, 1 lane x 14 bots each, cap 72,000. Pool all 6 worlds per arm with 993/995.
- After arm: req 995 on branch lead-cast-site-on (d859e0e4, only `enabled = true`; its unit test asserting off will fail there, never merge it), same seeds and cap as 993.
- Counting race req 993 on lead-cast-site: seeds typecraft + cold, 1 lane each, 14 bots, spawn, cap 72,000, switch off. Read: how many bots write `cast-site none near`, how long from the first to their cast (or the cap), and which report column is non-zero (refused/spent, behind, footprint, blocks, station).
- hal's sprint on main, run 50241337631 (cap 288,000): wake-after set. The first sprint measuring #455/#473/#475 together at the long cap. Re-read the wall from it (director/sprint-time.ts on its batches).

Findings so far (JOURNAL): seen far lava before the descent: ~3 of 67 descending bots, so the chooser switch alone will be flat. Post-kit time: tunnel at y -54 20-25%, own stairs 10-15%. Candidate cause 2: lava near but every site refused/spent (rs-l00-b05 tunnelled past it, walked back 3,000 ticks later and cast).

Next:
1. Race 993 back: if `none near` is common, read which column refuses and fix that rule (`spent` counts only sources already seen within 48 of the feet: a pool half-seen from a tunnel reads small).
2. Sprint 50241337631 back: recount the wall at cap 288,000; publish its biggest failure's replay (LOOP 3.4).
3. Then decide: race the cast_site switch, or grow its descent option (caves seen at depth via iron::cave_near with a lava band). The furnace press loop (72 furnaces in one bot) is a separate small item.
