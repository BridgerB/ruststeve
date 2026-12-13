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

## After: CI 49083225471 on 679da928 (RED: the CPU budget, nothing else)

It compiled; lint, test (2 jobs), cases, worlds green. Both walk halves fail on one line: the planner CPU budget.

| step | before (49073972097) | after (49083225471) |
|---|---|---|
| walk measure | 1:53 | 0:55 |
| kit measure | 3:24 | 1:16 |
| stone measure | 6:32 (8:48 on 49068311443) | 2:41 |
| release build | 1:26 / 3:25 | 3:31 / 4:29 |
| walk-wood job / stone job | 7.1 / 10.3 | 6.1 / 7.6 |

Outcomes identical, every line of all three reports compared with 49073972097's except the CPU line: walk 199/200 (qualifying 202, raw 212/220, failures {"NoPath": 12, "NoProgress": 17}, not reached landing 285), kit 199/200 (qualifying 213, raw 222/225, same failure map, landing 299), stone 199/200 (same failure map, landing 186, MangroveRoots); stalls 0, longest 201 in all three.

The budget (mean 500 µs, p99 5,000 µs, config/race.toml):

| measure | before: mean / p99 / ticks | after: mean / p99 / ticks | planner CPU total before / after |
|---|---|---|---|
| walk | 58 / 136 / 691,360 | 565 / 385 / 99,627 | 40 s / 56 s |
| kit | 78 / 106 / 1,387,360 | 1,056 / 8,065 / 138,224 | 108 s / 146 s |
| stone | 113 / 57 / 2,779,360 | 1,428 / 103,553 / 254,378 | 314 s / 363 s |

The planner's total CPU is about the same (a little higher: other runners, and four threads now kept busy). What changed is the ticks it is divided by: 86% (walk), 90% (kit) and 91% (stone) of the ticks counted before were after the aim was met, nearly free, and they held the mean and the p99 under budget. Over the ticks that walk to the aim, the planner is over budget on main today, in all three measures. The early stop did not make the planner slower; it stopped hiding this.

Not done, and not mine to choose (asked in ask.txt): raise the budget, count the CPU some other way, or give the planner's cost to its owner. I did not change the budget or the measure to make it green.

## Dec 13: option 3 (director 3:35 AM)

Head 4cc0fe21 = 679da928 + main 0f6d352f merged (bb920c98) + `[budget]` mean 2,000 µs, p99 150,000 µs: the measured worst (stone 1,428 / 103,553 on CI 49083225471) with about 40% room, since the same work measured 20% slower on one runner than the next. planner.md and docs/problems/planner-cpu.md record the cost. FUNCTIONAL.md's "p99 under 5 ms" aim is left as is (Bridger's): today's working p99 is two 50 ms ticks. CI #761.

## After, option 3: CI 49098997691 on 4cc0fe21 (green, 10:34-10:50 AM UTC, 15 min)

Before = main's CI 49094542128 on 0f6d352f (the base this head merged).

| step / job | main 0f6d352f | 4cc0fe21 |
|---|---|---|
| walk measure | 2:41 | 1:12 |
| kit measure | 4:52 | 1:37 |
| stone measure | 7:03 | 1:43 |
| release build (walk-wood / stone) | 4:19 / 3:19 | 4:34 / 2:56 |
| walk (walk-wood) job | 12.3 | 7.8 |
| walk (stone) job | 10.9 | 5.0 |

About 10 runner-minutes less per CI run; walk-wood is no longer the job over 12 (the slowest job is now test (1), 14.2, 13.9 on main).

Outcomes: every line of the three reports is identical to main's 0f6d352f run except the CPU line: walk 199/200 (qualifying 202, raw 212/220, {"NoPath": 12, "NoProgress": 17}, landing 285), kit 199/200 (qualifying 213, raw 222/225, {"Boxed": 2, "DropUnreachable": 24, "DropWalkFailed": 34, "NoPath": 180, "NoProgress": 6, "StepFailed": 27, "Uncollected": 19, "Unopened": 2}, landing 299), stone 199/200 (same qualifying/raw, its 10-key failure map identical, landing 186 MangroveRoots); stalls 0, longest 201. (My earlier "same failure map" for kit and stone meant the same as main's, not as walk's.)

CPU against the new budget (mean 2,000 µs, p99 150,000 µs): walk 696 / 503, kit 1,312 / 10,359, stone 877 / 61,677 µs over 99,627 / 138,224 / 254,378 ticks: PASS. Against 49083225471 the same work measured +23% (walk, kit) and -39% (stone mean): runner spread, which is why the budget has room above one run's numbers.

Merges clean with main edde7f89.
