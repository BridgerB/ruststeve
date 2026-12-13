# issue-ops-test-split: the test jobs split by package (Part of #0)

Director Dec 13 4:20 AM (test (1) job time). Branch issue-ops-test-split 161cc6f6 off main edde7f89. CI request #772.

## Where test (1)'s 14 minutes go (main CI 49094542128, log read in full)

- Build: 587 s (`Finished test profile [optimized] in 9m 47s`). Tests: 227 s (1,124 run). Setup ~30 s.
- sccache: 256 hits, 3 misses, but 317 calls not cacheable: 239 `crate-type` (test harnesses), 48 bins, 16 proc-macros. Every test binary is compiled at opt-level 1 on every run.
- `--partition count:k/2` splits the tests after the build, so BOTH jobs build all 237 test binaries; only the 227 s of tests are split.
- Test binaries per crate: plan 105, bot 45 (+4 bins), sim 14, world 10, physics 7, results 4, protocol 4, replay 2 (+10 bins), others 1-2.

## Change

The matrix runs `-p plan` in one job and `--workspace --exclude plan` (with the old cases/worlds filter) in the other, so each job builds only its own binaries. Same tests, same opt-level, same timeout.

## After

CI 49104721242 (request #772, head 161cc6f6): every build and test job green; the run was red only on lint's `brain-check --strict` (ci-on-runners.md cited the old nextest line). Fixed in 4961b00b, CI #783.

| job | main 49094542128 | 161cc6f6 |
|---|---|---|
| test (1) / test (plan) | 14.2 min (nextest step 817 s) | 7.7 min (442 s) |
| test (2) / test (rest) | 9.8 min (574 s) | 7.5 min (424 s) |
| test runner-minutes | 24.0 | 15.2 |

Both test jobs under 12; about 9 runner-minutes less per CI run. The walk halves on this run (12.8 / 11.8) are main's walk without the early stop (issue-ops-walk-early, verified, not merged yet).

## After, final: CI 49107688906 on 4961b00b (green, 12:08-12:24 UTC, 15 min)

| | main 49094542128 (0f6d352f): test (1) / test (2) | 4961b00b: test (plan) / test (rest) |
|---|---|---|
| job | 14.2 / 9.8 min | 9.8 / 9.3 min |
| build (`Finished ... in`) | 9:47 / 7:17 (all 237 binaries each) | 6:46 (106 binaries) / 4:56 (131) |
| tests (Summary) | 227 / 134 s | 160 / 243 s |
| tests run | 1,124 + 1,007 = 2,131 | 1,373 + 763 = 2,136 (base edde7f89 is one merge newer, #453) |
| test runner-minutes | 24.0 | 19.1 |

Both test jobs under 12 on this run and on #772 (7.7 / 7.5). The build each job pays fell 3-5 minutes; nothing is built twice. Slowest jobs on this run are the walk halves (13.1 stone), which issue-ops-walk-early (verified, not merged) takes to 5-8.
