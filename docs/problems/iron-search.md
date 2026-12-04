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

- **Pale-garden 6/14 on 61c9ec8a, read (47119401154 lane 1)**: the gap to main is deaths, not water. Main's pale races lost no bot to a death in 28 (47067473947, 47090131067); this branch lost 3 in 14 (arm C) and 5 in 14 here. The 8 misses: b00 a creeper on the mountain's surface at y 148 (held an iron pickaxe; upper band fired 6 times), b02 a skeleton while it went back to its furnace at 5 health ("retreat loop: return 1 of 1", the skeleton 5 from the furnace), b05 a warden (fled one at 7.7, no sculk seen, then cut stairs 16 blocks off it), b10 a skeleton during a relocation walk (one standoff end), b11 a creeper at tick 7,500, b06 at the cap (stairs up toward a log), b07 and b13 no-progress in water escapes (b13 "no bank or notch" in a lake, holding still). This branch's paths in the misses: upper band in 5, the kit stock's gather note in 8 (no early end), standoff in 2, cover failed and the run-long log refusal in none. Fixed from these: no return to a shooter at danger health (b02), a fled warden kept as sculk (b05), a far bank (b13).
- **The water escapes, read with `why`** (probe 47140401104): main 47090131067 jungle rs-l00-b00 (21,600 ticks) had sealed a cobblestone over its head under a lake, the only way out a dig into the lake: no seal under a source now. Main 47081707809 rs-l00-b12 (23,500 ticks) sat in the stream down its own stairs cut into a pond's bank, the cell over the head dry, so the seal never fired: the stream's feeder beside the head is sealed now. #71's code, changed here (director, Dec 3 8:40 AM).

- **Judged, Dec 3 (749d63ec against main bdb9fa56, 2 runs of 1x14 a seed, cap 36,000, `goal=iron-kit`, from spawn)**: 85/140 against 78/140. Arm runs: badlands 47157609156, 47186668970; jungle 47163544105, 47180978165; pale-garden 47160611852, 47192323775; cold 47169353108, 47197875435; typecraft 47175227920, 47203339458. Main runs: badlands 47166457116, 47189521391; jungle 47153666482, 47183828524; pale-garden 47150497790, 47195120474; cold 47172282385, 47200589509; typecraft 47178114432, 47206072942. iron_kit k/n, water endings (drowned or no-progress in an escape) / deaths, and the median tick of the kit:

  | seed | arm k/n | base k/n | arm water / deaths | base water / deaths | arm kit median | base kit median |
  |---|---|---|---|---|---|---|
  | badlands | 9/28 | 8/28 | 0 / 5 | 0 / 3 | 16620 | 20360 |
  | jungle | 18/28 | 15/28 | 1 / 5 | 0 / 2 | 15680 | 14460 |
  | pale | 18/28 | 19/28 | 1 / 4 | 0 / 5 | 12560 | 13620 |
  | cold | 19/28 | 15/28 | 0 / 8 | 0 / 6 | 13060 | 13080 |
  | typecraft | 21/28 | 21/28 | 1 / 7 | 2 / 5 | 13120 | 15000 |
  | all | 85/140 | 78/140 | 3 / 29 | 2 / 21 | | |

  One seed swings 5 to 13 of 14 between two runs of the same code (jungle arm 5 then 13; pale arm 12 then 6). Firings in the arm's 140 bots: night mined 15 bots, stream seals 15, far bank 1, source not sealed 2, partial digs 2, no return to a shooter 1, warden fled 0.
