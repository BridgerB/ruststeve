# A craft into a full pack (issue 257, nether: the cap in craft)

## The wall

Race 48548655082 (main 4f3b89b; the iron_kit snapshot of race-48433277383 lane 4, seed near-village, exact, 8 lanes of 1 bot, cap 20,000): 7 of 8 bots ended "cap in craft". Lane 1 failed `craft birch_planks` StaleWindow 12 times from tick 68,360 and was stuck, with 0 main slots free: 36 kinds in 36 slots (four cooked-meat stacks, two chests, two wooden pickaxes, 56 dirt, a bed, wool). The keep rule found every stack needed ("full pack: no wait, nothing the keep rule drops"), so nothing was dropped. A craft into a full pack gets no reply to its click (the same wall as the home trip's wall Q8, which `base.rs` fixed for the Home phase only).

## Fix

`survival.slot_sacrifice` (goals.toml: granite, andesite, diorite, tuff, gravel, wheat seeds, raw copper, feather, leather, string, poppy, brown mushroom, dripstone): once a full pack the keep rule drops nothing from has stood for `FULL_SACRIFICE_TICKS` (400), `Plan::sacrifice_slot` throws one leftover stack away, noted "a main slot freed: drop X from slot N". With a stack on the cursor (a craft's log with no slot to return to) it swaps the cursor stack into a leftover's slot, then throws the leftover out of the window.

## Tests

`plan/tests/full_pack.rs`: a full pack drops the first leftover; none held, nothing dropped; a stack on the cursor swaps into a leftover's slot.

## Evidence

Same race, same snapshot, 8 lanes: main 7/8 cap in craft, 0/8 nether (48548655082). First version (no cursor case) 4/8 cap in craft, 0/8 nether (48557168811, "a main slot freed" 135 times). With the cursor case: 3/8 cap in craft, nether 1/8 (48577021582, 129 firings, two lanes still on `craft birch_planks`, one pressing stone into furnaces to the cap). Not closed: a dropped leftover is picked up again by a bot that stands still, and the dig refills the pack; and a separate loop ("press stone into a furnace", 62 to 71 furnaces) fills a lane's whole run.
