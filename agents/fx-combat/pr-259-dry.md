## fix: stairs near a water-cut target keep dry (Part of #259)

Case: race 48474552074 (main f6229131), the exact prewall of rs-l05-b02 (race 48222665856 lane 5, near-portal), 8 lanes x 1 bot: 8/8 at the cap, every bot looping at (-132, 51, 783): "stairs up toward the log at (-136, 68, 783)", the stairs cut a cell beside an aquifer vein ((-133, 53, 783) and the water x -147..-133, y 51..55 round it), the shaft floods, "escape: refused (its stairs cut into water)", air dig-up through cobbled deepslate, the same stairs toward the next log of the tree (only the one refused cell was remembered), about 380 ticks a cycle, ten cycles and more, the bot ending at y 51.

Why the bot is there with no pickaxe (read from the source race's ledger, not fixed here): at tick 88,560 a bow craft took its last 3 sticks; its four spare stone pickaxes wore out, the last broke at tick 101,520; from then the tool reserve could make none (59 cobbled deepslate and a table held, 1 plank and 0 sticks: two sticks' worth of wood short). So the way out is a hand-dug shaft, 15 blocks of stone to the surface at y 67; no lake, so no swim-up or pillar exists there (blocks read by probe 48498250697).

Change (`Plan::dig_toward`, `Plan::water_cuts`): when stairs toward a target are cut by water the target is recorded; stairs begun within 24 blocks of such a target are built `dry` (the existing `Stairs::dry`: a cut cell with water beside turns the heading), with the ledger note "stairs kept dry toward ..." counting each. Unit test: the distance rule (`a_water_cut_keeps_the_stairs_nearby_dry`).

### Evidence (same exact case, 1 bot a lane, cap 15600)

- before, main: race 48474552074, 8 bots: 8/8 end in the water loop at y 51 ("its stairs cut into water" ending).
- after, this branch: races 48499105264 and 48506991939, 4 + 4 bots: 0/8 end in the water loop; all 8 climb out of the flooded pocket (stairs task of 3,720 ticks, "11 turned from water beside") and stand at (-128, 56, 789), y 56, then shelter for the night; "stairs kept dry" fired 6 times per bot (48 in all). The 8 runs are identical (one world, deterministic).
- CI: run 48512293666, green, on head 93ef9b6a.

### Not shown (so this is Part of, not Closes)

- No bot reaches a new stage or a log: hand-digging stone without a pickaxe is about 370 ticks a cell, the surface is 15 up, the cap leaves 15,600 ticks; the bots gain 5 net blocks and are alive and digging 6,000+ ticks past the stop (tick 221,400 to 228,980).
- One world, one case. The root cause upstream (no wood reserve for a pickaxe: a bow, ladders and the table can take the last sticks) is not fixed; a keep of 2 sticks or planks in `config/keep.toml` would prevent the case.
