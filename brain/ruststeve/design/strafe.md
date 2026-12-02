---
title: Strafe
description: How a 26.1.2 client moves backward, sideways and on a diagonal, read from the client jar (issue 70) - the key vector and its normalising, the 0.98 and sneak scales, the square-movement map that makes a diagonal walk of length 1, the yaw turn, the forward impulse a sprint needs, and the minor collision read along the input; and how physics, the world's key report and the sim follow it.
type: reference
tags: [physics, movement, strafe, sprint, packets, jar]
aliases: [strafe, back key, left key, right key, input vector, input_vector, modifyInput, modifyInputSpeedForSquareMovement, distanceToUnitSquare, hasForwardImpulse, config/strafe.toml]
status: verified
lastUpdated: 2026-11-28
verifiedAgainst: ruststeve@499398e4
sourceRefs:
  - "ruststeve:crates/physics/src/lib.rs#pub fn input_vector(controls: &Controls) -> (f64, f64) {"
  - "ruststeve:crates/physics/src/lib.rs#pub fn forward_impulse(controls: &Controls) -> bool {"
  - "ruststeve:crates/physics/src/lib.rs#pub fn minor_collision(yaw: f64, (strafe, input): (f64, f64), (dx, dz): (f64, f64)) -> bool {"
  - "ruststeve:config/strafe.toml#input_scale = 0.98"
  - "ruststeve:config/strafe.toml#forward_impulse_min = 1.0e-5"
  - "ruststeve:config/strafe.toml#diagonal_walk = 4.405"
  - "ruststeve:crates/world/src/lib.rs#pub fn input_flags(controls: &Controls) -> u8 {"
  - "ruststeve:crates/protocol/src/packets.rs#pub const INPUT_BACKWARD: u8 = 2;"
related:
  - "[[ruststeve/design/_moc|Design]]"
  - "[[physics]]"
  - "[[sprint]]"
---

# Strafe

Every number is in `config/strafe.toml`, each with the class and method it came from (probe 46183736540: `javap -c -p -constants` of the 26.1.2 client jar, which carries the server's classes too). This note is the prose; the findings and what the bot does with them are `docs/problems/strafe.md`.

## The input, in the jar's order
1. **The keys** (`KeyboardInput.tick`): forward is `calculateImpulse(forward, back)` and strafe `calculateImpulse(left, right)`, each +1, -1, or 0 when both or neither are held. The move vector is `Vec2(strafe, forward).normalized()`, so a diagonal's parts are each 0.7071. Left is +x of the input (`xxa`), forward +z (`zza`).
2. **The scales** (`LocalPlayer.modifyInput`, called from `applyInput`, which overrides `LivingEntity.applyInput`'s own 0.98): no keys stays zero; else ×0.98, ×the item's `itemUseSpeedMultiplier` while using an item (not modelled: the bot moves without one), ×`sneaking_speed` (0.3) while crouching.
3. **The square map** (`modifyInputSpeedForSquareMovement`, `distanceToUnitSquare`): the length is multiplied by `√(1 + (minor / major)²)` and capped at 1, along the same direction. On an axis the factor is 1, so a single key comes out as it went in: 0.98, or 0.294 sneaking. On a diagonal the factor is √2: a walk's 0.98 becomes 1 (capped), so **a diagonal walk is 4.405 b/s against 4.317 straight**; a sneak's 0.294 becomes 0.4158, so **each part of a diagonal sneak is the straight sneak's 0.294**. Movement fills the square, not the circle.
4. **The turn** (`Entity.moveRelative`, `getInputVector`): the input `(xxa, 0, zza)`, nothing under 1.0E-7 squared, normalised when over 1, ×the acceleration, then turned by the yaw: `(x·cos − z·sin, z·cos + x·sin)`. Facing south (yaw 0), left is east; facing west (yaw 90), left is south.

## The sprint
- **Only with a forward impulse** (`ClientInput.hasForwardImpulse`: the normalised key vector's forward part over 1.0E-5). Forward held and back not, with or without a strafe key: a forward diagonal starts and keeps a sprint (5.727 b/s); a pure strafe, a back-off, or forward with back never does, and letting forward go for a strafe stops a running sprint on that tick (`shouldStopRunSprinting`). See [[sprint]] for the rest of the rule.
- **The minor collision is read along the input** (`isHorizontalCollisionMinor` reads `xxa` and `zza`): a forward diagonal brushing a wall within 8° of its input keeps the sprint even when the facing is 40° from the wall, and one 20° into it loses it.
- The sprint-jump's push stays along the yaw (`LivingEntity.jumpFromGround`), whatever the keys.

## In ruststeve
- `physics::Controls` has `back`, `left` and `right` beside `forward` (`#[serde(default)]`, so old recordings read as forward-only). `physics::input_vector` is steps 1 to 3; `step_fed` does step 4. Forward or back alone keeps the walk's old expression, so **a forward-only body moves bit for bit as before** (the clojurecraft differential's `DIVERGING` list did not grow). The square map on an axis is the identity, kept exact rather than computed through `1 / len` and back.
- `physics::forward_impulse` is the sprint's key rule; `sprint_allowed` reads it instead of `forward`.
- `physics::minor_collision(yaw, (strafe, forward), move)` turns the whole input; with no strafe it is the old facing rule, bit for bit.
- **The key report**: `World::input_flags` sets backward 2, left 4 and right 8 beside forward 1, jump 16, shift 32 and sprint 64, sent in `player_input` when they change, as before.
- **The server** keeps the input (`setLastClientInput`) and reads only shift (`handlePlayerInput`): nothing moves by the strafe flags on the server, and the sim's `PlayerInput` arm reads only shift, as the jar does. The server never checks a move's speed ([[sprint]]), so the parity rows are the only check of the body.
- The planner's use (looking one way while moving another) is `plan::moves` and the walk's look, issue 70's planner part.

## Evidence
- Unit tests in `crates/physics/src/lib.rs`: back, left and right at 4.317 b/s, turned at yaw 90; a diagonal at 4.405 (3.115 each axis) and its sneak at 1.295 each axis; a strafe into a wall stops at the wall; no sprint without forward, a forward diagonal sprint at 5.727, a sprint stopped when forward goes; a minor collision read along the input. `crates/physics/tests/strafe_config.rs` holds the constants and the derived paces equal to `config/strafe.toml`.
- Not yet: the parity rows against a real server (`p03-*`, issue 70's parity part).
