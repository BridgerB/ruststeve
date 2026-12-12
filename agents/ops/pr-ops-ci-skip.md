Part of #0 (CI per PR as cheap and as fast as it can be; the 24-hour push, item 3: CI under 20 minutes).

What changed
- ci.yml `changes` job: a change that touches only brain/, docs/, site/ or a root *.md skips test, cases, worlds and walk (about 115 runner-minutes saved per such PR); lint still runs.
- `test` is three nextest partitions side by side (one job: 34 minutes on a loaded fleet, CI 48931689971).
- `cases`: a shard's cases run a thread each and print their seconds (shard 0's two cases took 31 minutes one after the other; the other shards 3 to 10).
- `walk` is two halves, the walk and kit measures and the stone measure (one job: 23 minutes).

Before (CI 48931689971, same fleet load): test 34 min, cases(0) 31, walk 23, worlds 10, cases(1-3) 3 to 10, lint 2.

- nextest runs with `--no-fail-fast`: a red main no longer stops a branch's run before the branch's own tests.

After, first run (CI 48944096625 on 1b7b4727, whole run 15 minutes, RED only on main's own failures: clippy route.rs:64, brain route-switch links, plan::bow_kit clean flow, plan::night kit climb, case 188-table-dig now passing): test partitions 12, 8 (cut short by fail-fast) and 12 min (the one that ran in full), cases(0) 13 (188-table-dig alone 745 s, 172-water-ladder 129 s, side by side), cases(1-3) 2 to 9, walk 11 and 11, worlds 9, lint 2. The threaded cases.rs compiled and passed clippy's bot check.

EVIDENCE PENDING: a green run of this head once main is green (not requested yet).

Note for the scheduler: a ci.yml run is now 13 jobs at its widest (changes, lint, 3 test, 4 cases, worlds, 2 walk, then ci-ok), not 8.
