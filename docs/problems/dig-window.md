# A dig with a window left open: no progress (bot-failure #247)

## The signature

`Bot stops at gear: no progress in dig` (#247): 5 bots by Dec 8 (cold 2, pale-garden 2, jungle 1), each with a dig "stalled (no progress for 1200 ticks)" again and again until the 24,000-tick no-progress end.

## What the cases show

- Race 48044024988 (main `634ffdcd`), `rs-l02-b07` (pale-garden, the issue's reproduce snapshot): in a pit at (-162, 83, -86) the bot put its crafting table down at (-163, 83, -86), beside the feet. From tick 9020 every walk to the stone at (-162, 82, -87) planned a ladder rung at (-162, 83, -86) on the table's east face: "walk: ladder at (-162, 83, -86) not laid (8 clicks on (-163, 83, -86) face 5)". Each click opened the table. The dig from the walk's end then stalled 1,200 ticks, 20 times; the crafts between them failed `StaleWindow`. The case ends "held ladder": the stone pickaxe never came back to hand.
- Race 48017291753, `rs-l06-b05` (pale-garden): a smelt at a furnace at (162, 162, -138) stalled at 18,360 with the furnace open; the dig of the coal ore at (163, 163, -138) over the head then stalled 1,200 ticks, 18 times, to the end ("held iron_ingot").

## The cause

Every hand-swap waits while a window is open (`hold::toward`, `Hold::Wait`). A dig, a stair cut and a redig hold a pickaxe through it, so with a window left open and the pickaxe not in hand they wait for good. The place had this close since #195; the dig did not. And the walk's ladder wall (`path::Cells::ladder_wall`) took any full solid block, a crafting table, chest or furnace too, whose right-click opens it rather than lays the ladder: that is how b07's window opened, 8 times a walk.

## The fix

- A dig, stairs or redig task (as the place already did) first closes a window open with no click in flight, noted "<task>: a window left open closed" with the window and menu ids.
- `ladder_wall` never names a block of `place::OPENS`.
- Tests: `crates/plan/tests/dig_window.rs` (a dig with a table's window open and the pickaxe in the pack closes the window once; a pit whose only wall is a table has no ladder wall, a stone wall beside it does).

## Done, in world terms

No dig waits on a window: one opened by mistake is closed the tick the dig steps, and a ladder is never clicked onto a table, chest or furnace.

## Evidence

(to fill: before/after on #247's reproduce snapshot, 8 bots an arm; firings of "dig: a window left open closed".)
