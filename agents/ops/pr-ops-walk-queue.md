# issue-ops-walk-queue: landing threads share one queue; the planner's CPU written down

Part of #0 (CI speed: every job under 12 minutes on a loaded fleet).

Branch issue-ops-walk-queue, head 353db50e, off main 92e048d5. CI request #744 (merge-ci, 7 jobs). Option (c) of my Dec 13 1:05 AM ask, the director's 1:15 AM entry: the thread queue alone, without the early stop (issue-ops-walk-early 679da928 stays as it is, no READY).

## What changed
- `simrace` landing measures: each thread takes the next landing from one counter instead of the fixed `i % threads` split. Each run is still a pure function of its landing and the results are sorted by index, so every line of the three reports should be identical to main's, CPU line included apart from runner noise.
- docs/problems/planner-cpu.md: the finding from CI 49083225471 (the CPU budget passes only with the ticks after each aim counted; stone-tools p99 104 ms over the ticks before it). Not fixed here: the budget is Bridger's, the planner's cost its owner's.
- brain: planner.md says both (pin 92e048d5).

## Before (main, CI 49073972097 on 2726e27c)
walk measure 1:53, kit 3:24, stone 6:32; jobs walk-wood 7.1, stone 10.3 min (13.0 on 49068311443).

## After
(to fill from CI #744: the three measure steps, both walk jobs, every other job's minutes; the report lines compared with 49073972097)

Expected gain: small. With the early stop gone the 232 non-wet landings all run to the cap, so their lengths differ only by cost per tick; the queue takes up the uneven end of a fixed split, not the bulk. If the stone measure is not faster beyond runner noise (6:32 to 8:48 on main for the same work), I say so here and the director decides whether it is still worth merging.

Unverified: everything above until #744 runs.
