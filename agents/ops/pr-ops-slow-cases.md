## ci(cases): balance the two cases shards by each case's measured seconds

Part of #0 (CI speed: the 3 slowest cases, 186-escape-noprogress, 395-nether-entry-b07, 395-nether-entry-b13).

### Why
On main 4f7e3f87 (CI 49138336934, the first with 186-shelter-box) `cases (0)` was the last job to finish: 9.6 min, after worlds 9.4 and test (plan) 9.0. The index-modulo split had put the five heaviest cases on shard 0 (395-b13, 186-escape-noprogress, 176-bed-night, 218-rods-idle, 187-idle): 12 cases, 1,546 case-seconds, 272 s of run; shard 1: 11 cases, 690 case-seconds, 120 s. A shard's cases run a thread each on a 4-core runner, so a shard's run grows with its summed CPU. 395-b13 can't get shorter: it runs 66,599 ticks to its tick-72000 deadline, and that outcome stays the same.

### What changed
- `cases/costs.toml`: each case's seconds in a CI cases job (main CI 49111923182; 186-shelter-box from 49138336934).
- `crates/bot/tests/cases.rs`: `shards()` assigns cases longest first, each to the lighter shard (ties: the lower shard, then the name). A case missing from costs.toml counts the median. Same cases, same expects, same judge. A new test checks that every case gets exactly one shard and that costs.toml names no deleted case.
- brain `ci-on-runners.md` (said four shards; now two, cost-balanced), `cases/README.md`.
- Expected split from the costs: about 805 / 810 case-seconds (on the before run's seconds: 1,115 / 1,121, against 1,546 / 690).

### Before (main CI 49138336934, 4f7e3f87)
| job | min | build | run (slowest case) |
|---|---|---|---|
| cases (0) | 9.6 | 4:34 | 272 s (395-b13 272, 186-escape 179, 176-bed 168, 218 151, 187 148) |
| cases (1) | 6.0 | 3:38 | 120 s (395-b07 120, 168-shielded 87, 186-shelter 86) |
| whole run | 10.4 | | last job: cases (0) at 17:17:16 UTC; worlds 9.4, test (plan) 9.0 |

### After (CI request 863 on 8408a9f2)
To fill: both cases jobs' minutes, builds, run seconds, every case line compared with the before (outcome, stop tick, why, ticks identical), whole-run wall.

### Unverified
- First compile of the new cases.rs is this CI.
- Build time varies by runner (3:30 to 4:34 on the same code), which is as large as the gain.
