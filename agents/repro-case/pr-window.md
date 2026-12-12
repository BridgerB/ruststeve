Part of #172 (case judge: a plan that met its aim has passed; turns main's case 342-stairs-underground green again)

Main's push CI 48941497166 on 2d920ebd went red on two cases. This fixes the one the case stack caused. It rides issue-fx-gear-lean (which holds both commits, a31ded57 and 1dc1545c) to turn main green; this branch is the same change alone.

**Cause.** `342-stairs-underground` (aim portal, stop 32,860, idle limit 24,000, status passes) gets past its stop, casts and lights its portal at 38,960, and its aim is then met ("portal met (a portal is lit)", `Plan::met`), so the plan chooses nothing more and the bot stands still. The progress watcher does not count the cast or the lit portal: its idle clock reads from 35,460. Before #381 (horizon) the case window ended at 56,880, short of 24,000 idle ticks, and the run ended "alive and moving". #381 widened a stall case's window by `IDLE_SLACK` (3,000 ticks, for #218's stall that begins 1,900 late), to 59,880, so the judge stopped the bot at 59,460 with "no progress for 24000 ticks".

**Change** (`crates/bot/src/case.rs`).
- 1dc1545c: a run whose plan has met its aim ends Passed, "the plan's aim is met". This is the fix.
- a31ded57: `moved_on`, a run `pass_ticks` past the stop whose last progress came more than `IDLE_SLACK` after the stop is Passed; a stall that begins inside the slack still runs to its idle limit, and a cap-made case (`stage_by`) passes by its stage only. This was my first reading of the cause and does not fix the case by itself (CI 48948575670 on a31ded57: still Stopped at 59,460, because the idle clock starts inside the slack). It stays as a guard on the wider window; its one visible effect is that 173-surface-explore and 173-water-pocket pass 1,800 ticks sooner.

**Tests.** `a_met_aim_is_a_pass`, `progress_well_past_the_stop_passes_and_a_late_start_of_the_same_stall_does_not` (crates/bot/src/case.rs, `stage_by_tests`).

**Evidence.** Probe 48954977053 on 1dc1545c: `case 342-stairs-underground (#342): Passed { at: 38960, why: "the plan's aim is met" }`, expected Passes; the 4 `stage_by_tests` pass. Before: Stopped at 59,460 on main 2d920ebd (run 48941497166, `cases (2)`) and on a31ded57 (run 48948575670).

**Unverified.** No full CI on 1dc1545c: main is red on lint (plan test `route`), test (`plan::bow_kit` `the_clean_flow_runs_the_kit_on_a_ready_world`) and `342-stairs-lane7`, none of them from this change, so a run here would be red on those. The other eight cases were not re-run on 1dc1545c; on a31ded57 the three shards that finished ran the other cases as before, and shard 0 was cancelled after 172-water-ladder passed.

**Not fixed here.** `342-stairs-lane7` (fx-ready, issue-342-lane7).
