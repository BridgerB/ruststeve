Part of #172 (cutter: a case of a bot that died no longer idle-stops at the cut, #277)

`replay case` defaulted a case's `idle_limit` to the stretch from the cut to the stop (the cut is inside the bot's idle stretch, so the sim should stop idling when the real one did). For a bot that ended in a DEATH that stretch is not an idle limit: #277's cut at 12,000 and death at 13,780 gave idle_limit 1,780, and the bot had already idled 11,940 ticks at the cut, so the case stopped at the cut with "no progress" and never reached the blazes.

Now a recording that ends with the bot dead cuts with the race's own no-progress cap (24,000). Stalls are unchanged (the stretch, or the prewall's stop-to-end stretch).

Test: `a_bot_that_died_gets_the_race_cap_not_the_stretch_to_its_stop` (crates/replay/src/bin/replay.rs, `idle_after`).

Evidence: with the cap, the re-cut #277 case replays its death exactly (probe 48895897903, Stopped "died" at 13780 = the recorded stop; with idle 1780 it stopped at the cut).

Unverified: death detection is `world.death` at the end of the folded recording (a bot that died and respawned later in the recording would read as alive).
