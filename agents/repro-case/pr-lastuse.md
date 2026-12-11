Part of #172 (sim parity: the use that breaks a tool still drops the block, #277)

`Sim::destroy_block` read the held tool after `wear_held`, so a tool breaking on the block it dug left the block with no drop. The server decides drops from the stack as it was before `mineBlock` wears it (`ServerPlayerGameMode.destroyBlock`). The fix reads the held tool first.

Found on the #277 exact case (277-pearls6-blaze-onfire, race 48441686200 lane 0): the real bot and the sim followed each other task for task from the cut at 12000 to 13600, then the real bot dug out of its pocket at (-18,75,227) in 20 ticks (a stone pickaxe on its last use, nether bricks, the drop held), and the sim bot's dig ran 320 ticks and failed "Uncollected (drop last seen at None)", because the breaking use gave no drop. The sim bot then met the blazes at 13975 instead of 13660, after the real death.

Test: `the_use_that_breaks_the_pickaxe_still_drops_the_block` (crates/sim/tests/survival.rs): stone dug with a stone pickaxe on its last point drops cobblestone and the pickaxe is gone.

Evidence: on the full case stack (late mobs, horizon fire blows, radius, skeleton, armour, stage_by, plus this fix) with the #277 case re-cut by the current cutter (cases 277, idle_limit 24000, status fails), probe 48895897903: the dig takes 20 ticks (13600 to 13620), the blaze contact is at 13633 to 13760 (real 13660 to 13760), the four recorded blows play (13707 fireball 2.9, 13727 and 13747 on_fire 1.0, 13767 on_fire 0.8) and the case is Stopped "died" at 13780 = the recorded stop (13780). #277 replays: yes. Before the fix the same case passes alive at 40780.

Unverified: the re-cut case needs the unmerged stack (the fire blows come from issue-case-horizon, the late mobs from issue-case-latemobs); it is on wip-stack277 only. The committed cases/277 (fx-late's cut on issue-fx-late-213) is a different cut (no recorded fire blows, idle_limit 1780) and does not reproduce the death.
