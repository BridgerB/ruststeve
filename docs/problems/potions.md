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

## Wall 3. The detour began 15 times and filled no bottle (85b)
- **Needs:** three water bottles made by a bot on its ordinary way.
- **Recorded failure:** the ledgers of seven races on main after #113 (46947567011, 46932774345, 46946520734, 46927805278, 46913236412, 46932064245, 46904805336; 185 bots): 15 detours, 0 bottles. Nine had their three sand and then used a furnace remembered down an old mine (y 10 to 29 under a surface at 62): "smelt failed: Unopened", "the furnace is gone", and two ran on "Missing" to the cap. Five ended "no sand seen with a walk to it" with 8 to 13 sand in view (cells and areas refused after `Uncollected` drops, 320 ticks each). One had its glass and no table. Most began at the tick of a respawn, with nothing held.
- **Cause:** one leg asked for sand, water and a remembered furnace at one place and one time.
- **Fix:** each step is its own, taken where it is cheap: sand within 12 with a walk (a drop lying near is picked up), smelted at a furnace at hand or held, crafted at a table at hand or held, filled at water within 24. No step without a pickaxe (a bare bot). The cap counts the ticks its own tasks took. The table and the furnace put down are taken along.
- **In the Nether:** the brewing no longer waits for seven rods: with two rods, the wart, the cream and the water held it brews on safe ground at once, and cream lying near and wart seen near are taken before that.

## Not met, because
- **Healing:** a glistering melon slice needs a melon slice (jungles, village farms) and eight gold nuggets. No leg of the race passes a melon.
- **Slow falling:** phantom membrane drops from phantoms, which come only after three nights without sleep, and fly. The bot neither waits for them nor shoots them.
