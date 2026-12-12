fix: stairs lay the floor beside a table under it, not onto the table (188)

What: `stairs::lays` clicks a stair's floor block onto the top of the block under the floor. When that block is a crafting table, furnace or chest (`place::OPENS`), the click opens its menu and no block is laid. Now, with an opener under the floor, the click goes onto a plain full block beside the floor at its own level. Two unit tests in `crates/plan/tests/stairs_floor.rs` (a table under the floor: the click lands beside it; no opener: unchanged). Notes: `docs/problems/ready-climb.md` wall 2, `brain/ruststeve/design/stairs-down.md`. Diff: 4 files, +61.

Why: #188 (ready, no progress in stairs, 131 bots). In race 48853954802 (main f812e6ba, the issue's exact prewall rs-l00-b02 of race 48700650329, 8x1) all 8 bots end at one cell, (143,-36,-418), standing on the crafting table they pressed furnaces at: every stairs task fails "a block laid at (143, -36, -418) did not show; turn the heading", then "the feet stayed ... for 1200 ticks", then the table is dug and placed again, for 13,800 ticks to the cap. #342 handled an opener under the feet; this is an opener under the floor.

Proof (same snapshot, seed fresh-162233334413117555, exact, 8 lanes x 1 bot, cap 15,600; counts from each lane's ledger):
- Before, main f812e6ba, race 48853954802: 8/8 stop at (143,-36,-418). Per lane: "did not show" 10, "feet stayed" 5 to 8, "dig the table" 16 to 19, stairs tasks ended 20 to 23 of which 5 succeeded.
- After, e0f1fcb9, race 48936242583: 0/8 stop there. Per lane: "did not show" 0, "feet stayed" 0, "dig the table" 1, stairs tasks ended 13 to 15, all succeeded. The bots leave the cell and end 50 to 60 blocks away at y 1 to 19 (five at (88,15,-455)). Replay verify: 0 mismatches.
- CI 48916499760 green on e0f1fcb9.

Not shown, and why this is Part of #188:
- No bot reaches ready. After the climb all 8 end at the cap idle: 7 in explore, 1 in defend, with "stairs down (no exposed None in sight with a route)" repeating from about tick 86,200 to the cap (lane 0: 7,316 times), no progress for 3,400 to 4,700 ticks. That is the next wall on this snapshot (the lava hunt's stairs with no target), not this fix's path.
- The new branch in `lays` writes no ledger note of its own (`lays` is a pure function with no plan in hand); its effect is counted by the refusal notes above going from 80 to 0 across the 8 lanes.
- The exact sim case `188-stairs` passes on main (a parity gap, sent to repro-case), so there is no sim case flip; it is not in this branch.
- The branch is based on f812e6ba, before fx-stall's issue-188-window merged; it merges clean into main (checked against 4a154d66). The after arm ran without the window fix.

Part of #188
