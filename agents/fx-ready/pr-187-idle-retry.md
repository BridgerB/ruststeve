Part of #187. Fixes the per-tick cost my lean-gate merge (#415) added to the exact case `cases/187-idle`, which made the cases shard holding it run past CI's timeout on every branch (ops: 1,925 s for 29,439 ticks on main 88de4de1; 129 s that morning).

Which merge did it (probe 49042573225, the case alone on each of main's heads, 360 s cap): #413 175 s, #414 174 s, #415 (issue-167-lean-gate) over 360 s, #416 and #417 over 360 s. With the lean gate kept the case's bot no longer goes back to the iron row ("Passed at 110,920, reached iron_kit" before #415); it idles for most of the run ("Passed at 119,360, alive and moving 6000 ticks past the stop"), "idle: nothing chosen (aim Race, chosen before the reserve gate idle, ...)" noted 15 times.

Cause (probe 49045320764 on #415's head: 1,481 s, four stack samples): the planner asks for a choice whenever the task is `Idle` and `retry_at` has passed; the race's nether task came back `Idle` without setting a retry, so the whole choice ran at every tick. The samples were in `hunt::prey` (always-rows), `exposed_near` under the bow kit's string search (twice) and `near_block_within` under the cache gate: no single scan, the whole choice every tick. The same shape as #414's (wall 1 of docs/problems/reserve-idle.md), there for the reserve climb's wood choice only.

What changed (crates/plan/src/lib.rs, `Plan::step_inner`): once `IDLE_RUN` (20) choices in a row have come to nothing, each next one waits `IDLE_WAIT` (5) ticks before the choice after it; any other choice resets the run. Counted in `Plan::idle_waits` and given in the "idle: nothing chosen" note. The always-rows (defend, eat, escape) run before the choice and are not held. Test: crates/plan/tests/idle_retry.rs. docs/problems/reserve-idle.md wall 2; brain planner.md.

How the wait was chosen (each a probe of the whole plan suite and the case):

| head | rule | plan tests | 187-idle |
|---|---|---|---|
| 9d7c9b60 | every idle choice waits 20 | 12 failed (beds 7, portal_way 1, spawn_bed 1, spawner_burn 3: chains that idle a tick between steps) | 219 s |
| daafdc49 | after 20 in a row, each waits 20 | 2 failed (a bed picked up after the wake, a portal walked into after the lava seal: a long idle ending on a world change was answered late) | 227 s |
| 2f8c85f3 | after 20 in a row, each waits 5 | all pass (probe 49057932501) | 265 s |

So: 174 s before #415, 1,481 s on #415's head, 265 s here. No case changed its outcome (probe 49048045455 ran all 14 with the first rule).

CI: run 49067310726, green on the head 3346c244 (main merged in; request 679).

Not verified: no live race. A bot past 20 idle choices answers a world change up to 5 ticks later than before. Other slow cases are slow for their own reasons and unchanged by this (186-escape-noprogress about 730 s, 395-nether-entry-b07 about 710 s, -b13 about 840 s, in probe 49051847628). Why the case's bot idles at all with the gate kept (#187's own stop) is not fixed here.
