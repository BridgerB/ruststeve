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
- **Judged (Dec 2), cold spawn, 14 bots, cap 72,000:** branch 46983823515 (eda52715) crafted bottles in 3/14 and filled three water bottles in 2/14 (rs-l00-b03 at 17,060, rs-l00-b04 at 35,580); main 46983829094 (7230613e) 0/14. The bottle tasks took 2,400 ticks across the 14 bots. Stages equal (gear 6/14, nether 1/14 on both); the one Nether bot saw no sand on its way and ended "brewing over: no water bottle". Deaths 5 on the branch, 8 on main, none by fire or lava. From the real iron_kit snapshot of race 46946714845 lane 0 (jungle, race 47026196499): sand dug at 11,260, three bottles filled at 28,580; the bot did not reach the portal by 52,800.
- **Still the wall:** no bot of these races reached the fortress with water bottles, so nothing was brewed or drunk. Fire resistance now waits on bots that reach the fortress, not on the bottles.

## Wall 4. No bot ever held magma cream (85c)
- **Needs:** one magma cream in the Nether, with awkward potions or water bottles and wart.
- **Recorded failure:** race 47246527650 (far-fortress, from a Nether snapshot holding three water bottles, 16 bots): 28 magma cubes came into sight, 18 blows landed on them in defends, no cream was picked up, and no brew note was written. The rods_7 snapshot it led to (race 47254212236, lane 0) holds 3 water bottles, 7 rods, no wart and no cream.
- **Cause:** no leg kills a magma cube on purpose: the defend row fights only one that comes within 4, and a cube's cream lies where it died.
- **Fix:** `cream_hunt`: while water or awkward potions are held and no cream, a cube of size 2 or more in sight within `cream_reach` with a route is hunted, over `engage_health` and never at a lava edge, at most `cream_hunts` times; its cream is picked up. Tests: `tests/cream.rs`.

## Wall 5. Bottles reach the Nether on one world only (85c)
- **Needs:** a second world's bot at the fortress holding water bottles.
- **Recorded failure:** every late snapshot on typecraft, pale-garden and cold since Dec 2 (16 nether, fortress and spawner snapshots read) holds no potion. The typecraft ready snapshot of race 47244713296 (lane 0) holds 3 glass bottles, unfilled: its bot (b06) tried one water source with no way to it nine times (`scoop failed: NoWay`) until the detour's cap, while the bottle branch ignored refusals. Pale-garden's lane of race 47099898451 saw no sand at all.
- **Fix (first):** a bottle fill passes sources refused a while. Judged by racing typecraft from that ready snapshot.
- **Fix (second):** the bottles need no water seen: with a water bucket held (every portal kit holds one), a hole is dug beside the feet, the bucket poured in, the bottles filled there, the water scooped back (`pour_step`, `pour_back`; tests/pour.rs).
- **Recorded failure (second):** race 47285061796 (typecraft, from race 47259116950's gear snapshot, the lineage that reached the typecraft fortress): b01 and b03 crafted 3 glass bottles each; b03 dug the hole and sent 14 pours, every one `place failed: NoRoom`, no water. The pour was a use on the hole's floor, and a bucket has no use on a block: the server pours along the look.
- **Fix (third):** a `Place` of a bucket sends a use with the look at the top of the hole's floor (`Place::bucket_look`; test `the_pour_is_a_use_along_the_look_into_the_hole`).

## Wall 7. By the spawner, the brewing waited out its leg (85c)
- **Recorded failure:** race 47287749488 (rods_7): the one bot left (three died to blazes by tick 2,140) noted "brewing waits for safe ground (a spawner within 18)" 20 times until the leg's cap, with water bottles and no wart: the wait held the wart walks too, and they were what led off that ground.
- **Fix:** unsafe ground holds the stand and the brews only; the wart walk and search go on, noted "brewing walks off unsafe ground for wart" (test `unsafe_ground_still_walks_for_wart`).

## Wall 6. No wart ever reached in the far-fortress (85c)
- **Needs:** nether wart in hand at the fortress, with water bottles.
- **Recorded failure:** races 47279959193 (rods_7) and 47281994019 (fortress snapshot): up to 13 wart walks per bot, every target at x 20 to 121, no wart seen. A region scan of the rods_7 snapshot finds one garden of 40 plants (x -49..-45, z -401..-395, y 60), 80 blocks west of the spawner. The brick bridge to it (z -404..-406) ends at a lava pool about 9 wide at x 10..20 by the spawner wing, so an open walk has no route west.
- **Cause:** the wart search walked open ground only, and the fortress's one garden lay past a gap.
- **Fix:** an open walk first, else a far walk that lays bridge cells within the fortress search's own bound (`far_bridges`, 48) and keeps its filler reserve, as the fortress search's legs do.
- **Recorded failure (second):** race 47292262325 (a bound of 10 bridge cells): walks laid 5 to 8 cells and reached the spawner wing's west end (7..9, -420), then "none with a route". The floor map shows two lava pools 13 across between the wing and the north-south corridor to the west bridge, and a 22-block gap north between the east and west corridors at z -418.
- **Why no route (85d, probe 47307785758):** `navmap` on race 47292262325 b03's recording at tick 25,560 (feet (15, 60, -419), "328 floors, 8 tried, none with a route"). The east and west corridors at z -418 do not meet: x -13 to 0 is solid netherrack at y 59 to 62 (the west wing's end wall is bricks at x -14). With the far walk's 40,000 nodes every route west (to the garden, to (-10, 61, -418), to (-20, 61, -400)) ends Partial at (2, 61, -418) after spending the whole budget. At 200,000 and 1,000,000 nodes the only route to the garden is 418 to 431 waypoints with 37 to 68 bridge cells, round by z -526 and x -116. The walk has no dig move, so 14 blocks of rock cost it a 400-block detour. Not node budget and not lava bridging: no tunnel.
- **Fix (85d, 94ff2499):** with floors seen and none walked to, the wart search tunnels to the farthest floor (`tunnel_toward`, the travel tunnel that reads unseen cells as rock), up to `WART_TUNNELS` (3). Notes "wart search: tunnel to", "tunnelled to", "tunnel to ... given up". Test `no_walk_to_any_floor_tunnels_to_one`.
- **Walks counted over their ground:** a walk's waypoints join the cells walked, so the next walk leaves the ground crossed (race 47287745256: walks re-crossed the east wing).
- **Awkward with no cream:** a bot holding awkward potions and no cream used to end its brewing; it now waits (`awaiting_cream`), carries the stand, hunts a cube in sight on any later Nether leg (the endermen leg is where cubes are seen: 9 in race 47273413218), and resumes on cream held.

