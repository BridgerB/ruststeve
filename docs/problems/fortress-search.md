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
