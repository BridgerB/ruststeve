# The fortress search (wall G4)

The Nether's search for a fortress with no bricks in view, by sight only. Agent fortress's wall file; the seeds' index is `docs/problems/seeds.md` (G4).

## Needs
- A bot that comes out of a Nether portal with no bricks in view finds a fortress hundreds of blocks off within a leg. On far-fortress, the nearest one to the post-Nov-28 portal at about (-32, 65, 17) is 386 blocks north, at (-34, 58, -369). Another lies 620 blocks west, at (-647, 52, 225).
- Strict no X-ray: a brick counts only when it is seen (a ray, the flood or the trail, `memory::sight::admit`). A tunnel through rock sees only its own walls.

## Risks
- Lava (the sea at y 31, pockets in the walls), ghasts in the open, piglins and hoglins. Far walks over lava killed 113 of 224 bots (docs/problems/fortress.md wall 3).
- Pickaxe uses: a two-high tunnel cell costs 2 uses, and a stone pickaxe has 131. The kit holds 5 sticks, enough for two pickaxes, and no wood.
- One world: there is only one real far-fortress Nether snapshot after gen-xray (race 46226837408 lane 1). Every race from it replays one portal and one pair of fortresses.

## Done, in world terms
More bots see a fortress, and sooner, from the same snapshot than on main, with no rise in deaths. The new paths' notes are counted in the ledger.

## The evidence (the cause)
- **Race 46818615337** (ac9e57d, 14 bots from the snapshot): 4 of 14 reached the fortress, at 69,280 to 69,600 run ticks against a cap of 72,000. **Race 46868574843** (main 60240e1, 4 lanes of 1 bot): 1 of 4, at 41,120.
- **No pickaxe for 94% of the search.** Every case file reads `no pickaxe: from tick 2,540 to 5,680`, for 62,820 to 67,100 ticks in all. The kit was a stone pickaxe at 3 uses, another nearly worn, and a wooden one. A stairs stretch of 6 cells took 100 to 160 ticks with a pickaxe and 660 to 680 by hand. That is 20 ticks a cell against 113: netherrack by hand takes 40 ticks a block, by the jar's `speed / hardness / 100` with hardness 0.4. The pack held a crafting table, 54 cobblestone and 5 sticks, and the Nether's search never made a pickaxe.
- **A blind tunnel above the band.** Bricks at (-34, 58, -369) lie on the north line x = -34 itself. The ac9e57d bots that went north tunnelled along it at y 69 to 74 and passed over them unseen, to z -611. Main's bot on the same line at y 61 to 67 struck them ("tunnel route 15 toward the fortress at (-34, 58, -369) … 2 blocks off on the plane" at tick 39,460). The west bots saw the other fortress only once their tunnel at y 90 broke into a warped-forest cavern at x -618. From there the bricks were 141 blocks off.
- **The heading** is the body's yaw at arrival, snapped to an axis and held, with a quarter turn when a leg has no route. Out of 14 bots, 4 went west, 5 north and 5 another way.
- **The "go along z" heuristic** is obsolete. Before 1.16 fortresses lay in strips along z. Since 20w16a they "generate evenly throughout the Nether" (minecraft.wiki, Nether Fortress, History). Each 432 by 432 region holds one structure, a fortress with chance 2/5 or a bastion. So no axis is better than another; holding one is what matters.

