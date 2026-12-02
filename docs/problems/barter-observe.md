# Bartering: measure and observe (issue 82, worker 82-jar)

The lead's index is [`barter.md`](barter.md). This file holds what 82-jar measured before the barter is built: what the 26.1.2 jar says about piglins, gold and the trade, and what gold and piglins the bots of our snapshots could see. Every fact below names the probe that read it.

## Probes

- **46181408588** (server jar, `--ref stack` b27b3358): the data pack entries naming piglins, bartering and gold (loot tables, tags, recipes) and `javap -c -p -constants` of `PiglinAi`, `Piglin`, `AbstractPiglin`, `PiglinBrute`, `PiglinBruteAi`, the piglin behaviours, `PiglinSpecificSensor`, `NearestItemSensor`, `GoToWantedItem`, `BehaviorUtils`, `ItemEntity` and `ZombifiedPiglin`.
- **46182032410** (server jar): every class that calls `PiglinAi.angerNearbyPiglins` and the flag it passes; `Mob`, `NearestLivingEntitySensor`, `PlayerSensor`, `Sensor` and `Monster` constants.
- **46181770684** and **46182212010** (the census): a probe-only Rust example (never committed) folded each snapshot bot's own recording with `record::Folder`, and at the snapshot's tick and every 2,000 ticks of the run counted the gold blocks in the chunks the bot had loaded that show a face to air (`plan::exposed_near`'s rule) and every piglin, brute and zombified piglin it was sent, by distance.
- **46175303782** (before this worker): the snapshots' player files (`results player-dat`).

## The trade (probe 46181408588)

### The loot table `gameplay/piglin_bartering`

One roll from one pool, 18 entries, **total weight 469**:

| Entry | Weight | Count | Chance a trade |
|---|---|---|---|
| obsidian | 40 | 1 | 8.53% |
| crying_obsidian | 40 | 1-3 | 8.53% |
| fire_charge | 40 | 1 | 8.53% |
| leather | 40 | 2-4 | 8.53% |
| soul_sand | 40 | 2-8 | 8.53% |
| nether_brick (the item) | 40 | 2-8 | 8.53% |
| spectral_arrow | 40 | 6-12 | 8.53% |
| gravel | 40 | 8-16 | 8.53% |
| blackstone | 40 | 8-16 | 8.53% |
| string | 20 | 3-9 | 4.26% |
| quartz | 20 | 5-12 | 4.26% |
| potion (water) | 10 | 1 | 2.13% |
| iron_nugget | 10 | 10-36 | 2.13% |
| **ender_pearl** | **10** | **2-4** | **2.13%** |
| dried_ghast | 10 | 1 | 2.13% |
| potion (fire resistance) | 8 | 1 | 1.71% |
| splash_potion (fire resistance) | 8 | 1 | 1.71% |
| iron_boots (soul speed, random level) | 8 | 1 | 1.71% |
| book (soul speed, random level) | 5 | 1 | 1.07% |

- **The pearl**: 10 in 469 = **2.13% a trade** (the issue's 4.7% is the 1.16.1 table). Its count is `uniform 2..4`, which rolls 2, 3 or 4 alike (mean 3). So **0.064 pearls an ingot, 15.6 ingots a pearl**.
- **Twelve pearls**: 189 ingots for an even chance and 340 for nine chances in ten. These come from the exact distribution, a pearl roll of p = 10/469 with 2 to 4 each, computed outside the repository.
- **Fire resistance** (a potion or a splash potion): 16 in 469, 3.4% a trade, about one in 29 ingots.
- **String**: 4.3% a trade at 3 to 9 (mean 6), 0.26 an ingot.
- **One random sequence for every lane**: the table draws from the per-world sequence `minecraft:gameplay/piglin_bartering` (`LootTable.getRandomItems` with the table's `random_sequence`). At b27b3358, `race.yml` reset only `minecraft:entities/enderman` for each lane (pearls-hunt wall 4), so every lane restored from one snapshot rolled the same trades in the same order. The lead's 78b464ff resets `minecraft:gameplay/piglin_bartering` the same way. `minecraft:blocks/nether_gold_ore` (the nuggets an ore drops) and `minecraft:entities/zombified_piglin` are still shared across lanes.

### How a piglin trades (`PiglinAi`, `Piglin`)

- **The currency**: `BARTERING_ITEM` is the gold ingot (`isBarterCurrency`). Only an ingot makes a trade. Every other item in `#piglin_loved` is admired and kept, not traded.
- **A right-click trades.** `Piglin.mobInteract` calls `PiglinAi.mobInteract`, which tests `canAdmire`:
  - admiring is not disabled;
  - the piglin is not already admiring;
  - it is an adult;
  - the item in the player's hand is an ingot.
  If it passes, the call takes one ingot from the hand (`consumeAndReturn(1)`), puts it in the piglin's off hand, sets `ADMIRING_ITEM` for 119 ticks, stops the piglin walking and returns SUCCESS. No walk and no item on the ground, so no other piglin can take it.
- **A dropped ingot trades too, but it has to be fetched.**
  - `NearestItemSensor` searches the piglin's box grown 32, 16 and 32, keeps items `closerThan 32`, and filters them by `Mob.wantsToPickUp`. That needs the gamerule `mob_griefing` and `canPickUpLoot`, which defaults to true for piglins (`AbstractPiglin.DEFAULT_PICK_UP_LOOT`). Then comes `PiglinAi.wantsToPickup`: an ingot is wanted only while the piglin holds no loved item in its off hand.
  - `StartAdmiringItemIfSeen(119)` starts the admiring.
  - In the `ADMIRE_ITEM` activity, `GoToWantedItem` walks to the item only if it is within **9** (`MAX_DISTANCE_TO_WALK_TO_ITEM`).
  - `StopAdmiringIfItemTooFarAway(9)` ends it past 9. `StopAdmiringIfTiredOfTryingToReachItem(200, 200)` disables admiring for 200 ticks after 200 ticks of trying.
  - The piglin takes the item when its box grown by `Mob.ITEM_PICKUP_REACH` = (1, 0, 1) touches it (probe 46182032410). It takes one ingot of the stack (`removeOneItemFromItemEntity`), holds it, and admires for a fresh 119 ticks.
- **Admire time: 119 ticks** (`ADMIRE_DURATION`; the memory's expiry). Then `StopHoldingItemIfNoLongerAdmiring` calls `stopHoldingOffHandItem(barter = true)`. Only an adult holding an ingot throws a trade (`isAdult`, `isBarterCurrency`). Each piglin admires one ingot at a time, and several piglins can each admire their own at once.
- **An admiring piglin does not fight.** `updateActivity` picks the first valid activity of `ADMIRE_ITEM, FIGHT, AVOID, CELEBRATE, RIDE, IDLE`.
- **Where the trade lands.**
  - `throwItems` aims at the piglin's `NEAREST_VISIBLE_PLAYER`'s position plus (0, 1, 0) when it has one. Otherwise it aims at `LandRandomPos.getPos(piglin, 4, 2)`, or its own position if that finds none.
  - `BehaviorUtils.throwItem` puts each stack at the piglin's x and z and its eye y less 0.3. It moves at `normalize(target - from) * 0.3` a tick and gets the default pickup delay, **10 ticks** (`ItemEntity.setDefaultPickUpDelay`).
  - So the trade flies at the bot at 0.3 a tick. How far it carries and where it lands is for the parity row p01.
  - A piglin that cannot see the bot throws to a random spot within 4 of itself.
- **Nuggets**: `gold_nugget` is not in `#piglin_loved`, but `pickUpItem` takes a whole nugget stack into the piglin's inventory if it fits. **A dropped nugget is lost to a piglin within reach.**
- **Food**: `#piglin_food` = porkchop and cooked porkchop. A piglin that has not eaten lately (`ATE_RECENTLY`) eats one it picks up.

### When a piglin attacks: gold armour (`isWearingSafeArmor`)

- **The rule**: any item in an `EquipmentSlotGroup.ARMOR` slot (head, chest, legs or feet) that is in `#piglin_safe_armor` = **golden_helmet, golden_chestplate, golden_leggings, golden_boots**. One piece in any armour slot is enough.
- **Without it**: `PiglinSpecificSensor` sets `NEAREST_TARGETABLE_PLAYER_NOT_WEARING_GOLD`, and `findNearestValidAttackTarget` returns that player when it is attackable. The piglin has 16 health, speed 0.35, attack 5 and follow range 16 (`Mob` default).
- **Anger** lasts 600 ticks (`ANGER_DURATION`).
- **Hitting a piglin**: `wasHurtBy` and `maybeRetaliate` anger it and its fellows (not read in detail).

### Gold mined or a chest opened (probe 46182032410)

`angerNearbyPiglins(level, player, onlyIfSeen)` takes every `Piglin` in the player's bounding box grown 16 on every axis (`PLAYER_ANGER_RANGE`). It filters them by the method reference that javap lists there, most likely `isIdle` (the `IDLE` activity: one admiring or fighting is not newly angered). If `onlyIfSeen` is set it filters them again by `BehaviorUtils.canSee`, which asks whether the player is in the piglin's `NEAREST_VISIBLE_LIVING_ENTITIES`. That sensor searches the piglin's box grown by its follow range (16) and needs a line of sight. Each piglin left gets the player as its anger target, or the nearest player under `universal_anger`.

| What the player does | Caller | onlyIfSeen |
|---|---|---|
| **breaks a `#guarded_by_piglins` block** | `Block` (the destroy path that spawns the particles and sends `BLOCK_DESTROY`) | **false: no sight needed** |
| opens a chest, barrel, ender chest or shulker box | `ChestBlock`, `BarrelBlock`, `EnderChestBlock`, `ShulkerBoxBlock` | true |
| opens a chest boat or chest minecart, breaks a container entity | `AbstractChestBoat`, `MinecartChest`, `ContainerEntity` | true |

**Gold mined in a closed tunnel still angers every idle piglin within 16 of the bot on any axis.** Walls and rock do not stop it. The planner's rule is a box, not a line of sight: no idle piglin inside the bot's box grown 16 when a guarded block breaks.

### The tags

- `#guarded_by_piglins` (block): gold_block, raw_gold_block, gilded_blackstone, `#gold_ores` (gold_ore, nether_gold_ore, deepslate_gold_ore), chest, trapped_chest, barrel, ender_chest, `#copper_chests`, `#shulker_boxes`.
- `#piglin_loved` (item, 26 entries): `#gold_ores`, gold_block, gilded_blackstone, light_weighted_pressure_plate, gold_ingot, bell, clock, golden_carrot, glistering_melon_slice, golden_apple, enchanted_golden_apple, the four golden armour pieces, golden_horse_armor, golden_nautilus_armor, golden_sword, golden_spear, golden_pickaxe, golden_shovel, golden_axe, golden_hoe, raw_gold, raw_gold_block, golden_dandelion.
- `#piglin_repellents`:
  - The block tag holds soul_fire, soul_torch, soul_wall_torch, soul_lantern and soul_campfire. `PiglinSpecificSensor.findNearestRepellent` looks 8 sideways and 4 up or down (`REPELLENT_DETECTION_RANGE_*`) and keeps only a valid repellent (`isValidRepellent`, probably a lit campfire). A piglin near one avoids it.
  - The item tag holds soul_torch, soul_lantern and soul_campfire, never picked up.
- `#piglin_safe_armor` (item): golden_helmet, golden_chestplate, golden_leggings, golden_boots.
- `#ignored_by_piglin_babies`: leather. `#piglin_preferred_weapons`: crossbow, golden_spear.

### Brutes, babies and zombified piglins

- **Brutes never trade and are never calmed by gold.**
  - `PiglinBruteAi` targets `NEAREST_VISIBLE_ATTACKABLE_PLAYER`, and neither `PiglinBrute`, `PiglinBruteAi` nor `PiglinBruteSpecificSensor` reads `isWearingSafeArmor`.
  - `PiglinBrute` has no `mobInteract` of its own and never reaches `PiglinAi.mobInteract`.
  - 50 health, speed 0.35, attack 7. It is its own entity type (`EntityKind::PiglinBrute`).
- **Babies take but never trade.**
  - `canAdmire` needs `isAdult`.
  - In `stopHoldingOffHandItem` a baby keeps or equips what it took and throws no trade, so **an ingot given to a baby is lost**.
  - 20% of piglins spawn as babies (`PROBABILITY_OF_SPAWNING_AS_BABY`).
- **Metadata**: index 16 is immune-to-zombification (`AbstractPiglin`). Piglin's own are 17 baby, 18 charging crossbow and 19 dancing, all booleans. **Admiring is not in the metadata**: it shows as a loved item in the off hand (the `set_equipment` packet).
- **Zombified piglins** (`entities/zombified_piglin`):
  - rotten_flesh 0-1 and gold_nugget 0-1, both with looting;
  - a gold_ingot at 2.5% when killed by a player.
  - That is about 0.08 ingots a kill (0.5 / 9 + 0.025). They are neutral until hurt and then call their fellows (pearls-observe.md, 18a.3). **Never a source of gold.**

### Gold: drops, recipes and tools

| Block or recipe | What the jar says |
|---|---|
| nether_gold_ore drop | gold_nugget `uniform 2..6`, **mean 4** (fortune `ore_drops`; silk touch drops the ore). So **2.25 ores an ingot**. |
| nether_gold_ore tool | hardness 3.0, needs a pickaxe, and in no `needs_*_tool` tag, so **a wooden pickaxe does**. Per tick a pickaxe takes speed / 3.0 / 30, so stone (4) breaks it in about 23 ticks, wood (2) in 45 and iron (6) in 15 (the speeds and uses of `crates/data/src/generated/tools.rs`, datagen from this jar: wood 59 uses, stone 131, iron 250). |
| gold_block | in `needs_iron_tool` (`incorrect_for_stone_tool` and `incorrect_for_wooden_tool` hold it): **an iron pickaxe or better**. It drops itself. |
| gold_ingot_from_gold_block | shapeless, 1 block to 9 ingots: **fits the 2x2 grid** (no table) |
| gold_ingot_from_nuggets | shaped 3x3, 9 nuggets: **needs a table** |
| gold_block | shaped 3x3, 9 ingots |
| golden_boots | `X X / X X`, 3 wide: **needs a table**, 4 ingots |
| golden_helmet | 5 ingots (3x3) |
| gilded_blackstone, raw_gold_block | guarded; not read further (gilded blackstone is a bastion block) |

## What the snapshots hold

### Gold carried (probe 46175303782; the lead's table in issue 82)

No snapshot bot holds a gold ingot, a gold block or any gold armour, and every feet slot is empty. Gold nuggets:

- fortress 45344386490 lane 1: 6;
- fortress 44678197603 lane 0: 12;
- each of the three rods_7 bots: 6;
- the rest: none.

Six nuggets are no ingot (nine are), so **no snapshot can make a single trade from what it carries.**

### The snapshot's memory holds no gold, by construction

`memory::WATCHED` (crates/memory/src/lib.rs) lists the kinds that start a record: tables, furnaces, chests, nether bricks, the spawner, obsidian, portals, the stronghold's kinds and the infested kinds. **Neither nether_gold_ore nor gold_block is watched**, so a snapshot's `memory.rsw` holds no gold sighting and a resumed bot knows no gold until it sees some again. The census therefore reads the recordings: the chunks the bot was sent, with a face to air, which is the rule `plan::exposed_near` uses and no X-ray.

### Gold seen exposed around each snapshot (probe 46181770684)

Counts of nether_gold_ore with an air face are taken at the snapshot's own tick, by horizontal distance from the bot, in the chunks the bot had loaded. The column "ever within 64" counts the distinct cells that showed an air face within 64 at any of the run's scans, every 2,000 ticks. The snapshot's own tick is not one of those scans, so it can read lower than "within 64". No gold_block was air-faced within 128 of any snapshot.

| Snapshot (bot, tick) | within 32 | within 64 | within 128 | nearest (3-D) | ever within 64 |
|---|---|---|---|---|---|
| fortress 44678197603 l0 (b02, 5,300) | 31 | 152 | 498 | 1.6 | 119 |
| fortress 45337739022 l0 (b00, 8,540) | 20 | 76 | 421 | 25.3 | 194 |
| fortress 45337739022 l2 (b00, 9,400) | 20 | 76 | 422 | 25.3 | 161 |
| fortress 45344386490 l1 (b00, 5,820) | 20 | 80 | 425 | 25.3 | 262 |
| rods_7 45358767468 l0 (b00, 5,320) | 31 | 158 | 407 | 8.0 | 165 |
| rods_7 45363542882 l1 (b00, 8,900) | 42 | 140 | 467 | 24.4 | 184 |
| rods_7 45363542882 l2 (b00, 6,700) | 28 | 165 | 411 | 13.9 | 189 |
| far-fortress fortress 46140744043 l3 (b07, 44,920) | 52 | 227 | 608 | 7.3 | 1,934 (the whole 71,000-tick run) |
| far-fortress spawner 46140744043 l3 (b07, 46,260) | 25 | 100 | 486 | 17.9 | (same run) |

- **Gold blocks**: only the far-fortress run saw them: 11 air-faced gold blocks and 15 gilded blackstone within 128 at some scan, the nearest 117 and 113 off at (-204, 89, -269) and (-207, 45, -267). That is a bastion, where the run also saw 12 brutes. Typecraft's runs saw no gold block and no gilded blackstone at all.
- **Ore veins**: nether_gold_ore lies in veins. Where an ore is mined, the cells behind it show a face to air in turn, so a vein yields more than its air-faced count without X-ray.

**In reach, not just in the loaded chunks** (probe 46182212010, at the snapshot's tick): the table counts nether gold ore with an air face, by 3-D distance and only where the ore's y is within 8 of the bot's feet. "Clumped" counts the ores whose nearest air-faced fellow touches them (within 1.5).

| Snapshot | feet y +-8, within 16 / 32 / 48 / 64 | all heights, within 3-D 64 | clumped |
|---|---|---|---|
| fortress 44678197603 l0 | 2 / 6 / 19 / 28 | 108 | 100 |
| fortress 45337739022 l0 and l2, 45344386490 l1 (one cell, (50.9, 64, 95.5)) | 0 / 0 / 8 / 17 | 61 to 65 | 54 to 58 |
| rods_7 45358767468 l0 | 1 / 2 / 15 / 46 | 132 | 113 |
| rods_7 45363542882 l1 | 0 / 2 / 15 / 29 | 119 | 103 |
| rods_7 45363542882 l2 | 0 / 1 / 11 / 39 | 125 | 106 |
| far-fortress fortress (b07, 44,920) | 9 / 21 / 27 / 41 | 198 | 183 |
| far-fortress spawner (b07, 46,260) | 0 / 5 / 14 / 20 | 92 | 84 |

- **The median gap to the nearest fellow is 1.0 everywhere**: the ore is in clumps, so a bot that reaches one clump mines several ores for one walk.
- **Few clumps are at the bot's own height.** The typecraft fortress cell has none within 32 at its feet's height and 17 within 64. The rest of the ore is up to 60 blocks above or below, in cave walls and ceilings.

### Piglins the bots saw (probe 46181770684)

Distinct entities by the nearest they came. The adult and baby counts, with the 20-tick samples that held an adult piglin within 32 (adult or baby from metadata index 17), come from probe 46182212010 and follow the table.

| Run (bot) | ticks | piglins within 16 / 32 / 64 / any | brutes (any) | zombified within 16 / 64 | 20-tick samples with a piglin within 16 |
|---|---|---|---|---|---|
| 44678197603 l0 (b02, made fortress) | 5,300 | 2 / 5 / 13 / 23 | 0 | 14 / 47 | 11 of 142 |
| 45337739022 l0 (b00, made fortress) | 12,000 | 0 / 12 / 26 / 37 | 0 | 8 / 102 | 0 of 600 |
| 45337739022 l2 (b00, made fortress) | 12,000 | 1 / 3 / 20 / 40 | 0 | 0 / 102 | 29 of 600 |
| 45344386490 l1 (b00, made fortress) | 8,420 | 0 / 5 / 24 / 41 | 0 | 9 / 113 | 0 of 421 |
| 45358767468 l0 (b00, made rods_7) | 5,660 | 0 / 1 / 7 / 14 | 0 | 3 / 64 | 0 of 283 |
| 45363542882 l1 (b00, made rods_7) | 9,320 | 0 / 0 / 2 / 8 | 0 | 2 / 63 | 0 of 466 |
| 45363542882 l2 (b00, made rods_7) | 6,960 | 0 / 1 / 1 / 8 | 0 | 3 / 56 | 0 of 348 |
| 46140744043 l3 (b07, made far-fortress fortress and spawner) | 71,000 | 7 / 33 / 106 / 235 | 12 | 23 / 392 | 161 of 3,550 |
| 45343411709 l0, l1, l2 (from fortress 45337739022 l2) | 3,100, 3,480, 1,260 | 1 / - / 6 / 15; 0 / - / 2 / 12; 0 / - / 1 / 10 | 0 | 0-4 / 2-47 | 4 of 155; 0; 0 |
| 45481633896 l0 to l3 (from rods_7 45363542882 l2) | 2,080, 12,000, 900, 3,640 | 0 / - / 4, 2, 3, 9 / 8, 12, 9, 22 | 0 | 3-5 / 31-71 | 0 in each |
| 45487204794 l0 to l3 (the same rods_7) | 12,000, 12,000, 1,220, 12,000 | 0 / - / 2, 1, 0, 2 / 12, 7, 6, 9 | 0 | 3-5 / 26-54 | 0 in each |

- **On typecraft, at the fortress and the spawner, piglins are few and far off**: 0 to 26 distinct within 64 over a whole run, and almost never within 16. Ten of the eleven resumed lanes never had one within 16.
- **Zombified piglins are many** (50 to 110 within 64 a run), neutral until hurt.
- **Far-fortress is the other world**: 106 piglins within 64 over its 71,000 ticks, 33 within 32, 7 within 16, and 12 brutes from a bastion about 115 blocks off.
- **No typecraft run saw a brute.**

**Adults and babies** (probe 46182212010):

| Run | adults within 16 / 32 / 64 | babies within 64 | samples with an adult within 32 |
|---|---|---|---|
| 44678197603 l0 | 2 / 5 / 12 | 1 | 39 of 142 (27%) |
| 45337739022 l0 | 0 / 9 / 21 | 5 | 213 of 600 (36%) |
| 45337739022 l2 | 1 / 3 / 16 | 4 | 313 of 600 (52%) |
| 45344386490 l1 | 0 / 4 / 21 | 3 | 137 of 421 (33%) |
| 45358767468 l0 (rods_7, the spawner) | 0 / 0 / 6 | 1 | 0 of 283 |
| 45363542882 l1 (rods_7) | 0 / 0 / 0 | 2 | 0 of 466 |
| 45363542882 l2 (rods_7) | 0 / 1 / 1 | 0 | 13 of 348 (4%) |
| 46140744043 l3 (far-fortress) | 6 / 25 / 82 | 24 | 745 of 3,550 (21%) |

- **At the typecraft fortress cell** an adult piglin is within 32 a third to a half of the time, but within 16 almost never.
- **At the typecraft spawner (rods_7)** there is no adult piglin to trade with: 0, 0 and 4% of samples.
- **Babies are about a fifth of the piglins seen**, as the jar's 20% says. Telling a baby from an adult (index 17) is required before any ingot is given.

## The cost model

### The hunt's rate (the pearls_12 lineage, probe 46182212010 reading each link's `snap.toml`)

| Link (each resumed from the one before) | session ticks | pearls | pearls per 1,000 ticks |
|---|---|---|---|
| endermen 45481633896 l2 (at the spawner, tick 40) to forest 45537545167 l0 | 4,020 | 0 | 0 (the walk) |
| forest to stuck 45578610032 l6 | 67,340 | 0 to 5 | 0.074 |
| stuck to pearls_6 45588764709 l0 | 40,920 | 5 to 6 | 0.024 |
| pearls_6 to pearls_9 45615781100 l6 | 39,920 | 6 to 9 | 0.075 |
| pearls_9 to pearls_12 45621953332 l7 | 21,620 | 9 to 12 | 0.139 |
| **the chain** | **173,820** | **12** | **0.069** |

- Each link is the first bot of an 8-lane race to reach its stage, so the chain is the best lane's pace, not a typical lane's.
- The fastest single stretch on record is 3 pearls in 11,360 ticks (race 45621953332 lane 1, `pearls.md`), 0.26 per 1,000.

### The barter's rate

**Assumptions, numbers from the jar unless named:**
- 2.25 ores an ingot.
- A stone pickaxe breaks an ore in 23 ticks.
- `d` blocks of netherrack tunnel or walk per ore, at about 10 ticks a block. Two cells of netherrack at 3 ticks each with a stone pickaxe (hardness 0.4, `hardness.rs`), plus the walk at vanilla's 4.3 blocks a second. The walk speed is not read from this jar.
- One calm adult within the right-click's reach for each ingot, 120 ticks a trade (119 admire, then the throw).
- Pickaxe uses: one an ore and two a tunnel block.

| d (blocks an ore) | ticks an ingot, mined + traded | pearls per 1,000 ticks | pickaxe uses an ingot | ticks for 189 ingots (an even chance of 12 pearls) |
|---|---|---|---|---|
| 2 | 97 + 120 = 217 | 0.29 | 11 | 41,000 |
| 5 | 164 + 120 = 284 | 0.23 | 25 | 54,000 |
| 10 | 277 + 120 = 397 | 0.16 | 47 | 75,000 |

Two calm adults at once halve the trade's share; at d 5 that is 0.29 per 1,000.

**On rate alone the barter matches or beats the hunt**, which ran at 0.069 over its chain and 0.139 on its best link, *while gold and a calm adult are both at hand*. Three things these snapshots hold say that it is not:

1. **Supply**. Twelve pearls need 189 ingots (an even chance) to 340 (nine in ten): **425 to 765 ores**. What each snapshot can see with an air face:
   - **within 64 at its own feet's height**: 17 to 46 ores, 8 to 20 ingots, 0.5 to 1.3 pearls;
   - **within 3-D 64 at any height**: 61 to 132 ores at typecraft and 198 at far-fortress. That is 27 to 59 ingots at typecraft (1.7 to 3.8 pearls) and 88 at far-fortress (5.6 pearls).
   - **within 128 at any height**: 407 to 498 ores at typecraft (11.6 to 14.2 pearls if every one were mined) and 608 at far-fortress (17.3).
   So the even-chance twelve is about **every air-faced ore within 128 blocks at every height**. That is a dig over a 256-block square, not a stand at one cell. Vein interiors add some, each seen only once the ore before it is out.
2. **Pickaxe uses**: twelve pearls cost **2,100 to 8,900 uses** at d 2 to 10. Against that:
   - **The typecraft fortress bots**: two stone pickaxes (at most 262 uses; the rods_7 pair of the same lineage had 144, pearls-observe 18a.1), and 13 sticks, enough for 6 more stone pickaxes (131 each). With 8 raw iron smelted into one iron pickaxe (250) that is about 1,200 to 1,300 uses.
   - **The far-fortress bot**: one wooden pickaxe (59), and 17 sticks and 124 cobbled deepslate for 8 stone pickaxes: about 1,100. Cobbled deepslate is a stone-tool material in vanilla; that was not read from this jar.
   - **Each rods_7 bot**: 144, and 3 sticks for one more: about 275.
   - The best of them holds half (at d 2) to an eighth (at d 10) of what twelve barter pearls cost, and every pickaxe made costs ticks the table above does not count.
3. **The rods_7 snapshots cannot make an ingot at all**: 6 nuggets each, no crafting table and no wood, and nuggets become ingots only in the 3x3 grid. At the spawner they also see no adult piglin (0 to 4% of samples). The fortress snapshots hold a table, sticks and logs, and see an adult within 32 a third to a half of the time.

Further costs, each counted once:
- Golden boots first: 4 ingots, about 9 ores and a table.
- Every guarded break waits until no idle adult piglin is inside the bot's box grown 16, sight or no sight. The trading needs one near, so mining and trading cannot share one spot.
- Babies, a fifth of the piglins seen, take an ingot and give nothing.
- Lanes from one snapshot rolled the same trades until 78b464ff reset `minecraft:gameplay/piglin_bartering`. They still roll the same nuggets from the same ore (`minecraft:blocks/nether_gold_ore`).

**The finding: bartering cannot beat the hunt for twelve pearls from these snapshots.**
- The rate per tick is not the reason: near the typecraft fortress it is two to four times the hunt's chain.
- The gold a bot can see without X-ray is the reason. So is the pickaxe budget, at best a half to an eighth of what twelve pearls cost.
- From rods_7 there is also no table and no piglin.

**By the director's ruling, the barter is a top-up.** From a fortress snapshot, with the table it holds, a bot may mine the air-faced clumps at its own height within 64. At the typecraft fortress cell that is 17 ores, about 7.6 ingots. Four go to the boots, which leaves about 3.6 trades: 0.23 pearls expected, plus string and fire resistance. It trades them with a calm adult before or after the hunt. Most of its value is the fire-resistance potions (3.4% a trade) and the gold already seen, not the pearls.

**Unverified**: the trade's landing distance (parity p01), the anger box in a real server (p03), the walk speed and the tunnel cost per ore (no bot has mined gold yet), and whether far-fortress's bastion gold blocks are reachable. They are 11 blocks, 99 ingots and about 6 pearls, but behind brutes, with an iron pickaxe needed and the anger box around every one.
