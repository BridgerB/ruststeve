# Potions (issue 85): walls

Issue 85 brews fire resistance, slow falling and healing and drinks them where they save a death. The design is in `brain/ruststeve/design/potions.md`, and the rules with their jar sources are in `config/brewing.toml` (probe 46885827994). The done condition has two parts. First, a parity row: brew one fire resistance potion, drink it, and stand in lava without damage. Second, from the `rods_7` snapshot on, fire and lava deaths drop to near zero, pooled over two 8-lane races.

## Wall 1. No real Nether snapshot holds a bottle
- **Needs:** three water bottles in the Nether.
- **Risk:** no water bottle can be made in the Nether. Water evaporates there when it is placed. A cauldron would hold it, but a cauldron is 7 iron. Glass needs sand, and the Nether has no sand. The fortress snapshot of race 46868574843, lane 0 (2026-12-02) holds a water bucket and 61 furnaces, but no sand, glass or bottle. Sand is in no stage's kit.
- **Done in world terms:** the bot passes through its portal holding three water bottles.
- **Now:** the bottles are made by an overworld detour before the Nether. Main's rule (2026-12-02): only when the detour is cheap, meaning a furnace is already placed near, sand has been seen within `sand_reach`, a water source is on record, and the whole detour stays under `detour_cap_ticks`, with a note at every step. Its cost is judged as ticks to the `nether` stage against main.

## Wall 2. Magma cream is chance
- **Needs:** one magma cream per fire resistance brew (three bottles).
- **Risk:** magma cubes are 3 of the fortress's 28 spawn weights, and one of size 2 or more drops `uniform(-2, 1)` cream: about a quarter of the kills give one. Slime balls (for the crafted cream) do not exist in the Nether.
- **Now:** the brewing leg makes the awkward potions whatever happens. It brews fire resistance only if magma cream is held, and otherwise ends with "brewing over: awkward held, no magma cream".

## Not met, because
- **Healing:** a glistering melon slice needs a melon slice (jungles, village farms) and eight gold nuggets. No leg of the race passes a melon.
- **Slow falling:** phantom membrane drops from phantoms, which come only after three nights without sleep, and fly. The bot neither waits for them nor shoots them.
