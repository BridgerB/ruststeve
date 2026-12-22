fix(plan): a craft in the hands closes a window left open

Part of #535

## What changed

A craft in the hands (window 0, no table) with another window open and no click pending closes that window before it clicks, and writes "craft: a window left open closed" with the window's id and menu. Behind `config/goals.toml` `[survival]` `craft_closes_window = true`. A craft at a table is left alone: it opens and closes its own window. This is the place's close (#195) and the stairs' (#342), for a hand craft.

## Why

In the three-arm armour race two of arm C's twelve bots ended "stuck" (reported as Cap) the same way: "smelt stalled (no progress for 1200 ticks; choose again)", the next tick "want planks for fuel", then "craft <planks> failed: TooManyClicks" 12 times in a row and "stuck (12 tasks failed in a row with none done)": run 51020823148 rs-l00-b00 (30,480 to 31,560, armour row unfinished) and run 51017267567 rs-l03-b00 (55,760 to 56,400, cooking for the food row). The watchdog that cuts a stalled task sets it idle and closes nothing, and a hand craft clicks window 0's slot ids.

## Evidence

- Probe run 51069548309 on 7c152ee8: clippy on plan and the plan tests, with `crates/plan/tests/craft_window.rs` (a hand craft with a furnace window open closes it and says so; a craft at a table does not): success.
- Full CI on the head e49f533d: run 51072901608, success.

## Not verified

- That the furnace window was open in those two bots is a hypothesis: their ledgers do not print the window, and it is read from the two earlier cases of the same shape. No race has counted "craft: a window left open closed" yet; its count beside the "TooManyClicks" endings is what confirms or refutes it.
