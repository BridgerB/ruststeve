# The iron search (generality item B, wall G3 of seeds.md)

The stage is `stone_pickaxe` → `gear`: an iron helmet, chestplate, leggings and sword, about 22 iron plus the pickaxe's. It is G3 in [`seeds.md`](seeds.md). The design note is [`brain/ruststeve/design/iron-search.md`](../../brain/ruststeve/design/iron-search.md); the code is `crates/plan/src/iron.rs` and the `// >>> iron search (gen)` block of `Plan::mine`.

## Needs
- With no exposed iron in sight, the bot looks somewhere new each time: new rock on every tunnel, not its own tunnels walked again.
- It mines where iron is: the middle band (y -24 to 56, densest at 16), in stone rather than deepslate where it can.
- It uses the free faces the world already gives: a cave or ravine seen beyond the 24 blocks `exposed_near` reads is walked to (or dug toward), and its walls are read from there.
- Each search ends on its own progress: a strip that stops getting longer is turned, and a strip that runs its length showing nothing is turned too.
- Every choice writes a ledger line, so its firings can be counted.

## Risks
- **Strict no X-ray.** A cave counts only when the bot sees it: a clear line from the eye to the cave cell through cells seen open (`defend::sight`, where a cell never seen exposed is rock). A strip's "fresh rock" counts air the eye has no line to as rock, so unseen air steers it neither toward nor away. Ore is still only taken through `exposed_near`. Air in the loaded chunk data is not a cave seen (the near miss below).
- **Caves are dangerous**: mobs in the dark (skeletons, cave spiders, creepers), water and lava. The walk's own route rules and the defence rows still apply, and caves are sought only inside iron's band (above y -24: vanilla fills the caves under y -54 with lava).
- **Stairs up and level strips meet water, gravel and lava like any staircase**: the stairs' own refusals apply (`stairs::refusal`), and a heading is "fresh" only when its first step is not refused.
- **Turning too often** wastes the strip: a strip is turned only after `strip_len` blocks or `strip_stalls` tunnels in a row with no progress.

## Done (world terms)
Paired against `stack` on the 8-seed relay's `stone_pickaxe` snapshots (race 46124595679, lanes 0 to 6), cap 72,000: gear is reached on more seeds and in more runs than the baseline 4a1bda89 (typecraft 2/14, far-stronghold 1/14, cold 3/14, pale-garden 3/14, badlands 0/14, jungle 0/14). The new paths' ledger lines are counted in the judging races, and no bot is seen walking its own tunnel for a whole task.

## The last recorded failure (baseline 7f1af997, the bot of 4a1bda89)

### 1. Tunnels that walk the bot's own tunnel again (race 46130982111, typecraft, 14 bots)
- **What happened**: 2 of 14 geared. Of the 3,711 level tunnels that ended "cut 6 stairs (look again for what to mine)", **2,727 ended in under 100 ticks**. Six level steps through stone with a stone pickaxe take at least twelve digs, about 300 ticks; under 100 ticks, nothing was cut. Those tasks took 138,980 of the race's 1,008,000 bot ticks; the tunnels that did cut took 377,900 more and the race gained 154 raw iron in all.
- **Read (rs-l00-b00, the case and the senses)**: from tick 58,400 to the cap (13,600 ticks) the feet moved between x 133.9 and 139.4 at y -40, z -124.5, on deepslate, and the stone pickaxe stayed at 93 uses: nothing dug. The ledger is one line pair after another:
  ```text
   70440 end #836 stairs after 60 ticks: cut 6 stairs (look again for what to mine)
   70440 start #837 stairs: tunnel (no exposed Some(IronOre) in sight, at its depth)
   70500 end #837 stairs after 60 ticks: cut 6 stairs (look again for what to mine)
  ```
  The same bot did it at y -10 from tick 43,600 to 54,200 (x 126.8 to 131.5, the pickaxe at 85 uses throughout), until a creeper moved it.
