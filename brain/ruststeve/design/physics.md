---
title: Physics
description: How ruststeve moves its own body - a bit-exact port of clojurecraft's physics step (collision, step-up, gravity and drag, fluids, fall distance), the world's solid and fluid oracles, when the world steps it, and the movement packets it sends as vanilla does.
type: reference
tags: [physics, movement, collision, water, packets, core]
aliases: [water physics, swim up, water_height, water_pace_factor, config/swim.toml, physics crate, step, Body, Controls, strafe, back key, sprint, sprint_allowed, step_fed, move_player_pos_rot, movement packets, differential test, server corrections]
status: verified
lastUpdated: 2026-12-02
verifiedAgainst: ruststeve@4c0b0a1b clojurecraft@be85a92
sourceRefs:
  - "ruststeve:crates/physics/src/lib.rs#pub fn step(solid: &impl Solid, fluid: &impl FluidAt, body: &Body, controls: &Controls) -> Body {"
  - "ruststeve:crates/physics/src/lib.rs#pub fn sprint_allowed(body: &Body, food: Option<i32>, controls: &Controls) -> bool {"
  - "ruststeve:crates/physics/src/lib.rs#pub fn input_vector(controls: &Controls) -> (f64, f64) {"
  - "ruststeve:crates/physics/src/lib.rs#pub fn land_tick(solid: &impl Solid, pos: Vec3, [vx, vy, vz]: Vec3) -> (Vec3, Vec3, bool, bool) {"
  - "ruststeve:crates/physics/tests/differential.rs#fn every_tick_equals_clojurecraft() {"
  - "ruststeve:crates/physics/src/lib.rs#pub fn water_height(fluid: &impl FluidAt, pos: Vec3) -> f64 {"
  - "ruststeve:crates/physics/tests/swim_config.rs#fn the_constants_are_config_swim_toml() {"
  - "ruststeve:config/swim.toml#jump_threshold = 0.4"
  - "ruststeve:crates/world/src/lib.rs#pub fn solid(&self, x: i32, y: i32, z: i32) -> Option<f64> {"
  - "ruststeve:crates/world/src/lib.rs#fn tick(&mut self) -> Vec<Effect> {"
  - "ruststeve:crates/bot/src/lib.rs#pub fn walk_controls(tick: u64) -> physics::Controls {"
  - "clojurecraft:src/clojurecraft/physics.clj#siblings' ports of the client): no buoyancy to speak of, a swim-up of 0.04 a tick while jumping,"
related:
  - "[[ruststeve/design/_moc|Design]]"
  - "[[cc-physics]]"
  - "[[mc-water]]"
  - "[[world-value]]"
  - "[[recordings]]"
  - "[[sprint]]"
  - "[[inertia-before-the-move]]"
  - "[[strafe]]"
---

# Physics

The server does not move the player: the client simulates its own movement each tick and reports where it is. The `physics` crate (core, no I/O) is clojurecraft's `physics.clj` in Rust ([[cc-physics]]), function for function and constant for constant.