## Wall 8. Wart held, and no table to make the stand (85d)
- **Needs:** a crafting table at hand or held when the brewing reaches its stand (a blaze rod over three blackstone or cobblestone is a table recipe).
- **Recorded failure:** race 47312724005 (`dev-garden`, development only): 4 of 4 bots dug nether wart at the far-fortress garden in their first 100 ticks, then "brewing over: no crafting table at hand or held". The far-fortress rods_7 bot holds 33 blackstone and 1 oak plank, no table and no logs.
- **Fix (84217664, e4733f54):** four planks held make a table in the 2x2 grid; else the brewing waits for a table ("brewing waits for a table", `awaiting_table`) and never ends for one. While it waits, a log or stem held is made planks ("brewing: planks for a table") and one seen within 24 with a found walk is dug by hand ("brewing: wood for a table"); with a table or four planks held it resumes as a new leg ("brewing resumes: a table held"). Race 47316590954 (`dev-garden`, aac2a12a): the wait fired 4 of 4 and the bots went on to the endermen stage at about tick 5,000 with no table yet (before the wood step).
- **Proven on a development start only** (race 47321984443, `dev-garden`, e4733f54; never evidence): b02 dug wart at tick 120, waited for a table, dug a crimson stem on the endermen leg (9,080), made planks, a table, a stand and powder, brewed 3 awkward (9,780) and 3 fire resistance (10,200), "brewing over: all brewed"; b03 earned 3 fire resistance at 11,580. b02 drank one with lava within 3 (13,540; the effect on until 17,140). 2 of 4 brewed, 1 drank (b00 died to a blaze fireball at 4,520, b01 to a wither skeleton at about 2,100). The cream was given by the start.
- **Tests:** `no_table_waits_then_resumes`, `a_stem_held_while_waiting_is_made_planks` (crates/plan/tests/cream.rs).

## Wall 9. The far-fortress lineage digs by hand (85d)
- **Recorded failure:** the far-fortress rods_7 snapshots hold no pickaxe ("picks 0" in every senses row). Race 47309720210's b01 tunnelled 108 steps toward a floor 58 off and its leg's cap (12,000 ticks) came at step 48. Race 47317108894 (495c2d6f, the shortest tunnel within 40 steps): a bot tunnelled 24 steps by hand to (60, 60, -379) in about 7,600 ticks ("tunnelled to"), began a second of 30 steps, and the leg's cap came at 14,840. The tunnels went north and east, where the floors farthest from the ground covered lay, and never west to the garden.
- **Tried and reverted (2700419d):** `WART_SEARCH_FAR` 64 (floors 64 off the walked ground first). Race 47330242014: 2 walks a bot, then "no short tunnel" (61 to 95 steps, one at (-26, 60, -409), the first west target) and "brewing over: no nether wart" by 5,100, against 9 walks with 32 (race 47323618574). The far floors have no walk and no short tunnel from the spawner wing.
- **Open:** the wart search ranks floors by distance from the ground covered within 48 of the feet, and the garden is 80 west of the spawner. A pickaxe from the 33 blackstone held needs sticks, and so a log.

## Not met, because
- **Healing:** a glistering melon slice needs a melon slice (jungles, village farms) and eight gold nuggets. No leg of the race passes a melon.
- **Slow falling:** phantom membrane drops from phantoms, which come only after three nights without sleep, and fly. The bot neither waits for them nor shoots them.
