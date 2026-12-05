# Problem: every move turns the body (issue 70, strafe and back)

**Status: the three done conditions met (2026-12-04, "Bar 3 judged" at the end).** The lead wrote this file. Each worker appends its own section (measure and machine, parity, planner), and the lead keeps the walls and the races. `physics::Controls` has only forward, jump and sneak, so every dodge, retreat and fight's back-off turns the whole body to move. The End's dodges look away from the dragon to run, and a retreat turns its back on the creeper.

## What the bot needs
- A body that moves backward, left, right and on a diagonal as a 26.1.2 client does: the input vector, its scale, the diagonal, the sneak, and the rule that only a forward impulse sprints. The keys go to the server in `player_input`.
- A planner that can say "move that way, look this way". The dodge keeps the dragon or the fireball in view, the retreat backs off facing the creeper, and a fight circles its target.

## Risks
- A wrong input vector goes unseen. The server never checks a move's speed (sprint.md, "Server checks"), so the parity rows are the only check.
- Strafe costs the sprint. Vanilla sprints only with a forward impulse, so a pure sideways or backward move is at the walking pace. A dodge or retreat that faces the threat must not give up speed it needs.
- A move that looks away from where it goes walks blind into what the eyes do not watch: lava, drops, a wall. Every safety check of the walk must keep reading the direction of travel, not the look.

## Done, in world terms
- Parity rows for backward, left, right and a diagonal on flat ground, plus a strafe stopped by a wall, with the table at "all but 2".
- Unit tests: a dodge moves sideways with the look held on the threat, and a retreat backs off facing it.
- From the crystals frontier, knock and charge deaths are lower than on 9e1cfa0, pooled over two 8-lane races. The baseline is 22 lanes: races 46108868213 (15) and 46110034183 (7).

## The cold arrow deaths (lead, from the case files and senses of five cold races)
The question, handed on from #56: cold arrow deaths were 25 and 43 on #56's final code (v2 46157448809, v2b 46162586086) and 35 and 25 on its first sprint (v1 46142638883, v1 replicate 46170083955). The single cold baseline (46142641530, stack 201dfcfe, no sprint) had 19. The hunger fix did not bring them down.

**Read.** Every arrow death's position (the case file's `where`) and every bot's 10-second senses rows were read for all five races. The deaths cluster in one place in the cold world: a cave under the spawn area, at y 4 to 17, x 10 to 60, z -70 to -10. Inside it is a knot of deaths at about (32, 4 to 5, -50) in four of the five races (9 deaths). A bot in that cave was shot from 24 different skeletons in one run (rs-l03-b10 of v2b). The box was drawn from the deaths, after the fact.

| race | arm | arrow deaths | in the cave | outside it | bots that entered the cave | bot-minutes in the cave | cave deaths per cave-minute |
|---|---|---|---|---|---|---|---|
| 46142641530 | baseline (201dfcfe) | 19 | 6 | 13 | 20 | 38 | 0.16 |
| 46142638883 | sprint v1 (865a088b) | 35 | 22 | 13 | 34 | 132 | 0.17 |
| 46170083955 | sprint v1 replicate | 25 | 21 | 4 | 32 | 99 | 0.21 |
| 46157448809 | sprint v2 (08655391) | 25 | 15 | 10 | 23 | 46 | 0.33 |
| 46162586086 | sprint v2b (08655391) | 43 | 33 | 10 | 51 | 284 | 0.12 |

**Answer: exposure to one cave, not the sprint's behaviour.**
- Outside the cave, arrow deaths are no higher with sprint: 13 against 13, 4, 10 and 10.
- Inside it, the four sprint races pooled have 91 deaths in 561 bot-minutes, 0.162 a minute. The baseline has 6 in 38, 0.158 a minute. Per minute spent there, the death rate is the same.
- The whole difference is how many bots go into the cave and how long they stay: 20 bots and 38 minutes on the baseline, against 23 to 51 bots and 46 to 284 minutes with sprint. More sprinting bots live through the opening, reach the iron depth sooner and dig down into the same cave. The same world in every lane means the same cave in every lane.
- Arrow hits taken per race (`hit arrow by skeleton` lines): 140 baseline; 160, 124, 170 and 229 with sprint. They follow the cave minutes.

**Caveats.** There is one baseline race, and six deaths inside the cave give its rate a wide interval. The cave box was drawn after the deaths were seen. All five races are one world. Each lane holds 14 bots in the same world, so the bots of a lane are not independent.

