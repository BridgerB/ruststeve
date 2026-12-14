# Overland and the stronghold (issue 19e, 19f)

Agent Q4's wall file; the index is [`eyes.md`](eyes.md). From the overworld surface with the eyes' fix in hand to standing in the stronghold's portal room.

## Needs
- **Overland**: from where the bot comes up (near the old stairs' top at (55, 70, -133)) to the fix, about 1,537 blocks almost due east in this world (Q5's probe 45685968956, development knowledge only), on foot, by day, with a hut at night, rivers bridged, oceans gone round, no healing without food.
- **The dig**: from the surface near the fix into the portal room, never through open caves, never over the lava under the ring or the side pools by the door, never opening an infested block; the spawner broken, a nook sealed at the ring's side.

## Risks
- Night mobs and creepers on a two-day walk; a bot that cannot heal (food under 18 with nothing to eat).
- Water: aquifers beside the stairs (overworld-leg wall 7), rivers, an ocean on the bearing.
- Silverfish: the spawner wakes them within 16; an infested block broken wakes its neighbours.
- One world, one stronghold, one route: every result here is said with that.

## Done, in world terms
A race from the frontier reaches `stronghold` (a frame seen within 128), then `portal_room` (the feet on the room's floor within 7 of the ring's centre).

## The build (2026-11-25)
- **`crates/plan/src/overland.rs`**, `Plan::overland_task`: legs of 64 to 128 to a cell on seen ground on the bearing to `OverlandState::fix` (set by the caller from the eyes' `Plan.fix`); a far walk that bridges over water (`path::Cells::far_over_water`, keep 32, at most 40 a leg); an ocean (64 or more of water on the bearing) turns the bearing 60 toward the side with more land seen; a leg with no gain in 600 ticks or three walks turns 30; the fix 32 nearer every 1,200 walking ticks or a turn; a hut under `DUSK_MARGIN` or under the danger line with food (a held furnace put down and raw meat cooked inside), its wall dug on the fix's side to leave. None once a frame is seen; within 24 of the fix with none seen, the stronghold's search starts there.
- **`crates/plan/src/stronghold.rs`**, `room`/`room_of` (pure, the ring's centre from any frames seen, the feet's floor two under the frames: the `PortalRoom` template), `stand_target` (on the floor, out of the ring, two or more from lava), `Plan::stronghold_task`: dry stairs out of the room's footprint (toward the target while they end 10 or more off the centre, else away), the travel tunnel at the floor's level, a plain walk only within 24 at that height; inside, the spawner broken, the standing cell, a nook; with no frame at the fix, dry stairs down to y 30 and a square spiral of tunnel legs toward stone bricks seen.
- **Shared, fenced**: infested blocks refused by `stairs::refusal` and walls to `tunnel`'s route; `walk::More::water`; `[overland]` and `[stronghold]` in `config/goals.toml`; one call site in `nether_task` (`eyes_stronghold_task`, in the overworld with eyes held or a room known).
- **Merged** (c680b59, 5e5dfa7): Q1's memory record of `EndPortalFrame`; Q3's `Plan.fix`, `eyes_task` and `eyes_way` wired in `eyes_stronghold_task` (pickaxes, the stronghold, the eyes' throw, the overland to the fix or to the next throw's spot).
- **Unit tests** (`crates/plan/tests/overland_stronghold.rs`, hand-built worlds): the room from its frames, the standing cell clear of lava, the dry descent out of the footprint, infested blocks never opened, a river bridged, an ocean gone round, a hut at dusk, the progress turn, the arrival's hand-over to the search.

## Walls

### Wall 1: no frame on record; the search stops at the stronghold's wall (race 45689919380, 2026-11-25)
A development race (`dev-stronghold`, `dev_fix` (1648, -16) on the throwaway branch `issue-19-q4-dev` at c958f6f, 2 lanes x 1 bot, cap 12,000, resumed from the frontier). Development knowledge, never evidence.
- **What worked**: lane 0's overland reached the fix in 4 legs and 1,320 ticks. It turned 30 once at a 44-block water crossing (over the 40 limit) and bridged a 31-block river with 31 netherrack (`bridge block laid` x31). The dry stairs took it from y 66 to y 29 in 6 legs.
- **Cause 1, structural**: at c958f6f no frame was on record. `frames_near` reads `world::stage::kind_near(EndPortalFrame)`, and only Q1 (6a175ac) watches and indexes that kind. The real room is 20 west and 18 north of the located point (Q5's probe 45690314001: ring x 1626-1630, z -36..-32, y 19, feet y 17), well inside the view distance. With Q1 merged (c680b59) the room should be found from the surface, and the search becomes the fallback.
- **Cause 2**: the search's tunnel ends within 5 of a seen brick (`tunnel::REACH`, to the cell), but a dig reaches 4 from the eye.
  - Lane 0 stood at (1646, 29, -8), 5.3 from the bricks at (1650, 27, -10). The tunnel returned `None`, and the search fell through to the spiral with the false note "no frame and no stone bricks seen".
  - The spiral's route climbed to y 35, over `search_y` + 1, so the stairs down began again (leg 7). The bot went down and up at the wall.
  - Lane 1 stood over bricks 5 straight down at (1660, 22, -18). It flipped between two bricks and the spiral point every 20 ticks from tick 5,200 to the cap.
- **Cause 3**: lane 0's one stone pickaxe came down the stairs to 13 uses, with 67 cobblestone and no table in the pack, and broke. It ended on a wooden pickaxe. `spares_wanted` is closed once a portal is known.
- **Fixes** (8894152, plus the step down after 5e5dfa7):
  - `descended` latches the search's stairs.
  - A wall step digs toward a brick short of a dig's reach, on the level or down through the floor. A brick in reach is broken, `wall_breaks` (4) at most.
  - The spiral's note gives the bricks seen.
  - `stronghold_pickaxes` makes `spare_pickaxes` stone pickaxes from the pack's table and sticks (added to both dev kits) between tasks.
- **Count to confirm**: "portal room found" from the surface; "stronghold wall step" and "stronghold wall broken" firing only when no frame is seen; "stronghold pickaxes held".

### Wall 2: the room is found from the surface; a full pack and the floor-level flip (race 45695074789, 2026-11-25)
A development race on b09cf7b (`dev-stronghold`, no `dev_fix`: the eyes thrown 150 west of the stronghold), 2 lanes x 1 bot, cap 12,000, from the frontier. Development knowledge, never evidence.
- **What worked**:
  - Both lanes found the room from the surface, with Q1's frames: "portal room found: ring centre [1628, 19, -34] (12 frames seen, floor feet y 17)". That matches Q5's probe 45690314001 exactly.
  - Lane 1 found it at tick 300, 133 off, after one throw. Lane 0 found it at tick 1,240 on the overland's first leg, 116 off.
  - Lane 0's throw 1 shattered, and the craft safety net made the eye back from a rod and a pearl.
  - Lane 1 made a stone pickaxe at tick 1,300: table placed, crafted, table dug again.
  - Both reached stage `stronghold`, and the dry stairs went down 6 a leg with no water.
- **Cause 1, a full pack**: the frontier's pack came up full (67 netherrack, 50 soul soil, warped blocks and roots).
  - Lane 0 took no cobblestone from 9 stair legs, so it never had the makings of a pickaxe. Its one stone pickaxe was down to 5 uses at tick 4,780.
  - Lane 1's second round crafted planks into a full pack 8 times ("Missing", the stack left on the cursor) until `pick_tasks` ended the round.
  - Fix: `[stronghold] junk` (the Nether's leftovers, 64 netherrack kept) joins the junk drop in the overworld while the stronghold is the aim, and no pickaxe round begins on a full pack.
- **Cause 2, the floor-level flip**: lane 0's stairs reached the floor's height at (1591, 24, 34), 103 blocks off the target. The tunnel's 102-step route climbs (to y 40), and after its first leg the stairs down began again, the same down-and-up as wall 1. Fix: `at_floor` latches. From then on the stairs take over only beyond `tunnel::RISE` (16) above or below.
- **Stand target**: (1624, 17, -30), on the south-west side of the ring for a bot coming from the south-west. It is outside the ring's ±3 box, with no lava within 2. Not yet walked to.

### Wall 3: the yo-yo round the floor; 19 off at the cap (race 45698008920, 2026-11-25)
A development race on a3cfb50 (`dev-stronghold`, no `dev_fix`), 2 lanes x 1 bot, cap 12,000, from the frontier. Development knowledge, never evidence.
- **What worked**:
  - Both lanes found the room from the surface at tick 1,160.
  - The junk drop made room: quartz, nuggets, soul soil, warped roots and nylium, then the stairs' stone.
  - Stone pickaxes were made three times in all (lane 0 at 1,600; lane 1 at 2,040, 4,800 and 8,720, after its pickaxe broke at 8,260). No lane went without one.
  - Lane 0 ended at (1616, 17, -24) on mossy stone bricks, tunnelling at the floor's level, 19 off its standing cell (step 12 of 25).
- **Cause**: lane 1's stairs legs cut 6. From y 19 a leg ended at 13, under the floor's band (16 to 18), and the stairs up went back to 19. `at_floor` latched only within 1 of the floor, so it never latched, and the bot repeated the same two cells from tick 8,820 to the cap.
- **Fixes**:
  - `at_floor` latches within a stairs leg's cut (`STAIR_LEG`, 6) of the floor.
  - Far rooms are walked to on the surface first (`stronghold_surface`): both lanes began their stairs 112 to 118 off and reached the floor's height 78 to 92 off, leaving the tunnel the rest.

### Wall 4: 4 blocks short; the tunnel's climb against the stairs (race 45703184922, 2026-11-25)
A development race on 47589db (`dev-stronghold`, Q2's home merged), 2 lanes x 1 bot, cap 12,000, from the frontier. Development knowledge, never evidence.
- **What worked**: every earlier fix fired.
  - Home was over at tick 120-140, and the planner went to the eyes' phase (47589db).
  - Q3's walks to open ground ran before throw 1.
  - The room was found from the surface at tick 240-340.
  - Two surface walks took the bots from 89-107 off to 73 off.
  - Two pickaxe rounds a lane; no lane went without a pickaxe.
  - `at_floor` latched at y 23.
- **Cause 1, lane 0**: the tunnel took it to (1620, 20, -30), 4 across and 3 over its standing cell (1624, 17, -30). The tunnel's route ends within `tunnel::REACH` (5) of its target, and the plain walk needs the feet within 1 of the floor. So "stronghold tunnel has no way" 326 times, from tick 5,480 to the cap.
- **Cause 2, lane 1**: at the floor, the tunnel's 40-step route climbed to y 40 under a river (3 cells blocked). At 22 over the floor, beyond `RISE`, the stairs down began again and alternated with the tunnel from tick 7,780 to the cap, with 3 water escapes.
- **Fixes**:
  - At the tunnel's end within `REACH` + 2: a walk to the cell (a drop into the room), else a wall step.
  - Once at the floor, the stairs run only when the tunnel and the last steps have nothing.
- **Still open**: the junk drop and pick-up churn: 167 leather drops in lane 0, one every 40 ticks while standing still. That is the shared junk mechanism, not this file's.

### Wall 5: the climb under the river, the radius of 7 (races 45706776687 to 45716720148, 2026-11-25)
Development races (`dev-stronghold`, from the frontier, 2 lanes x 1 bot, cap 12,000). Development knowledge, never evidence.
- **Results**: `portal_room` 1/2 on dc2fee6 (45706776687), 2/2 on a6bc06d (45709849027), 1/2 on 11311c0 (45714294764), 2/2 on d867b43 (45716720148). Every bot that reached it broke the spawner, sealed a nook and waited at 20 health.
- **Cause 1, the climb**: `tunnel::SAFE_Y`'s cost under y 40 is the Nether's lava sea. In the overworld it took the routes to a room at y 17 up to y 40, under the river at x 1583 to 1614 and into its water (4 escapes, the last still trapped at the cap). Fix (73e5562, 11311c0): `tunnel::Limits::max_y` (fenced; every other caller keeps the old box) caps the room's route at the floor + 6. With no capped way, the approach turns to the room's north or south side twice, then the uncapped route.
- **Cause 2, inside by a radius**: `inside` was 7 from the ring's centre. A bot one cell into the west wall, 5 off on x, counted as in. It sealed and waited out of the stage's ±4.5 box. Fix (d867b43): `inside` reads the stage's own box, as `stand_target` does.
- **The junk churn** (a6bc06d): "junk held back" and "junk placed" fire. Crimson fungus drops fell from 123 to 29 in a run; leather still comes back while walking.

### Wall 6: the whole overland; a throw that waits, junk placed one block at a time (race 45719263137, 2026-11-25)
A development race on d52804d (`dev-overworld-eyes`, the bot at the surface by the overworld portal, from the frontier), 2 lanes x 1 bot, cap 48,000. Development knowledge, never evidence.
- **Lane 0, what worked**:
  - The throws gave a fix with err 70.
  - 11 legs east, with 3 turns, 26 bridge blocks (the rivers at x 464-528 and 1583-1614) and a night hut of 11 blocks at (647, 72, 79), from tick 5,660 to dawn.
  - 1 meal; the food never fell under 19 and the health ended at 20.
  - Stage `stronghold` at tick 27,440. Then the stairs, 2 pickaxe rounds (one pickaxe broke at 38,260), 10 silverfish fights, 15 last steps and 12 wall steps, to (1623, 18, -28), a cell from its standing cell.
- **Cause 1, lane 1**: at throw 2's spot (tick 2,660), Q3's guard read a canopy 12 out on the bearing, and the throw waited for good. Nothing moved the bot; it idled 21,000 ticks, its stuck snapshot published. Fix (b3293bc): after 600 ticks waiting at the spot, it moves 20 blocks round the compass, 4 times at most ("overland throw spot moved").
- **Cause 2, lane 0**: from tick 35,500 to the cap, `junk_place` put cobblestone down 270 times, one item a task against stacks of 64 that never freed a slot. Each placed block was dug back by the last steps. Fix: a held-back block is placed only from a stack of 8 or under (`JUNK_PLACE_MAX`); a bigger stack is released from the hold and dropped whole ("junk released").
- **Leather** is off `[survival] junk` (d52804d): kept, 4 items in one slot.

### Wall 7: boxed in by its own hut (race 45725479883, 2026-11-25)
A development race on 5c62f28 (`dev-overworld-eyes`, from the frontier), 2 lanes x 1 bot, cap 48,000. Development knowledge, never evidence.
- **What worked**: lane 1's throw spot moved after 620 ticks of waiting ("overland throw spot moved (1 of 4)"); throw 2 went and the fix came (err 70). Both lanes walked east and huted at dusk.
- **Cause**: the hut's exit digs one cell on the fix's axis at the feet and the head. Lane 1's hut took 22 blocks (the body moved while it was built), so those cells were air inside it and the wall stood beyond. From dawn (tick 17,660) every far walk died in 4 expansions: 302 failed in a row, turning the bearing each time, to the cap. Lane 0 was the same at (55, 80, -36), 2 expansions.
- **Fix**: a far walk that dies within `ENCLOSED_EXPANSIONS` (8) is boxed in. A wall cell is dug toward the leg's target, else on any side, head before feet, never infested or the furnace ("overland dig out").

### Wall 8: the moved spot counted as reached (race 45729721263, 2026-11-25)
A development race on bbfe300 (`dev-overworld-eyes`, from the frontier), 2 lanes x 1 bot, cap 48,000. Development knowledge, never evidence.
- **Cause**: a throw's walk point was reached at `[overland] arrive` (24), the fix's radius. The spot moved 20 ("overland throw spot moved", 4 of 4 in lane 0) counted as reached where the bot stood, and the throw waited on the same canopy at (216, 75, 29) from tick 2,320 through the night, idle 14,600 ticks. Both lanes did the same.
- **Fix**: a walk point is reached at a leg's own reach (`leg_reach`, 6), and never hands over to the search. A leg with nothing seen at its length looks no farther than its aim (a 20-block move is not overshot by a 32-block leg).

### Wall 9: a wide canopy, a hollow after a fight (race 45747459284, 2026-11-26)
A development race on af03d06 (`dev-overworld-eyes`, from the frontier), 2 lanes x 1 bot, cap 48,000. Development knowledge, never evidence.
- **Lane 1**: `portal_room` at tick 36,260. 1 eye fetched and 1 given up; 11 pearls left; 16 junk placed and 3 released.
- **Lane 0, cause 1**: one wide canopy blocked throw 2's column at all four moved spots (ticks 2,800 to 5,540). The throw went only after the night, at the last spot (17,880), and that eye was fetched. Fixes: 12 moves in three rings of 20, 40 and 60 (9df4d21). With the moves spent, the throw goes anyway (`EyeState::force_throw`, 01c1764).
- **Lane 0, cause 2**: a creeper and two skeletons at tick 22,000-23,000 left it in a hollow at (525, 57, -4), at 17 health, healed. Every far walk out failed (31 to 140 expansions, no route), each failure backing off 6,400 ticks: idle from 23,520 to the cap. Fix: after `TUNNEL_AFTER` (2) refused leg walks in a row, the leg goes by the tunnel, which digs its own way ("overland leg N by tunnel").

## fx-late, 2026-12-07: the search begun with a worn pickaxe

Race 47762261621 (6bcbd61f, 8 lanes of 1 bot from `typecraft`'s overworld snapshot, cap 60,000): 8/8 crossed the overland with 12 to 14 eyes; 5/8 ended in the search's stairs at the fix (1647, -16) with 0 pickaxe uses, and 0/8 reached the stronghold. Lane 2 arrived at 43,520 with a stone pickaxe of 17 uses, began the spiral, broke it at 44,140 on leg 2, and from then cut 6 stairs a leg by hand in 3,280 ticks, to y 41 at the cap. It held 60 cobblestone but no sticks and no table, so `stronghold_pickaxes` could make nothing; the home stage's surface tools had handed over at 65 uses, enough for the home stage's floor (60) and not for the overland's bridges and the 35 blocks down. Fix: `Plan::search_tools`, the surface tools again before the first stairs leg, up to `search_uses` (2 a block down plus 60). Unverified on races at the time of writing.

## fx-late, 2026-12-07: the first throw waits on a foe that never comes

Race 47779157395 lane 1 (f6199cbd, one bot from `typecraft`'s overworld snapshot): on the surface with 14 eyes from tick 23,720, its first throw noted "waits (a Spider (391) within 16)" and "(a Skeleton (390) within 16)" every 600 ticks to past 40,000 (no progress 21,840 ticks at 40,820). `eyes::blocked` counted any hostile within `hostile_clear`, near or caged, with no bound on the wait. Fix: `Plan::eyes_foe_wait`, each foe passed over once it has come no block nearer in `FOE_WAIT_TICKS` (1,200). Test: `eyes_drop::a_foe_that_never_comes_is_passed_over`.

## fx-eyes, 2026-12-12: the search goes down beside the start stairs and round them

**The wall: finding the stronghold (6% step success).** Read from race 47824376629 (c234d257, 6 lanes of 1 bot from `typecraft`'s overworld snapshot, cap 60,000: 6/6 overland, 0/6 `stronghold`), each bot's ledger.

- **Since gen-xray (Nov 28) the search is the only way in.** A frame is on record only once a ray from the eye reaches it (`crates/memory`), so "portal room found" from the surface 116 to 133 off (walls 2 to 4, Nov 25) cannot happen again: every bot arrives with "no frame seen; the search starts here".
- **The fix is right and is not the room.** Lanes 0, 1, 4 and 5 (the four that came to it): "fix (1648, -16)" with err 2 to 3 after the refine throw, `locate`'s point exactly. The ring is 20 west and 18 north of it (`eyes-model.md`).
- **Cause 1, the way down ends over the bricks and beside the well.** Lanes 1, 4 and 5 reached "stronghold search at depth" at y 31, 28 and 29, at (1655, 17), (1653, -40) and (1665, -10): 18 to 34 off the fix, each leg a quarter turn from the last. The only bricks this world has shown a bot near the fix are at (1650, 27, -10) (wall 1, race 45689919380): 2 and 6 past the fix, the corner of a 5 by 5 from 2 to 6 past it on both axes, the start stairs' well, with its top under `search_y` 30.
- **Cause 2, the spiral is blind.** From there lane 1 tunnelled 11 spiral legs in 18,900 ticks, lane 4 4 legs in 18,800, lane 5 5 legs in 22,800, at y 30 to 39 (the tunnel's route climbs), every leg noted "0 stone bricks seen exposed". A tunnel in rock sees its own walls; with no X-ray a ring 16 to 40 out at one height finds a stronghold only by cutting into it.
- **Not the cause here**: pickaxes (291, 51 and 51 uses at depth; the pickaxes-first gate fired in lanes 0 and 1).
- **Also read, not yet fixed** (the time the cap ran out on): throw 2 waited on a canopy at each of up to 10 spots and through a night in lane 0 (ticks 15,480 to 35,420); the 1,300 blocks from the baseline's fix to the refine throw took 10,700 ticks in lane 0 and 21,400 to 22,800 in lanes 1, 4 and 5; lanes 2 and 3 threw no refine by 60,000.

**Fix** (`issue-fx-eyes-search`):
- `stair_column`: the well's middle, `[stronghold] stair_off` 4 past the fix on both axes.
- `column_dir`: each stairs leg heads for the column on the axis the feet are further off, and on through it once inside, so the legs cross the well or run beside its wall in every 11 heights (the well is 11 tall); a leg begun again from the same cell turns a quarter.
- The way down ends at the first stone brick laid open under `BRICKS_UNDER_Y` 53 ("stronghold search: stone bricks seen at ... on the way down"), and `search_y` is -20: the bricks decide the depth, not a height fitted to one world.
- Tests: `the_legs_cross_the_start_stairs_column_all_the_way_down`, `a_leg_that_went_nowhere_turns`, `the_way_down_heads_for_the_start_stairs_column`, `a_brick_seen_on_the_way_down_ends_the_stairs`.
- **Count to read**: "stronghold search: stone bricks seen", "stronghold wall broken", then stage `stronghold`.
- **The jar** (probe 48960800692, `javap -c -p -constants` of the 26.1.2 server jar): `StrongholdStructure.generatePieces` makes `StartPiece(random, chunkPos.getBlockX(2), chunkPos.getBlockZ(2))`; `StairsDown`'s start constructor is `makeBoundingBox(x, 64, z, direction, 5, 11, 5)`, so the well is the 5 by 5 from 2 to 6 past the chunk's corner, 11 tall: `stair_off` 4 is its middle. Then `moveBelowSeaLevel(63, -64, random, 10)`: the structure's top goes to its height less 63, plus `nextInt` of what is left under 53; so the top, the start stairs' own, is 52 at the highest and for a stronghold 40 to 50 tall about -20 at the lowest (the height is not read from the jar). `StartPiece.getLocatorPosition` is the portal room's when it has one: not what `locate` and the eye use here (they gave (1648, -16), the chunk's corner, with the ring at (1628, -34)).
- **Inside** (the second half; before it, after `wall_breaks` 4 the search went back to the spiral in rock and nothing walked a corridor): `corridor_target` floods the walker's own moves from the feet and takes the nearest cell on a seen stone-brick floor 6 or more (`CORRIDOR_GAP`) from the feet and from every cell a corridor walk began from or went to; `Plan::stronghold_corridor` walks there, 96 walks at most, before the bricks' tunnel and the wall's breaks. Notes: "stronghold corridor walk N to ...", "stronghold corridor: no route to ...". Tests: `a_corridor_is_walked_a_stretch_at_a_time`, `no_corridor_walk_in_rock`.
- **Probe 48958452430** (8b1a1e42): the lib's 9 stronghold tests and `overland_stronghold`'s 27 pass; clippy fails only on `crates/plan/tests/route.rs:64`, which is main's (2d920ebd).
- **Not built**: doors. A wooden or iron door or iron bars across a corridor ends the flood there; the wall's breaks are the only way past.

## fx-eyes, 2026-12-12: the baseline throw waits half a minute at every canopy

Race 47824376629 (c234d257, `typecraft`'s overworld snapshot): "eye throw 2 (baseline) waits (the drop's column 12 out on the bearing is blocked ...)" in 5 of 6 lanes, 2 to 10 spots a lane. Each spot cost the walk there and `WAY_WAIT` 600 ticks of standing before the next move, though a canopy or a cliff does not go away. Lane 0 stood at 10 spots from tick 15,480 to 21,780, the night came, and throw 2 went at 35,420: 19,900 ticks for one throw of a 60,000 cap. Lanes 1 and 4 lost 3,900 each, lane 3 2,300.

**Fix**: `EyeState::apex_wait` says the due throw waits on its column; the spot then moves after `WAY_WAIT_STILL` 40 ticks, not 600 (a foe or the night still waits 600). `eyes::next_spot` passes over a spot whose own column is already seen blocked from here (`Plan::eyes_spot_blocked`), never the last of the 12. The move's note says the ticks waited and the spots passed over. Test: `a_spot_seen_blocked_is_passed_over`. **Count to read**: "overland throw spot moved" with its waited ticks, and the tick of "eye throw 2 (baseline)".

## fx-eyes, 2026-12-12: the search in the closed loop, and the room entered on a corridor walk

`crates/bot/tests/stronghold_search.rs` runs the planner in lockstep on flat ground with what race 47824376629 had under its fix: a 5 by 5 stone-brick well 2 to 6 past the fix with its top at y 27, a 20-long corridor from its foot, the sim's portal room at the corridor's end; the kit of an overland arrival; seed 19; 9,000 ticks. One synthetic world and one seed: development evidence, not the race.

- Main 09a986f9's code under the test (probe 49003582158): 6 stairs legs to y 29 by tick 1,576, then 8 spiral legs to the end, every one "0 stone bricks seen exposed"; no corridor walk, no room. The race's three searches again.
- This branch (probe 49005027640): 8 stairs legs through the well's column, "stone bricks seen at (5, 17, 6) on the way down" at 2,104, 6 corridor walks, "portal room found" (11 frames) and "stronghold way kept: 15 marks" at 2,316, then the End kit up the bot's own way (7 walks, 7 old stairs legs) and on the surface at 3,390. Health 20 throughout.

The first two runs of the test (probes 49002524906, 49003582158) reached the room with no "portal room found" and no way kept: six corridor walks take about 200 ticks, the frames came into view in the middle of the last one, and the world's stage said portal_room before the search had another decision (`end_portal_task` is the planner's first call). `Plan::stronghold_arrived`, called where the End kit begins, reads the room and closes the way; `stronghold_room` also looks at every decision once the search has descended, not every `look_every`.

Not fixed, seen in the same runs: after the climb the End kit walks toward `[end_kit]`'s wood points, which are typecraft's coordinates (1,615 off in the test's world).

## fx-eyes, 2026-12-12: a grate across the corridor, the spiral's level, the standing cell

The closed-loop test with iron bars over the corridor's whole inside 9 past the well (`a_grate_across_the_corridor_is_passed`), before these fixes (probe 49006062747): two corridor walks up to the bars, then four "stronghold wall broken" on the corridor's own floor, then "stronghold search leg 1 toward (16, -20, 0)", then 47 turns between "tunnel stairs up toward stone bricks at (4, 17, 8)" and "tunnel stairs down toward the search" to the end of the run. No room.

- **The grate is dug open.** `stronghold::corridor_bar` runs the corridor walk's flood and takes the nearest iron bars, iron door or oak door beside a seen brick floor whose far side the flood did not reach and that is seen as air or not seen (a window has seen rock or brick behind it). `Plan::stronghold_bars` walks to the floor beside it and digs it, a cell a decision, `BAR_BREAKS` 24 at most. Notes: "stronghold corridor: bars opened at", "to the bars at", "no route to the bars at".
- **The spiral keeps the height the way down ended at** (`StrongholdState::depth`). With `search_y` -20 as the floor under the lowest start, the spiral had become a spiral at y -20 for a search that had ended its way down at the bricks.
- **A broken wall is no target again.** With `wall_breaks` spent, a brick within `BROKEN_NEAR` 8 of a broken one is passed over: the turns between that wall and the spiral end.
- **The standing cell is walked onto.** After the grate the room was found from (6, 18, 32), one cell outside the stage's box; the standing cell was (6, 18, 33); the last-steps walk's range of 1 was met where the feet stood, and the search began that walk of 0 cells 6,617 times, one a tick (probe 49007057109). The range is 0 to a standing cell, 1 as before to the fallback point beside the ring. The walk and its range are older than this branch; the look at every decision is what brought the sim to stand there.

After (probe 49007057109, before the standing-cell fix): "bars opened at (4, 18, 16)" at 2,221 and "(4, 19, 16)" at 2,277, no wall broken, no spiral leg, "portal room found" at 2,383.

Not fixed: with no corridor floor and no grate left, the bricks "in reach" that the wall's breaks take can be the corridor's own floor.

## fx-eyes, 2026-12-13: the real world (race 47824376629's recordings, cut into cases)

The rule "no race without a firing" (Dec 13): cases cut by `replay case` from lanes 1, 4 and 5 just before each bot reached the fix, run on this branch's planner in the lockstep sim on the real columns, the eyes' fix given (the recordings are from before plan checkpoints). `crates/bot/tests/stronghold_real.rs` (`STRONGHOLD_CASES`, `STRONGHOLD_BOX`).

- On the PR's head (probe 49143444722): "stone bricks seen ... on the way down" in 3 of 3 lanes, corridor walks in 2; no room.
- The real start stairs (probe 49145152794, the blocks): a brick ring x 1650 to 1654, z -14 to -10, top y 28, its inside steps down to y 19 and its foot through an oak door at (1652, 19..20, -15) into a room x 1647 to 1656, z -24 to -16, y 17 to 23.
- Lane 5's stairs ran down along the well's west wall (x 1650, 2 off the middle: the old `column_dir` counted 2 off as in the column) and came to rest on that room's ceiling at (1650, 24, -20); the way down ended there, the corridor walk went to the well's wall top and the breaks dug down through the wall.
- Fixed on the follow-up: the way down ends only where 6 cells the walker reaches stand on seen brick floor (`brick_floor_cells`, `INSIDE_CELLS`): a ceiling does not end it. Not enough alone (probe 49147699593: the same story).
- Tried and dropped (probe 49150207240): a tunnel to the well's middle at the feet's height once among its bricks: 3 tunnels a lane ended east of the well, and the rule broke three unit tests and the synthetic test. Reverted.
- Tried and dropped (probes 49152384180, 49180599983): `column_leg`, a heading and a length for each leg so the legs go down through the well's 3 by 3 inside (simulated over 2,401 starts within 24: every start passes it, then at least once in every 4 heights). Green on every unit and sim test, worse on the real cases than the ceiling rule alone: lane 1 607 legs and no brick (28 legs and bricks before), lane 5 1,042 legs and no brick, lane 4 no change. Reverted.
- What the real cases showed, still open: (1) the legs are re-decided from a new cell each time, so a leg that goes nowhere is never counted as one: lane 1 went round three cells ((1646, 34, -12), (1640, 41, -12), (1640, 40, -12)) for 600 legs with no pickaxe use spent; (2) in lane 5 the tool reserve ("tool reserve: climb out for wood": 137 uses at y 28, 144 to climb to y 64, no pickaxe makeable) took turns with the search's legs, stairs up for a log, stairs down again, with no progress invariant over the pair. Fixed on the follow-up: `FLAT_LEGS` 6 legs in a row that begin no lower than the lowest a leg began from end the way down at that height (`way_down_step`; ledger "stronghold search: the way down went flat at y"); the spiral runs there.
