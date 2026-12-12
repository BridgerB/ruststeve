Part of #167 (wall 6 of docs/problems/ready-wood.md; the case 342-stairs-lane7 was cut for #342, which is closed). The lava hunt's stairs get boxed on a ledge inside a cave: no floor under any heading down, no level step, and no walk back up the hunt's own stairs (their drops are one way). The bot then repeats "stairs down ... Boxed after 0 stairs" until the no-progress end. This is the stop of the exact case `cases/342-stairs-lane7` on main since 040c643e, and the same shape as #167's wall 6 (race 48129825984 rs-l01-b00, 529 boxed stairs).

What changed (crates/plan): `Stairs::over_drop` records where a plain staircase down was boxed with "no floor at" under all four headings. `Plan::mine` answers with stairs up, once a cell ("stairs down boxed over a drop: stairs up from <cell>"). The lava hunt then cuts stairs up toward the open sky with the existing surface climb, at most 12 tasks ("boxed over a drop: stairs up to the sky from <cell>"), walks elsewhere ("boxed over a drop: the descent begins elsewhere") and begins its own stairs from there. Unit tests in crates/plan/tests/hunt_wood.rs (the staircase says where it was boxed; the climb is once a cell and leaves the climb to the sky owed). docs/problems/ready-wood.md wall 6 and the stairs-down brain note are updated; the brain note also had conflict markers on main, joined here.

Evidence, the exact case in the sim (one probe a try, the hunt_wood tests green in each):

| head | probe | case 342-stairs-lane7 | notes fired |
|---|---|---|---|
| main 040c643e, decd7825, 2d920ebd | 48948040625 | Stopped 33,260, no progress 4,800, idle | - |
| 6e8ce095, the climb alone | 48952092736 | Stopped 33,260 | climb 1; the next leg fell back into the pocket |
| d5b959f7, a level tunnel after it | 48954089953 | Stopped 33,260 | level legs 2, both "its floor Air" |
| 57bface0, a walk back up the own stairs | 48954987332 | Stopped 33,260 | walk 1, NoPath at (210, 56, -24) |
| beda65cf, stairs up to the sky | 48955704825 | **Passed at 40,780** (alive and moving 6,000 ticks past the stop) | climb 1, up to the sky 11, elsewhere 1 |

In the passing run the bot reaches the open sky at (200, 71, -25), walks off at 31,100, and its new stairs are at y -20 at (208, -20, 25) by the end, with no boxed stairs after the first two.

Why the case went red on main: it passes at 24f829cd (probe 48948040625) and stops from 040c643e on; the merges between are the sim and case-harness stack (#375, #378, #381, #388, #390) and nether-floor's tunnel.rs. The run differs from tick 20,086 by two cobblestone and then meets this wall. Which of those merges moved the run was not chased.

CI: run 49019397049, green on the head 78ac79b3 (main 958032e4 merged in; request 543). The earlier run 48976521412 was green on every job but the cases shard that main's slow 188-table-dig case held to the timeout.

Not verified: no live race. No snapshot stops at this wall (the old stuck snapshot of rs-l01-b00 did not stop there again on main, race 48189952538), so the live count of the three notes is 0 and there is no paired 8x1 for it; the exact case is the proof. One sim case, one cave. fx-late's "boxed: dig down" (#373) fired 0 times in this case before and after. The climb to the sky gives back the depth dug (about 26 blocks here) and costs about 2,000 ticks; a way down into the cave itself (laying a floor going down, or a safe dig under the feet) would be cheaper and is not built.
