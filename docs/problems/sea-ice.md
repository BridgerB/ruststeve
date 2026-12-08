# Sea ice (#176, #170): the drowning guard takes ice for open water

Owner: fx-stall. Signatures `ready|drowned` (bot-failure #176) and `gear|drowned` (#170), band:water.

## Needs

From gear onward the bot cuts stairs up to the open sky. In a cold biome the stairs can break into a frozen sea or lake from below, and the escape and the drowning guard (`end::Plan::drown_guard`) have to bring the bot out to air.

## Risks

The route classifier (`path::classify`) calls ice awkward (slippery), and counts it solid only when the bot stands on it (`Cells::ice`). The guard reads shut and open cells through `end::solid`, which is the route class. So under sea ice the cell over the eye is not shut. The guard never fires early (`roofed_now`), and at low air it has nothing to dig (`roofed` false) and no route to air (`air_straight_up` takes the ice for open). It falls through to "up, pressing into a side" and swims the body into the ice. With the head against ice at y 62, the feet rest at 60.2. The eye at 61.82 sits under a source block's fill line (61.89), so the eyes never come out, and the bot drowns.

## Last recorded failure

Race 47744845996 lane 1 bot 6 (beached-wreck): it dug up out of the water from y 55 at 38880, rose to (95, 60.2, 34), and drowned at 39320. The guard noted "head out of the water at (95, 61, 34)" at 99 air and nothing after. `why --at 39250` (probe 47938627409): ice at y 62 over water from y 61 down; air over the ice; the shore a grass block at (94, 61, 34). Race 47819125662 lane 4 bot 11 (cold, snowy taiga) died the same way at (-133, 60.2, -475), and #170's lane 1 bot 0 at (188, 60.2, 104).

## Done (in world terms)

Under ice, the guard digs the ice over the head (noted "air: dig up out of the water at … (the cell over the head shut: Some(Ice))"). Broken over water, the ice turns to water, the column opens to air, and the bot comes up. No bot drowns under ice from the #176 snapshot.

## Fix

`crates/plan/src/end.rs` `solid`: ice, packed ice, blue ice and frosted ice are full blocks to the guard and the End code (where none stands). The dig note names the block. Test `crates/plan/tests/swim.rs` `under_sea_ice_the_guard_digs_the_ice_over_the_head` (the grid's shape at y 55 to 62): on main the guard notes only "head out of the water"; with the fix it digs (8, 62, 8).
