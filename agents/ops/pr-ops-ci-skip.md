Part of #0 (CI per PR as cheap and as fast as it can be; the 24-hour push, item 3: CI under 20 minutes).

What changed
- ci.yml `changes` job: a change that touches only brain/, docs/, site/ or a root *.md skips test, cases, worlds and walk (about 115 runner-minutes saved per such PR); lint still runs.
- `test` is three nextest partitions side by side (one job: 34 minutes on a loaded fleet, CI 48931689971).
- `cases`: a shard's cases run a thread each and print their seconds, so a shard takes as long as its slowest case (shard 0's two cases took 31 minutes one after the other); two shards instead of four, and the job's timeout goes from 50 to 75 minutes (188-table-dig alone ran 12 to 37 minutes and cut three green heads at 50; why it is slow is the case's question, fx-ready).
- `walk` is two halves, the walk and kit measures and the stone measure (one job: 23 minutes); they start after lint.
- nextest runs with `--no-fail-fast`: a red main no longer stops a branch's run before the branch's own tests.
- A run holds at most 8 runners at once (lint, 3 test, 2 cases, worlds, then the 2 walk halves in lint's place), as before the split, so it fits beside a race.

Before (CI 48931689971, same fleet load): test 34 min, cases(0) 31, walk 23, worlds 10, cases(1-3) 3 to 10, lint 2.

After, first run of the split (CI 48944096625 on 1b7b4727, four case shards, whole run 15 minutes, RED only on main's failures of that night): test partitions 12, 8 (cut short by fail-fast) and 12 min (the one that ran in full), cases(0) 13 (188-table-dig alone 745 s, 172-water-ladder 129 s, side by side), cases(1-3) 2 to 9, walk 11 and 11, worlds 9, lint 2.

EVIDENCE PENDING: a green run of this head, a58ac242 (CI request #503): its minutes with two case shards and the 8-runner peak, and 188-table-dig's seconds.
