The pearls hunt's pillar out of a hole sees a hole wider than one cell. Behind a switch, off (`config/goals.toml [pearls] hole_cells = 1`, the single shaft as before), so nothing changes for a bot on main.

Why: the pillar out of a hole asked that all four sides of the feet be shut a block up, and the dig out of a pocket asked that every side be shut at the feet or the head. A hole two cells wide is neither. In race 50452247639 (mountain-portal, restock floor on) lane 1 stood from tick 17,340 in a hole of 2 cells, 2 deep, inside a warped fungus cap at (649, 68, 125), open to the sky, holding 48 netherrack and 4 pickaxes; every walk ended NoPath (221) and it ended no-progress. A `why` and `replan` probe (50460844179) at that tick shows the hole and a route search that ends after 2 nodes.

What changed:
- `config/goals.toml [pearls] hole_cells`: standing cells a hole may hold (1 is the single shaft; the race ran 4).
- `plan::pearls::in_hole` (new, pure): the standing cells joined to the feet on their level, that many at most, every cell beside them shut a block up; a step out, a drop beside or a wider floor is no hole. Unit test on a hand-built floor in `crates/plan/tests/pearls.rs` (two and three cells, a step out, a drop, flat ground).
- `out_of_hole` asks it; its ledger note "out of the hole" now says the width allowed.

Evidence (switch on at 4, on a copy branch that also set the restock floor to 8, so the arms differ by `hole_cells` alone; 1 bot a lane, cap 72,000, the mountain-portal `pearls_6` snapshot; one world):
- ON run 50464835833 (5 bots), OFF run 50452247639 (6 bots).
- `pearls_9`: 2 of 5 against 0 of 6. Pearls picked 8 against 6.
- "out of the hole" fired 31 times, in 2 of 5 bots. One of them stood in the same hole at (648, 68, 125) and was out at tick 18,180.
- NoPath 69 against 317. "no way to the burrow" 35 (3 bots) against 141. No no-progress ending against one.
- CI: run 50473015937 green on 1a7e8a23. Probe 50461726452 (clippy on plan, the pearls tests) green.

Unverified:
- One world, 5 and 6 bots sharing one arrival each: the stage count is 2 against 0, not a rate.
- The bot in the hole took 28 pillars over 3,600 ticks to leave it: each block it put under itself the restock dug again ("restock: dig (648, 68, 125)"). That loop is not fixed here.
- Run 50464835833 reads "cancelled" because its insight publish job was cancelled; the 5 lanes and the release publish succeeded.
- No brain note is updated in this PR.
