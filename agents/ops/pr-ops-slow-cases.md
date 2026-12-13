## Slow cases: cost-balanced case shards, block_of_state by a table

Part of #0 (CI speed: the 3 slowest cases, 186-escape-noprogress, 395-nether-entry-b07, 395-nether-entry-b13).

### Why
On main 4f7e3f87 (CI 49138336934, the first with 186-shelter-box) `cases (0)` was the last job to finish: 9.6 min, after worlds 9.4 and test (plan) 9.0. The index-modulo split had put the five heaviest cases on shard 0 (395-b13, 186-escape-noprogress, 176-bed-night, 218-rods-idle, 187-idle): 12 cases, 1,546 case-seconds, 272 s of run; shard 1: 11 cases, 690 case-seconds, 120 s. A shard's cases run a thread each on a 4-core runner, so a shard's run grows with its summed CPU. 395-b13 can't get shorter: it runs 66,599 ticks to its tick-72000 deadline, and that outcome stays the same.

### What changed
- `cases/costs.toml`: each case's seconds in a CI cases job (main CI 49111923182; 186-shelter-box from 49138336934).
- `crates/bot/tests/cases.rs`: `shards()` assigns cases longest first, each to the lighter shard (ties: the lower shard, then the name). A case missing from costs.toml counts the median. Same cases, same expects, same judge. A new test checks that every case gets exactly one shard and that costs.toml names no deleted case.
- `block_of_state` (crates/data, generated, and datagen's emit.rs, which writes the same bytes): one index into a compile-time state-to-run table (`RUN_OF_STATE`, 29,873 u16) instead of a binary search over 1,168 runs. The mapping is built from the same sorted runs, so every answer is the same; counts.rs now checks every state against BLOCKS' first..=last. Why: probe 49138756491 profiled 395-nether-entry-b13 alone and found block_of_state at 19.7% of its CPU (World::block_at 6.8%, Column::state_at 4.0%); the planner's own functions are smaller.
- brain `datagen.md`, brain `ci-on-runners.md` (said four shards; now two, cost-balanced), `cases/README.md`.
- Expected split from the costs: about 805 / 810 case-seconds (on the before run's seconds: 1,115 / 1,121, against 1,546 / 690).

### Before (main CI 49138336934, 4f7e3f87)
| job | min | build | run (slowest case) |
|---|---|---|---|
| cases (0) | 9.6 | 4:34 | 272 s (395-b13 272, 186-escape 179, 176-bed 168, 218 151, 187 148) |
| cases (1) | 6.0 | 3:38 | 120 s (395-b07 120, 168-shielded 87, 186-shelter 86) |
| whole run | 10.4 | | last job: cases (0) at 17:17:16 UTC; worlds 9.4, test (plan) 9.0 |

### Alone (probe 49138756491, main 4f7e3f87, one case at a time on a 4-core runner)
| case | alone | in its CI shard (49138336934) |
|---|---|---|
| 395-nether-entry-b13 | 141 s | 272 s |
| 395-nether-entry-b07 | 70 s | 120 s |
| 186-escape-noprogress | 54 s | 179 s |
| 186-shelter-box | 32 s | 86 s |
Contention, not the cases themselves, doubles or triples them; b13 alone (141 s) is the floor of its shard's run.

### Probe 49141122111 (req 876 on 18cfcbe2: summed-seconds split + table)
- clippy (data, datagen, bot, all targets, -D warnings) clean; data tests 16/16 (state_ids_run_0_to_29872 now checks all 29,873 states).
- All 23 case lines identical to main 49138336934 (outcome, at, why, task, ticks).
- Shards in turn on one runner: 232 s / 166 s (main 272 / 120). Summed seconds balanced (1,048 / 1,105) but b13 ran alone at the tail of a full shard.
- b13 alone 156 s (main's probe: 141 s, another runner): the table's gain is not visible across runners; A/B on one runner in the next probe.

### Model split (04bd8965)
costs.toml now holds CPU seconds, inferred from 49141122111's finish times with 4 cores shared evenly (the model reproduces its walls: 231 / 165). The split minimises the slowest shard's modelled run: greedy, then moves and swaps scored by the slowest run, then the sum of squares. Predicted 178 / 178 s, which is the exhaustive optimum for these costs. b13's shard: b13, b07, 186-escape-noprogress, 176-bed-night, 168-arrow-stairs.

### Probe 49143860422 (req 898 on 04bd8965), one runner
- clippy clean. All 23 case lines identical to main 49138336934 (outcome, at, why, task, ticks).
- Shards in turn: 154 s (5 cases: b13 153, b07 89, 186-escape 73, 176-bed 63, 168-arrow-stairs 2) / 144 s (18 cases). Main 272 / 120; summed-seconds split 232 / 166. The model predicted 178 / 178: its scale is ~15% high (b13's CPU 177 against 125-156 measured alone), the same for every case, so the split holds.
- block_of_state table, A/B on the same runner, b13 alone: branch 125 s, 125 s; main 4f7e3f87 142 s, 143 s. 12% off the slowest case, every outcome the same.

### Cases job, expected
Run 154 s against 272 s on main: about 2 min off cases (0), the last job on main's CI (9.6 min), which leaves worlds (9.4) or test (plan) (9.0) last.

### After (CI 49156000676 on 04bd8965, green; merges clean with main 9d9e96bd)
| job | before (main 49138336934) | after |
|---|---|---|
| cases (0) | 9.6 min: build 4:34, run 272 s (12 cases) | 7.5 min: build 4:38, run 139 s (5 cases: b13 138, b07 83, 186-escape 68, 176-bed 60, 168-arrow-stairs 3) |
| cases (1) | 6.0 min: build 3:38, run 120 s (11 cases) | 9.6 min: build 6:09, run 184 s (18 cases) |
| slower shard's run | 272 s | 184 s |
| whole run | 10.4 min (cases (0) last) | 10.4 min (cases (1) last; worlds 8.1, test (rest) 7.8) |

- Every case line (outcome, at, why, task, ticks) identical to the before, all 23. No case dropped (5 + 18 = 23; the new test checks each case gets one shard) or loosened (no case.toml touched).
- **Why the whole run did not get shorter here: the runner.** Both cases jobs did the same build work (150 compile requests, 98 hits, 11 misses each). cases (1)'s runner took 47.1 s per compile against 34 s on cases (0)'s, so its build took 6:09 against 4:38. Its cases also ran ~1.27x slower than on the probe runner (184 s against 144 s). On the probe's single runner the two shards ran 154 / 144 s.
- The fair measure is the slower shard's run (272 -> 184 s here, 154 s on one runner). The build (3.5-6 min, most of it the bot crate missing sccache on every new commit) is now the larger part of each cases job, and it is the next CI-speed limit.
- block_of_state: b13 alone 125 / 125 s against main's 142 / 143 s on the same runner (probe 49143860422).

### Unverified
- The model's absolute scale is ~15% high; the split depends only on the ratios. A new case counts the median until its CPU seconds are written in costs.toml.
- Measure on main's first CI after the merge (job ends, slower shard's run).

### On main after the merge (CI 49160495263 on 66688256, green)
| | before 49138336934 (4f7e3f87) | before 49144721283 (9d9e96bd) | after 49160495263 (66688256) |
|---|---|---|---|
| cases (0) | 9.6 min: build 4:34, run 272 s | 10.8 min: build 5:45, run 279 s | 7.1 min: build 4:28, run 135 s (5 cases) |
| cases (1) | 6.0 min: build 3:38, run 120 s | 6.9 min: build 4:36, run 111 s | 9.5 min: build 5:57, run 185 s (18 cases) |
| slower shard's run | 272 s | 279 s | 185 s |
| last job | cases (0) | cases (0) | cases (1), 27 s before walk-wood ends |
| whole run | 10.4 min | 11.7 min | 10.2 min |
- All 23 outcomes as expected (same at, why, ticks as before).
- The split is ~45 s off balance on CI runners in both CI runs (cases (0) 139 / 135 s, cases (1) 184 / 185 s; on the probe runner 154 / 144): 18 threads on a CI runner lose more than the model's even sharing gives. Recalibrating costs.toml from these two CI runs would bring both to ~160 s: worth it only together with the build work, since the build (4:28-5:57) is now twice the run.
