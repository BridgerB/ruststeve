# The ready leg (fx-gear): iron gear to the kit under the open sky

**Needs.** From `gear` (iron armour and sword), a bucket and a water bucket, flint and steel, then back up under the open sky stocked with logs and food (`Plan::readied`, `world::stage::Stage::Ready`). fx-gear owns the time and the cast chain's pieces (bucket, water, flint and steel, lava, the cast); fx-ready owns the stairs caps, #167 and #193.

**Done, in world terms.** More geared bots reach `ready`, sooner, on the leg's own gear snapshots, before vs after, 8 or more bots an arm.

**Where the time goes** (scoreboard race 47778094173, main 2bebb32c, 112 bots on 8 seeds: 63 geared, 4 ready by the dashboard):

- 35 of 63 made the kit (median 12,900 ticks after gear); all but one then spent the rest of the run, a median 20,320 ticks, failing to come up under the open sky (`stairs up toward the surface`: 28 runs end capped in stairs). That climb is fx-ready's.
- 28 never made the kit. Their biggest sinks: stairs up toward a water bank (`stairs_to_bank`), swims up in water, iron search descents.
- Across the leg (1,744,920 bot-ticks): stairs 47%, escape 12%, explore 8%, smelt 7%. By task: stairs up toward the surface 14.0%, stairs up toward the bank 10.0%, own stairs down 9.1%, escape refused 6.0%, swim up to the lift's height 5.0%, smelting iron 4.5%.

## Wall 1: two sources of one lake reset the bank's stall count

`stairs_to_bank` cuts stairs up toward the cell over a water source seen with no walk to it (`dig_toward`), and three tasks that come no nearer refuse it. The count is kept by the cell aimed at (`Plan::toward`). Under a lake the nearest source changes as the bot moves: it cut level one way toward one source (its stairs up refused under the water), and from there the other source was the nearest, a new cell, the count begun again.

- rs-l07-b08: 487 bank tasks, 471 of them at (-106, 63, 382) and (-103, 63, 382) by turns, feet at y 29 (34 under), "cut 6 stairs" each, 24,240 ticks, capped without the water bucket.
- rs-l00-b06: 542 tasks at (-124, 63, 97) and (-122, 63, 97), 19,660 ticks. rs-l00-b01: 108 tasks at four cells within 3 blocks, 14,820 ticks.
- Stairs up toward the bank: 174,420 ticks over 33 bots, 1,078 tasks ending "cut 6 stairs".

**Fix (fx-gear-bank).** A bank within `BANK_SAME` (4 blocks on x or z, at one height) of the one held is that one, so the count runs on; when it is given up, `stalled_area` refuses every bank within `AREA_RADIUS` (6) for `FAILURE_MEMORY_TICKS`, for good after `BLOCKED_AFTER` give-ups there, and the ledger says "bank given up: <cell>". Only a bank `stairs_to_bank` itself aimed at (`Plan::bank_aim`) is held so: `toward` is shared with every dig-toward (ore, logs, the lava hunt). Test: `crates/plan/tests/bank_same.rs`.

**Judged** (2 lanes x 4 bots an arm, 39afb195 against main 59de0553): the shore gear snapshot (lane 7, cap 40000), 47808102153 vs 47810795428: kit 5/8 vs 5/8, ready 0/8 vs 0/8, "bank given up" 2 firings; the typecraft gear snapshot (lane 0, cap 36000), 47818681016 vs 47825617133: kit 4/8 vs 5/8, ready 0/8 vs 0/8, 0 firings. The two-cell swap did not happen on main from either snapshot (0 of 16 bots): no pair shows the loop cut, and none shows a loss.
