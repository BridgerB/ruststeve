# The gear leg's time (fx-gear): stone pickaxe to iron armour and sword

**Needs.** From the stone pickaxe, 22 raw iron (config/goals.toml gear's wants), smelted, then a helmet, chestplate, leggings and sword. Speedrunners do it in minutes; wide race 47722087854 (main 5e97f667) took a leg median of 27,420 ticks, 50 of 79 bots.

**Done, in world terms.** The leg's median falls on its own stone_pickaxe snapshots, before vs after, 8 or more bots an arm, with gear's k/n held.

**Where the time goes** (the 50 gearing bots of 47722087854, from the senses rows' task by height; per bot, the mean of 31,900 ticks):

| sink | ticks a bot | share |
|---|---|---|
| stairs down for iron (no ore in sight), nearly all above y 32: the one descent from the surface | 4,950 | 15.5% |
| smelting the iron at one furnace (fixed by the fan, `docs/problems/gear-smelt.md`) | 4,790 | 15.0% |
| the strip at the band, "look again", unseen-air turns | 3,060 | 9.6% |
| digging seen ore and walking to it | 3,420 | 10.7% |
| cooking food | 1,250 | 3.9% |
| digging the table to take it along (by hand, ~90 ticks, ~12 a bot) | 1,170 | 3.7% |
| night waits ("hut given up") | 960 | 3.0% |

Across the leg, `stairs` tasks are 37% and `dig` 11% of all ticks. In the iron band (y 0 to 31) the search costs 693 ticks a raw iron; at y 56 to 79 it costs 10,801 (passing through). Most bots descend once (89 descents through y 40 for 79 bots).

## Wall 1: a stair costs 75 ticks

A stair is three digs and a step (`plan::stairs`). Every "cut 6 stairs" of the race averaged 74.6 ticks a stair (3,221,560 ticks, 43,210 stairs). Stone with a stone pickaxe breaks in 12 ticks, but:

- FINISH went at `ticks × 1.15 + 2` (clojurecraft's margin): 16 ticks for 12. The server takes a FINISH at 70% of its own ticks, and an earlier one is a delayed destroy, never an abort (brain/game/mc-dig-timing.md). The vanilla client sends it at the break time.
- Each hand-over (a dig confirmed, its collect with nothing to collect, the next cell's dig made, then begun; the step onto the stair; the next plan) took a tick of its own: five or six a stair.

**Fix (fx-gear-dig).** FINISH at `ticks × slowdown + 1` (`dig::FINISH_MARGIN` 1.0, `FINISH_EXTRA_TICKS` 1), for every dig; `Stairs::step` runs a quiet stage's tick on into the next (at most `CHAIN_MAX` 4 more), counted as `chained` in the stairs' end note "(N chained)". Test: `crates/bot/tests/stairs.rs` `six_stone_stairs_chain_their_digs`.

**Judge.** Before vs after on a stone_pickaxe snapshot of wide race 47722087854: ticks a stair, the leg median, gear k/n, the chained count.
