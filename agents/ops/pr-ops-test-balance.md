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

After: EVIDENCE PENDING (CI request #674 on 88ec2355).

Unverified until then: the build time in CI. Its sccache holds main's unoptimized objects, so this branch's first run builds at opt-level 1 cold (the probe's 11 minutes) and will read slower than the steady state; main's first CI after the merge refills the cache, and that run is the measure.
