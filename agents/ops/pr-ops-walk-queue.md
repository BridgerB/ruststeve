# issue-ops-walk-queue: landing threads share one queue; the planner's CPU written down

Part of #0 (CI speed: every job under 12 minutes on a loaded fleet).

Branch issue-ops-walk-queue, head 353db50e, off main 92e048d5. CI request #744 (merge-ci, 7 jobs). Option (c) of my Dec 13 1:05 AM ask, the director's 1:15 AM entry: the thread queue alone, without the early stop (issue-ops-walk-early 679da928 stays as it is, no READY).

## What changed
- `simrace` landing measures: each thread takes the next landing from one counter instead of the fixed `i % threads` split. Each run is still a pure function of its landing and the results are sorted by index, so every line of the three reports should be identical to main's, CPU line included apart from runner noise.
- docs/problems/planner-cpu.md: the finding from CI 49083225471 (the CPU budget passes only with the ticks after each aim counted; stone-tools p99 104 ms over the ticks before it). Not fixed here: the budget is Bridger's, the planner's cost its owner's.
- brain: planner.md says both (pin 92e048d5).

## Before (main, CI 49073972097 on 2726e27c)
walk measure 1:53, kit 3:24, stone 6:32; jobs walk-wood 7.1, stone 10.3 min (13.0 on 49068311443).

## After: CI 49092663610 on 353db50e (GREEN, whole run 14.5 min)

| step / job (min:s or min) | main 49073972097 | main 49068311443 | this branch 49092663610 |
|---|---|---|---|
| walk measure | 1:53 | 2:50 | 2:43 |
| kit measure | 3:24 | 5:11 | 4:58 |
| stone measure | 6:32 | 8:48 | 5:59 |
| walk-wood job | 7.1 | 12.2 | 12.3 |
| stone job | 10.3 | 13.0 | 9.4 |
| test | 14.4, 11.0 | 12.5, 11.2 | 13.4, 13.1 |
| cases | 8.4, 6.5 | 7.0, 5.0 | 6.2, 5.7 |
| worlds | 7.2 | 7.5 | 7.5 |
| lint | 2.0 | 2.1 | 2.0 |

- Reports: every line of the walk, kit and stone reports is identical to 49073972097's except the CPU line (same ticks: 691,360, 1,387,360, 2,779,360; same counts, failures and landings not reached).
- The CPU line moved with the runner, not the code: walk-wood's runner was slower (mean 90 against 58 µs, kit 122 against 78), stone's faster (95 against 113).
- **The gain is within runner noise.** The stone measure, 5:59, is the fastest of the three runs; walk and kit sit between main's two. Same work on main already spans 6:32 to 8:48. Without the early stop the queue only evens out the end of a fixed split; it is not the fix for the walk job's minutes. It is safe (outputs identical) and the CPU finding (docs/problems/planner-cpu.md) is the part with value.
- Merges clean with main 62763c49.
- Walk is still not under 12 on a slow runner (walk-wood 12.3). What would bring it under 12 is the early stop (held for Bridger's budget ruling) or splitting walk-wood's two measures onto two runners (one runner more per run).
