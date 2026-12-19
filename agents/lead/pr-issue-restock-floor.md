The floor the pearls hunt digs filler from is read again once the bot has walked away from where it was read. Behind a switch, off (`config/goals.toml [pearls] restock_floor_reach = 0`), so nothing changes for a bot on main.

Why: the restock keeps the first floor height it read (`pearls.restock_floor`) until the filler is back. A bot that restocks at y 69, walks up to y 86 and restocks again digs toward the old floor and digs itself into a closed pocket. In race 50435183072 (mountain-portal, 6 bots) every bot ended no-progress with 0 pearls; a `why` and `replan` probe (50446580437) on lane 1 at tick 23,440 found the bot at (631, 68, 177) inside a closed pocket of 70 air cells in netherrack, its route `None` after 15 nodes.

What changed:
- `config/goals.toml [pearls] restock_floor_reach`: columns from where the floor was read beyond which it is read again (0 is off; the race ran 8).
- `plan::pearls::restock_floor_now` (new, pure): the floor to dig at, where it was read, and whether it was read again; unit test on hand-set cells in `crates/plan/tests/pearls.rs`.
- `Pearls.restock_from` (new recorded field, serde default) beside `restock_floor`; both cleared when the filler is back. Ledger note: "restock floor read again: y <n>".

Evidence (switch on at 8, on a copy branch; 6 lanes of 1 bot, cap 72,000, the mountain-portal `pearls_6` snapshot; one world):
- ON run 50452247639, OFF run 50435183072.
- "restock floor read again" fired 22 times, in 6 of 6 bots.
- Pearls picked 6 (1, 2, 0, 1, 2, 0) against 0. "burrow built at" 20, in 6 of 6 bots.
- "no way to the burrow" 141 (2 bots) against 433; "no burrow site" 41 against 161; floor digs 103 against 405.
- Endings: cap 2, piglin arrow 2, zombified piglin 1, no-progress 1, against 6 of 6 no-progress.
- `pearls_9`: 0 of 6 on both arms.
- CI: run 50459228562 green on 03fb07c0. Probe 50447548901 (clippy on plan, the pearls tests) green.

Unverified:
- The stage count did not move (0 of 6 both arms), so the switch stays off until a second world is raced.
- One world, 6 bots sharing one arrival: closer to 1 sample than 6. Run 50452247639 reads "cancelled" because its insight publish job was cancelled; the 6 lanes and the release publish succeeded.
- Two ON bots still met "no way to the burrow" (lane 1 from tick 17,400 to its no-progress end; lane 3 from 4,160 to 12,000): a second cause not read yet.
- No brain note is updated in this PR.