- **The arm's extra deaths (29 against 21)**: skeleton arrows. Ten arm deaths had a shot hold in the 1,200 ticks before (main 4). Three died after "shot hold: no healing" (00c55f48) let the hold go at 7, 1.5 and 12 health with food 16 to 17 (no regeneration under 18), and its rest (1,200 ticks, lifted only by a rise in health) kept the next hold off while arrows took them: cold rs-l00-b05 (10,520 to 10,760), pale rs-l00-b13 (16,980 to 17,500), typecraft rs-l00-b13 (14,200 to 14,780). Fixed in eb6d677d: the end needs health over `danger_health`, and a hit lifts the rest.
- **Badlands' night**: night idle fell only where a pickaxe was held at dusk (arm r1 214 of 1,803 rows, main r1 291 of 2,143); in arm r2 all 7 night-idle bots had no pickaxe at the first dusk (386 rows). The badlands wall is wood before the first dusk: arm r2 rs-l00-b07 had 22 walks to logs fail NoPath before dusk, each log chosen "with a route" (the route preview and the walk disagree; pathing).
- **Cave spawns, badlands**: 3 of 14 bare-handed bots (arm r1) spawned at y 43 to 47 and wandered the cave under rock, where the boxed-start climb (open sky, at the start) never fires. 8f89d96e walks such a bot back to its spawn column (open to the sky by vanilla's rule), twice at most. Not raced yet.
- **Wood underground**: jungle arm r1 rs-l00-b09 ran out of sticks and planks underground (247 cobblestone, 6 raw iron, 2 tables) and could not replace a broken pickaxe; rs-l00-b08 held 10 raw iron at the cap, in "stairs up toward the log". Not fixed.
- **Confirmed on the final head** (4f172ffa: eb6d677d with main 7ae89c62 merged; one run a seed, same inputs): cold 6/14 (47214300618), pale-garden 8/14 (47216204654), typecraft 11/14 (47218397312), jungle 12/14 (47221050171), badlands 7/14 (47223988795): 44/70, against the judge's 42.5 per 70 for the arm and 39 for main. Deaths before the kit 10 (cold 8). Water endings 3, and 2 bots short of the stone pickaxe (both in water), against none on main's same seeds.
- **Stairs flooded from one place** (jungle 47221050171 rs-l00-b06): from (19, 54, -64) under the seal it had laid at (19, 56, -64), it cut "stairs up toward the log" for 94 logs in turn, each stair digging the seal first, for 21,000 ticks. Fix 12a6098c: stairs up are refused from within a block of a cell flooded twice, whatever the target ("stairs up refused here").
- **The one-block step out of a pool** (typecraft 47218397312 rs-l00-b11 at (-65, 41, 62), cold 47214300618 rs-l00-b04 at (-67, 60, -82)): one feet cell held for about 24,000 ticks, banks one block up and over refused "no nearer in 40" in turn and chosen again, nothing in the way to dig, no notch. Open: whether the body gets the out-of-water lift at that wall is not read yet.
- **Badlands' crown logs, tried and reverted**: the walks to logs that fail `NoPath` go to logs high over the feet (four badlands races: 845 of 977 walks to logs 4 or more over the feet at the walk's end failed, 60 of 369 at 3 or under; arm r2 rs-l00-b07 walked to azalea crown logs 5 up with the trunk's foot seen, why probe 47226483697). A rise cost in `nearest_log` (86ad480f) took badlands to 2/14 (47228948507) with more failing walks (176 of 262); reverted in 6870b05a. Open.
- **Badlands' cave pocket, tried and reverted**: five bare-handed bots of 47223988795 stood 24,000 ticks in one pocket at (-19, 37, 22), 7 under the spawn cell, each return to the spawn column failing at once (0 waypoints); main loses 2 to 3 bots a run there. Stairs toward the spawn cell (1ad2150b) fired 16 times in four bots of 47231802983 and none left the pocket (each stairs task cut after 80 to 340 ticks with no reason written); reverted in 881c6036. Open.
- **The unhealed hold still lets go into danger**: cold 47214300618 rs-l00-b02 was let go at 11.8 health (food 17, nothing to eat, two shooters near), walked into a cave of creepers and zombies and died 900 ticks later.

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

## G3 from spawn (gen-g3, Dec 3, on main 46b17553)

### The bar
`iron_kit` k/n from spawn (`goal=iron-kit`), paired against main, 14 bots an arm on at least 5 seeds (shore excluded), clearly higher, and no earlier stage dropping. G1 (the opening) is already gone on main's iron-kit aim: race 47056591081 had its first table at a median 1,260 (pale-garden) to 6,700 (badlands) run ticks.

### Read (race 47056591081, 72b's branch, jungle, pale-garden and badlands, 14 bots each, cap 36,000)
`iron_kit` 21/42. The 21 that missed, from their case files and ledgers (`g3-runs/scripts/cases.ts`, `irony.ts`):
- **Stuck, not searching (7)**: four in one never-fought defend for 4,000 to 24,320 ticks (the standoff, below), one in a shot hold for 27,000 ticks (the unhealed hold), one relocating from the deep dark 168 times (below), one escaping water 4,080 ticks.
- **Shot or blown up (7)**: skeleton arrows, two of them at about tick 1,400 barehanded on badlands. The defence's walls, not the search's.
- **Badlands' late wood (4)**: the first table at 23,380 to 26,780 ticks; `walk-to-log` 73,720 ticks over the lane.
- **Iron in hand, not made into the kit (3)**: 4 to 9 raw iron at the cap.
- **Never saw iron (0)** that was not one of the stuck above.
- Where iron was taken: jungle and badlands spawn at y 47 to 81 and mined at y 0 to 39; pale-garden spawns at y 132 to 150, saw 188 ores over y 80, and spent 101,160 ticks in stairs, most of them down to 16.

### 1. The standoff
- **What happened**: rs-l01-b05 (pale-garden) began a never-fought defend at 7,720 with Creeper 2185 at 7.7, walled and pillared, and then stood at (-9, 79, -81) to 32,040 (`NoProgress` 24,000) with the creeper parked at 18 to 19, starving to 1 health. rs-l00-b00 (jungle) did the same with its creeper at 20 for 18,920 ticks, starved and was blown up.
- **Cause**: the defend's never-fought reach is `flee_clear` (20); it ends only past it. A creeper follows only within 16, so one parked at 17 to 20 never closes and never leaves, and nothing measures the retreat's progress.
- **Fix**: `Defend::standoff_over`: past `flee_radius` with the foe no nearer by a block for `flee_standoff` (600) ticks, the retreat ends ("standoff: …"); the planner's danger entry (work within `flee_clear` of the mob waits) is unchanged. Tests: `crates/plan/tests/standoff.rs`.

### 2. The unhealed hold
- **What happened**: rs-l00-b02 (jungle) held out of a skeleton's sight at 8 health and food 17 from 8,060 for 16,578 ticks, then again to the cap: 28,000 ticks idle.
- **Cause**: `shot_hold` waits for health over 13. Regeneration needs food 18, and the bot had nothing to eat.
- **Fix**: no health gained in `hold_heal` (400) ticks ends the hold ("shot hold: no healing"), and no hold begins for `hold_rest` (1,200) unless health rises. Test: `a_hold_that_heals_nothing_ends_and_rests`.

### 3. The deep dark's way out
- **What happened**: rs-l01-b10 (pale-garden) at y 8 to 9 beside sculk seen at (2, 13, 37): 168 relocations, each an explore leg 48 blocks off at the feet's height that failed `NoPath` in rock, to the cap.
- **Tried and reverted**: stairs up and away from the sculk (da6417be, "deep dark: stairs up from"). In arm C's pale-garden (race 47097159997) 5 bots cut them: 2 died to a warden's sonic boom (rs-l01-b09, b12, at 18,460 and 19,540, smelting 25 blocks from the sculk they had climbed beside), 1 to a skeleton, 2 made the kit; main's four races had no warden death. Each stair is a block broken within the margin, a vibration a sensor hears (16 calibrated), and a shrieker's third answer is a warden. Reverted; the relocation loop stays open. Next: leave on a walk with no digging (a route away from the sculk over cells already open), never a dig inside the margin.

### 4. The upper band
- **Game fact** (brain/game/mc-iron.md, from the 26.1.2 jar): `ore_iron_upper` is 90 veins a chunk from y 80 to 384 peaking at 232, in every overworld biome: 0.19 veins a layer a chunk at y 130 against the middle band's 0.25 at 16, in stone, with no deepslate, lava caves or deep dark.
- **Fix**: an iron row with the feet at or over `upper_from` (130) runs its strip where it stands ("iron search: upper band at …"). Test: `in_the_upper_band_the_strip_runs_where_the_feet_stand`.

### 5. The boxed start (and a reverted climb)
- **Main's baseline** (race 47067473947, main 46b17553, cap 36,000, `goal=iron-kit`): `iron_kit` badlands 6/14, jungle 9/14, pale-garden 11/14 (26/42). On badlands 7 of 14 never left the start: 5 spawned in a cave at y 44 and walked into a pocket at y 37, 2 spawned in a pit on terracotta at y 58; every explore leg and relocation failed `NoPath` for 24,000 ticks.
- **First try, reverted**: a second relocation under rock cut stairs up to the sky by hand. In race 47074101876 it fired 55 times, but the climbs out of the sealed cave cut into an aquifer at y 54 and drowned 4 of the 5 bare-handed bots (rs-l02-b02: "stairs up toward the surface", then trapped in water under a shut cell, dead at 7,760), and it sent bots mining under rock with a pickaxe up to the sky. A death is never a plan: the climb under rock is gone.
- **Kept**: only a bot with no pickaxe, under the open sky, still within 8 blocks of where its run began, climbs out on its second relocation ("relocate: boxed in, stairs up"). Test: `a_second_relocation_boxed_at_the_start_cuts_stairs_up` (a pit climbs, a sealed cave does not).
- **The sealed cave stays open**: a bare-handed bot in a sealed cave needs a way out that does not dig blind into water (its own trail back, or a pillar from blocks it can carry). Next.

### Arm B (race 47074101876 on b4b931cf, same seeds and inputs as main's baseline)
- `iron_kit` badlands 7/14 (median 19,660), jungle 10/14 (12,900), pale-garden 10/14 (14,500, p25 9,080 against main's 14,460): 27/42 against 26/42. Not yet clearly higher; this arm carried the reverted climb (4 drowned).
- Firings: "standoff:" 5 (no death after any), "iron search: upper band at" 20, "deep dark: stairs up from" 28, the climb 55, "shot hold: no healing" 0 (no hold went unhealed in this race).
- **Wall 6: the badlands opening, logs with no path tried for the run** (main 47090858366 badlands 5/14, arm C 47083483033 4/14). The badlands misses are wood, not iron: tables at 23,000 to 32,000 ticks and bots stuck at `table`. Every bot of both arms walked to the same five plateau logs ((-118, 72, 13), (-118, 71, 43), (-175, 82, -26), (-108, 70, 57), (-108, 70, 59)): 239 `NoPath` walks in arm C, 151 on main; arm C rs-l00-b11 spent 15,820 ticks in 50 of them after its table's drop was taken. Cause: a relocation clears `refused`, so the three strikes that refuse a cell for good were forgotten every 12 failures. Fix e8835950: `Plan::unwalkable`, a run-long count of `NoPath` walks to a log; at 4 it is refused for the run (ledger "walk to X refused for the run").
- **Wall 7: the stock held past enough logs** (arm C rs-l00-b04): 6 logs at tick 2,720, then 3,500 ticks of walks to logs with no path until `stock_ticks` ran out at 6,300. Fix b635b704: `stock_min` 5 and `stock_stall` 1,200: enough held and none gained for a minute ends the stock (ledger "kit stock: no log in N ticks, on with L").
- **Wall 8: cover that does not hide** (main 47081707809 cold: 3 of its 6 deaths were skeleton arrows in a shot hold). rs-l01-b09 at 12 health walked to cover cells a block apart for 160 ticks, the skeleton 1 to 4 blocks off and under the ledge, and took 4 arrows to dead; the defence had given up ("no way to Skeleton, -3.6 over the eye"). Fix f9429a5a: `hold_hits` 2: two arrows in one hold end its cover walks and it digs in (ledger "shot hold: cover failed"; the run total counts it).
- **Wall 9: a walk into water, cut by the escape, chosen again** (main 47090131067 pale-garden rs-l01-b13, and b06 the same): 52 water escapes and 18,600 ticks, each ending in the same walk through water to iron ore at (-3, 132, 11), which the next escape cut; a cut is not a failure, so the ore was never refused, and the run ended no-progress at 28,180. Fix 49c27aee: a walk cut by a water escape refuses its target, for good after three, as stairs cut into water already did (ledger "refused X: its walk led into water"). No unit test: no plan test builds a world the water-trap row fires in; judged by its ledger count.
- **Not fixed here: the flooded stair shaft** (same race, jungle: 4 of 5 misses in escape-water; l00-b00 21,600 ticks at one feet cell (27, 48, -48)). Its stairs cut into water; the banks it finds stand 3 over the water and are refused in turn, the list cleared at 8 and the same banks chosen again; `Escape::notch` finds no wall cell without water beside it. Needs a way up that is not a swim. #71's code.
- **The cave spawns are vanilla's** (probe 47097699778, the jar's `PlayerSpawnFinder`): `start=spawn` has no spread; vanilla picks a column within `respawn_radius` and spawns on its MOTION_BLOCKING top, so a spawn at y 44 under a y 64 surface is a shaft open to the sky down to y 43. A draw per run: 5 of 14 (main 47067473947), 2 (arm C), 1 (main 47090858366).
- **Measured, Dec 3 (cap 36,000, goal iron-kit, from spawn; iron_kit k/n)**:

  | seed | main 46b17553 | this branch |
  |---|---|---|
  | badlands | 6/14 (47067473947), 5/14 (47090858366) | 4/14 (ef4be262, 47083483033), 6/14 (b635b704, 47100479613), 4/14 (61c9ec8a, 47119401154) |
  | jungle | 9/14 (47067473947), 9/14 (47090131067) | 9/14 (ef4be262, 47097159997), 9/14 (61c9ec8a) |
  | pale-garden | 11/14, 10/14 | 11/14 (ef4be262), 6/14 (61c9ec8a) |
  | cold | 7/14 (47081707809), 8/14 (47109862081) | 10/14 (96f814fe, 47103548823), 17/28 (61c9ec8a, 47109867087) |
  | typecraft | 11/14 (47081707809) | 27/28 (61c9ec8a, 47109867087) |

  Not clearly higher. One seed swings 4 to 5 of 14 between runs of near-identical code (pale-garden 11, 10, 11, 6; badlands 6, 5, 4, 6, 4): the spawn column is a fresh draw each run (vanilla's `PlayerSpawnFinder`), and some draws land by a mountain pond (pale-garden) or in a cave shaft (badlands). On 61c9ec8a's pale-garden 6/14, 4 misses were water escapes that began before any G3 path fired, as main's pale misses did. The misses that remain, over every race, are water escapes (#71's flooded shaft and pond), deaths (creepers, skeletons; a warden on 61c9ec8a too, after the climb was reverted), and badlands' opening (plateau logs, nights waited in the open); iron search itself is now a small share.
- **Main's misses, all five of its races** (47067473947, 47081707809 typecraft and cold, 47090131067 jungle and pale-garden again; 98 bots): 11 deaths (skeleton arrows 5, drowned 3, a zombie, a spider, a fall), 14 stuck (6 idle: the boxed starts, the shot hold, the deep dark; 4 in a water escape; 4 walk or explore loops), 10 slow at the cap. Main's own noise on one seed is 1 to 2 of 14 (pale-garden 11 then 10, jungle 9 then 9); cold's 7 misses were 6 deaths underground.
- **The water escape that never ends** (main 47081707809 rs-l00-b12, 23,500 ticks): its trail shows banks one cell off and two up ((-52, 59, 120) from feet at (-51, 57, 120)), each refused after "no nearer in 40" and the same few chosen again in turn; the feet sink in a one-wide flooded shaft (y 55 to 58) and never reach a bank's height. The escape needs a bound on banks tried again and a way up that is not a swim (a notch dug at the feet's height, stairs). #71's water; read here, not fixed here.
- **Also seen, not this file's**: a bot afloat in a lush-cave pool, "eyes out, 0.05 a tick on the plane", for 17,520 (main rs-l01-b03) and 23,880 ticks (B rs-l00-b05): the swim-on rule holds the trap count while the bot goes nowhere. #71's water.

### Unverified
- The kept code is not raced yet. The judge: this branch against main from spawn, 14 bots an arm, cap 36,000, `goal=iron-kit`, on jungle, pale-garden, badlands, typecraft, cold and far-stronghold. Count the notes "standoff:", "shot hold: no healing", "deep dark: stairs up from", "upper band at", and the run totals.
