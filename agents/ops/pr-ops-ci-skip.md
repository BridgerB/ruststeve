Part of #0 (CI per PR as cheap and as fast as it can be; the 24-hour push, item 3: CI under 20 minutes).

What changed
- ci.yml `changes` job: a change that touches only brain/, docs/, site/ or a root *.md skips test, cases, worlds and walk (about 115 runner-minutes saved per such PR); lint still runs.
- `test` is three nextest partitions side by side (one job: 34 minutes on a loaded fleet, CI 48931689971).
- `cases`: a shard's cases run a thread each and print their seconds (shard 0's two cases took 31 minutes one after the other; the other shards 3 to 10).
- `walk` is two halves, the walk and kit measures and the stone measure (one job: 23 minutes).

Before (CI 48931689971, same fleet load): test 34 min, cases(0) 31, walk 23, worlds 10, cases(1-3) 3 to 10, lint 2.

After: EVIDENCE PENDING (CI request #354 on this head).

Note for the scheduler: a ci.yml run is now 13 jobs at its widest (changes, lint, 3 test, 4 cases, worlds, 2 walk, then ci-ok), not 8.
