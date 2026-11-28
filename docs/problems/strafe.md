# Problem: every move turns the body (issue 70, strafe and back)

**Status: the machine is in progress.** The lead wrote this file. Each worker appends its own section (measure and machine, parity, planner), and the lead keeps the walls and the races. `physics::Controls` has only forward, jump and sneak, so every dodge, retreat and fight's back-off turns the whole body to move. The End's dodges look away from the dragon to run, and a retreat turns its back on the creeper.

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

## Walls (lead)
