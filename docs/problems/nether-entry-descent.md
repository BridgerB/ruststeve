# Nether entry, phase C: the descent after the kit (fx-gear, Part of #312)

Phase C is the way from the made kit to the lava the cast needs. Wall 1 (a stair over a cave floor) was judged and dropped on issue-fx-gear-ledge (b1152630, this file there): it fired in 6 of 8 bots and no bot stopped at a cave floor.

## Wall 2: stairs to a far bank cut into the water beside the bot

- Seen: main's sprint race 49023496239 (8d962a1, 8 seeds x 14 bots, cap 72,000): 82 bots made the kit, 9 entered the Nether. From the kit to the first water bucket: median 3,700 ticks, p75 4,760, 9 bots never; 179,160 ticks on the water way before the scoop; 26 bots cut stairs into water before it. rs-l04-b06: kit at 10,380, 16 cuts at 6 banks, its bucket filled at 17,800. rs-l02-b02: kit at 9,720, 4 cuts on one bank at 13,260 to 13,500, filled at 17,560.
- Read (`why` with the source split, probe 49052189227): rs-l02-b02 at 13,120 and 13,260 stood among 132 water sources (radius 8, y 33 to 44; 0 to 3 flowing), rs-l04-b06 at 12,220 and 12,360 among 506 (0 to 5 flowing). Memory kept 0 water sources within 24 in all four.
- Cause: `memory::SeenSource::check` keeps water only with air straight over it (issue 14b: cave water under a ceiling is the aquifer trap). The cave water is never on record, `Plan::scoop` finds no source within 24, and cuts stairs up to a far surface bank through the same water, again and again.
- Fix (issue-fx-gear-wetcut d0b89b48, 10b2d431): `Plan::cut_water`: with no remembered source within 24 and a water cut near the feet (`water_cuts`, `WATER_CUT_NEAR`), the sources seen within `CUT_WATER_NEAR` (7) of the feet are scooped; noted "scoop the cut's water at". The memory rule stays, so cave water is not sought before a cut. Tests: `after_a_water_cut_the_water_beside_the_feet_is_scooped`, `with_no_water_cut_the_cave_water_is_not_sought` (probe 49053249740, green).

## Judged on the wrong snapshot

The after race 49059836560 (race-fxwet-after 9d24e8ec = dc5854f8 + the fix, the lean iron_kit typecraft snapshot of race 48720736143 lane 0, exact, 8x1, cap 72,000) fired the path 0 times in 8 bots: every bot filled its bucket from surface water at tick 15,020 to 15,040, right after the start, so the wall is not in that snapshot. Nether 0/8 against the before arm's 5/8 (48998613657), with 3 deaths (skeleton, witch, zombie) and 3 to 6 iron pickaxes broken per bot (dc5854f8 lacks main's lean-gate fix 2e0041c1). With 0 firings the pair says nothing about the fix.

The snapshot that holds the wall is the sprint's own: snapshot-iron_kit-49023496239-race-49023496239-lane-2 is rs-l02-b02 at its kit (9,720), the bot that cut into the cave water four times from 13,260. A pair there on main 88de4de1 (before) and on the fix merged with main (after) would judge it.

## Judged on the wall's own snapshot, and dropped

Director's yes (Dec 12 9:50 PM): one pair on snapshot-iron_kit-49023496239-race-49023496239-lane-2 (rs-l02-b02 at its kit, tick 9,720; far-fortress), exact, 8x1, cap 72,000.

| arm | run | ref | in the Nether | entry ticks | water cuts per bot l0..l7 | first scoop | "scoop the cut's water" |
|---|---|---|---|---|---|---|---|
| before | 49069465620 | main b71b9f7e | 5/8 | 40,660, 42,940, 53,880, 57,160, 68,260 | 1, 8, 8, 8, 8, 2, 7, 8 | 14,280 to 19,300 | - |
| after | 49073650710 | 3d71eaad (fix + b71b9f7e) | 3/8 in the summary (2 entry ticks in the last evidence: 51,220, 56,920) | | 5, 10, 8, 6, 5, 2, 5, 5 | 14,880 to 19,080 | 0 in 8 |

The wall is in this snapshot (every bot of both arms cut stairs to a bank into water), but the path never fired, so the fix is dropped and issue-fx-gear-wetcut stays unmerged. The after arm's lane 2 ledger says why it stayed silent:

- Its gate "no remembered source within 24" is the wrong test: at 9,900 and 10,900 memory held sources within 24 whose stands no route reached ("no scoop routes: 2 sources within 24, first (-26, 17, 114)"), so `cut_water` stepped aside and the bank stairs were cut as before.
- Its gate "a water cut near the feet" reads `water_cuts`, which holds the refused bank targets, not where the stairs met the water; a bank 33 blocks off on the plane is not near the feet that were in the water.
- A scan that found sources but routed none wrote nothing, so the ledger cannot tell "no source seen within 7" from "no stand reached".

A next try, if any, keys on the cut itself (the cell the stairs met the water, kept when the escape starts), takes the seen sources whether or not unroutable remembered ones exist, and notes every scan that finds sources but routes none.

## Redone on the cut cell (director, Dec 13 12:25 AM), judged, and dropped

efba8829 keeps the cell where a staircase met water (`Plan::water_cut_cells`) and, with the feet within 16 of it, tries the sources seen within 7 of it before any remembered source; a scan that routes none notes "cut water not scooped". Sim gate passed (probe 49081827730: the plan test records the cut and fires; the physics sim fills the bucket from a roofed lake beside a shaft, "cut-water scoops: 1; met true").

After race 49084594261 (efba8829 = main b71b9f7e + the fix) against before 49069465620, the same snapshot: Nether 3/8 (65,380, 67,420, 67,700) against 5/8 (median 53,880). "scoop the cut's water" 0 times; "cut water not scooped" 11 to 32 times in every bot (181 in all). The scans see the water (178 sources within 7 of the cut 63 times, 100 sources 20 times, 108 sources 4 times; a few cuts with 0 to 4), but `Scoop::route_now` routes a stand to none of the two tried each time. Water cuts per bot 6, 4, 6, 3, 11, 10, 13, 7 (before 1, 8, 8, 8, 8, 2, 7, 8). Worse on its own target: dropped, the branch stays unmerged.

What this says: the wall is not only that memory forgets cave water. The flooded cave around the cut has no stand the scoop's planner accepts (the sim's dry shaft beside a still lake had one; a real cut floods the shaft). A next fix would be in the scoop's stand (a stand in water, or the bucket used from the escape's own swim, where the eyes are next to the source), and it needs a case cut from this snapshot's recording at a "cut water not scooped" tick (rs-l04-b00 of 49084594261 at 10,020, cut at (-32, 11, 115)), not a hand-built lake.