## How it works
- `step(solid, fluid, &Body, &Controls) -> Body` is pure. `Body` holds position, velocity, on-ground, against-a-wall, jump cooldown, fall distance and the in-water, in-lava and eye-in-water flags; `Controls` are forward, back, left, right, jump, sneak, yaw, an optional pitch and the sprint wish. `step_on` is `step` with a third oracle (below), and `step_fed` is `step_on` with the food (the world calls it); `step` treats every block as plain.
- The world is read through two oracles, as in clojurecraft. `World::solid` is a full cube (1.0), a flat box's top (a carpet's 0.0625, from the generated collision table, [[datagen]]) or nothing; **an unloaded cell is a full cube**, so the body never falls out of the world. `World::fluid` is water or lava with its level (the state's offset from the block's first state).
- **A third oracle, the surface** (issue 16): `World::surface` gives each block's speed and jump factors from the generated table (`data::generated::movement`, [[datagen]]: soul sand 0.4; honey 0.4 and a jump of 0.5) and whether it is water or a bubble column. After each move the horizontal velocity is multiplied by the speed factor of the block the feet are in (a body on soul sand stands inside its cell), or, when that is 1, of the block 0.500001 under the body in the column of its supporting block (`Entity.getBlockSpeedFactor`); water at the feet asks no further. A walk on soul sand settles at 0.098 / (1 - 0.4 × 0.546) a tick, 2.51 blocks a second against 4.32. Friction (ice 0.98, slime 0.8) is in the table and not applied: every block is 0.6. `physics::pace_factor(speed_factor)` is a steady walk's share of the plain pace, `(1 - inertia) / (1 - factor × inertia)` (0.581 on soul sand and honey), for a route's cost.
- **Sneaking** (issue 16): the input is scaled by the `sneaking_speed` attribute (0.3: 1.30 blocks a second) and the move is backed off an edge in steps of 0.05 while nothing is within a step's height (0.6) under the moved box (`Player.maybeBackOffFromEdge`); the velocity is kept. In a liquid sneak also sinks, as before.
- **Back and strafe** (issue 70, [[strafe]]): the input is the client's, in the jar's order (`physics::input_vector`): the key vector `(left − right, forward − back)` normalised, ×0.98, ×0.3 sneaking, stretched to the unit square (a diagonal walk is of length 1: 4.405 b/s against 4.317), then turned by the yaw in `step_fed` and normalised there when over 1. Forward or back alone keeps the old expression, so a forward-only body is bit for bit what it was.
- **Water** (issue 71, [[mc-water]]; every number in `config/swim.toml`, read from the 26.1.2 jar, probe 46823358099, held equal by `tests/swim_config.rs`): a body is in water by any touch of its box deflated by 0.001 (`Entity.getFluidInteractionBox`), not clojurecraft's 0.4-high contraction (the 1.12 rule). With jump held, `water_height` (how far up the box the water reaches) decides: in water off the ground or deeper than 0.4 the body swims up `0.03999999910593033` a tick (`jumpInLiquid`); on the ground, or in water no deeper than 0.4, it jumps from the ground (`LivingEntity.aiStep`). In water the acceleration is `0.02f` and the drag `0.8f` on every axis, gravity 0.005, then the bank's lift (0.3 pressing into a bank whose box 0.6 up is free); sneaking sinks only in water. Lava keeps clojurecraft's values. `physics::water_pace_factor` is a steady walk or swim in water against the plain walk, 0.454 (1.96 blocks a second), a route's cost per cell in water its inverse ([[pathfinding]]).
- **Sprinting** (issue 56): `Controls.sprint` is the wish; `physics::sprint_allowed(body, food, controls)` is the client's rule (`LocalPlayer.aiStep`; the numbers are [[sprint]]'s `config/sprint.toml`, mirrored as constants and held equal by the test `the_constants_are_config_sprint_toml`): a forward impulse (forward held and back not, a strafe key or none: `physics::forward_impulse`, issue 70), food over 6 (`None`, unknown, counts as enough), no horizontal collision last tick unless a minor one (the move still within 8° of the input turned by the yaw, `isHorizontalCollisionMinor`; with no strafe key that is the facing, kept as `Body.minor_horizontal_collision`), not in water, and for a start no sneak (a sprint held into a crouch keeps going, at the sneak's input). One change from vanilla: letting the wish go stops the sprint, where a client's flag holds until a stop rule; the server checks neither. `step_fed(…, food)` decides it before it moves and leaves it in `Body.sprinting`; `step_on` is `step_fed` with no food, for predictions. Sprinting, the ground acceleration is ×1.3 (the `movement_speed` modifier, 0.3 multiplied-total: 5.612 blocks a second), the air's is 0.026 (`Player.getFlyingSpeed`), and a jump is pushed 0.2 along the yaw (`LivingEntity.jumpFromGround`). Food is a parameter, not a field: physics never changes it, and the world, which holds it, passes it each tick.
- **The keys** (issue 16): on each tick the world sends `player_input` (one byte: forward 1, backward 2, left 4, right 8, jump 16, shift 32, sprint 64: the sprint key held; the server reads only shift) when the pressed keys differ from the last sent, before the movement packet, as `LocalPlayer.tick` does; a respawn forgets what was sent. A server learns the bot sneaks only from this: magma spares a sneaking player and its pose crouches.
- **The sprint report** (issue 56): the world steps the body with `step_fed` and the food it holds (`Player.food`, from `set_health`; `None` before the first, which lets a sprint go on), so hunger stops a sprint as it does a client's. After the step and before the movement packet, `report_sprint` sends `player_command` START_SPRINTING or STOP_SPRINTING when `Body.sprinting` differs from `sent_sprinting` (`LocalPlayer.sendPosition`'s `sendIsSprintingIfNeeded`); unlike the keys it is kept across a respawn, so a portal's kept server flag gets its STOP. Each report is a ledger `Sprint` fact ([[observe-first]]).
- **When it runs**: on every `Event::Tick`, once a teleport has placed the body and its column is loaded. A teleport places the body and zeroes its velocity; a dimension change clears it, and so does `Act::Respawn` after a death (the body waits for the server's next position).
- **What it sends** (clojurecraft's `movement-packets`): `move_player_pos_rot` when the position or look changed, otherwise `move_player_status_only` every 20 ticks. Flags: bit 0 on the ground, bit 1 against a wall.
- **What to press** arrives as `Event::Controls`, recorded like every event ([[recordings]]), so `replay verify` covers physics. Today `bot --walk square` sends a scripted staircase walk; the planner replaces it (issue 09).

## Evidence
- **Differential test** (`crates/physics/tests/differential.rs`): 13 scenarios (flat walk, wall, jump onto a block, carpet, ledge fall, still water, swim up, bank impulse, lava, sneak in water, turning, jump cooldown), 752 ticks, compared with clojurecraft's own `step` run once outside this repository. **Every field is bit-equal**, including the yaw's `sin`/`cos`, except where the two inertia rules part ([[inertia-before-the-move]]): the chain is bit-equal on the 6 scenarios that never part and up to the first parting on the 7 listed in `DIVERGING`, and each tick stepped once from clojurecraft's own state (`every_step_from_clojurecraft_state_agrees`) is bit-equal but for the horizontal velocity of a parting tick, which is clojurecraft's times the ratio of the inertias. Since issue 71 the 5 scenarios with water (`VANILLA_WATER`) are left out by design: the water follows the jar, not clojurecraft, and `tests/swim_config.rs` checks it against the jar's rules; `DIVERGING` lists 6.
- **Live**: a 30 s staircase walk on a local 26.1.2 server: 34.5 blocks from the start, **0 server corrections** (teleports after the first), `replay verify` 0 mismatches over 5,858 events.

## Gotchas
- **No ground, still the status**: a body whose column is not loaded runs no physics but still sends `move_player_status_only` once a second; the server re-centres a player's chunks only on a reported move, so a teleport far from the loaded columns otherwise deadlocks (found by the parity table, [[parity-table]]). A look asked for (`Controls.pitch` set) still goes out there as `move_player_pos_rot` when it changed (issue 20e): the server judges an enderman's stare by the look it holds, which after a teleport into the End is the one it set until a look packet comes (race 45913296602 lane 1: angered on tick 60 of the arrival).
- **Inertia before the move** (issue 56, [[inertia-before-the-move]]): on land a tick keeps the ground's 0.546 of its horizontal velocity when the body stood on the ground before it moved, else the air's 0.91 (`LivingEntity.travelInAir` reads `onGround()` before the move). clojurecraft read it after the move, so a jump's take-off kept 0.91 and its landing 0.546: a sprint-jump ran at 8.756 blocks a second against vanilla's 7.127.
- **Vanilla's collision tolerance** (`physics::COLLISION_EPSILON`, 1e-7, from `VoxelShape.collideX`): a face within 1e-7 of the box's own counts as ahead, and the other axes must overlap by more than 1e-7. clojurecraft's port had none, so a box whose edge rounded a hair past a face (-2.3 + 0.3 = -1.9999999999999998) walked into the block and the server corrected it; the server model's 1,000 generated worlds found it ([[server-model]]). The differential against clojurecraft stays bit-equal: its scenarios never sit on that edge.
- A server correction is a `player_position` after the first: the server's verdict that the client moved wrongly. Counting them is the live test.
- The world uses the controls' yaw for the look it sends; the pitch is the controls' when set (kept as the player's pitch from then on, and sent with `use_item` too), else the server's.
- The walk can die on a normal-difficulty night (no survival yet, issue 12): `xtask server --difficulty peaceful` gives a quiet local server.

## Limits
- The body stays 1.8 high and its eye at 1.62 while sneaking (a server's crouching player is 1.5 high with the eye at 1.27); the first sneaking tick is not at full input as a client's is; the supporting block's second try (the box moved back by the last move) is not made. `docs/problems/client-parity.md` has the read.
- Collision shapes are default-state only: a slab or stair in another state collides as its default shape, as in clojurecraft. Routes avoid them.
- Swimming (the swim pose an underwater sprint enters, its 0.6-high box, its pitch-led lift and water inertia 0.9; `config/swim.toml` [swim] has its numbers) and water's currents (`applyCurrentTo`, 0.014) are not modelled, so the body never sprints in water: the conservative half of vanilla's rule. Blindness (which stops a sprint) and using an item (which refuses a start) are not read.

## Issue 14a
- `Controls.pitch` (`Option<f32>`, `#[serde(default)]`): the look sent with the move when set, for a bucket used along it ([[buckets-and-fluids]]). The physics step ignores it.

## Issue 72: climbing (docs/problems/climb.md, config/climb.toml)
- `Solid` is a trait whose `boxes_at` gives a block's boxes (a closure still gives its one box); `Shaped { solid, surface }` gives a ladder its 3/16 box against its wall by `facing` (`ladder_box`), and `step_fed` collides through it. `Surface.climb` is `Climb::Ladder(Facing)`, `Vine` (weeping, twisting, cave vines too) or `Scaffolding` (`Climb::of` by registry name, `BlockTags.CLIMBABLE`).
- With a climbable at the feet's cell and no liquid, before the move the horizontal velocity is clamped to ±`CLIMB_CLAMP` (0.15000000596046448) and the fall to it, and sneaking (not in scaffolding) holds: a fall becomes 0 (`handleOnClimbable`). After the move, pressing into something or jump sets vy to `CLIMB_SPEED` 0.2 (in water only pressing; never in lava). A climb resets the fall distance.
- Scaffolding (72b, `ScaffoldingBlock.getCollisionShape`): `Shaped` carries the body's feet before the move and the shift key (`feet`, `descending`); scaffolding is a floor (a full box, `top` 1.0) only with the feet over its top (less `ABOVE_EPS` 1.0e-5) and no shift, else nothing: a body inside climbs it, and sneaking it sinks through at 0.15 a tick (no hold in scaffolding). The unstable bottom (`distance` over 0 and `bottom`) is not modelled. Parity 47054838104: `p05-scaffold-up`, `-stand`, `-down` match.

## Issue 73: boats (docs/problems/boats.md, config/boat.toml)
- `physics::boat::tick` is `AbstractBoat.tick` of the 26.1.2 jar for a boat the player controls: the status (in water, under still or flowing water, on land, in air), `floatBoat`'s drag, gravity and lift, `controlBoat`'s turn and push, then the hull's move (1.375 by 0.5625, vertical first, then the longer horizontal axis, no step). Forward in water is 0.4 blocks a tick at the limit. Not modelled: the push of flowing water.

## See also
- [[cc-physics]] - the original.
- [[mc-water]] - what the fluid rules mean for a bot.