## The fix
1. **The tool reserve** (`plan::reserve`, `[tool_reserve]`): in any dimension, a digging task chosen with no pickaxe left waits while a stone pickaxe is made, when the makings are held (three `#stone_tool_materials`, two sticks' worth of wood, a table held or at hand). The table goes down beside the feet, the crafts are made, and the table is dug again. The notes are "tool reserve: no pickaxe, one made from the pack", "tool reserve step N", "tool reserve: stone pickaxe made" and "tool reserve: no pickaxe made".
2. **The band** (`[fortress_search] band` 54 to 62): each search leg's target height is the feet's, clamped into the band. The tunnel's route box is topped at the band's top (never under the feet): race 46923331619's routes to a leg at y 62 climbed to 70 to 75 and ended at 67, "within reach" of the target, and passed over the bricks at (-34, 58, -369) once more. The note is "search tunnel leg toward … y Y in the band 54 to 62".
3. **Wood for the reserve** (`Plan::search_wood`, `[fortress_search] wood_*`): the kit's 5 sticks make two pickaxes. With under 20 pickaxe uses left and under two sticks' worth of wood, a stem or log seen within 24 is walked to and dug, and more after it while one is near, up to 16 sticks' worth (two stems, 8 pickaxes). The notes are "search: wood walk to", "search: wood dug at", "search: no walk to the wood" and "search: no more wood near".
4. **Open ground first** (`Plan::search_walk`): a leg is walked where a found route runs with no bridge, else by a far walk laying 6 bridge cells at most with 32 filler kept back. The tunnel comes only when neither has a route, and the walk is tried again after tunnel stretches, 3 times a leg. The notes are "search leg by walk", "search leg by far walk" and "search leg: no open way".

## Unit tests (crates/plan/tests/fortress_search.rs)
- The rules match the config, and the band clamps.
- An open cavern floor is walked, never tunnelled.
- From y 80 in solid rock, the leg is aimed at y 62.
- No pickaxe with the kit's makings: the dig waits while the table goes down. A held pickaxe lets the dig go, and a task that does not dig never waits.
- No pickaxe and no sticks with a warped stem in view: it is walked to or dug before any leg. With sticks held, no wood walk.

## Walls

### 1. Two pickaxes, then the hand again (race 46907034154, cdda1ab0)
- **The pair** (far-fortress, the Nether snapshot of race 46226837408 lane 1, 4 lanes of 4 bots, cap 48,000):
  - main 731dacbe (race 46897215568): fortress 0 of 16, 3 deaths (a ghast's fireball, a piglin's arrow, a piglin).
  - cdda1ab0 (race 46907034154): fortress 2 of 16, at 13,260 and 34,560. 4 deaths (a skeleton's arrow, a piglin's arrow, two piglins).
- **The reserve fired** in all 14 bots with evidence (lane 0's evidence holds two), 25 times in all ("tool reserve: stone pickaxe made"). The kit's 5 sticks make two pickaxes, and each lasted about 2,400 ticks. After the second, every bot dug by hand again, for 28,060 to 41,440 ticks.
- **The bots went farther:** at 45,600 ticks they were 650 to 700 blocks out, against 350 to 450 on main.
- **The north fortress was struck at 13,260** (rs-l01-b00). The west line at z 10 to 18 passes 210 blocks north of the west fortress at (-647, 52, 225) and saw nothing in rock. The ac9e57d bots met that fortress only through a warped-forest cavern at y 90, which the band now keeps them under.
- **The walk never found a route** in rock: 0 walks and 0 far walks, against 13 to 41 "no open way" notes a bot (None or Partial).
- **12 of those 14 bots saw a warped forest's blocks.** So: wood for the reserve, item 3 above.

### 2. Wood, then the band's cap (races 46923331619 and 46932064245)
- **40409a2a, with wood** (race 46923331619): 1 of 16, at 41,140, with 7 deaths: six to piglins (two of them within 600 ticks of the arrival) and a ghast's fireball. The wood path fired in 2 bots. One dug 5 stems and made 6 pickaxes; those two bots cut 23 to 25 legs, against 10 to 12 for the others. The other bots never had a stem within 24 when they ran short.
- **Routes still climbed over the band:** routes to a leg target at y 62 rose to 70 to 75 and ended at 67, "within reach" of the target. The north bots crossed z -304 to -396 at y 67 to 75, over the bricks at 58. Fixed in d9bb5763 by topping the route's box at the band (`travel_tunnel_capped`).
- **d9bb5763** (race 46932064245): 1 of 16, at 12,480, with 2 deaths (a piglin, a ghast's fireball). The legs now run at y 52 to 62. Of the 16 bots, the one that took the north line found the north fortress. The rest went west along z 0 to 60, past the west fortress 165 to 225 blocks to the south, and saw nothing in rock.

### The judge (each arm 4 lanes of 4 bots, cap 48,000; the same snapshots)
| world (snapshot) | arm | run | fortress k/n | ticks to the fortress (median, p25 to p75) | deaths (all, the run) |
|---|---|---|---|---|---|
| far-fortress (race 46226837408 lane 1) | main 731dacbe | 46897215568 | 0/16 | - | 3 |
| far-fortress | cdda1ab0 (reserve, band, walk) | 46907034154 | 2/16 | 13,260 and 34,560 | 4 |
| far-fortress | 40409a2a (+ wood) | 46923331619 | 1/16 | 41,140 | 7 |
| far-fortress | d9bb5763 (+ the band's cap) | 46932064245 | 1/16 | 12,480 | 2 |
| typecraft (race 46213510644 lane 0) | main 731dacbe | 46913236412 | 11/16 | 5,400 (2,880 to 6,760) | 5 |
| typecraft | d9bb5763 | 46927805278 | 12/16 | 2,960 (2,400 to 5,900) | 8 |

- **On typecraft, most deaths come after the fortress**, at the spawner stage, which this change does not touch. Within 2,420 ticks of the arrival, before any search, a ghast's lava killed one bot and a hoglin another.
- **Only two worlds, and one snapshot from before gen-xray.** The far-fortress snapshot (race 46226837408) ran on 07c2a897, gen-xray's merge. The typecraft snapshot (race 46213510644) ran on b168f144, which does not hold gen-xray, so its memory may carry X-ray cells. Both typecraft arms' code holds the seeded-memory fix (78a28c12: seeded sightings are untrusted until seen).
- **Every arm ran before the flood fix** (0f4df435, lava stops the sight flood): the walk could see bricks through lava then.

### 3. Caverns tunnelled round by hand (gen-g4, from the same three races' ledgers)
- **Read** (all "search leg: no open way" notes of races 46907034154, 46923331619 and 46932064245, 41 bots, 1,175 legs): the far walk had a found route in 543 of them, 21 with 7 to 10 bridge cells, 49 with 11 to 20, 109 with 21 to 40, 213 with 41 to 80 and 151 with more; it was refused by `far_bridges` 6 every time, and the leg was tunnelled. A found far walk of that many bridges is a cavern or a lava sea's open air across the leg: the one place a look's rays reach 128 blocks. The tunnel went round it in rock, mostly by hand (the senses' "picks 0" from about tick 5,000).
- **Cause (hypothesis until counted):** the cap keeps the search blind and slow. Bridging needs no pickaxe; netherrack filler is plentiful (283 to 586 held).
- **Fix** (gen-g4): `far_bridges` 48, a leg's length; still found routes only, `keep` 32 held back. The note is "search leg by far walk toward … N to bridge".

### 4. Far walks down to the lava sea (race 47055356172, 421ada35, A)
- **A** (far_bridges 48; far-fortress snapshot race-46226837408 lane 1, 1 lane of 8 bots, cap 48,000): fortress 2 of 8, at 10,220 and 10,260 (both the north fortress); 4 deaths: a piglin's spear (b02), a ghast's fireball (b05, 19 far-walk notes), fire (b06, 11 far-walk notes, at y 33 by the sea), a ghast's fireball (b07, at about 2,440 ticks). The far walk fired in all 8 bots.
- **Cause (b06):** the leg's goal is a plane goal, so a route may end, or pass, far under the band, down by the lava sea.
- **Fix B** (`[fortress_search] walk_floor` 48, the fortress band's floor): a leg's walk route whose feet pass under it is refused (note "walk: dips to y N under 48") and the leg tunnelled.

### 5. At the fortress, no spawner and nothing more to see (race 47055356172)
- **Read** (b01's ledger): the tunnel struck bricks at (-42, 43, -366), the pillar's foot under the north fortress (the fortress's bricks at y 58); the stage went to `fortress` at 10,220. Then 23,000 ticks of "explore … (no spawner and no unvisited bricks in view)" back and forth along x -41 from z -285 to -349 at y 43 to 45. Every brick seen had been stood near; the fortress, hollow, lay in rock above, unseen.
- **Fix C** (`plan::fortress_breach`): with no spawner on record and every brick seen stood near, the highest brick seen within 3 chunks is dug (or tunnelled to), then the next highest, up the pillar and into the corridors, 48 at most a run. Notes "fortress breach: dig the brick at …" and "fortress breach: no way to the brick at …".
- **Pair** (far-fortress, the fortress snapshot of race 47055356172 lane 0, 1 lane of 8 bots, cap 24,000): C 304fa224 (race 47065124190) **spawner 2 of 8**, at 11,820 and 15,300, 1 death (a blaze's fireball at the spawner); main 46b17553 (race 47065128675) **spawner 0 of 8**, 0 deaths, all 8 pacing at y 43 under the fortress to the cap. The breach fired in all 8 C bots (6 to 48 dig notes a bot); they stood among 1,100 to 6,100 bricks seen by the cap. The far-fortress frontier moves to the C race's spawner snapshot (strict no X-ray).

### 6. Explore legs that never got farther (race 47126571691, before C was on main)
- **Read** (the fortress snapshot of race 46868574843 lane 0, far-fortress, 1 lane of 14, cap 24,000; issue 75's footwork arm, the switch the only change): 10 of 14 bots wrote "explore to … failed: NoPath (turn the heading a quarter)" 252 to 365 times each, from one cell near (-35, 61, -368) beside the bricks at (-35, 58, -370), until the cap; 5 of 14 met the spawner. Its pair 47126578941 (the switch off) had 0 such lines and 12 of 14. Footwork is not the cause: the run had no fight and no footwork note. Both arms entered the spawner search from the same pocket (the seeded bricks admitted at 340 to 1,660); the off arm's first explore walks moved (NoProgress after 200 ticks, the feet carried off to the corridors at z -397), the on arm's failed NoPath in 20 to 40 ticks and the feet never left. Which of the two a bot got is chance on one tree; the loop it fell into is structural.
- **Cause, two parts.** (1) The corridor walk `refuse`d every brick it tried before the route came back, so the dig toward the nearest brick right after it was always refused (dead code), and the breach (C, not in that race) filters refused bricks too: with every brick tried, both saw none. (2) Explore legs had no progress invariant: a failed leg turned the heading a quarter and the next leg left from the same feet, forever.
- **Fix D** (`plan::explore_stuck`): the corridor walk keeps its own list of bricks tried (`Travel::corridor_tried`, 600 ticks), so the dig and the breach still see them; and failed explore legs with the feet within 8 of where the run of failures began are counted (`Travel::stuck`), and at 4 (a full turn) the spawner search cuts the search tunnel instead of another walk. Note "explore legs stuck: the search tunnel instead".

### 7. Inside the fortress, a brick at a time (race 47065124190 b03, C)
- **Read**: with 4,754 bricks seen, the corridor walk went to (-49, 59, -415), then -50, -51, -52, -53 at 13,700 to 13,740, each "explored after 0 ticks". "Stood near" read only the trail, a mark every 200 ticks, so a walk of 0 to 40 ticks left none and the brick beside the feet was always the nearest unvisited one. The same bot spent its 48 breaches on the roof bricks at y 72 over its corridor.
- **Fix E**: the feet and the last 24 explore ends count as stood near, so each corridor walk goes past the 8 blocks round the feet.

### 8. A rest that heals nothing, to the cap (races 47144129965 and 47144136460)
- **Read**: the fortress snapshot of race 46868574843 lane 0 starts every bot at health 9.76 and food 13 with no food held (the 36 food points a portal is entered with were eaten on the way). One hit put a bot under the danger line (8); `take_cover` then hid it for good. Rest ticks out of 24,000: D 8 bots at 8,360 to 20,500; main 10 bots at 80 to 21,120. Food under 18 heals nothing. The bots that reach the spawner arrive at about 10 health, are burned to 2.86 by the first blazes and rest: no rods at 7 in any arm.
- **Tried F and reverted** (14558b7b, `plan::carry_on`): under the danger line with nothing to heal with, the spawner search went on once quiet (no hostile within 16 for 200 ticks, no spawner awake). It fired in 7 of 14 bots and total rest fell from about 84,700 to 14,700 ticks, but deaths rose from 5 to 13 of 14 (6 to wither skeletons; race 47151930879 against main 47144136460, far-fortress), spawner 8/14 against 7/14. On typecraft (47151945885 against 47153031955) spawner 0/14 against 1/14, deaths 8 against 11. A bot at 3 to 7 health walking the corridors dies: reverted.
- **The wall is food.** No real fortress snapshot holds food (46868574843 lane 0 and 47055356172 lane 0: food 13 to 14, none held), and the blaze fight needs health. Next: food at the fortress (the way back to the overworld to hunt, by a recorded trail, or hoglins in a crimson forest), then the spawner.

### The judge of A, B and C (gen-g4; each arm 1 lane of 8 bots; the same snapshots)
| world (snapshot) | arm | run | fortress k/n | ticks to the fortress (median, p25 to p75) | spawner k/n | deaths | farthest from the portal (median of 8) |
|---|---|---|---|---|---|---|---|
| far-fortress nether (race 46226837408 lane 1), cap 48,000 | main 46b17553 | 47057896977 | 2/8 | 8,980 and 9,100 | - | 2 | 447 |
| far-fortress | main 46b17553, a second lane | 47081788987 | 5/8 | 14,460 (14,420 to 14,520) | - | 3 | 403 |
| far-fortress | A 421ada35 | 47055356172 | 2/8 | 10,220 and 10,260 | - | 4 | 434 |
| far-fortress | A+B dc39c311 | 47063036823 | 2/8 | 8,620 and 10,340 | - | 1 | 791 |
| far-fortress | A+B+C 304fa224 | 47073151322 | 4/8 | 13,180 (13,060 to 19,280) | 0/8 | 2 | 451 |
| far-fortress fortress (race 47055356172 lane 0), cap 24,000 | main 46b17553 | 47065128675 | 8/8 | - | 0/8 | 0 | - |
| far-fortress fortress | A+B+C 304fa224 | 47065124190 | 8/8 | - | 2/8 (11,820 and 15,300) | 1 | - |
| typecraft fortress (race 46213510644 lane 0, before gen-xray), cap 24,000 | main 46b17553 | 47096133991 | 8/8 | - | 0/8 | 3 | - |
| typecraft fortress | A+B+C 304fa224 | 47091969592 | 8/8 | - | 2/8 (4,120 and 20,860) | 3 | - |
| typecraft nether (race 46213510644 lane 0, before gen-xray), cap 36,000 | main 46b17553 | 47070721902 | 4/8 | 9,300 (8,040 to 11,040) | 0/8 | 3 | - |
| typecraft nether | A+B+C 304fa224 | 47070717635 | 6/8 | 2,020 (1,700 to 2,440) | 0/8 | 4 | - |

- **The breach on two worlds:** spawner 4 of 16 against 0 of 16 (2 of 8 on each world), the same deaths (4 against 3). The breach fired in 14 of 16 bots.
- **The far walk fired** in all 8 bots of each far-fortress arm (2 to 19 "search leg by far walk" task starts a bot); "dips to y" in 6 of 8 B bots.
- **On far-fortress the fortress rate did not move.** Pooled over two lanes an arm, main 7 of 16, the search with B (dc39c311 and 304fa224, the same search code) 6 of 16; deaths 5 of 16 against 3 of 16. In every lane the bots whose heading was north met the north fortress, and the rest did not. B carries the others farther (a median 791 blocks from the portal against 447 on main; the bots that did not meet a fortress reached 497 to 1,068 against 517 to 538), and one B bot saw the bricks of a third fortress, east at (651, 62, 55), as the cap came. The heading's axis, not the speed, decides which fortress is met; one world and 8 bots an arm cannot show a rate.

### 9. No food carried in: the look for animals paced (race 46226837408 lane 1, from spawn)
- **Read**: the far-fortress Nether snapshot (lane 1, rs-l01-b11, the root of both fortress snapshots) went in at 66,280 "into the Nether short of food (provisions 0 of 36; no animal lives under rock)". From 2,520 to 17,920 it had explored for animals ("provisions N of 48: look for animals") and found one sheep (2 mutton, eaten raw at 36,300 and 46,480). Its legs alternated between two targets, (-32, 65, 202) and (-95, 65, 123), from 7,000 to 17,920, each "failed: NoProgress" after 200 ticks, the feet carried back and forth between (-32, 65, 154) and (-47, 65, 123). Every bot of the lane did it: 46 to 81 legs each, 36 to 71 of them NoProgress, as few as 7 distinct targets in 72 legs.
- **Cause**: `explore_walk`'s leg was `Goal::Afar` (any cell 44 blocks off the feet), but the walk's progress invariant measures the distance to the heading's target. The cheapest far cell was where the last leg began, so the route went back, never got closer to the target, and failed; the heading turned and the next leg went back again. The wood explore had the same bug and was fixed by G2 (`explore::wood_explore`); `explore_walk` serves the provisions, the food look, the fortress search, the endermen and nine more callers.
- **Fix G** (`Plan::explore_ahead`): `explore_walk` tries a leg along the heading's quarter (`Goal::Ahead`, 48 then 16 blocks, each quarter in turn) before the `Afar` leg, which stays the fallback. Counted: each leg's note says "ahead on the quarter … leg N ahead and M any way", the fallback's "any way (no leg ahead on a quarter)". Test `explore_legs_hold_a_quarter`.
- **Food in the Nether, from the jar** (probe 47174969964, the 26.1.2 loot tables): hoglin 2 to 4 porkchops (cooked if it burns) and leather; strider string only; piglin bartering no food at all; a zombified piglin rotten flesh 0 to 1 (`data::generated::loot`). The fortress has none, so the food is carried in.

### 10. Raw meat eaten raw beside a furnace (race 46226837408 lane 1 b11)
- **Read**: b11 smelted raw iron four times at (-110, 13, 123) from 24,580 to 32,000 holding its 2 raw mutton and coal, never cooked them, and ate both raw at 36,300 and 46,480: 2 food points each, where cooked mutton gives 6. The cook phase (overworld-leg wall 4) and the shield stop cook only at their own times.
- **Fix H** (`shield::cook_after`, `Plan::after_smelt`): after any smelt whose result is not food, raw meat held is cooked at that furnace as far as the fuel held burns. Note "cook on the way", counted in `Travel::side_cooks`. Test `raw_meat_is_cooked_after_another_smelt`.
- **Judged** (race 47181872643, far-fortress gear snapshot of race 46226837408 lane 1): fired 15 times; 9 cooked, 6 failed "Occupied" at once, begun in the tick the iron batch's window was still open. Now the cook waits for the next `decide` with no window open (`Travel::cook_due`).

### 11. No way up, from one place, and the Nether entered with no food (races 47181872643, 47181877973, 47181885053)
- **Read** (gear snapshots, far-fortress race 46226837408 lane 1 and cold race 46130988348 lane 0; 3 lanes of 14, cap 40,000): 8 of 42 bots wrote "not ready (no way up to the surface: on to the cast as it is)" and skipped the second stocking (the 30 pieces of meat and the cook). Each spent its 8 stair targets in 60 to 300 ticks from one feet cell: 7 "StepFailed after 0 stairs" on the same first step whatever the heading (b00 of 47181872643: (-118, 18, 50) onto (-119, 19, 50), NoPath, eight times), 1 boxed in water at (-107, 13, 124). The one base bot that reached the Nether (47181877973 b06) was that boxed one: in with 0 food. The base arm's b02 meanwhile showed wall 9 on current code: "the look for animals is over (6 walks failed running; 0 of 30 pieces)", its legs alternating (78, 64, 16) and (-45, 64, 42).
- **Fix I** (`SURFACE_MOVES` 3, `Travel::surface_moves`): when every way up is refused, an explore walk away (`explore_walk`, wall 9's legs) and the 8 tries again from there, up to 3 places, before "not ready". Note "surface: up from elsewhere".

### 12. Legs ahead walked at the danger line under rock (race 47192183444, cold, G+H+I)
- **Read** (the final batches of all eight gear races, `deaths.ts`): the G arms died 16 of 56 bots, the base arms 12 of 56 (G+H+I against main 15 of 42 against 11 of 42, 0.96 against 0.73 per 100,000 bot-ticks); none of the 16 had a cook (H) or a surface walk (I) in the 800 ticks before the death. Most died on iron trips and smelts (skeleton arrows, zombies) and in water, the same causes as the base arms. Two had an ahead leg there, both cold: b11 at 3.9 health, food 11 and saturation 0 (no regeneration under 18), walked "up for food" and relocate legs ahead through a cave at y -10 to -23 (21,060), met a zombie and a skeleton and died at 21,740; b00 at 13.2 health met a creeper 80 ticks into a food leg underground. On main the `Afar` leg paced back to ground already walked (wall 9), which kept a hurt bot in the cave part it knew; G made the same walk reach new dark ground.
- **Fix J** (`Plan::explore_ahead`): at or under `danger_health` with no open sky, no leg ahead; `explore_walk` falls back to the `Afar` leg. Note "explore: no leg ahead under rock at the danger line". Test `no_leg_ahead_under_rock_at_the_danger_line`.
- **Judged** (cold gear snapshot, G+H+I+J race 47219183530 against main 47219188134): J fired 24 times in 4 bots; none of the J arm's 4 deaths had an ahead leg in its last 800 ticks (a skeleton at a spider hunt, a zombie villager at a furnace craft, zombies at stairs and at a relocate at 10.4 health). Deaths are not lower (4 of 14, 0.70 per 100,000 bot-ticks): the excess against main is cave fights on iron trips and smelts, and the G arms spend more of the run under y 40 on cold (2,404 of 2,837 senses rows against 1,892 of 2,812) because they get further (water bucket 13 against 2, flint and steel 9 against 2). That main replicate is jammed: 9 of 14 bots ended no-progress smelting at one shared furnace at (-11, 16, -196), 349 tries; one furnace for many bots is a multi-bot artifact of the race, not of one bot.

### 13. One furnace for a lane: batches lost to the others (race 47219188134, cold, main)
- **Needs**: a bot smelts at a furnace it can count on; on a server shared with other players (and in every race lane, where 8 to 14 bots resume from one snapshot holding one furnace in memory) a furnace another works is not one.
- **Measured** (`gen-g4-scripts/jam.ts`, `jam2.ts`; 36 downloaded races, 401 bots): every gear-snapshot race had 9 to 13 of its 14 bots smelt at one furnace (the snapshot bot's). Smelts by the furnace's user count: 1 bot 202 smelts, 5 `Slow`; 2 bots 132, 6; 3 to 5 bots 136, 17; 6 or more bots 1,311, 811 `Slow` (62%). 30 bots failed `Slow` 3 or more times (each about 700 ticks); one race of 11 from gear jammed outright: 47219188134, 9 of 14 ended no-progress smelting iron at (-11, 16, -196), 680 `Slow`. The others take the results out and load their own input, so the batch never comes in its time. Fortress and spawner snapshots smelt nothing and never jam.
- **Risk**: every multi-bot race from a gear snapshot judges a smelt-heavy change partly on queueing at one block, and can stall a whole arm (the main arm that judged J).
- **Fix K** (`Plan::furnace_failed`): a smelt that fails `Slow` refuses its furnace, as `Unopened` did (`FAILURE_MEMORY_TICKS`, for good after `BLOCKED_AFTER`); the next smelt finds another or places its own. `Occupied` does not (the bot's own leftovers are collected there). Note "furnace refused: slow", `Travel::slow_furnaces`. Test `a_slow_furnace_is_refused`.
- **Done** when a gear race's `Slow` count at furnaces of 6 or more bots falls and no arm ends no-progress on smelt, with the fix's note counted.

### 14. Pits dug for bottle sand at the shore (race 47237006650, far-fortress, the ready snapshot)
- **Needs**: from `ready` to the cast without a stall; the bottles row (issue 85b) is a cheap detour and must stay one.
- **Read** (the ready snapshot of race 47192172087 lane 0, the only far-fortress one holding food; 3 lanes of 8, cap 60,000, g4d 4afa88f7; evidence at tick ~36,000): 15 of 24 bots wrote "escape: soaked, in water too long" at y 61 to 62, and 6 ended there "trapped in water" for 20,000 ticks and more. Each had been digging "sand for glass bottles" on the beach at sea level: every cell dug beside water floods, the next widens the pool, the furnace for glass goes down on the last dry cell beside it (l00-b05: furnace at (62, 63, -70), the escape's only bank target (62, 64, -70) on top of it, refused, "notch before another bank" failing, 1,200-tick stalls to the end).
- **Fix L** (`brew::by_water`): sand with water on a side or over it is not dug for bottles; sand back from the shore is. Note "sand by water left" (`Potions::wet_sand_left`). Test `sand_by_water_is_left`.
- **First judge** (the same snapshot and cap, 1 lane of 8, L e044a3fc race 47247949954 against g4d's 3 lanes of 8, race 47237006650): ended trapped in water 1 of 8 against 6 of 24; soaked at all 2 of 8 against 14 of 24; "sand by water left" in 3 bots, 11 times; bottles made 2 of 8 against 9 of 24; the Nether 0 of 8 against 3 of 24 (n of 8). The one trapped (b03) swam to dry sand, dug it from the shallows, put its furnace on the bank beside it and was soaked 340 ticks into the smelt.
- **Fix L, second part** (`brew::feet_in_water`): no glass furnace put down and no glass smelt begun with the feet in water. Note "glass waits for dry feet". Test `glass_waits_for_dry_feet`.
- **Done** when the ready-snapshot race's bots no longer end trapped in water after a bottle dig, with the note counted, and bottles are still made.

### 15. At the spawner, healthy and fed, over the blazes with no way down (race 47246527650, the food-holding Nether snapshot)
- **Needs**: rods_7 from a bot at the spawner with food (walls 8 to 12 gave it food: race 47237006650 put 3 of 24 bots into the Nether holding 15 to 20 food and 20 to 30 cooked pieces).
- **Read** (Nether snapshot race-47237006650 lane 2, 2 lanes of 8, cap 48,000, K+L e044a3fc): l00-b00 reached the fortress at 26,180 and the spawner at 30,520, 20 health, food 15, an iron sword. It stood on bricks at (27, 65, -409), the blazes 2 to 6 blocks under its eye: 92 "shooter fight given up: no way to Blaze … for 20 ticks", 2 blows landed in 5,600 ticks, and between them the spawner task chose `Idle` with no note: no walk to any fight post cell (`defend::post_cells` on the spawner's own height), and nothing tried after it.
- **Tried and reverted, M** (67838073 and e8113a5b, reverted together): no walk to the deck, a dig to it (the nearest post cell or a side of the spawner, by `dig_toward`), note "fight post: dig to the deck"; the idle left noted "at the spawner: no post".
- **Judged M** (the spawner snapshot of race 47246527650 lane 0, holding food; 1 lane of 8 each, cap 16,000). First pair: M race 47254212236 rods_7 1 of 8 (b00 at 6,540, 9 rods; the far-fortress world's first, post-gen-xray; that snapshot is the frontier now), rods held at the end 9, 5, 5, 2, 4, 4, 0, 5, the dig 26 times in 6 bots; without M (e044a3fc) race 47254216681 0 of 8, rods 5, 5, 5, 3, 1, 1, 2, 1. Replicate: M (e8113a5b) race 47264269843 0 of 8, rods 3, 2, 3, 3, 6, 2, 1, 3, the dig 11 times in 3 bots; without M race 47264273500 1 of 8, rods 4, 7, 4, 2, 2, 5, 2, 2. Pooled 16 each: rods_7 1 against 1, rods held 57 against 51, deaths 0 against 0. It fires and does not help: the stuck-over-the-blazes case of b00 is rare from this snapshot, and the rods come at the kill rate (about 3 rods in 16,000 ticks), not at the post. Reverted.
- **Tried and reverted, N** (38b68b12, reverted 71968d92): post cells refused only when they have no route. Read from the M arm's 22 to 25 "no post" notes a bot; those were written on the post too, where holding is the plan, so the premise was wrong. M+N race 47260788235: rods_7 0 of 8, rods 5, 3, 2, 3, 1, 2, 5, 4, blows 176, 0 deaths: no gain over M.
- **Second world**: typecraft's fortress snapshot (race 46213510644 lane 0, from before gen-xray), 1 lane of 8, cap 30,000: spawner 0 of 8 in both arms (race 47259467900 with M, 47259471725 without), so M's situation never came. The spawner search on typecraft is the wall before it (the typecraft rows of walls 5 and 6).
- **Also read, a lead, not fixed here**: that bot came into the Nether with no sticks, 1 plank and 2 cobbled deepslate, so the tool reserve could make nothing; its pickaxes broke at 320, 4,920 and 5,760 and it dug 30,360 ticks by hand. The stone went to "press stone into a furnace" (49 furnaces held), but wood is the binding limit: 2 planks short of any pickaxe.
- **Done** when bots at the spawner with food reach the deck, kill blazes and hold 7 rods, on this snapshot and a second world.

### 16. Rods with food at the spawner: one lane fights, the other swings at nothing (race 47267723736)
- **Measured** (the food-holding spawner snapshot of race 47246527650 lane 0; 2 lanes of 8, cap 40,000, bb0128b1): spawner 15 of 16, rods_7 7 of 16 (median 30,640 session ticks, 25,200 to 33,480), deaths 3 (a wither skeleton, fire, a blaze). Every earlier far-fortress spawner and fortress snapshot held no food and gave rods_7 0 (walls 8 and 9). All 7 are lane 1: 7 of 8 there, 0 of 8 in lane 0, from the same snapshot.
- **Read**: lane 0's bots began 361 to 497 defends each, 358 to 495 of them "defended: 0 swings", with "no way to Blaze" 123 to 443 times, and landed 0 to 39 blows; lane 1's began 8 to 181, landed 24 to 130 (b07 130, 14 rods). Three lane-0 bots ended no-progress in defend (24,000 ticks), the blaze 1.4 to 2.6 under the eye within 4 and never struck. Not read yet: what differs at lane 0's spawner (the blazes' cells against the deck, a wall or fence between, the bots' own digging).
- **Next**: read the lane-0 bots' positions against the spawner and the blazes from the recording (`why` at a 0-swing defend), then fix what keeps the strike from landing; judge on both lanes.

## What is left
The search is still blind in rock. A line finds a fortress only if it runs into the bricks (the band's job) or breaks into a cavern that looks onto them. On far-fortress the west fortress lies 165 to 225 blocks off the west line, and nothing a tunnel does sees that far. The next lever is sight from caverns: when a stretch breaks into open air, look across it and walk its edge at the band. Bastions are a second lever: one seen means no fortress in its 432-block region, so the search should leave the region.

