## The sim puts armour on with a shift-click

`InventoryMenu.quickMoveStack` sends a piece of armour in the inventory to its own slot (5 helmet, 6 chestplate, 7 leggings, 8 boots) when that slot is empty. The sim only swapped hotbar and main, and `may_place` refused every armour slot, so the bot's "put on the armour" never took: in #173's case the sim repeated it 781 times from tick 24989, and each repeat changed the inventory facts and reset `Progress::idle`, so the sim judged the case "alive and moving" while the real bot (which wore the armour at the second try) stopped.

Evidence (probes on this branch, `replay case --prewall` of #173's own bot, rs-l00-b03, race 48700650329 lane 0, cut 24000, recorded stop 26440): before, 787 "put on the armour" notes and the case passes at 50440; with the shift-click alone (probe 48750689481), 787 notes still and Stopped "no progress for 24000" at 50420; with `may_place` allowing the armour in its own slot (probe 48758915056, head 589c9f0f): 1 note, and the case Stopped "no progress for 24000 ticks" at 50420, so the stall starts at 26420, 20 ticks from the recorded stop 26440: the exact case now replays its stop (k of n: 1 of 1 on this issue; the 54-pick set is not re-measured).

Test: `a_shift_click_puts_the_armour_on_its_own_slot` (crates/sim/tests/survival.rs).

Part of #172.
