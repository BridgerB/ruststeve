## A cast digs a leaf wall behind its water pour before the lava (off by default)

**What changed.** `[survival] cast_dry_wall = false` (off). A cast's water pour is a use of the bucket along the look at the wall behind the cell over the hole. The game puts a water bucket's water into a block that can hold water (leaves, a slab) instead of beside it, and a full cube does not let it out. With the switch on, at a cell's lava pour (the lava still in its bucket) a seen wall behind the cell over the hole whose state has the `waterlogged` property is dug; the wall's own place op then puts cobblestone there. `build::water_wall` and `build::takes_water` are pure; `Cast::wet_wall` names the wall; each wall is noted once: "cast: a wall that takes water at ... dug before the lava". Nothing changes on main until the switch is set.

**Why.** Race 50715672268 lane 2 cast at a spruce forest's edge beside the spawn's lava pool. At tick 20,700 both buckets were empty, the wall at (7, 65, 5) was spruce leaves and no water stood anywhere in view (probe 50727398448); the lava source ran into the door cell and the cast ended "Exposed after 28 ops, at :pour :water". Surface casts at that pool with the switch off, over all my races from that spawn: 0 of 8 lit, 7 "Exposed" at the first water pour.

**Evidence (race copies, switch on).**
- Race 50732709960 lane 2: three walls dug at (11, 66, -2), (11, 66, -5), (11, 67, -5), then "portal lit (109 ops done)" 3,040 ticks after the cast began; in the Nether at 28,020.
- Race 50738531703 b09: seven walls dug, "portal lit (95 ops done)" after 2,460 ticks; in the Nether at 30,860.
- Where the note fired: 2 casts, 2 lit. A paired race from the iron_kit snapshot of that bot (races 50752387397 on, 50755772238 off) cast only under ground, 3 of 3 lit in each arm, the switch never asked: it shows no change there and nothing about the surface. The switch goes on only after more surface casts are counted; this PR puts it on main, off.

**Checks.** Three unit tests in `crates/plan/tests/dry_wall.rs` (the wall's cell, which blocks take water, the cast naming the wall only when asked, on a hand-built view). Probe run 50729041245 on c27b66fe: clippy clean, plan tests pass. Full CI on the head 2c28911a: run 50760035837, green.

**Unverified.** Only one of the seven "Exposed" casts had its wall read from a recording. One surface cast with the switch on failed "Exposed" at a place op before any pour (race 50732709960 lane 1): another exposure this does not answer. Slabs and other water-holding blocks are covered by the same property but only leaves have been seen.
