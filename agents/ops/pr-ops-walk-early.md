# issue-ops-walk-early: end a landing's run at its aim

Part of #0 (CI speed: every job under 12 minutes on a loaded fleet).

Branch issue-ops-walk-early, head 679da928, off main 2726e27c. CI request #721 (merge-ci, 7 jobs).

## Where the walk job's minutes go (read from the job logs)

| run | stone half: build / stone measure / job | walk-wood half: build / walk / kit / job |
|---|---|---|
| 49029956116 (88de4de1) | 3:20 / 6:03 / 9.7 | 5:02 / 2:49 / 5:09 / 13.3 |
| 49039781096 (9897fb84, branch) | 3:16 / 6:26 / 10.0 | 3:45 / 2:07 / 3:58 / 10.5 |
| 49053754292 (31dfa817) | 4:09 / 8:42 / 13.2 | 3:08 / 2:06 / 3:50 / 9.5 |
| 49063595856 (b71b9f7e) | 1:48 / 6:37 / 8.7 | 1:55 / 2:26 / 4:29 / 9.3 |
| 49068311443 (9d36cb05) | 3:51 / 8:48 / 13.0 | 3:50 / 2:50 / 5:11 / 12.2 |
| 49073972097 (2726e27c) | 3:25 / 6:32 / 10.3 | 1:26 / 1:53 / 3:24 / 7.1 |

- The stone measure is the largest step (6:03 to 8:48), then the release build (1:26 to 5:02).
- The stone measure does the same work every run: "landings run 320 ... excluded wet 88", planner CPU over 2,779,360 ticks, 199/200 reached, in both 49068311443 and 49073972097. 2,779,360 = 232 × 11,980: every one of the 232 non-wet landings runs to the 12,000-tick cap (less the settle), the 199 that met the goal included. `lockstep::run_acting` has no way to stop early, and `landings::run_one` never asked.
- The same work took 8:48 on one run and 6:32 on the next: the planner's own mean was 135 µs/tick against 113 µs, so the runner was about 20% slower. Runner speed is the rest of the spread, not the code.

## What changed

- `lockstep::Hooks` gets `done`, asked before each tick (true ends the run); `run_acting_until` passes one. `run_acting` and the case runner pass `|| false`: no change for them.
- `landings::run_one` ends once the plan has `reached` or `met` its aim (neither is ever reset). Not on `stuck`, so a stopped planner runs to the cap and its stall counts as before.
- `simrace` landings: threads take the next landing from one counter instead of the fixed `i % threads` split, since runs now differ in length. Each run is still a pure function of its landing; results are sorted by index as before.
- brain: planner.md says so (pin 2726e27c).

## What the measure's numbers may do

- Reached counts and the "not reached" list: unchanged (a run that met its aim is counted the same; one that did not runs to the cap as before).
- Stalls: post-goal ticks are no longer looked at. They added no stall before (longest stall 201 with them in).
- Planner CPU mean and p99: now over the ticks before the aim only, so the tick count drops and mean/p99 may move; the budget is mean 500 µs, p99 5,000 µs against 113-135 and 57-85 today.

## After

(to fill from CI #721: each walk step's seconds, the three measures' lines against the table above, every other job's minutes)

Unverified: everything above until #721 runs; the code has not been compiled anywhere.
