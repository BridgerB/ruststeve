# ready: no progress in smelt (#324)

**Cause (wall 1).** In the gear row the smelt uses the nearest furnace the bot remembers within 64 blocks (`near_block`). On beached-wreck (race 48437840973, lanes 0-7 of the prewall case of race 48256229448 lane 5) that furnace is at (-74, 17, 164), 45 blocks off across water, while the bot stands at (-73, 26, 212) holding five furnaces. The smelt walks into the water, the water escape cuts it ("trapped in water; cut smelt"), the escape returns to the bank, the smelt starts again: 62 loops to the 15,600-tick cap, with a RawCopper drop and pick-up in each. 8/8 bots end at the cap, 6 in escape and 2 in smelt; no bot reaches `ready`.

**Fix.** A remembered furnace farther than `FURNACE_FAR` (24) blocks is left behind when a furnace is held, so the needs planner places one where the bot stands (the cook row already does this through `at_hand`). Ledger note: "furnace left behind".

**Done when** the case's bots smelt and pass `ready`: 0/8 stuck in the smelt/escape loop, "furnace left behind" counted.
