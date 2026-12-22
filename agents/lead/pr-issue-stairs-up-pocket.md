fix(plan): stairs dig a fallen block out of the feet's cell

Part of #535

## What changed

- A staircase digs a falling block (gravel, sand) out of the cell the body's feet are in before it cuts or walks a stair (`stairs::fallen_at_feet`, in the `Cut` stage). Behind `config/goals.toml` `[survival]` `stairs_feet_dig = true`; the planner sets it on the task each step. The stairs' end line counts it: "(n fallen blocks dug at the feet)".
- A refused stair step now names the room it had: the block kinds under the feet, at the feet, the head, over the head and at the step, with the body's position. Before, the refusal named only the step's floor.
- Case `173-surface-explore` is marked `passes` again.

This is the second of the two regressions #535 stated when it switched the gate on.

## Evidence

- The cause, read from the case with the gate on (probe run 51023954834, the refusal with the room named): "the walk from (135, 38, 312) onto (135, 39, 311) failed NoPath (its floor Some(Andesite); body at [135.50, 38.0, 312.65]; under the feet Some(Cobblestone), feet Some(Gravel), head Some(Air), over the head Some(Air), step feet Some(Air), step head Some(Air))". Stairs up for water were cut under gravel; it fell into the feet's cell; "escape-wall" dug the eyes' cell (135, 39, 312) only. No walk begins from inside a block, so every stair up and every relocate from there failed the same way (25 such lines) to the no-progress stop at 13,340.
- With the rule (probe run 51028623720 on be0b2771): "cut 6 stairs (69 chained) (1 fallen blocks dug at the feet)" at 8,860, and the case ends "Passed { at: 11940, why: alive and moving 6000 ticks past the stop }".
- Unit tests `crates/plan/tests/stairs_feet.rs` on a hand-built pocket: the block at the feet is dug first with the switch on; with it off the stair is as before; open feet, feet on top of gravel and stone at the feet are not dug.
- Full CI on the head 7a91f4e6: run 51042021343, success.

## Not verified

- No race has counted "fallen blocks dug at the feet" yet: the evidence is the one recorded case. The pocket is older than the gate (the gate only changed the order that led the bot into it), so the count in the next race from main says how common it is.
- What the gate changed in this case is the order: the armour row took the bot under ground before it held a water bucket. That order is not changed here.