**What it means for the bot (not this issue's fix).** A place where the bot is shot again and again is a shooting gallery, and nothing makes the planner leave it: each death came at the end of 5 to 17 hits. The structural answer is a progress invariant on harm: arrow hits counted per area, and an area over a limit refused for mining for a while, as `flee_clear` refuses a creeper's ground. That belongs to #76 (bow against mobs: fight back at range) or a later wall. Strafe does not change it.

## The planner (70-planner)
**What exists.** `plan::moves` turns a wanted way and a threat's bearing into a look and the four move keys (`hold`): the body goes exactly along the way; the threat within 90 degrees of it gives forward and a side with the sprint asked, the look 45 off the way toward the threat (the threat at most 45 off the look); past 90, a side, back and a side, or back, the look within 22.5 of the threat, no sprint. `relative(look, want)` is the nearest of the eight ways, ties toward forward. `Walk::look_at` holds a walk's eyes on a point; `None` is the old walk bit for bit. The End's fireball, charge and knock dodges and the pace in sight walk (and press straight on from water) with the look on the fireball while it is seen, else the dragon. Yaw only: the pitch stays `end_gaze`'s.

**Reading the way of travel, not the look (the risk above).** Three checks read the yaw as the way and would walk blind under a held look: the pace gate's ground look-ahead (`sprint::judge_fed` → `ground_ahead`), its wall test's step-up (`step_up_ahead`), and `breath_ahead`'s point ahead. All three now read `moves::heading`, identical for a forward-only move (`a_strafe_reads_the_ground_along_its_way_not_its_look`: lava by the F+L line, not the facing's, refuses). `breath_ahead`'s hold lets go of every move key. The walk's own edge checks (`edge_sneak`, `lava_edge`, the End's void edge) read cells, not the yaw. `keep_look` and `end_gaze` change only the pitch. `shield::controls` clears only forward: harmless while only End moves hold a look.

**The pace gate and dodges.** The gate judged a tick by the task in hand, not by the row that sent it: a dodge runs from `charge_step` ahead of every task, so under `Task::Idle` it was `Pace::Still` and its sprint was always cleared; under another task it was a walk on the food budget. A dodge now has its own pace, `Pace::Dodge` (a separate commit): it asks only with the wish, skips the food budget, is refused at the body's food floor ("sprint refused, food floor"), and keeps every ground rule.

**Ledger.** "strafe: fireball dodge to [x, y, z], look held on the fireball (keys F+L, sprint asked)" once a dodge (charge and knock by name); "strafe: paced in sight to …, look held on the dragon (…)" once a strafe; `DragonState::strafe_ticks` and `strafe_sprint_ticks`. "sprint begun, dodge" counts dodges that sprinted.

**The retreat faces the creeper (iii).** After the pace gate, `Plan::retreat_facing`: a Defend retreat from a `never_fight` kind whose move goes on with no sprint backs off with the back key facing the foe, the way unchanged (a walk backward is a walk, so no speed is given up). With the sprint had it faces the way; each facing begun again is a flip, counted in its note ("strafe: retreat backs off facing the creeper (keys B, no sprint)", the task's ticks and flips), so a race shows whether it churns. Its jump (from `horizontal_collision`) still takes a one-block step backing into it (`a_creeper_retreat_backing_into_a_step_gets_over_it`).

**Unverified.** Every claim above is from unit tests on hand-built worlds (`crates/plan/tests/strafe.rs`, `moves.rs`, `sprint.rs`); no race has run these dodges or this retreat. Whether F+L with the threat 45 off the look dodges as well as the old face-the-way walk is the race's question (knock and charge deaths against 9e1cfa0). A fight's circling is not wired.

## Measured (70-machine, probe 46183736540, `javap -c -p -constants` of the 26.1.2 client jar)
Every number is in `config/strafe.toml` with its class and method. The prose is `brain/ruststeve/design/strafe.md`.

| What | Value | Source |
|---|---|---|
| Keys | forward = `calculateImpulse(forward, back)`, strafe = `calculateImpulse(left, right)`: +1, -1, or 0 for both or neither | `KeyboardInput.calculateImpulse`, `KeyboardInput.tick` |
| Key vector | `Vec2(strafe, forward).normalized()`: a diagonal's parts are 0.7071; under 1.0E-4 long it is zero | `KeyboardInput.tick`, `Vec2.normalized` |
| Scales | no keys stays zero; else ×0.98, ×`itemUseSpeedMultiplier` while using an item, ×`sneaking_speed` (0.3) while crouching or crawling | `LocalPlayer.modifyInput`, from `LocalPlayer.applyInput` (which replaces `LivingEntity.applyInput`'s own 0.98) |
| Square map | length ×`√(1 + (minor/major)²)`, capped at 1: an axis is unchanged, a diagonal walk goes from 0.98 to 1, a diagonal sneak's parts are each 0.294 | `modifyInputSpeedForSquareMovement`, `distanceToUnitSquare` |
| Turn | `(xxa, 0, zza)`: under 1.0E-7 squared nothing, over 1 normalised, ×speed, then `(x·cos − z·sin, z·cos + x·sin)` with `yaw × 0.017453292f` through `Mth`'s table | `Entity.moveRelative`, `Entity.getInputVector` |
| Paces (derived) | straight in any key 4.317 b/s; diagonal 4.405 (3.115 each axis); diagonal sneak 1.295 each axis; diagonal sprint 5.727 | the above with `config/sprint.toml` [speed] |
| Sprint needs | a forward impulse: the key vector's forward part over 1.0E-5, so forward and not back, a strafe key or none. A strafe alone, a back-off, or forward with back never sprints; letting forward go stops a running sprint | `ClientInput.hasForwardImpulse`, `canStartSprinting`, `shouldStopRunSprinting` |
| Minor collision | `xxa` and `zza` turned by the yaw, against the collided move, under 8°: read along the input, strafe included, not the facing | `LocalPlayer.isHorizontalCollisionMinor` |
| Sprint-jump | its 0.2 push stays along the yaw | `LivingEntity.jumpFromGround` (S1) |
| Flags | forward 1, backward 2, left 4, right 8, jump 16, shift 32, sprint 64 | `Input.<clinit>` |
| Server | keeps the input (`setLastClientInput`) and reads only shift (`setShiftKeyDown`); nothing moves by the strafe flags | `ServerGamePacketListenerImpl.handlePlayerInput` |

What this changes in the plan:
- **A forward diagonal sprints.** A dodge that holds forward with left or right runs at 5.727 b/s, faster than a straight sprint. A pure strafe or a back-off walks at 4.317 and cannot sprint at all.
- **A diagonal walk is 2% faster than a straight one** (4.405 against 4.317): the square map, not a bug.
- **The server takes the keys on trust.** It moves nothing by them, so the parity rows are the only check that the body moves as a client does.
- **Item use slows the input** by the item's own multiplier (`itemUseSpeedMultiplier`, not a fixed 0.2). The body does not model it, as `physics::sprint_allowed` already assumes the bot moves without using an item; a walk that eats on the move is faster in the model than in the game.

Done in the machine (70-machine): `physics::Controls` `back`, `left`, `right`; `physics::input_vector` (steps above, a single axis kept exact, so forward-only is bit for bit as before); `forward_impulse` in `sprint_allowed`; `minor_collision` turns the whole input; `World::input_flags` sends backward, left and right; the sim reads only shift, as the server does. Unit tests in `crates/physics/src/lib.rs`, the config held equal by `crates/physics/tests/strafe_config.rs`.

Not read: `Mth.sin`'s table is not used (the physics keeps libm's `sin`, as the walk always has, and the differential holds it equal to clojurecraft); swimming's input (`travelInWater` takes the same `moveRelative`, so a strafe in water follows the same rule, but the swim pose is not modelled).

## Parity (70-parity)
**Status: passed.** Parity 46188958490 on ccdd8207: "229 of 247 moments match in every field (tolerance: at least 188): PASS". All five p03 rows match real against sim with a gap of 0.000, all "ground dry clean Full": `p03-back` [58, 87, 136], `p03-left` [58, 87, 148], `p03-right` [58, 88, 160], `p03-strafe-wall` [53, 88, 172] (stopped by the wall), `p03-diagonal` [56, 92, 190]. The 18 that differ are the 17 End e-rows and `m00-3` (a position gap of 1.676), none of them a p03 row.

Five rows in `config/moments.toml` after the p02 sprint rows, on landing 2 at 50 east of the centre, each 12 from the next (the nearest other row, `e03-strike`, ends at 42 east). Each is laid in its own sealed stone box: floor, roof and four walls first, then the air inside, so the bot is never buried for a tick and no water, sand or slope gets in whatever the captured surface is. All five run 40 ticks with `position_tolerance = 0.25`, like the p02 rows. The server never checks a move's speed, so where the body ends is the only check that the input vector is right.

| row | script | the look | the keys | the way it goes | the box (from the feet cell) |
|---|---|---|---|---|---|
| `p03-back` | `keys:b:90` | west | back | east | a corridor 3 wide, 16 long |
| `p03-left` | `keys:l:0` | south | left | east | the same corridor |
| `p03-right` | `keys:r:180` | north | right | east | the same corridor |
| `p03-strafe-wall` | `keys:l:0` | south | left | east, into a wall 4 off, then standing against it | 5 long, the wall at x + 4 |
| `p03-diagonal` | `keys:fl:0` | south | forward and left | south-east | a room 14 by 14 |

The script is `keys:<keys>:<yaw>` (`Script::Keys` in `crates/bot/src/script.rs`). `<keys>` is one or more of `f`, `b`, `l`, `r` and `s` (the sprint key, which the body refuses without a forward impulse), each at most once, named in that order. `TOLERANCE` goes from 183 to 188.

### Wall L1: the retreat loop (70-parity)
- **Read:** race 46142641530 rs-l00-b00 (cold baseline). The bot went round "collect 3 IronIngot at (67, 20, 3) (a batch was left cooking)", then "defend Zombie 713 (Retreat)", four times (ticks 12240 to 12600), at 6.3 health and then 3.3 and 0.3, and the zombie killed it. So L1 is not creeper-only.
- **Cause (from the code; the ledger lines fit it):** both batch collects (`Plan::decide`, `Plan::base_task`) were returned before `refused_now` was asked. A creeper's `dangers` entry never held the furnace, and a zombie set none.
- **Fix:** `plan::retreat_loop` (brain [[retreat-loop]]). A gate in front of both collects holds a refused furnace. It counts returns to a furnace with a seen hostile within `flee_radius` of it, and the return past `retreat_returns` (1, goals.toml) holds the furnace while that foe stays within `flee_clear`. A danger entry refuses work by it, the batch is kept, and a bot by the foe walks out past `flee_clear` first. Every firing writes a note: "retreat loop: return", "… refused", "… out past", "… no way out", "… free again", and "collect held".
- **Unverified:** how often each note fires in a race, and the death count after more than two retreats from one foe (L1's done condition).

### Wall L3: the retreat's route (70-parity)
- **Read (b13):** race 46157448809 rs-l00-b13. A replan at tick 5600 (probe 46195366530) swapped the route for away steps and back 8 times in 82 ticks (5617 to 5699): away steps at 5.9, 5.9, 6.0 and 5.9, routed at 8.0, 6.7, 7.2, 6.1 and 7.9. The bot gained about 2.5 blocks.
- **Cause (b13):** one line both ways, `defend::NEVER_CLOSE` (6). `away_step` drops the route, so each crossing builds a new one.
- **Fix (b13):** a route in use is left for away steps only within `route_held_within` (4.5, goals.toml). Its note fires once when the hold ends: "retreat path: route held n ticks inside 6.0, then …".
- **Read (the hold's safety, replan probe 46207973042 on c3eca0f2, b13 at 5600):** the route taken at 8.0 (25 steps) walked at the creeper (keys F and F+R facing it, 5631 to 5642), and the hold kept it to 4.4 ("route held 16 ticks inside 6.0, then away steps" at 5647). Before the hold, the away steps had taken over at 6.0.
- **Fix:** inside `NEVER_CLOSE`, a route whose next waypoint is nearer the foe on the plane than the body is dropped for the away steps: "retreat path: route closes on <kind> <id> (<d> -> <d'>), away steps". Outside 6 the route is as before, and there is no new threshold. Tests (`retreat_path.rs`): b13's geometry, a corridor whose only way away runs toward the creeper; and a creeper walking in at `creeper_pace`. In both, no tick inside 6 walks at it.
- **The gap after it (from the code, 6c79edcb):** in a dead-end corridor whose only way away runs toward the creeper, the closing route was dropped, the away steps walked into the dead end, and the way out was never asked. The search found a route each time (the closing one), so a creeper walking in reached a bot with nothing to stop it.
- **Fix (director's terms, 5:51 to 6:03 PM):**
  - **Away steps onto ground that runs on.** `defend::away_step_open` takes only a step with `away_run` steps farther from the foe past it (`path::open_run`). It never walks into a dead end while an open run lies elsewhere.
  - **The only route.** A route dropped for closing with no such step, or a route found any of whose waypoints passes nearer the foe than the bot stands or inside `NEVER_CLOSE` (the whole route, probe 46216447540: a dead end's only route ran past the creeper, taken at 7.7 and dropped at 6.0 in a loop), is the only route. The way out is judged at once: "retreat way out: the only route closes on <kind> <id> at <d>". With b12's kit that means a wall in the way in.
  - **By hand.** With no tool, a soft block on the away side is still dug ("dig (x, y, z) by hand, …") when `dig::break_ticks` beats the creeper's coming.
  - **Shut is no closing (CI 46210049272, the director's terms of 6:28 PM).** After case v's wall, the stairs route's first waypoint, one cell toward x 62, read as closing on the creeper above. It was never taken, and "the only route closes" was written every tick. The closing checks now stand down while the foe's way in is shut (no open way of seen cells two high), read again every tick. Notes: "route closing ignored: way in shut by (x, y, z)" when the stand-down begins, and "route closing checked again: way in open" the tick it ends. "the only route closes" is written once a retreat. Test: the wall is taken away mid-climb, and the check comes back that tick.
- **Tests (`retreat_path.rs`, the corridor at 0.215859 a tick):**
  - with the kit, a wall goes in between and the bot never comes inside `fuse_range`;
  - a dirt dead end is dug by hand and left;
  - an open branch on the away side is taken, not the dead end;
  - with nothing carried in stone, see the wall below.

### Wall: no way out (70-parity)
- **What:** a never-fought foe walking into a dead end in stone, the bot carrying no block and no tool, with no route that does not run at it and no step away. No dig (stone by hand is past `way_out_ticks`), no wall, no pillar. A creeper is never fought, so nothing in the plan keeps it off.
- **The plan says it, once a retreat:** "retreat way out: no way out: <reasons>". The test (`with_no_way_out_the_plan_says_so_once_and_never_stands`) asserts that note and that the bot never stands idle. It claims nothing about the distance.
- **Open:** prevention upstream. Never be in a dead end without a block or a pickaxe when a creeper is about; that is the kit rule, and a count of this note across races says how often it bites.
- **Read (b12):** rs-l00-b12 did not stall forever. It died at 28660, at 20 health ("death.attack.explosion.player creeper"), after 1300, 1200 and 1120 ticks of `defend stalled` standing in its smelting pocket at (61, 19, -55).
  - The creeper was at server-truth Pos (62.5, 22, -50.8), the dead end of the bot's own one-wide tunnel, about 5 off ("creeper at 5", ticks 27220 to 28580).
  - At 28620 it came to 1.2 ("away steps, never struck") with its fuse lit.
- **Cause (b12, from probe 46196836347):** the pocket was closed to the walk. The replan's `--route` from (61, 19, -55), at 26326 and at 28600, to the stairs down (62, 12, -62), the stair's top (62, 17, -57) and the upper tunnel (62, 22, -56), expands 7 nodes each time and ends at (62, 19, -55). For the stairs: "(62, 19, -56): no floor: air under it is Clear; the head cell is stone (Solid)". So neither `Away` nor `AwayOpen` can leave; the way out needs a dig. Why the upper tunnel's way in is refused too is not yet read cell by cell.
- **Fix (b12), part one:** the defend's own flee asks for `Goal::AwayOpen` first, and falls back to `Away` ("open run 3" or "no open run: plain away" in the routed note). This does not reach b12's pocket.
- **Fix (b12), part two: the way out** (`crates/plan/src/retreat_out.rs`, on the director's terms of 3:51 and 3:54 PM). It starts at a flee search that finds no route, or only a partial one ending no more than 2 farther from the foe than the bot. It tries, in this order:
  - **Dig early:** the one seen block that opens a step out of the pocket away from the foe. That is the head cell over an open feet cell with a floor within 3, or the feet cell under an open head.
    - It is refused inside `fuse_range`. It is also refused, while the foe's open way in stands, when `d − fuse_range ≤ ticks × creeper_pace`.
    - In b12 the dig is (62, 20, -56), 17 ticks with a stone pickaxe, so it is refused at 5.1.
  - **Wall off:** a carried full block into the foe's open way in, at the farthest cell of it within reach. Once the way in is shut, the dig goes next ("…, its way in shut") rather than a stand.
  - **Pillar:** one block up, placed under the feet.
  - Each try is bounded by `way_out_tries` (4) and `way_out_ticks` (60). Each notes its start and its result, and a try that cannot fire notes "none (why)" once.
- **Unverified:**
  - Both fixes are unit tests only (`crates/plan/tests/retreat_path.rs`; the way out in 70-planner's `crates/plan/tests/retreat_out.rs`).
  - Whether one block of wall holds a creeper out, and whether the pillar's click times right on the server.
  - `creeper_pace` is not measured. 0.2159 (the player's walk) is a stated upper bound. The derived figure is 0.138, `(movement_speed 0.25 × goal speed 1.0)² / 0.454` by crates/sim/src/life.rs's formula, with both inputs from memory.
- **Measure next:** the creeper's pace. Either a javap probe of `Creeper.createAttributes` and its `MeleeAttackGoal` speed, or a race's truth files (`.truth.rst`, creeper Pos once a minute) for positions over time.

## Walls (lead)

### L3: a never-fight retreat that never gains distance (race 46157448809, lane 0, on 08655391)

- The record is "Wall L3: the retreat's route (70-parity)" above: b13's flip-flop (fixed in ddc5a910, unit tests only), b12's death in a pocket closed to the walk (probe 46196836347), and the dig-out that is next.
- **Done when:** a replan of b13 at 5600 holds the route; a replan of b12 at 28600 digs out and leaves the pocket. Then a short race from the nearest snapshot counts the new notes and the deaths to creepers.

### L4: a pressing zombie ends a creeper retreat (race 46214395151, #74's fbc2f246, read-only)

- **rs-l02-b03, a death:** it was retreating from creeper#1929 at 7760. At 7780 the ledger has "defend switched to Zombie 1648 from Creeper 1929 at 7.5", with creepers at 7 and 8. It fought the zombie (a crit, then plain strikes); creeper#1469's fuse was at 3 at 7840, and it died at 7860.
- **Cause (from the code; the ledger lines fit it):** `Defend::step_inner`'s pressing switch turns to any hostile within `defend_radius` once the defend's own foe is farther than that. For a creeper retreat, its own foe is always farther than `defend_radius` (4), so the first zombie in reach ended the retreat while creepers stood at 7 and 8.
- **Fix (lead-70, director's fence of 9:3x PM):** while the defend's foe is a never-fought kind and a live never-fought foe stands within `flee_radius` (8, goals.toml), the switch is held. It is noted once a pressing foe, "defend held on <kind> <id> at <d>: <kind> <id> presses, a never-fought foe (<id>) within 8.0 at <d>". Off the guard the switch is unchanged. Tests: tests/retreat_path.rs, a zombie at 2 with the creeper at 7 (held, one note) and at 12 (turned to).
- **Widened (race 46223696211, cold lane 0, rs-l00-b13, #74's proof race, read-only):** fighting at 3560-3600, "strike plain: creeper near" from 3640, "defend switched to Spider 88 … it presses the bot" at 3660, creeper#455's fuse at 3 at 3680, dead at 3700. The guard above held only a creeper retreat; a fight went on and switched fighters with a creeper at its fuse. Now a never-fought foe within `flee_radius` is the defend's foe whatever it was fighting: turned to in Retreat, noted "defend turned to <kind> <id> at <d> from <kind> <id>: a never-fought foe within 8.0" (test: fighting a zombie at 2, a creeper at 6, turned to in Retreat, no swing, noted once).
- **Not in this fix:** fleeing the zombie with the creeper. The retreat moves away from the creeper and the zombie follows into it; zombie deaths under the guard, if the L3 pair shows them, are their own wall.
- **Also on L3's ground (lead-74's read of the same race):** four never-fought retreats that never struck and died, rs-l01-b05 (9960), rs-l04-b04 (22400), rs-l06-b03 (9860), rs-l06-b13 (17580). The first two ledgers show "away steps … at 5.9", then "sprint refused, wall", then the fuse at 3: away steps into a wall with no way out asked, the shape `away_step_open` and the way out (L3) were built for. A hypothesis until the L3 pair is read.
- **Done when:** the L3 snapshot pair counts the "defend held on" firings, the zombie and creeper deaths per arm.

### L5 (tried and reverted): dodges walk; a sprinting dodge faces its way

- **What was asked:** the End pair (be981896 against main 07c2a897, release race-46101740935's crystals snapshots) showed 28 charge dodges on the new arm against 68 on base. Did #70's strafe (the look held on the dragon) take the charge dodge's tick, or slow it?
- **What the ledgers say:** the strafe never pre-empts the dodge: every "charge: dodge to" on the new arm has its "strafe: charge dodge to" twin, the strafe executing it. The gap is fewer charges (53 charging phases over 7 bots against 72 over 7) and far charges not dodged (a bot 42 off on a pillar). Hits in a charging phase: new 3, base 6.
- **The hypothesis refuted:** looking at the dragon, a dodge away from it is keyed B, L or R, and vanilla sprints only with forward held (new arm: 288 of 301 knock dodges and 24 of 35 charge dodges with no F). But base's dodges walked too: the sprint was on at 11 of 235 base dodge ticks against 13 of 149 new (the last `server: sprint on|off` at or before each dodge's tick, 20-tick ledger buckets). Vanilla's back and strafe speed equals the forward walk (parity 46188958490: p03-back, -left, -right all moved alike, real against sim). So walking dodges are how both arms dodge, not a #70 regression.
- **The follow-up:** a dragon knock or charge dodge whose way is more than 45° off the look could face its way and sprint (`Pace::Dodge`), holding the look only when the dodge cell is roughly ahead, with the look back on the dragon within a configured number of ticks. Fireball dodges keep the look. That would beat both arms; it is an improvement to judge on its own pair, not a fix owed by #70.
- **The End deaths, read first (2026-12-02, races 46871105397 and 46878662213 on be5e691, 16 bots, crystals snapshots of one world):** 4 wins, 6 deaths: 3 `death.attack.mob`, 2 `death.fell.assist`, 1 breath. Pooled with the #70 pair (46225157542 to 46225181635, 16 bots), knock and charge deaths are 10 of 16 End deaths (6 mob, 4 fell), breath 6. Of the 125 dragon blow events on the 16 recent bots (one per 20-tick bucket), 87 came within 40 ticks of a knock or charge dodge: takeoff knock 27, holding after a knock 25 or a charge 16, a charge 7, landing 7, sitting-flaming 5. The sprint was on at 6 of those 87. The dodges were keyed B 17, B+L 21, B+R 12, L or R 14, and F and a side 23 (sprint asked, still walking: the pace gate's hold from the dodges before, "sprint on (asked)" then "sprint off (released)" inside one dodge). Two more deaths came at the perch, struck at the fountain with the bot idle under `recover` (46871105397 rs-l02-b00, 46225172601 rs-l00-b00); not this wall.
- **The fix tried (3f750c24, branch issue-70-dragon; reverted, never in main):** `moves::dodge_hold` for knock and charge dodges: the look on the dragon kept while it lies within 90 of the way (F, F+L or F+R, sprinting), else the dodge faces its way, F alone, the sprint asked ("faced its way to sprint, the dragon behind"). The pace gate lets their sprint past a hold ("sprint hold passed, dodge"). The look comes back with the dragon task once the dodge ends; no new number. Fireball dodges keep the look.
- **Judged (2026-12-02, 8 paired lanes an arm, one bot each, cap 48000, crystals snapshots of one world; new 3f8fcf72: 46932874415, 46932876645, 46932879253, 46932884807, 46942367623, 46942373164, 46942379244, 46942384344; main 515852e1: 46932890991, 46932898267, 46932902038, 46932903865, 46942390457, 46942396186, 46942401790, 46942407172): no benefit shown.** Wins 1 new, 2 main; deaths to a dragon knock 1 and 2; breath deaths 3 and 1 (a fireball's cloud on a bot standing or fireball-dodging; no L5 path). The code fires: 512 knock and charge dodges noted, 460 faced their way, 4643 of 4661 dodge ticks counted sprinted (3424 faced), 486 "sprint hold passed" notes; main 520 dodges, none faced. Dragon mob blows per 10,000 fight ticks: 2.47 new, 2.55 main. Blows within 40 ticks of a knock or charge dodge: 44 new (22 with the sprint on) against 25 main (2 with it on), 8.6 against 4.8 per 100 dodges. 30 of new's 44 are two bots (46942379244 and 46942384344). Not better, and the target rate is worse at this size (8 bots an arm).
- **Reverted (2026-12-02):** a worse outcome on its own target is reverted and written down (AGENTS.md section 4, rule 8). Knock and charge dodges keep the look on the dragon, as #70 merged them. The code and its tests are in git at 3f750c24.
- **Where the new arm's blows fall (46942384344, read line by line):** the knock at the perch's takeoff. "dragon phase sitting-scanning -> takeoff", the "strafe: knock dodge to ..." note (faced its way, except a watched one at 7880) and the hit share one 20-tick bucket, at 4300, 7880, 13660, 14960, 15640 and 16400: the dragon takes off on the bot at the fountain and the blow lands before a sprint can cover the ground. A hypothesis for the next fix: step off before the dragon leaves the perch, rather than dodge at takeoff.

### L6: the way out's walls seal the bot in (fixed in #70: a held-back retreat ends)

Seen in the L3 pair, #70 eb323b92, race 46803680664 (seed cold, stone_pickaxe lane 2). Three bots did the same thing: rs-l00-b01, b03 and b07.

- **What happened:**
  1. At about 3,900 to 4,100: "retreat way out: the only route closes on Creeper 31 at 7.8".
  2. The way out walled four cells around the bot, (35, 38..41, -48) and (36, 41, -47). Then it gave "none (4 tries spent)".
  3. About 800 ticks later, a Fight on Spider 30 went stale (no blow landed in `NO_HIT_TICKS`) and turned to Retreat.
  4. From then on, every `FLEE_RETRY_TICKS` (20) the flee search found "routed (route 5 steps, open run 3)". Its walk ended on its first step, and `safe_ahead` was false, so the ledger reads "held back" with the spider at 7.2. This repeated 940 times, from about tick 5,000 to the cap at 24,000.
- **Main** (902b3b43, the same snapshot, race 46803683789) places no way-out walls, and none of its bots stalled there. Deaths are unchanged.
- **Cause (from the ledger; the walk's own failure is not noted):** a Retreat from a foe that is not a never-fight kind has no progress invariant. It ends only past the foe's reach and margin, and a bot shut in by its own walls never gets there.
- **Done when:** a Retreat held back while the foe does not close ends after a bound, with a note, and a test builds the sealed pocket. Then a pair from stone_pickaxe lane 2 counts the note and the stall.
- **Fix (a588924d, main's ruling: L6 gates #70):** a Retreat from a kind that is fought, held back `retreat_stall_ticks` (600, config/goals.toml) with no gain of `retreat_stall_gain` (1 block, on the foe's distance or the feet) and no blow either way, ends with "retreat given up: held back N ticks, <kind> <id> at <d> (from <d0>), no gain and no blow either way". The planner then leaves a foe that was never struck alone a while unless its kind hits the bot. A never-fight retreat is never ended this way. Tests: `crates/plan/tests/retreat_stall.rs`, on a one-wide column five high (b01's stand on its own wall block, (36, 41, -47)).

## Bar 3 judged (70c, 2026-12-04)

The issue's third done condition, read literally: from the crystals frontier (release race-46101740935, `snapshot-crystals-46101740935-race-46101740935-lane-1.tar.zst`), with dodges using strafe, knock and charge deaths lower than on 9e1cfa0, pooled over two 8-lane races. The snapshot predates gen-xray, so both arms resume with the same seeded memory.

- **Strafe arm:** main b3dba176 (strafe from #103; L5 reverted; pr-70d's L7 to L10 not in it), ref `race-70c-main`, 16 lanes of one bot, cap 48,000, goal race: races 47442685135 (3), 47447766759 (1), 47450375835 (2), 47453569963 (2), 47456642953 (2), 47461799090 (2), 47464176222 (2), 47466741596 (1), 47471737625 (1). Run with 3 runners at a time, so as nine races, not two.
- **Baseline:** 9e1cfa0, the same snapshot and cap: races 46108868213 (15) and 46110034183 (7), 22 bots (named at the top of this file).

| | strafe (main b3dba176), 16 | 9e1cfa0, 22 |
|---|---|---|
| knock and charge deaths (`death.fell.assist` or `death.attack.mob` by the dragon) | **3 (19%)** | **6 (27%)**: fell 5, mob 1 |
| wins (stage win) | 4 (25%) | 7 (32%) |
| breath deaths (`indirectMagic`) | 4 | 6 |
| other ends | cap 3, no-progress 2 | cap 2, drowned 1 |
| dragon mob blows per 10,000 fight ticks | 3.04 (122) | 2.76 (147) |
| knock and charge dodges | 1,415 | 2,108 |
| mob blows within 40 ticks after one | 47 (3.3 per 100) | 49 (2.3 per 100) |

- **The path fires:** 1,403 of the 1,415 knock and charge dodges carry their `strafe: knock|charge dodge to …, look held on the dragon (keys …)` note.
- **Lower, as the bar asks, but small:** 3 of 16 against 6 of 22 is not a significant difference at this size, and wins and the mob-blow rate lean the other way, also within noise. The no-progress end (20 game minutes with no progress) is race tooling newer than 9e1cfa0; its two bots were alive when cut.
- **The three deaths (all `death.fell.assist`):**
  - 47461799090 lane 0, tick 4,920: striking the head from the head stand (-9, 65, 1); the dragon took off on the bot, the knock dodge (F+L, look held) began in the same 20-tick bucket, blows 5.0 and 2.5, flung 27 up. This is L5's takeoff-at-the-fountain pattern.
  - 47466741596, tick 31,160: a charge dodge keyed R with no sprint (34 ticks of flight), struck anyway, flung off the island's edge at (86, 44, 28). A walking-pace sideways dodge (Risks: strafe costs the sprint).
  - 47471737625, tick 1,960: struck at the head stand (-7, 65, 3) in sitting-scanning ("no head stand open"), then hit again as the dragon charged from the perch, flung about 40 up; no dodge began before the blow.
- **Where main's blows fall (the next wall, not this issue's bar):** 64 of 122 mob blows came within 40 ticks of a perch walk (`dragon: go`), mostly to or from the head stand; 33 after a strafed knock dodge; by phase, 52 of the 122 fell in the takeoff phases (sitting-scanning to takeoff 22, takeoff to holding 30). Stepping off the head before the takeoff, not a faster dodge, is the lead (L5's reading, and two of the three deaths here).
- Script: a throwaway tally over the ledgers (`hit mob_attack by ender_dragon`, one per 20-tick bucket, classed by the last phase change and the last dodge note within 40 ticks).
