# Entering the Nether on the lean route (fx-gear): Part of #312

**Needs.** A bot that holds the lean kit (iron pickaxe, bucket, water bucket, flint and steel) casts its portal and enters the Nether while the race still has time for the fortress.

**Done, in world terms.** From the lean runs' own `iron_kit` snapshots (races 48720736143 and 48752283833), before against after on the same snapshot, one bot a lane, 8 lanes: half of the kit holders in the Nether inside 72,000 ticks, kit-to-Nether ticks down.

**The record** (lean scoreboard race 48720736143, 8 seeds x 14 bots from spawn, cap 72,000): 98 of 112 bots hold the kit at a median of 15,480 ticks, and 88 of them never enter the Nether (12% do): 50 end at the cap in stairs, 22 dead, 16 no-progress. After the pickaxe and the bucket the bots spend 51% of their ticks in stairs (1.47M of 2.88M bot-ticks).

## Wall 1: the pools seen while caving are not gone back to

Once the kit is made the clean flow (`Plan::clean_flow`) holds the bot until it stands under the open sky and has stocked logs and food (`kit_stocking`), so a bot that made its kit in a cave at y 10 first cuts stairs up to the surface. Then, with no cast site within 48 blocks (`cast::LAVA_RADIUS`), the lava hunt looked for a far pool only within 160 blocks of the feet (`cast::FAR_RADIUS`, `far_pool`), and with none there cut its own blind stairs about 120 blocks down to feet y -54 and tunnelled for the lava sea. Memory keeps every exposed lava source it saw, in pools by chunk column, at any distance; the lava passed while caving for iron was on record the whole time and was never asked for beyond the far radius.

**Fix.** `memory::Memory::sources_all` lists a fluid's kept sources in a dimension; `cast::known_pool` is the nearest remembered source, at any distance, whose pool holds a frame's ten sources as seen (the ten-source rule stays: a smaller pool is refused as `spent` on arrival). `cast::far_pool` is that pool beyond the site radius, so the hunt's held target and the own stairs' heading take it however far the caving led, and a held target ends as gone only when memory drops the source (it ended "gone" as soon as it lay outside the far radius). `plan::surface_skip`: with the kit made under rock in the overworld and such a pool on record, the clean flow counts the bot readied where it stands and goes on to the cast; the ledger note is "surface trip skipped: a lava pool is remembered". Under the open sky the stocking is as before, and with no pool on record the climb and the blind stairs are as before.

Tests: `crates/plan/tests/lava_known.rs` (a pool seen 296 blocks off: outside the far radius, the far pool and the hunt's held target at any distance; nine sources, a given-up site and a forgotten source refuse it; the skip under rock only).

**Risks.** A bot that skips the surface enters the Nether with the food and logs it holds, not the reserve: deaths and starving after the portal are counted in the judge. A pool seen far away is walked or dug toward through the caves the bot came by; the hunt's stalls give a target up as before.

**Unverified.** Not raced yet. How many kit holders have a pool of ten on record when the kit is made is the first number the judge gives (the note's count).

**Judge.** Lean `iron_kit` snapshots of 48720736143 and 48752283833, 8 x 1, before (the lean default alone) against after: bots in the Nether, kit-to-Nether ticks, "surface trip skipped" and "lava target" counts, deaths before and after the portal.
