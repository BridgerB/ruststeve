# Swimming (issue 71)

## Needs
- A bot that ends up in water gets on: it wades shallow water at water's pace, swims across deep water with its head out, climbs out onto a bank, and never drowns.
- The physics in water is the 26.1.2 client's, read from the jar, so the bot is never faster than a player in water and its predictions are its real motion.

## Risks
- Drowning: the eyes under water lose a breath a tick (300 full), and at -20 the player takes 2 (`drown`). A bot that sits in a pit, a flooded stair or its own clutch water dies there (race 46045482138 lane 5 in the End: 8 drown hits in 140 ticks, idle, dead at 34,900).
- Stranded: the route planner had no node in water ("the feet cell is water"), so every walk from spread water failed `NoPath` (frontier race 45954274931 lanes 2 and 3, `docs/problems/end-dragon.md` wall 33).
- A wrong water model is a quiet cheat: clojurecraft's 1.12 rule left a body at the surface on air's drag (0.91) for part of each bob, faster than water allows.

## Done (in world terms)
- Parity rows agree with a real server: swim up in a 3-deep pool, swim across 10 blocks, walk out of 1-deep water, a swim with the eyes under losing air; the table stays at "all but 2".
- Unit tests: a route starts in shallow water; a bot in a 2-deep pit with its air running out surfaces.
- No `drown` death in a frontier race from `crystals` and in the iron-kit race (`start=stone`, `goal=iron-kit`), each pooled over two 8-lane races.

## Measured (probe 46823358099, `javap -c -p -constants` of the 26.1.2 client jar)
Every number is in `config/swim.toml` with the class and method it was read from.
- **In water is any touch.** `Entity.getFluidInteractionBox` is the box deflated by 0.001; `isInWater()` is whether it touches water. clojurecraft (and so the physics until now) asked with the box contracted 0.401 from the top and the bottom: the 1.12 rule.
- **Jump held** (`LivingEntity.aiStep`): with water's height up the box `h`, in water and (off the ground or `h` over 0.4) swims up, `+0.03999999910593033` (`jumpInLiquid`); else, on the ground or in water no deeper than 0.4, a ground jump (`jumpFromGround`). So on the floor of 1-deep source water (8/9 of the block, 0.888 up the box) jump swims, and only thin flowing water allows a ground jump.
- **Travel in water** (`travelInWater`): acceleration `0.02f`; drag `0.8f` on every axis (`0.9f` sprinting, `0.96f` with dolphin's grace; depth strider blends toward the ground's); then gravity `0.08 / 16`; then the bank's lift, 0.3 when pressing into a bank whose box 0.6 up is free (`jumpOutOfFluid`).
- **The swim** (not modelled): sprinting under water swims (`Entity.updateSwimming`), the box 0.6 high, the look's pitch lifting or sinking (`Player.travel`: 0.06, 0.085 looking down past -0.2); a sprint is refused in shallow water (`LocalPlayer.isSprintingPossible`) and may start under water.

## What changed
- `physics`: water by the jar's rules (above); lava keeps clojurecraft's values, its own question. `physics::water_pace_factor` is 0.454: a walk in water goes 1.96 blocks a second against 4.32.
- `path::Cells::wading` (every walk's cells but an overland leg that bridges a river): a 1-deep water cell over a floor with the head in air is a node (`wadeable`), a water surface over deeper water a node reached by `MoveKind::Swim` (`swimmable`); each costs water's pace, 2.2 a cell. A route starts in water, and a drop may land in water. Plain `path::plan` keeps clojurecraft's rule (liquids are walls) for the route differential.
- `walk`: jump held in water (swims up; the bank's lift does the rest), a water waypoint reached bobbing (`SWIM_REACH`). Ledger notes: "walk: route through water" (cells waded and swum) and "walk: swim up in water" (once a walk).
- The air rule: `Plan::drown_guard`, the End's guard, now holds in every dimension: the eyes in water with the air under 100, or a drown hit within 40 ticks, and the head goes out (a swim up pressing into a side whose top is open, or the cell over the head dug). Its notes are "air: head out of the water at …" and "air: dig up out of the water at …" outside the End ("end: …" in it).
- Parity: rows `p04-swim-up`, `p04-swim-across`, `p04-wade-out`, `p04-air`; the outcome class gains `air` (full, losing, out).

## Parity
- **First run** (46835062117, rows only, 9053d408): 2 of 4. `p04-swim-up` and `p04-swim-across` ended 0.2 and 0.36 apart, the real bot out of the water and the model's in: at an open surface the bob is a phase the two sides need not share. Both rows now swim under a roof one over the water, the head held against it. `p04-wade-out` agreed but never left the water on either side: with forward alone the bank's lift asks the box 0.6 up free of water too, which on the floor of 1-deep water it never is. Jump swims the box up first (the row is now `keys:fj:270`), and the escape keeps jump held on the floor of shallow water.

## Not done
- The swim pose (a sprint under water) is not modelled: the body never sprints in water, the slower and legal half.
- Currents (`applyCurrentTo`, 0.014) are not modelled: in flowing water a player is pushed and the bot is not.
- The dodges' straight press from water (`dragon.rs`, wall 33) is left as it is: they plan with plain `path::plan`.

## Last recorded failure
- Race 46045482138 lane 5 (End, drowned in a pit, fixed in the End by the drowning guard); frontier race 45954274931 lanes 2 and 3 (stranded in spread water, `NoPath`).
