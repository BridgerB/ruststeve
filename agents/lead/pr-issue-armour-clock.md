feat(gate): armour row clock 24,000 ticks

Part of #535

## What changed

`config/portal_gate.toml`: the armour row's `clock_ticks` goes from 12000 to 24000, with the race that set it as the comment. No code changes. The brain note `food-and-hunting.md` has the numbers.

## Why

The director's three-arm race (Dec 22 2:00 AM): stone_pickaxe snapshots of race-50796535952 lanes 3, 4 and 5, 4 lone bots a world, until rods_7, cap 140,000, 12 bots an arm. None of the arms carries #536 to #539.

| arm | row begun | met 4 pieces | over the clock (pieces held) | died or stuck in the row | Nether | fortress | spawner | rods_7 |
|---|---|---|---|---|---|---|---|---|
| A: main a371bff8, clock 12,000 (runs 51037357147, 51057100390, 51057494373) | 11 | 0 | 8 (2, 3, 2, 1, 2, 2, 2, 2) | 3 | 2 | 0 | 0 | 0 |
| B: 12,000 with cheaper rules (runs 51020807883, 51029420713, 51035807584) | 11 | 3 (9,830, 10,232, 12,126 ticks) | 8 (3, 3, 3, 1, 2, 2, 3, 2) | 0 | 3 | 2 | 0 | 0 |
| C: clock 24,000 (runs 51017267567, 51020823148, 51029833364) | 12 | 8 (8,872 to 17,176 ticks; 6 past 12,000) | 2 (3, 1) | 2 | 2 | 2 | 2 | 0 (one bot 5 rods) |

Pieces worn by the bots that entered the Nether: A 2 and 1; B 3, 2 and 3; C 4 and 1. Time finishes the set (8 against 0 and 3); Nether entries did not drop against A (2 against 2).

## Evidence

- Full CI on the head e0944bf0: run 51085558475, success.
- Arm C is this change raced: branch issue-armour-clock-c 0c909db3 is main a371bff8 with this one number.

## Not verified

- No bot reached rods_7 in any arm; the judge's second half (rods) is 0 against 0, with C's 2 spawners and one bot at 5 rods the nearest.
- 12 bots an arm on three worlds: 8 of 12 against 0 of 11 is clear for "met", the Nether counts (2, 3, 2) are not a difference.
- The iron pickaxe broke inside the row in 4 bots of A and 5 of C, 0 of B: the rule that stopped it (stone cut by another pickaxe) comes as its own PR.
- The longer clock has not been raced on top of #536 to #539.
