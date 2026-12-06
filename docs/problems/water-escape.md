# Water escape: the lift that never fires, and the dig that comes too late (issues 170, 172, 176)

Phase B bot-failure issues: #172 "Bot stops at gear: no progress in escape", #170 "Bot stops at gear: killed by drown", #176 "Bot stops at ready: killed by drown". All first seen in race 47626280828 (main `d0f47a39`, 8 lanes, 16 bots a lane, from spawn).

## The count

In race 47626280828, 28 of 128 bots ended in an escape-water task: 10 `no-progress` (24,000 ticks in escape), 11 drowned with the note "the cell over the head shut", 2 to drowned mobs, 3 at the cap, and 2 others. Water is the most common general wall.

## Needs

A bot in water under a low roof, or in water one cell deep beside a bank one cell up, gets onto the bank. A bot whose eyes are under water under a shut cell reaches air before its air runs out.

## Risks

- Digging a lid that holds water back floods the shaft (blaze wall 11): never dig one with water over it.
- Jump held at the wrong time bobs the body over a notch's lift window (issue 71).
- The drown guard runs ahead of every task: firing it earlier must not fight a task that walks a flooded route on purpose.

## Done, in world terms

The issue's own snapshots stop no more at this wall: before (main) against after (this branch), 8 or more bots an arm, the new paths counted in the ledger.

## Cause 1: the lift's two needs (issue 172, no progress)

The physics' only lift out of water (`OUT_OF_LIQUID_IMPULSE`, vanilla `travelInFluid`) fires when the body presses into a wall and its box moved 0.6 up (`BANK_PROBE`) is free of solids and of any cell holding fluid (vanilla's `containsAnyLiquid` takes whole cells, not the fluid's height). Two shapes break it. I read them from the stuck snapshots' region files:

