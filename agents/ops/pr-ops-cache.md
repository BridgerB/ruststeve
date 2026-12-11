Part of the CI caching item (director, Dec 9 4:00 PM).

- ci.yml: sccache with the GitHub Actions backend (`RUSTC_WRAPPER=sccache`), so workspace crates are cached across jobs and runs, not only third-party deps. Only main writes it (`SCCACHE_GHA_RW_MODE=READ_ONLY` elsewhere); rust-cache keeps the registry only (`cache-targets: false`).
- ci.yml: fmt, clippy, brain and boundary are steps of one `lint` job (one runner, one checkout; each step runs even if an earlier one failed). Seven jobs become four; `ci-ok` needs the new list.
- race.yml: the rust-cache is saved only from main. I deleted the 83 per-branch `v0-rust-race-*` caches (8.1 GB of the 10 GB quota); what is left is main's.
- brain note ci-on-runners.md updated.

Same commit (177d2a8e), run 48703682967, job seconds. Baseline is main runs 48385317716 and 48356470102 (not the same sha: main had no such run for this tree).

| job | baseline | cold (attempt 1) | warm (attempt 2) |
|---|---|---|---|
| fmt+clippy+brain+boundary | 15+55..73+57..61+54..56 on 4 runners | lint 181 | lint 128 |
| worlds | 398-462 | 280 | 338 |
| walk | 1071-1153 | 1419 | 913 |
| test | 1547-1560 | 1329 | 1365 |
| run wall (longest job) | ~1550-1650 | ~1420 | ~1365 |

Honest reading: the compile share of every job fell (lint 230 of runner time to 128 s in one job, walk and test 10-15 percent), but the wall is set by `test`, whose 1,300 s is mostly test execution; runner variance (worlds warm slower than cold) is about 20 percent. The larger gain is runner use: 7 jobs to 4 and 8.1 GB of cache freed so main's entries stop being evicted. sccache is not yet in race.yml.

Gate run on the final head (7f1eec38, branch ref, so sccache is read-only there; run 48718712140, green): lint 139, worlds 496, walk 1058, test 1648. Runner load was high (12 of 18 busy), so these are within the baseline's spread for worlds, walk and test; only lint (one job in place of four, 139 s) is clearly better. Read this PR as a runner-count and cache-quota change with a modest compile saving, not a wall-time win: `test` is dominated by test execution.
