# Defend switch: two zombies, the retreat thrown away every tick (bot-failure #171)

## The signature

"Bot stops at gear: killed by zombie" (#171, 68 bots by Dec 8). The newest cases are all on race 48044024988 lane 4 (near-village, resumed from its stone_pickaxe snapshot, main 634ffdcd): rs-l04-b04, b06 and b11, three of the lane's four zombie deaths out of 14 bots.

## What the cases show

- rs-l04-b04: from tick 18120 to its death at 18820 the ledger has 35 notes "defend switched to Zombie A from Zombie B at 4.x: it presses the bot", up to 14 in one 20-tick row, flipping between zombies 5696 and 6960 (7400 and 5364 joined later). Health went 17.8 to 7.9 to 0 in a retreat that never got anywhere. b06 had 9 such switches, b11 had 11.
- Each of the three also began a dig-in that failed at once with "the feet left the shaft" (docs/problems/dig-in.md on issue-171-dig-in).

## The cause

`Defend::step_inner` turns to `defend::pressing` every tick while its own foe is farther than `defend_radius` (4.0). `pressing`'s second branch takes the nearest mob of a kind that hit the bot within 40 ticks, out to `ranged_radius`, other than the current foe. With two zombies both a little past 4, each one is the other's "pressing" foe: the defend switched back and forth, and every switch reset `flee` (the retreat path), `cover`, `no_way` and `last_hit_at`. The retreat began again every tick, so it never moved the bot away from either.

## The fix

A pressing foe is turned to only when it stands nearer than the defend's own live foe (`Defend::kept_from`). Otherwise the defend keeps its foe and notes `defend kept on <kind> <id> at <d>: <id> presses at <d>, no nearer` once a foe. A gone or dead own foe, or a nearer pressing one, still switches as before. Tests: `crates/plan/tests/retreat_path.rs` (`a_pressing_foe_no_nearer_than_its_own_is_not_turned_to`, `a_nearer_pressing_foe_is_still_turned_to`).

## Done, in world terms

On #171's snapshot (race-48044024988 lane-4 stone_pickaxe, near-village), a bot set on by two zombies keeps one foe and retreats or fights it; zombie deaths drop against main on the same snapshot, 8 or more bots an arm, and the "defend kept on" note is counted.

## Evidence

Pending: BASE (main) vs FIX arms on the snapshot above.
