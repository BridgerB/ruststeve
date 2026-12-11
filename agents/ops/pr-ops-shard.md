Part of fx-ready's CI timeout (director, Dec 11 4:50 AM). Builds on issue-ops-cache (the merger merges that first; this branch contains it).

`bot::cases` is one test that loops over every directory under `cases/`; on a loaded fleet it took about 41 minutes and, inside the `test` job, hit the 50-minute timeout. nextest cannot partition a single test, so the split is in the test: `CASE_SHARD=<k>/<n>` runs the cases whose index in the sorted list is k modulo n (unset means all, `CASE=<name>` still runs one). ci.yml gets a `cases` job with four shards (`fail-fast: false`, 50 minutes each, sccache read-only like the other jobs), and `test` skips the cases binary (`-E 'not (package(bot) and binary(cases))'`). `ci-ok` needs the new job. A shard with no cases passes. The brain note ci-on-runners.md is updated.

Proof: CI on the final head, run id in the READY line: the `cases` shards' times and the `test` job's time against the earlier ~1,350-1,650 s.

Gate run 48780869966 on 2a995208, green (job seconds): cases shards 168, 94, 142, 230 (the slowest 230 s; five cases on main today), test 1,894 (loaded fleet), lint 155, worlds 495, walk 1,193. The cases no longer share the `test` job's 50 minutes; `test` itself is slow because its ~1,870 other tests are, and it is the next target if it nears the timeout.
