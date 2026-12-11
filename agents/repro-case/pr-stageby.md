## A case kind for the stops a race's cap made: `stage_by`

A race that ends at its cap with the bot alive and moving has no stall tick to stop at, so the exact case of such a failure (#167: no stage past gear by 288000) replayed the bot faithfully and was judged "Passed alive and moving". `Expect.stage_by` (`replay case ... --stage-by <tick>`) names the bot's server tick by which a stage above the case's must be reached; the case then stops there ("no stage past the case's by tick N"), the run window extends to it, and an older case without the field reads as none.

Evidence: probe 48777771315 on this branch, #167's own bot (rs-l02-b10, race 48433277383 lane 2, prewall cut 265200, `--stage-by 288000`): Stopped at 288000, "no stage past the case's by tick 288000", task stairs (before: Passed at 288000, probe 48731528539 on main). The case replays its stop (1 of 1 for this case kind; the 54 picks are unchanged). A fix for #167 flips it to passes by reaching the next stage before 288000.

Tests: `a_case_with_a_stage_by_stops_at_that_tick_only` and `stage_by_round_trips_and_defaults_to_none` (crates/bot/src/case.rs, `stage_by_tests`).

Part of #172.
