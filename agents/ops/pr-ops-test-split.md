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

(CI #772: per-job build and test seconds; expected: both jobs under 12 min, total test runner-minutes down since nothing is built twice.)
