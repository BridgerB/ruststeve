## Cases carry the mobs that came into view after the cut and the drops as the recording shows them

Two parity gaps that kept exact cases from replaying their stop (the director's top priority, FLEET-RULES "Every failure is reproduced").

- Late mobs: a case placed only the mobs the bot knew at the cut, so a creeper, zombie or blaze that found the bot later was absent from the sim. `Case.world.spawns` now holds each mob first seen after the cut (tick, id, kind, place); the sim places it at that tick (`Sim::spawn_late`, announced with `AddEntity`) and steers it along its recorded track. A mob's attack still arrives only as the recorded blows from the earlier blow-replay change.
- Drops: the sim's own random spread put a dug block's item where the server's did not, so a bot the real run saw pick an item up missed it in the sim and never moved on (#322: raw iron at 23380, `Uncollected` after 340 ticks). `Case.world.drops` holds the position and velocity of each item first seen after the cut, and `Survival.recorded_drops` hands them to `pop_resource` by block cell.
- Tests: `a_late_mob_is_placed_under_its_recorded_id_and_announced` (crates/sim/tests/life.rs, Sim::spawn_late) and `a_recorded_drop_places_the_item_where_the_server_put_it` (crates/sim/tests/survival.rs, Survival::recorded_drops).
- `replay case` prints the counts (late mobs, tracks, blows, drops) and the first late hostile mobs.

Evidence (probes on this branch): #322's case (rs-l02-b09, run 48258574611 lane 2, cut 22800, stop 26340) now follows the real ledger task for task up to tick 23880 (before: it parted at 23380 on the iron drop). First divergence now: 23960, the real bot's walk to the log at (75,72,5) fails NoPath while the sim plans stairs; suspected cause: the case's 9 by 9 columns (next change). The case still passes, so #322 is not closed by this.

k of n over the 54 picks (probes 48729431813, 48729687976, 48729697684): 9 replay their stop, 18 stop elsewhere, 24 pass, 2 no outcome, 1 passes by stage; the same 9 as before this change (the gain here is in how far cases follow the real run, which a stop count does not show).

Part of #172.
