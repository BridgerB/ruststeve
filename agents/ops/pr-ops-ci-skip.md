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

After, this head (CI 49007692976 on a58ac242, GREEN, a full fleet so jobs waited for runners): lint 1 min, test partitions 11, 11 and 7, worlds 7, walk 10 and 12, cases(1) 3 (four cases, 45 to 157 s each), cases(0) 44. Every job but one is under 13 minutes.

Not under 20 minutes yet, and why: the whole run took 54 minutes because of one case. In cases(0) the five cases ran side by side: 172-water-ladder 203 s, 173-water-pocket 136 s, 342-stairs-underground 273 s, 343-idle-boxed-falling 237 s, and 188-table-dig 2,599 s (43 minutes for 14,599 ticks, about 6 ticks a second where the others run 40 to 200). On main the same case took 37 minutes (CI 48962071269). The 75-minute timeout is what kept this run green; at 50 it had 6 minutes to spare. With 188-table-dig as fast as the other cases the run is about 13 minutes of jobs. That was the case's own slowness on this head's base, not something the workflow can shard away: main has had the fix since #414 (issue-188-night-scan, 3,240 s to 93 s for the same ticks; its CI 48991249790 ran the whole cases(0) shard in 5 minutes 24 s), and this head, cut before it, does not. The first main CI after this merges is the measure of "under 20".

Unverified: the 8-runner peak under a free fleet (this run never had 8 runners at once).
