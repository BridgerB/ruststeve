fix(plan): a level tunnel out from under a lake after a boxed dig down

Part of #535

## What changed

Behind `config/goals.toml` `[survival]` `boxed_tunnels = 3` (0 turns it off):

- The boxed dig down (#197: one cell under the feet after 4 stairs failed Boxed) also takes a floor the bot laid itself, cobblestone or cobbled deepslate (`shaft_cell_ok_laid`).
- When that dig down happens within `WATER_CUT_NEAR` of a water cut, the next 3 stairs toward the target are dry level tunnels (6 steps each) instead of the stair up, each noted "boxed under water: a level tunnel first" (`Plan::dig_toward`, `Plan.boxed_tunnels_left`). One cell lower there is rock over the cut.

## Why

Among the 44 bots of the three-arm armour race and arm D, two idled to the no-progress stop under a lake, and nothing in the planner moves the feet out from under the water:

- Run 51057100390 rs-l03-b00 (gear; at (-28, 53, -135), a log at y 63): "stairs kept dry toward" the log failed "Boxed ... water beside" 428 times. The dig down fired 9 times from 29,460 to 31,660 ("shaft cell 8 of 8"), each shaft climbed out of into the same box, and from there it idled to 56,440.
- Run 51029833364 rs-l00-b00 (iron kit; at (-362, 30, -619), water at y 32 on every side): Boxed 235 times, standing on cobblestone it had laid, so the dig down (plain rock only) never fired; idle to 68,540.

A dry stair that is refused on every heading takes its level steps through its own open corridor and fails from the same cell again.

## Evidence

- Probe run 51104221238 on d205e3ff (the same code; the head adds the brain note): clippy on plan and world and the plan tests, with `crates/plan/tests/water_box.rs` on a hand-built lake (water two cells over the feet: a dry stair up and a dry level step are Boxed on every heading; one cell lower the dry level tunnel is cut; the shaft takes cobblestone only with the switch): success.
- Full CI on the head 52f5b16c: run 51112925633, success.

## Not verified

- No race has fired "boxed under water: a level tunnel first"; its count beside the "stairs failed: Boxed" endings in the next race that has it is the evidence. The planner's part (the tunnels owed after the dig down) has no unit test of its own: the tests cover the stairs' geometry and the shaft rule.
- 3 tunnels (18 blocks) is a first bound, not a measurement: a wider lake takes another dig down and three more, a cell deeper each time.
- A third bot at the cap in a dry stair (run 51017267567 rs-l00-b00) is not this: its last pickaxe broke at 95,480 at depth and it cut 6 stairs in 2,800 ticks by hand toward a log to the cap.
