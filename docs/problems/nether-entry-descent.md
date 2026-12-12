# Nether entry, phase C: the descent after the kit (fx-gear, Part of #312)

Phase C is the descent from the surface stocking to the lava the cast needs. On the lean iron_kit typecraft snapshot (race-48720736143 lane 0) the capped bots of race 49007488560 reached feet y -47..-52 and then spent about 50,000 ticks without a cast.

## Wall 1: a stair over a cave floor has no walk

- Seen: rs-l00-b00 of race 49007488560 at (103, -14, 511), on a one-block roof over an open dripstone cavern (air y -16..-18, floor y -19; why probe 49019224840 at tick 50300). Every own-stairs heading ended "the walk ... failed NoPath (its floor Some(Air))", 18 times, then 16,040 ticks of tunnels. The same refusal per bot l00..l07: 18, 3, 4, 2, 1, 5, 6, 13.
- Cause in code: the stairs plan a stair over a short drop (`short_drop`, MAX_DROP 3), but the step walks to `Goal::Block` on the stair, and a cell with air under it has no route, so the stair fails StepFailed.
- Fix tried (branch issue-fx-gear-ledge e9ef8465): when that walk fails and a floor is seen within the short drop, the feet are steered straight off the edge; counted as "(N short drops onto a floor below)" in the stairs' end note. Sim test `a_stair_over_a_short_drop_is_stepped_off_onto_the_floor_below` (probe 49020436604: Done, 6 stairs, 1 dropped).

## Judged, and not proven

One after race against the before arm, same snapshot, exact, 8x1, cap 72000; the after ref race-fxledge-after 5e8a021b is the before arm's dc5854f8 plus e9ef8465 only.

| arm | run | in the Nether | first entry (run tick) | "floor Some(Air)" refusals | short drops (bots) |
|---|---|---|---|---|---|
| before | 48998613657 | 5/8 | median 48,094 | not counted | - |
| after | 49034735420 | 2/8 | 52,780 (l00) | 2 (52 in the earlier after arm 49007488560) | 14 (6 of 8 bots) |

The path fires and does what it says: the refusal it targets fell from 52 to 2 and the drops end in cut stairs. But Nether entries fell from 5/8 to 2/8, worse on its own target, so it is dropped and the branch stays unmerged. None of the six bots that did not enter stopped at a cave floor: the cap found them in stairs kept dry from water (l01), stairs up toward a log (l03), crafting a stick (l05), the bow kit's arrows (l06), own stairs down "no site over the lava sea" (l07), and a skeleton killed l04. Every bot of both arms broke its iron pickaxe between ticks 17,500 and 20,800 on the first stairs down and went back for iron, so most of the spread is upstream of phase C. The cave floor was a cause in one bot's tail, not the wall.

Both arms ran on dc5854f8, which does not hold 2e0041c1 (main's lean-gate fix, issue 167: the gate stays passed once its iron pickaxe is made; docs/problems/lean-gate.md wall 1). On that base every bot broke its iron pickaxe 2 to 6 times and went back to iron searches each time (before arm l00: broken at 18,920, 36,380, 41,520, 50,580, 62,480, about 30,000 of its 63,000 ticks after the snapshot without one). That swamps any phase C change, so the next phase C pair runs on main, not on dc5854f8.