- **The other checks** (fast = a "cut 6 stairs" tunnel under 100 ticks):

  | race | seed | fast tunnels (ticks) | tunnels that cut (ticks) | raw iron gained |
  |---|---|---|---|---|
  | 46127598383 | relay leg 2, 7 lanes | 1,555 (80,860) | 1,406 (489,100) | 527 |
  | 46130982111 | typecraft | 2,727 (138,980) | 984 (377,900) | 154 |
  | 46130984192 | far-stronghold | 671 (34,540) | 355 (120,320) | 127 |
  | 46130986262 | badlands | 21 (1,080) | 56 (21,740) | 2 |
  | 46130988348 | cold | 150 (7,840) | 388 (142,480) | 148 |
  | 46130990489 | jungle | 591 (29,380) | 363 (120,400) | 93 |
  | 46130992689 | pale-garden | 1,330 (66,240) | 348 (128,260) | 160 |

- **Cause (structural)**: the fallback's level tunnel (`Stairs::level` on the held heading's cardinal) is the same tunnel every time. `Plan::mine` takes the heading from `self.heading`, which a tunnel that ends "done" never turns. At a face it cannot cut (refused: lava beside, a falling block, no floor), the tunnel's level step turns a quarter inside the task, and a cell already open is never refused, so it turns back into its own tunnel and walks it, each step counted as a stair. Six such steps are "done", and the next task starts on the same heading at the same face. Nothing measures what a tunnel showed: there is no invariant on new rock opened or ore seen per block dug.
- **A second cause (typecraft)**: the bots end deep: final feet y -40, -5, -16, -23, -27, -41, -23, 15, -12, -20, -53, -19, -35, -35 (median about -23). The dig toward ore below (`Stairs::new` toward it) and short drops take them down and nothing brings them up. Below y 0 the rock is deepslate (twice stone's dig time) and the middle band thins to nothing at y -24.
- **Not this file's walls** (read, left to their owners): pale-garden's mountain bots died to skeleton arrows walking at exposed mountain iron (7 of 14 deaths); badlands had no logs (G3's own note); jungle lost 4 bots to creepers.

### The fix (this branch)
`crates/plan/src/iron.rs`, used by the iron rows (iron ore, deepslate iron ore) at their depth, before the old tunnel:
1. **Rise to the band**: feet under `rise_below` (y 0) cut stairs up (`Stairs::up`), noted "rise toward iron's band".
2. **A cave seen**: an open cave cell (a cross of open cells at the feet's height with room over it and a floor under it, which a one-wide tunnel never makes) 24 to 48 blocks off on the plane, inside y -24 to 56, not near one already taken, **with a clear line of sight from the eye** (at most `cave_rays` 64 lines traced a search, nearest first), is walked to; with no route it is dug toward (at most 8 tasks). Noted "walk into the cave at …" or "dig toward a cave at …".
3. **A strip in fresh rock**: the level tunnel goes only on a heading whose next 3 columns hold no cell seen open from the eye and whose first step is not refused, noted "strip begun …" or "strip turned from open cells ahead …". A strip that runs `strip_len` (24) blocks, or makes no progress for `strip_stalls` (2) tunnels in a row, is ended and turned a quarter, left and right in turn, noted with its blocks and the raw iron it gave.
4. **No fresh rock on any heading**: stairs down while the feet are over both the depth and y 6 (the rise line plus a staircase), else stairs up, never the old shuttle, noted "no fresh rock on any heading" and "stairs down for fresh rock" or "stairs up for fresh rock".

### The near miss: a cave read from the chunk data (8f26631f, caught before any judging)
- **What it did**: the first version's `cave_near` took any cave-shaped air within 48 blocks from `w.block_at`, so a cave sealed behind 40 blocks of rock counted as seen. That is air read from loaded chunk data, not a cave the bot observed: X-ray. `fresh` likewise turned from air ahead whether or not it had been seen.
- **Caught by**: the director, on review, before any judging race. The two short races on it (46162793178 typecraft, 46162796333 far-stronghold) were cancelled.
- **Fix**: a cave counts only with a line of sight from the eye through cells seen open (`iron::cave_seen`, `defend::sight`); `fresh` counts unseen air as rock. Tests: `a_cave_sealed_behind_rock_is_not_sought`, `a_cave_seen_beyond_view_is_found_and_a_tunnel_is_not` (a seen room taken, a sealed one beside it never), `unseen_air_ahead_is_rock_to_a_strip` (plan), and the fleet guard `no_target_in_rock_never_seen` (bot, crates/bot/tests/no_xray.rs): the whole planner closed loop against the model with sealed caves and sealed iron ore round the descent, every target it holds each tick checked against them.

### 2. The short races on 2de20d20 (paired against relay leg 2's snapshots, cap 36,000)
- **Read by lead-69**: typecraft 46168732551, tunnels under 100 ticks 848 of 1,259 → 154 of 545; far-stronghold 46168734718, 98 of 276 → 6 of 285; gear 0/14 on both sides of both. Notes: typecraft rise 12, cave seen 3, fresh rock 414, turned 2, no fresh rock 251; far-stronghold cave seen 3, fresh rock 149, turned 10, no fresh rock 55.
- **Read here (typecraft's 14 ledgers)**: no strip tunnel ended under 100 ticks (0 of 135). The fast ones left are "stairs down" above the depth (141 of 263, 7,600 ticks): bots back from the surface walking down their own staircase, which is the way down, not a shuttle.
- **"No fresh rock" is one place, again and again**: 92 of the notes in this race, most of them repeats at one feet cell (12 at (155, 11, -136), 12 at (151, 15, -137), 10 at (152, 15, -140)). These were bots boxed by an aquifer at y 11 to 16 round (150, -137). Every staircase failed `Boxed` on water ("water at" 348 times in those refusals), every 20 ticks, until twelve failures in a row relocated them.
- **Fix**: a second "no fresh rock" in a row at the same feet hands the place straight to the relocation (`IronSearch::boxed_again`, noted as "relocate (n of 6) (no fresh rock twice in a row at …: the place is spent)"). Test: `no_fresh_rock_twice_at_one_place_hands_it_to_the_relocation`.

## G3: the honest search (issue-g3-iron, after gen-xray)

### The wall
- **#78's relay** (from spawn, `goal=race`, cap 72,000, 14 bots a seed): `iron_kit` 0/56 on main (3cc8fc5b, wave 1 46213513160: typecraft, far-stronghold, far-fortress, badlands) and 0/56 with the food fix; `gear` 7/56 on main. The race goal asks gear first (about 22 iron), so the kit's iron comes after it.
- **Read here (46213513160 lane 0, typecraft, 14 ledgers, main without the search)**: after the stone pickaxe the bots spent 159,020 ticks in `tunnel (no exposed … in sight, at its depth)`, 97,700 walking to ore, 55,540 in stairs down; they gained 0 to 37 raw iron each (about 20 typical) in some 50,000 ticks. 1,433 walks (to ore and to logs) failed `NoPath`. 3 of 14 reached gear.
- **gen-xray** (PR #95) made sight honest, which removes ore and caves the old rule counted as exposed: the search must find iron by what the bot sees.

### Needs
- Ore on cliffs, hillsides and ravine walls seen from the surface, farther than `exposed_near`'s 24 blocks and its 12 up or down.
- Caves and ravines seen from the surface and while descending, not only at the depth.
- Every mode on a budget of iron seen or gained per tick (and per strip block), handing over when spent.
- One sight rule (`memory::sight`, `plan::seen::source`) for every cell acted on.

### The fix (crates/plan/src/iron.rs)
- **Looks round** every 100 ticks: 256 rays of `memory::sight::fan` out to 64, stopping where sight stops; ore a ray stops on is iron seen, a cave cell it passes in the band is a cave seen ("iron search: seen: ore at …", "iron search: seen: cave at …").
- **Mode order** ore in sight, caves in sight, then (at the depth only) the rise and the strip. Ore in sight comes before caves: a seen ore is a sure raw iron, a cave only a chance of one.
- **Ore in sight**: walked to, or dug toward (stairs up allowed), 8 cuts then given up.
- **Caves**: the looks' caves or `cave_near`'s rings, each now judged by `seen::source` (was `defend::sight`); sought above the depth too.
- **The strip's fresh rock** asks `seen::source` (was `defend::sight`); the rise line is y 8 (deepslate's gradient ends there; was 0).
- **Budgets** (`[iron]` in config/goals.toml): ore 2,400 ticks, caves 2,400 ticks then a rest of 6,000, the strip 96 blocks or 6,000 ticks, each counted from the mode's last iron seen or gained; spent: "iron search: mode spent: …", and the strip relocates.
- Tests: `crates/plan/tests/iron_search.rs`, section G3 (a look sees cliff iron and never the ore inside the cliff; a ravine floor from its edge and never a sealed cave; the planner walks to looked ore and never to ore in rock; each budget spends its mode; ore counted once; strip blocks counted; a spent strip relocates; a look takes caves apart and in reach; the whole search never holds a target in rock it has not seen).

### The deep dark (the director's rule, from #78's final relay)
- **What happened**: all 7 warden deaths of #78's relay were on pale-garden at iron depth, y 7 to 13, in the deep dark: one in `stairs: tunnel (no exposed IronOre in sight, at its depth)`, one walking to iron ore at (66, 13, -62).
- **Fix**: sculk seen by a look's rays is kept; no iron target, cave or strip tunnel within `dark_margin` (16, vanilla's vibration ranges: config/goals.toml) of it, and feet within it relocate. Notes `iron search: deep dark: sculk seen at`, `… ore refused at`, `… cave refused at`, `… heading … refused`, `… relocate from`. Tests: `seen_sculk_beside_seen_ore_refuses_the_ore`, `sculk_never_seen_steers_nothing` (no X-ray), `feet_in_the_margin_of_seen_sculk_relocate`, `a_strip_never_heads_within_the_margin_of_seen_sculk`, `sculk_is_kept_apart_and_said_once_a_deep_dark`.

### Unverified
- No race yet on this branch; lead-69 judges from spawn on the 8 seeds, `iron-kit` k/n paired against main. The notes to count there, by prefix: `iron search: seen: ore`, `iron search: seen: cave`, `iron search: ore in sight:`, `iron search: cave in sight:`, `iron search: strip:`, `iron search: mode now:`, `iron search: mode spent:`, `iron search: deep dark:`, and the run's close `iron search: run total: ore seen N`.
- The budgets are reasoned (comments in config/goals.toml), not measured; the first race's notes are their measure.

### Judge wave 1 (cap 48,000, goal iron-kit, 4 seeds; G3 46231410438 vs main 46231412032)
- Both arms reach `iron_kit` on all four seeds (from the lanes' last progress files): the 0/112 of #78 was `goal=race`, which asks gear first. The bar is therefore k/n above main's, not the first kit.
- **The look round admitted 0 of 159 ore**: not a bug in `take_look`. `exposed_near` reads every choice and the look every 100 ticks, so ore within its 24 blocks is always seen first; looks did hold ore (9 "ore in sight: walk to"), only none new.
- **Strips "left after 0 blocks" (10 in lane 0)**: rs-l00-b00 began a strip at (-39, 11, 51); the mine walked to iron at (-40, 4, 55) on a route that ran out of ground 2 blocks from it (`replan` at 8140: result None, 406 nodes, end (-40, 5, 56)) and failed `NoPath` there, refusing the ore's area; the search then walked to looked iron at (-43, 28, 43), 24 up, on a route that ran out 13 blocks short (`replan` at 8240: end (-42, 16, 44)), back up its own stairs, and the strip was left. Probe 46803382354. Cause: `Walk::route_now` takes any route with waypoints for an `Arrive::Goal` walk, and a dig walk's search that runs out of ground is walked to its end whether or not the end reaches the block.
- **Measured** (probe 46807774636, `replan` at the start of 57 walks to ore that failed `NoPath` in lane 0, six bots): 44 searches ran out of ground (`None`), 6 ran out of budget, 7 found a route; of the route ends, 33 were out of reach of the ore and 17 within it.
- **Fix**: `Walk::enclosed_short` (the search ran out of ground and the end is out of `REACH`) refuses the walk in the mine, in the wants' walks (`X will need it`) and in ore in sight ("walk to … refused: ends short", `ore_short` in the run total); a dig walk that fails with the block within reach of the feet digs it ("dig … from the walk's end"). Test: `a_dig_walk_whose_ground_runs_out_out_of_reach_is_short`.
- **No fresh rock near an earlier one** (b33f5bdd): `boxed_near` is "nearer than six", so the level a staircase lands on (six along, six down) is another place.
- **The other rows' tunnels walked their own tunnel** (judge wave 1, all 56 ledgers): 629 of 767 coal tunnels ("tunnel (no exposed CoalOre in sight, at its depth)") and 151 of 192 gravel tunnels ended in under 100 ticks having cut nothing, the 2,727-of-3,711 shuttle of the first failure above, which the iron search had fixed for iron only. Bots with raw iron in hand waited on coal. **Fix**: `Plan::fresh_tunnel` gives the other rows' tunnel (not iron's, not the lava hunt's) the strip's fresh-rock rule: the held heading while fresh, else the first fresh one held from then ("fresh tunnel: turned to …"), else the place is spent and relocated ("fresh tunnel: no fresh rock on any heading at …"); counted in the run total. Test: `the_other_rows_tunnel_into_fresh_rock`.
- **Back up for planks** (judge wave 1, the 28 kit bots from stone pickaxe to kit): 51,000 ticks in "stairs up toward the log" (planks for fuel, sticks, a second table), and four bots whose every pickaxe wore out underground cut stairs up by hand for 20,000 to 30,000 ticks each (rs-l00-b11, rs-l00-b13, rs-l03-b12, rs-l02-b09). The race aim stocks 12 logs before its first descent (the clean flow); the iron-kit aim stocked none. **Fix**: `Plan::kit_stock`, the iron-kit aim's stock: a bare bot at the surface holds `stock_logs` (8) before its first descent, looked for at most `stock_ticks` (6,000); a bot that starts under rock or with a pickaxe is never sent for them. Notes "kit stock: gather 8 logs", "kit stock: N logs held", "kit stock: not from a bare start". Test: `a_bare_bot_at_the_surface_stocks_logs_and_one_under_rock_does_not`.

### Judge on 5e54a474 (46810170999, 8 seeds, cap 72,000, iron-kit), paired with main 902b3b43 (46802756101)
- `iron_kit` 55/112 at a median 13,380 ticks against main's 36/112 at 16,300; seven seeds of eight in both (shore: no tree, every bot stuck before its first log, both arms). Per seed, G3 against main: badlands 4/5, cold 1/4, far-fortress 12/5, far-stronghold 10/6, jungle 7/1, pale-garden 13/7, typecraft 8/8.
- **Deaths before the kit 33 against 24**: skeleton arrows 23 against 8, nine on cold. The bots walked back out to ore between the defence's retreats to cover at 3 to 6 health (rs-l04-b05: retreat to cover, walk to iron at (30, 15, -53), retreat, walk, dead at 11,480 with three shooters seeing it; rs-l04-b10 walked to iron at 3.9 health). The defence's retreat ends once no shooter sees the bot, and the next choice is the same ore in their sight.
- **Fix**: `Plan::shot_hold`, at the head of every mine row: hurt (`hold_health` 13) with a skeleton near (`cover::shooters`), the bot holds out of the shooters' sight: where it stands when none sees it, never in the open (seen, it walks to a cell none sees, `cover::cover_cells`, or digs in away from the nearest), until health is back over the line or none has been near for `hold_clear` (200) ticks. Notes "shot hold: N shooters near", "shot hold: to cover at", "shot hold: dig in on", "shot hold: over". Test: `hurt_with_a_shooter_near_the_bot_holds_out_of_its_sight`.
- **A bot born on a tree's crown** (46810170999 rs-l04-b04, at (29, 80, -67) on a spruce; main's cold lane and the bow race's cold lane had the same): every walk to a log and every explore failed `NoPath` (`replan`, probe 46828044171: 5 nodes, the crown's edges all drops), 308 walks in all, and it stood there 20,000 ticks. **Fix**: `Plan::canopy_down`, before the log explore: on leaves, with a fall of at most `canopy_drop` (3) open cells onto a floor the sight rule admits (sight passes leaves), dig the leaves under the feet ("canopy: dig the leaves under the feet at …", counted in the run total). Test: `on_a_crown_the_bot_digs_down_through_the_leaves_only_over_a_short_fall`.

## G3 round 2 (issue-g3c-iron, from main ba562059)
Round 1 (issue-g3-iron 4d37e275, not merged) left three walls, in order of bots lost. Each is read here from the ledgers and a `why` probe before any fix; every fix writes a note that is counted.

### Wall 1: the badlands cave pocket at (-19, 37, 22)
- **What happens**: the badlands spawn is in a cave at y 44. Bots with nothing in hand walk off down its 2- and 3-block drops to a pocket at (-19, 37, 22), 7 under the start, and never leave: 1 to 6 of 14 bots a race (races 47267285102, 47274016276, 47278965325 and their pairs), each `NoProgress` idle at 24,000 ticks.
- **Why round 1's stairs out were cut** (race 47231802983 rs-l00-b01, ledger): every cut was a defend: "defend Skeleton … (a hostile within 4 …; cut stairs)". Five skeletons stood 13 under the pocket, seen down the drop beside it, and `defend::foe_except`'s shooter branch chose them at range; each fight held back with no step toward the foe and gave up "no way" after 20 ticks, and the next skeleton was chosen (an ignored foe comes back after 600 ticks). The stairs were cut every 100 to 180 ticks, before one block of stone broke by hand (150 ticks). The ledger said "- (-)" because a cut task's end took the note before the new task's start note, and a cut writes none.
- **Tried and reverted**: `defend::shooter_under` (a shooter more than a strike's reach under the feet with no safe step toward it is no foe; "shooter under the feet left", 25521a3d). Judge race 47315600567 (jungle, e0530bf6) got `iron_kit` 6/14 against main's 13/14 (47317225909): it fired in 7 bots and 6 of them failed, with 12 to 19 shot holds each against main's 0 to 3. A skeleton below that sees the bot shoots it; the defend that cannot reach it still goes to cover after 20 ticks, and leaving it alone took that cover away. The pocket's cuts are left as they were.
- **Fixes**: `Plan::stairs_up_the_trail` (no walk ahead nor back: stairs up toward the highest place stood, its start or a trail mark; "stairs up toward its own trail at"); a cut task ends "cut by <task>".
- **The spawn ledge** (race 47267285102 rs-l02-b09, `why` at 3000): a bot spawned on a one-wide ledge of a canyon wall at (-8, 58, 2), every way off a fall past the drop rule or a wall, and made no task in 24,000 ticks. With no place stood over the feet the stairs aim at the highest seen ledge within 8 (`seen_ledge_over`, "stairs up toward a seen ledge at").

### Wall 2: water
- **A capped hole** (race 47267285102 lane 1, jungle, `why` at 3590 and 5700): three bots dug a one-wide shaft at (35, 57, -52) under beach sand; water poured in and the column was later capped at y 59. Every bank was 3 over the feet and refused in turn for 24,000 ticks; the notch looked only at the cap's height, two over the feet, and its rule refused the open cell (35, 58, -51) beside the water because water lay beside it. Tried (ba9a7272) and reverted: the notch a block under the surface, with only the cells to dig judged as holding water back. In the sim (bot tests/escape.rs, probes 47311450677 and 47312083343) it chose the open cell and dug its dirt head, but the bot never stepped up onto it: the cap over its own column holds the body under it, so a step up needs the cap dug too, and in the race the cap had water over it (y 60 at 5700). Open: a way out of a capped column that does not flood it (a tunnel at the feet's level, or blocks placed).
- **A dig cut by water, again and again** (race 47274016276 lane 2 rs-l02-b02, badlands): 122 escapes and 135 digs over 20,000 ticks, each a swim to the stone at (136, 63, 61) and its dig, cut by the escape. Fix: a `Dig` or `ToLog` cut by a water trap refuses its block ("refused X: its dig cut by water").

### Wall 3: badlands wood
- **Crown logs** (race 47274016276 lane 2 rs-l02-b08): 68 walks to logs, 19,720 ticks, every one `NoPath`, 15 to one crown log at (-118, 72, 13), each retried after a relocation forgot its refusal; no log in 36,000 ticks. Round 1's rank by rise was tried and reverted (badlands 2/14 on one race). Fix: a log whose walks failed `NoPath` three times is given up for the run ("log given up for the run").
- **Judged alone**: arm d4ece3f1 without it (race-g3c-nogu 18c4b1ff) did no better on either seed: badlands 3/14 (arm 2/14), jungle 5/14 with 6 deaths (arm 12/14). Kept.

### Tried and reverted: the shot hold let go with no way to heal
- **The wall** (race 47315600567, jungle, e0530bf6): two bots held out of shooters' sight 24,000 ticks at health 11.5 and 5.3, food 17 and 16, nothing held to eat: under 18 food health never comes back, so the hold never ends.
- **The fix** (d1b6d4b3): over `danger_health`, hurt, food under `eat::HEALS_FROM` and none held, no hold ("shot hold: none, no way to heal").
- **Why it went**: arm-jungle-2 (race 47356580520) 4/14 against main 11/14, 6 skeleton-arrow deaths; 5 bots fired it and 3 of them died. rs-l00-b00 let go at 10.2 at tick 10,200 and went back to work in the skeletons' sight: 7.2, 4.2, 0.2, dead at 16,400. In nogu-jungle-1, 2 of the 6 dead fired it. A bot that cannot heal is no safer for walking into the shooters; the long hold stays a wall (food, not the hold, is the fix).

### The judge (not passed)
Goal iron-kit from spawn, cap 36,000, 14 bots a race, one lane; main is ba562059 (`race-g3c-main`). Iron kits:

| seed | arm | main |
|---|---|---|
| badlands | 2, 4 (d4ece3f1) | 4, 3 |
| cold | 8, 7 (d4ece3f1) | 8, 10 |
| jungle | 8, 8 (40a64761) | 13, 11, 10 |
| pale garden | 10, 9 (d4ece3f1) | 5, 11 |
| typecraft | 9 (d4ece3f1), 10 (40a64761) | 13, 14 |
| all | 75 / 140 | 92 / 140 (jungle's first two) |

- **Not clearly higher; lower on jungle and typecraft.** Every jungle race of a build from this branch came in under main's lowest: 12, 4, 6 (e0530bf6), 5 (without the log give-up), 8, 8 (40a64761), 6 (40a64761 without the water cut, race 47391675936); main 13, 11, 10.
- **Not explained by the new paths.** In 40a64761's typecraft race the new paths fired in one bot; in its jungle races, the water cut in 7 of 28, the trail stairs in 2, the log give-up in 1. Taking out the log give-up (jungle 5, badlands 3) or the water cut (jungle 6) did not bring jungle back. The `track` change is ledger text only (no reader of a record's outcome in plan or bot), every path notes when it acts, and tick rate (20.0) and plan time per tick match main's.
- **Run to run spread is wide**: main's pale garden went 5 then 11 on one commit; the ledgers of one bot in two races part at tick 40 (spawns differ per race), so bots are not paired across races.
- **What did measure**: pale garden arm 19/28 against 16/28; deaths fewer on badlands (2 against 6) and cold kit median 11,620 against 14,160. None is clear of the spread.