- **Lane 0 bot 5** (typecraft, snapshot `stuck-rs-l00-b05`): feet at 37.0 to 37.2 in flowing water at (22, 37, -99), air at y 38, stone at (22, 39, -99). Banks at y 38 one cell west, floor at y 37, two cells of air over it. The lift needs feet at 37.4 or more (box clear of the water's cell 37) and at most 36.6 (box under the stone at 39). No height does both. The escape refused the banks in turn from tick 16,900 to 42,280: `no nearer in 40; refused (21, 38, -101)` and so on.
- **Lane 5 bot 2** (jungle, snapshot `stuck-rs-l05-b06`): feet at 11.04 in water at (-9, 11, 106), open air at y 12 and 13 over it, the bank at (-10, 12, 106). The roof is not the problem here. Issue 71 lets go of jump when the body presses into a wall off the ground with its eyes out. In water one cell deep the feet rest on the floor, 0.4 under the lift's height: jump held on the ground lifts the body one tick off the floor, then it is let go, and the body bobs between 37.0 and 37.2 for good.
- **Lane 4 bot 11** (cold, snapshot `stuck-rs-l04-b11`): a two-high tunnel at (-86, 14, -137), a trickle of flowing water on its floor, stone at (-86, 16, -137), the ledge a cell up. A step up needs a third cell of room over the feet's column.

Lane 0 bot 2 (a drown, #170) spent 1,300 ticks in the first shape at (-132, 16, 175) (water at y 16 and 17, andesite at y 19) before it moved into the aquifer next to it.

**Fix** (`plan::escape`):
- `under_lift`: pressing into the bank off the ground, eyes out, with the feet under the water's top less 0.6, jump stays held. Noted once an escape ("escape: swim up to the lift's height"); the report counts "rise ticks".
- `lift_lid`: stuck, with nothing else in the way, dig the lowest full cell over the feet's own column up to the target's head height. Never one with water over it. Noted "escape: lid over the lift dug at …"; the report counts "lift lids".

## Cause 2: the air rule waits, then digs at a 25-fold slowdown (issues 170, 176)

Ten of the 11 drowned bots began their last escape as "its stairs cut into water" or "trapped in water; cut stairs". The air guard (`end::Plan::drown_guard`, issue 71) fired at 99 air each time: 180 to 260 ticks after the escape began, for most of them. It then dug the cell over the eye with jump held, under water and off the ground: 25 times the dry break time. Stone with a stone pickaxe is about 300 ticks that way, against 100 ticks of air and 200 of drown hits.

**Lane 4 bot 6** (cold, read from lane 4's snapshot): its stairs at (117, 47..52, 28..30) broke into a sealed aquifer with no air over it. The guard dug (117, 49, 28) at 99 air. Air stood at (117, 49, 29), a cell south of its eye, over a water cell its body fits through.

**Fix** (`end::Plan::drown_guard`):
- Outside the End, the eyes in water under a shut cell fires the guard at once, at any air.
- Before any dig, it swims a cell sideways to a side its body fits through with air over it. Noted "air: swim to the air beside at …".
- The End's rule is unchanged: low air only (race 46103123144).

## Tests

- `plan::escape` unit tests: `a_roof_two_over_the_water_is_the_lifts_lid`, `feet_on_the_floor_of_water_a_cell_deep_are_under_the_lift`.
- `bot/tests/escape.rs`, in the sim: `water_a_cell_deep_under_a_roof_is_climbed_out_of`, `shut_over_the_eye_the_air_beside_is_swum_to`. The ordinary walker climbs out of still source water a cell deep before any trap fires, so the rise is tested on the escape itself: `plan/tests/water_escape.rs`, `flowing_water_a_cell_deep_is_risen_out_of_onto_the_bank` (water at level 3, as lane 5 bot 2 had).

## Evidence

**Tests on runners.** Probe 47645768731 ran the new sim tests on main: all three fail (drowned, still trapped, never escaped). Probe 47647302991 ran them on the fix: all pass, with the plan and bot suites. The level-3 test (`flowing_water_a_cell_deep_is_risen_out_of_onto_the_bank`) also passes on main (probe 47647305641). It proves the rise path fires and gets the bot out. It does not reproduce lane 5 bot 2's stall.

**The stuck snapshot.** Race 47648004705 (main) and race 47648007458 (fix) started 8 bots each from `stuck-rs-l00-b05`, cap 6,000. On both arms all 8 leave the water, and no escape fires. A restart clears the escape that held the bot, and the bots walk out downstream. So this snapshot does not stop on main either: it is no reproduction.

**Paired races on the issue race's own lanes.** I raced from `snapshot-stone_pickaxe` of race 47626280828's lanes 0, 5 and 4, just before the iron search that cut into water. Each arm had 8 bots a world, cap 36,000, goal race.

| world | main run | fix run | drowned (main / fix) | "escape still trapped" reports | gear |
|---|---|---|---|---|---|
| typecraft | 47649297392 | 47649300142 | 1 / 0 | 1 / 0 | 3 / 3 |
| jungle | 47649302868 | 47653639244 | 1 / 0 | 8 / 0 | 5 / 2 |
| cold | 47653647616 | 47653656184 | 0 / 1 | 1 / 0 | 2 / 2 |
| **pooled, 24 a side** | | | **2 / 1** | **10 / 0** | **10 / 7** |

- **The new paths fired** on the fix arm: "swim up to the lift's height" 41 times, "lid over the lift dug" 4, "swim to the air beside" 23.
- **No escape ran 2,400 ticks** on the fix arm, against 10 such reports on main. Neither arm had a no-progress ending in escape.
- **The jungle gear drop (5 to 2)** is in bots where no new path fired. Jungle bots 2, 3, 6 and 7 never ran the guard and never noted a rise or a lid. Their code paths are main's, so the drop is the world's chance (two mob deaths and a skeleton among them), not this change.

**The next wall** (cold, fix arm, bot 2): the guard, early at full air, dug up through a column of water, at (4, 16, 9), then (4, 18, 9), then (4, 19, 9). Each dig opened onto more water, and the bot drowned digging under water off the ground. Main's guard digs the same way, only at 99 air. The fix for this belongs in the guard: a way back down the stairs the bot came by, or a seal, instead of a dig into water. It is not done here.
