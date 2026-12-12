Part of #172 (case judge: a bot that worked on well past the stop passes; turns main's case 342-stairs-underground green again)

Main's push CI 48941497166 on 2d920ebd went red on two cases. This fixes the one the case stack caused.

**Cause.** #381 (horizon) widened a stall case's window by `IDLE_SLACK` (3,000 ticks) so that a sim stall beginning a little after the recorded one (#218, 1,900 ticks late) can still fill its idle limit. `342-stairs-underground` (stop 32,860, idle limit 24,000, status passes) gets past its stop, casts and lights its portal at 38,960, then has nothing left to do under its aim ("idle: nothing chosen (aim Portal ...)") and stands still. The old window ended at 56,880, before 24,000 idle ticks had passed; the wider one ends at 59,880, so the judge stopped it at 59,460 with "no progress for 24000 ticks" (job `cases (2)` of run 48941497166).

**Change.** `moved_on` in `crates/bot/src/case.rs`: once the run is `pass_ticks` past the stop and the bot's last progress came more than `IDLE_SLACK` after the stop, the case is Passed ("alive and moving"). A stall that begins inside the slack still runs on to its idle limit, so #218's case is judged as before. A cap-made case (`stage_by`) passes by its stage only.

**Test.** `progress_well_past_the_stop_passes_and_a_late_start_of_the_same_stall_does_not` (crates/bot/src/case.rs), with the underground case's own ticks and #218's 1,900-tick late start.

**Evidence.** CI on the head: the `cases` shards must show `case 342-stairs-underground (#342): Passed`.

**Not fixed here.** `342-stairs-lane7` is red for another reason: it stops at 33,260 with "no progress for 4800 ticks", idle from 28,460, which is before its stop (32,980) and inside the old window, so the window is not the cause. Its ledger ends in "own stairs down ... Boxed ... no floor" and "stairs down (no exposed None in sight with a route)" at (215, 42, -31). A probe (request 405) runs that case at four of main's merges to name the one that turned it.
