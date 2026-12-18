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

## HANDOFF (Dec 17, 11:40 PM Denver)

In flight:
- Branch `lead-cast-site` at 35fea8c4: `crates/plan/src/cast_site.rs` (pure `choose_cast_site(&CastView, &CastSiteRules) -> CastChoice`, 9 unit tests), `config/cast_site.toml` (`enabled = false`, weights with sources), wired in `cast_task` via `Planner::cast_site_choice` (writes `cast-site seen|descend <ticks>` notes; a chosen pool is held in `lava_hold` and the own-stairs descent skipped). CI: run-request 988 (ci.yml, merge-ci). No PR opened yet.

Finding (JOURNAL, counted on sprint 49163899699 ledgers in /workspace/scratch/b, gone next turn): seen far lava before the descent happened for about 3 of 67 descending bots. The chooser is right in shape but small in effect on its own. The time after the kit goes to `stairs: tunnel` at y -54 (20-25%) and own stairs (10-15%); the tunnel is a blind 1x2 line at ~100+ ticks a block, broken up by furnace pressing and pickaxe breaks.

Next:
1. CI 988 green: fix whatever it says (no local builds).
2. Grow the chooser's descent option instead of racing the switch flat: price the search at depth by what it can see. Candidates, each a row in cast_site.toml: (a) a 1x2 tunnel vs a tunnel that opens side windows every N blocks (more cave faces seen per block cut); (b) descend through seen caves rather than "stairs in rock, no walk through caves" (cave air at depth is where lava lakes sit). Read `Planner::mine` and the `tunnel` reason path before choosing.
3. Separately small: the furnace press loop (`craft: press stone into a furnace`) interrupts the tunnel every ~3,000 ticks; 72 furnaces held by one bot. Worth a count across all bots.
4. Then a 1-runner probe on a snapshot of a tunnelling bot (case files of 49163899699: rs-l00-b05 tunnelled 41,000-54,000) with the switch on, then the paired race.
