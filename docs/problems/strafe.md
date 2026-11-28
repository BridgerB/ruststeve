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
**Status: rows written, not yet run.** Five rows in `config/moments.toml` after the p02 sprint rows, on landing 2 at 50 east of the centre, each 12 from the next (the nearest other row, `e03-strike`, ends at 42 east). Each is laid in its own sealed stone box: floor, roof and four walls first, then the air inside, so the bot is never buried for a tick and no water, sand or slope gets in whatever the captured surface is. All five run 40 ticks with `position_tolerance = 0.25`, like the p02 rows. The server never checks a move's speed, so where the body ends is the only check that the input vector is right.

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

## Walls (lead)

### L3: a never-fight retreat that never gains distance (race 46157448809, lane 0, on 08655391)

- **b12, a death.** At tick 28620 the ledger has "Creeper 3147 at 1.2: away steps, never struck (yaw 22)" and the fuse at 1. At 28660 the defend ends in "Death { killer: death.attack.explosion.player creeper }", at 20 hp. It had stood still for 1300 + 1200 + 1120 ticks before that, each stretch ending "defend stalled (no progress for 1200 ticks)" with Retreat chosen again and "sprint refused, wall". The bot was in its own smelting pocket, around (61, 19, -55), with the furnace at (60, 20, -55). Truth puts the creeper at (62.5, 22, -50.8), at the dead end of the bot's one-wide tunnel at x 62. The bot's own stairs ran south and down from the pocket, (62, 19, -56) to (62, 11, -62), every step away from the creeper. Yet the defend's flee built a plain `Goal::Away`, found no route, and went straight into a wall (probes 46195366530 and 46196194530). `Goal::AwayOpen` is used only by the retreat loop's walk-out, which never ran here: b12 has 0 "retreat loop" notes, because the creeper cut a smelt.
- **b13, a flip-flop.** In a replan from tick 5600 on 8536330b, the retreat path changes 9 times in 82 ticks. "Away steps" comes at 6.0 or closer and "routed" above it: `NEVER_CLOSE` = 6.0 (defend.rs) is one line used both ways. `away_step` drops the route, so each crossing builds a new one of 23 to 25 steps. The creeper stays 5.9 to 8.0 away, and the bot gains about 2.5 blocks.
- **Cause (b13, from the code; the replan notes fit it):** the switch between a route and away steps has no hysteresis.
- **Not yet confirmed (b12):** why `Goal::Away` rejects the stairs. The first step down is a 2-block drop at (62, 19, -56). A replan with `--route 62,12,-62` will say.
- **Fix in hand (70-parity, in defend.rs's granted strafe blocks):**
  - Hold a route until it ends or fails, and switch to away steps only under a lower line, kept in goals.toml.
  - The defend's flee tries `Goal::AwayOpen` and falls back to `Goal::Away` with a note.
  - Fix path.rs as well if the replan shows the stairs rejected.
- **Done when:** in a replan of b12 at 28600, the bot takes the stairs. In a replan of b13 at 5600, the route holds. Then a short race from the nearest snapshot counts the new notes and the deaths to creepers.
