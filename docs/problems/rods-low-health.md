# Rods held, low health, among the blazes (#277)

## The stop

Issue #277, "Bot stops at pearls_6: killed by blaze (onfire)". Every case resumes the forest snapshot of race 47726287562 lane 0 (seed fresh-185437364685278726): the bot stands on the fortress bridge 20 off the blaze spawner at (213, 63, 125), seven rods held, at 2.9 health, food 18, with 13 blazes in range, and a full pack (64 furnaces from the stone press).

On main e3c2f798 (race 48216449946, 8 lanes of 1 bot, cap 4,000) all 8 died to the blazes between tick 100 and 380: fireball 4, on fire 3, a blaze's touch 1.

## The cause

Three rules each right alone, wrong together at low health:

- Wall 28 (potions.md): with the rods held, a meal only to heal waits while a shooter sees the bot or a spawner is awake beside it ("heal-eat held: rods held, unsafe ground"). The leave walk is meant to be the cure.
- The leave walk (`spawner_task`) finds no plain way out under the shooters ("walk: no ladders under a shooter (13 shooters in range)") and runs along the bridge in their sight.
- The defend row's retreat (a blaze within 4) runs the bot along the bridge again.

At 2.9 to 4.9 health a bot in 13 blazes' sight lives about 100 to 200 ticks: two small fireballs, or one and its fire. Nothing in the plan stopped the shooting while it healed.

## The fix

`crates/plan/src/heal_pocket.rs`, asked by `spawner_task` before the leave walk: with the rods held, health 8 or under, a shooter in range and a shelter block held, the bot walls itself in where it stands (the endermen leg's `pocket_step`: the cells beside the feet and the head, the side of the threat first, then the roof). While the pocket goes up the defend row's retreat and the meal wait; sealed, the heal-eat hold lifts and the bot eats; at health 16 (or after 2,400 ticks) it digs open the side away from the spawner and takes the leave walk.

Two walls found in the first after arms:

- With every main slot full the hand's swap through the cursor left the block on the cursor, and the cursor rule dropped the stack (lane 2 of race 48219975869: 40 cobblestone, then the bricks, then the netherrack). The pocket's block now comes to the hand by a number-key swap (click mode 2, no cursor).
- The meal's own swap cut the pocket before it was sealed and dropped the pocket's cobblestone off the cursor the same way (lane 1 of race 48223310586). No meal now until the pocket is sealed.

Notes: "heal pocket: begun", "… to the hand by its number key", "pocket block n", "heal pocket: sealed", "heal pocket: rest over", "heal pocket: opened at", "heal pocket: out", "heal pocket: given up".

## Open

- A bot already alight at 2.9 health may burn before the third block (lane 3 of race 48223310586, dead at tick 180).
- The full pack itself (64 furnaces from the stone press, fx-gear's #207) makes every swap a cursor risk.

## The pair

The issue's snapshot, 1 bot a lane, 8 an arm.

| arm | run | cap | dead by tick 400 | alive at the cap | blaze deaths | pockets sealed and out |
|---|---|---|---|---|---|---|
| main e3c2f798 | 48216449946 | 4,000 | 8/8 | 0/8 | 8/8 (ticks 100 to 380) | - |
| fix e43dc063 | 48235950907 | 7,000 | 0/8 | 6/8 | 2/8 (ticks 3,960 and 4,780) | 8/8 |

The two later deaths are walls of their own, after the pocket:

- Out of the pocket at health 16.9, the leave walk still finds no way past the shooters ("walk: no ladders under a shooter", 9 in range); once the endermen leg has taken over (`ender.left`) no second pocket goes up, and at health 4.3 a fireball and its fire end it (lane 0, tick 3,960).
- With the rods held the defend row leaves blazes alone ("rods held: Blaze 20 left alone"), even one striking in touch: three blows took 12.9 health to 2.1 (lane 4, tick 4,780).

## A rest that cannot heal (#277 / #356, Dec 11)

The pearls_6 snapshots of race 48441686200 (rs-l00-b00, rs-l00-b01) put a bot in the Nether at 5.7 health, food 17, saturation 0, no food held, beside the spawner. Food 17 is under the 18 natural regeneration needs, so the pocket's rest never heals: BEFORE arm 48874411290 (main, 8 lanes x 1) stopped 8/8 NoProgress at the snapshot cell after three 2,400-tick rests and then the danger-line refusal in `explore_ahead` (0 deaths; the sim replays the same stop, probe 48883615637). The blaze onfire death of the original bots is what follows when one leaves at 5.7.

The rest is futile when the bar is under 18 and no safe food and no raw food is held (`heal_pocket::rest_futile`). The way out, in order: (a) food held or raw food held is not futile (the eat and cook rows act); (b) prey within 12 is hunted (`heal pocket: futile, hunt`); (c) a covered tunnel (`tunnel_toward_covered`, rock kept over the head) toward the nearest Nether portal on record (`heal pocket: futile, tunnel home`), else `heal pocket: futile, no portal known`. Firings are counted in `HealPocket::futile` and the notes. Test: `crates/plan/tests/heal_futile.rs`.
