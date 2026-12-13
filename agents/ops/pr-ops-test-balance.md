Part of #0 (CI speed: every job under 12 minutes on a loaded fleet).

What changed
- ci.yml `test`: built at opt-level 1 (`CARGO_PROFILE_TEST_OPT_LEVEL=1`; debug assertions and overflow checks stay on, the dev defaults), in two nextest partitions instead of three.
- `test` leaves the bot's `worlds` binary to the `worlds` job, which runs the same test in release with 1,000 worlds.
- Timeouts: test 40 to 20 minutes, walk 60 to 30. (The cases timeout came down to 30 in #436.)
- A run now holds at most 7 runners at once (was 8).
- brain: ci-on-runners says so.

Why: unoptimized, nextest's count partition put both long heading sims in partition 2, which took 16.3 minutes (CI 49039781096: test execution 822 s against 537 and 461; bot::heading a_wall_is_tunnelled_on_the_axis_at_two_digs_a_metre 431 s, a_lava_sea_is_bridged_with_the_keep_held_after_a_restock 305 s). Every slow test is an unoptimized sim.

Measured first (probe 49055521579 on main 31dfa817, one runner, opt-level 1, no compile cache): all 2,126 tests passed, the whole suite in 378 s. The slowest: bot::planner over_generated_worlds 105 s (321 unoptimized), the two heading sims 76 and 62 s (431 and 305), endermen hand_over 73 s (213). The cold build took 10 minutes 52 s.

Before (CI 49039781096): test partitions 10.9, 16.3 and 9.5 minutes; whole run 17.1.

After, CI 49066469139 on 88ec2355 (GREEN, whole run 16.5 minutes): test partitions 15.5 and 12.1 minutes, of which the build was 11 min 14 s and 9 min 22 s (cold at opt-level 1: the branch reads main's sccache, which holds only unoptimized objects) and the tests 227 s and 135 s, all 2,124 passing. cases 6.8 and 5.7, worlds 7.2, walk 13.5 and 13.3, lint 2.2.

Test execution went from 537 + 461 + 822 s on three runners to 227 + 135 s on two. With a warm cache (main's first CI after the merge saves the opt-level-1 objects) each test job should be about 2 minutes of build plus 2 to 4 of tests, so 5 to 7 minutes; that run is the measure, and I will read it.

Next limit: walk, 13.3 and 13.5 minutes on this run (10.0 and 10.5 on CI 49039781096): it already runs in release, so it is the measures themselves (simrace); a follow-up if every job must be under 12.

Unverified: the warm-cache test times (main's first CI after the merge).

## Measured on main after the merge (Dec 13, 12:20 AM Denver)

Both main CIs since #438 already hold it: 49068311443 is on 9d36cb05, #438's own merge commit, so it is an "after", not the before. The before is the last main CI without it, 49063595856 on b71b9f7e (old ci.yml: three unoptimized partitions).

| job (minutes) | before 49063595856 (b71b9f7e) | after 49068311443 (9d36cb05) | after 49073972097 (2726e27c) |
|---|---|---|---|
| test | 12.0, 12.6, 9.8 (3 jobs) | 12.5, 11.2 (2 jobs) | 14.4, 11.0 (2 jobs) |
| of which build | 1:58, 1:50, 1:37 | 9:05, 9:01 | 10:17, 8:37 |
| walk | 9.3, 8.7 | 12.2, 13.0 | 7.1, 10.3 |
| worlds | 10.5 | 7.5 | 7.2 |
| cases | 6.2, 7.4 | 7.0, 5.0 | 8.4, 6.5 |
| lint | 2.9 | 2.1 | 2.0 |
| jobs' span (first start to last end) | 13.3 | 15.1 | 15.4 |
| run wall | 13.4 | 15.3 | 32.4 |

- Not met: the slowest test job did not get shorter (12.6 before, 12.5 and 14.4 after). Test execution did drop (225 s and 117 s on 2726e27c), and the run uses one runner less, but the opt-level-1 build stays 8.6 to 10.3 minutes on a warm cache. My "about 2 minutes warm" was wrong.
- Why, from the test (1) log on 2726e27c: sccache hit 98% (255 hits, 4 misses), and every third-party crate was in by 05:56:32, 28 s into the step. The other 9.8 minutes are what sccache does not cache: 287 non-cacheable calls ("crate-type" 239, "crate-type (bin)" 48: the test harnesses and binaries) plus the workspace crates changed since the cache, now compiled at opt-level 1. Unoptimized, the same build took 1.6 to 2 minutes.
- Run wall 32.4 on 49073972097 is not CI work: every job had finished by 06:10:11 UTC and ci-ok waited 17 minutes for a runner (started 06:27:09). walk (walk-wood) also started 5.8 minutes after lint for want of a runner.
- Next for test, not started: opt-level 1 only where the sims are (the bot crate's tests, `[profile.test.package.bot]`, or the heavy sim test binaries alone), the rest at 0. Needs a probe for the build split first; the director picks whether it comes before walk.
