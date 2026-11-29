# Issue 82: piglin bartering, ender pearls for gold

**Status: in progress (2026-11-28).** The index for issue 82 (#82). The measured facts are in [`barter-observe.md`](barter-observe.md); the planner is `plan::barter` (`brain/ruststeve/design/barter.md`).

## Needs
From the `fortress` or `rods_7` snapshots, a bot that holds or can cheaply get gold trades it with piglins for ender pearls (and side loot) at a stand a piglin cannot follow into, wearing one golden piece so piglins stay neutral, with the enderman hunt (`plan::pearls`) as the fallback. A parity row shows a piglin given an ingot throws its trade.

## Done (world terms)
The issue's bar: the parity row p01 passes on a real server; from the `fortress` or `rods_7` snapshots, the pearls stage's median ticks are lower and its deaths no higher than on the previous commit, pooled over two 8-lane races, judged on more than one world (typecraft and far-fortress).

Pearls-stage median ticks lower: NOT MET, because the 26.1.2 table gives 0.064 pearls an ingot (probe 46181408588) and the gold reachable without X-ray buys 0 to ~1 pearl. #82 is judged instead on (main's decision under Bridger's delegation, 2026-11-28): (a) parity p01 on a real server (met: parity 46184956418); (b) the barter firing from a fortress snapshot with gold in hand, its ledger lines counted; (c) pearls-stage deaths no higher and median ticks no more than 10% worse, over 2x8 lanes on the typecraft fortress and far-fortress, far-fortress judged by pearls got k/n since its hunt route is typecraft-only. The gates below (wall 2's stack gate, the race gate) hold first.

## The starting bots (probe 46175303782, the player files)
No snapshot bot holds a gold ingot or any gold armour; every feet slot is empty. rods_7 (typecraft, at the spawner): 6 nuggets each, no table, no wood. Typecraft fortress: 0 or 6 nuggets, a table and logs. Far-fortress fortress and spawner: no gold, a table, a wooden pickaxe.

## Risks
- **The odds** (probe 46181408588): the 26.1.2 table gives the pearl weight 10 of 469, 2 to 4 at once: 2.13% an ingot, 0.064 pearls an ingot, about 15.6 ingots a pearl, about 188 for 12. The issue's 4.7% is the 1.16.1 table. Nether gold ore drops 2 to 6 nuggets: about 35 ores a pearl, each seen exposed and mined with no piglin in sight within 16. So barter is a top-up (gold in hand and cheap seen-exposed gold near the route), never a long gold hunt (the director's ruling, 2026-11-28).
- Brutes are never neutral; babies never trade; mining gold or opening a chest in sight angers piglins within 16 for 600 ticks.

## Index of walls

### 1. Lanes from one snapshot roll the same trades (a sibling of pearls-hunt wall 4)
A piglin's barter draws from the world random sequence `minecraft:gameplay/piglin_bartering` (probe 46181408588), kept in the world's `random_sequences.dat` like the enderman loot's. Every lane restored from one snapshot would get the same item at its nth trade, so k lanes would be one sample. Fix: race.yml's "Each lane its own loot rolls" step resets that sequence too, to the same per-run-and-lane seed as the enderman one (the drop chances are the game's, only the lanes' rolls are independent). Probe 46182172912 checks the command's reply on a real server.

### 2. A gold ore beside a sealed air pocket counts as seen (closing: gen-xray merged, probe pending)
memory's sightings (`world::Seen::check`) count a block as seen when any of its six neighbours is see-through, so a nether gold ore next to an air pocket sealed in rock, never seen and never walked, enters memory and can be chosen as a gold source. That is the fleet's X-ray gap that issue-gen-xray is closing (its seen rule: eye sight plus walked cells). The gold kinds (`memory::BARTER_WATCHED`: nether gold ore, gold block, gilded blackstone) go through the same `World::observe` and `Seen::check` path as every watched kind, with no gold-specific check, so gen-xray's rule covers them when it stacks. The test `a_gold_ore_beside_a_sealed_pocket_is_never_remembered` (`crates/world/tests/barter_sight.rs`) fails under today's rule (probe 46184961042, `--include-ignored`: "a gold ore whose only air is a sealed pocket is X-ray") and is `#[ignore]`d with this wall's name; it is to be un-ignored when gen-xray stacks (the director's ruling, 2026-11-28: no workaround). gen-xray reached main (b310d7d3, PR #95): `Seen::check` now needs a source that saw the cell (a ray, the eye's flood, the walked trail) and `exposed_near` refuses a face no source sees. Both tests (the world one and the planner's `gold_ore_beside_a_sealed_air_pocket_is_never_chosen`) are un-ignored on the merge; the wall closes when a probe passes them. Memory a pre-gen-xray snapshot carries was still recorded under the old rule: it stays untrusted until issue-gen-seeded lands, so `dig_gold` stays off until then.

**Stack gate (the director, 2026-11-28):** #82 does not stack while this test is ignored. When gen-xray reaches `stack`, merge stack in, remove the `#[ignore]`, and the test must pass; if it does not, #82 waits.

**Race gate (the director, 2026-11-28):** with gold in memory a far-fortress bot remembers 3,902 to 7,106 nether gold ores by the end of a run (probe 46184708796), recorded at chunk load under the old neighbour rule: not what the bot saw, so digging toward them is X-ray. Until gen-xray is merged into issue-82-barter: unit tests and parity only; a probe on a recorded world is an observation, never evidence; any race runs with the gold dig off (`[barter]` dig switch off: barter only from gold already in hand) and says so. When gen-xray stacks: merge stack in, re-run the memkinds probe, and the count of gold ores still seen under the new rule replaces the census's supply figures (`barter-observe.md`); the bar proposal is re-checked against it.
