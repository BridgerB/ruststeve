# A cut collect waits for a whole batch again (bot-failure #276)

## The signature

`Bot stops at gear: no progress in smelt` (#276): 3 bots by Dec 8 (typecraft 2, near-wreck 1), each ending in a smelt "collect N … (a batch was left cooking)" for 24,000 ticks.

## What the cases show

Race 48017291753 (main `634ffdcd`), `rs-l00-b09` (typecraft): at 33,220 a smelt loaded 13 raw iron into the furnace at (-74, 15, 339) and waited on the cook standing in a pool at (-73, 13, 335). From 34,060 the water cut it every 600 ticks ("escape: soaked, in water too long"); the escape dug a notch and was out in 20 to 180 ticks, and the planner began "collect 13 IronIngot" again. The ingots came out one every 200 ticks, 14 held by 36,140, and the furnace was then empty, but every collect still waited for 13 more. Why probe 48136660697 at 34,500: the furnace's window open (menu 14), 9 raw iron and 1 coal in it, 5 ingots held.

## The cause

A collect counts what it gains from its own start (`Smelt::before`), and a cut smelt left its batch to be collected with the batch's whole count (`Smelt::left_batches`, `Plan::keep_batch`). So each cut restarted the count from zero: after the furnace emptied, no collect could finish. The stall rule that drops a collect that never comes (85, wall 24) never fired, because the water cut every collect at 600 ticks, under its 1,200.

## The fix

`Smelt::left_batches` takes the results held since the task began off a single batch's count and keeps nothing once all are held; `keep_batch` notes "smelt collect kept: N of M" when the kept count is less than the collect set out for, and drops the batch when nothing is left. Test: `crates/plan/tests/fan.rs` `a_cut_collect_leaves_only_what_is_still_to_come`.

## Done, in world terms

A collect cut and begun again waits only for what is still in the furnace, and ends when the batch is held.

## Evidence

(to fill: #276's reproduce snapshot, main against the fix, 8 bots an arm; firings of "smelt collect kept".)
