# Entering the Nether on the lean route (fx-gear): Part of #312

**Needs.** A bot that holds the lean kit (iron pickaxe, bucket, water bucket, flint and steel) casts its portal and enters the Nether while the race still has time for the fortress.

**Done, in world terms.** From the lean runs' own `iron_kit` snapshots (races 48720736143 and 48752283833), before against after on the same snapshot, one bot a lane, 8 lanes: half of the kit holders in the Nether inside 72,000 ticks, kit-to-Nether ticks down.

**The record** (lean scoreboard race 48720736143, 8 seeds x 14 bots from spawn, cap 72,000): 98 of 112 bots hold the kit at a median of 15,480 ticks, and 88 of them never enter the Nether (12% do): 50 end at the cap in stairs, 22 dead, 16 no-progress. After the pickaxe and the bucket the bots spend 51% of their ticks in stairs (1.47M of 2.88M bot-ticks).

## Wall 1: the pools seen while caving are not gone back to

Once the kit is made the clean flow (`Plan::clean_flow`) holds the bot until it stands under the open sky and has stocked logs and food (`kit_stocking`), so a bot that made its kit in a cave at y 10 first cuts stairs up to the surface. Then, with no cast site within 48 blocks (`cast::LAVA_RADIUS`), the lava hunt looked for a far pool only within 160 blocks of the feet (`cast::FAR_RADIUS`, `far_pool`), and with none there cut its own blind stairs about 120 blocks down to feet y -54 and tunnelled for the lava sea. Memory keeps every exposed lava source it saw, in pools by chunk column, at any distance; the lava passed while caving for iron was on record the whole time and was never asked for beyond the far radius.

**Fix.** `memory::Memory::sources_all` lists a fluid's kept sources in a dimension; `cast::known_pool` is the nearest remembered source, at any distance, whose pool holds a frame's ten sources as seen (the ten-source rule stays: a smaller pool is refused as `spent` on arrival). `cast::far_pool` is that pool beyond the site radius, so the hunt's held target and the own stairs' heading take it however far the caving led, and a held target ends as gone only when memory drops the source (it ended "gone" as soon as it lay outside the far radius). `plan::surface_skip`: with the kit made under rock in the overworld and such a pool on record, the clean flow counts the bot readied where it stands and goes on to the cast; the ledger note is "surface trip skipped: a lava pool is remembered". Under the open sky the stocking is as before, and with no pool on record the climb and the blind stairs are as before.

Tests: `crates/plan/tests/lava_known.rs` (a pool seen 296 blocks off: outside the far radius, the far pool and the hunt's held target at any distance; nine sources, a given-up site and a forgotten source refuse it; the skip under rock only).

**Risks.** A bot that skips the surface enters the Nether with the food and logs it holds, not the reserve: deaths and starving after the portal are counted in the judge. A pool seen far away is walked or dug toward through the caves the bot came by; the hunt's stalls give a target up as before.

**Judged, and not proven: the new paths did not fire (Dec 12).** One pair on the lean `iron_kit` snapshot of race 48720736143 lane 0 (typecraft; one world), exact resume with the snapshot's memory trusted, 8 lanes x 1 bot, cap 72,000 server ticks from the resume: before = run 48998613657 (dc5854f8, the lean default alone), after = run 49007488560 (6642bdbd).

| 8 bots an arm | before | after |
|---|---|---|
| in the Nether | 5 | 3 |
| kit-to-Nether ticks (those that entered) | 24,200 to 55,220, median 47,940 | 31,600, 34,820, 48,260 |
| cast tasks begun | 7 | 5 |
| "surface trip skipped" notes | 0 | 0 |
| hunt targets beyond 160 blocks | 0 | 0 |
| stairs-up-to-the-surface tasks begun | 63 | 80 |
| bots that stocked again on the surface | 8 | 6 |

The after arm's three "lava target" notes were 61 to 93 blocks from the feet, inside the old far radius, and its one "a pool of ten at" leg likewise: the any-distance pool and the surface skip fired 0 times in 8 bots. So this bot, at its kit, holds no pool of ten on record: the caving for iron on this world passed no such pool, and the wall's premise does not hold here. The arms differ (5 against 3) with the fix never running, which is the spread of 8 live bots, not the fix. By the rule (no count, or a worse outcome: not shipped) wall 1's fix is not READY; the branch `issue-fx-gear-pool` stays unmerged.

What the after arm does show about the wall: every bot spends 10,360 to 15,700 ticks (median about 13,000) between the kit and the end of its surface stocking, and then, of the five that never entered, four never begin a cast in the 50,000 ticks left: their task ticks after the kit are spread over own stairs down (9.6%), tunnels (8.4%), stairs up toward logs (5.6%), explore (4.9%), the iron search's strip (4.2%) and smelting more iron, none above 10%.
