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

## Wall 2: no sword before the iron leg

The dig-in fix's arm on this snapshot (race 48125760539, issue-171-dig-in 1401c7a9) re-anchored 5 knocked dig-ins and failed none on "the feet left the shaft", yet 3 of 8 bots still died to zombies: every dig-in began at 2.6 to 11 health with zombies in contact, and the bot died within 60 ticks while it dug. What split the bots was the sword. The race's rows make no sword before the gear row's iron one; a stone sword was made only by the end kit's cobweb row (`web-sword`), by chance. In the arm, lane 0's four bots made one at tick 7560 and none died to a zombie; lane 1's four never did and all four died (3 zombies, 1 skeleton). In race 48044024988 lane 4, all three swordless bots (b04, b11, b13) died to zombies. Pooled: 6 of 7 swordless bots died to zombies, against 1 zombie death among the 15 that made a sword. A stone pickaxe deals 3, a stone sword 5: a zombie's 20 health takes 7 blows against 4.

The fix: a `stone-sword` row (`Plan::sword_wanted`, `plan::sword_makeable`). A race bot in the overworld, not yet geared, holding a pickaxe and no sword, crafts a stone sword when the pack holds three sticks' wood and two stone and a table is at hand or held. Like the ladders row, it ends when its next step is no craft or place (never a trip), and is asked again after `ladders::RETRY_TICKS`. Notes: `stone sword: made ahead`, `stone sword held`, `stone sword not makeable`. Tests: `crates/plan/tests/wear.rs`.

## Evidence

Pending: BASE (main) 48128675744, SWITCH (8f1b9eaa) 48132367904, SWORD (switch + sword) arms on the snapshot above.
