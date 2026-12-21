## A filler restock's ticks are not walking ticks

### What ships

Nothing changes behaviour as merged: the filler restock is off on main (`[overland] filler_min = 0`), and this fix acts only while a restock is in hand.

The overland's progress rule turns the way when the fix has not come `progress_blocks` nearer in `progress_ticks` of walking. A night's hut already resets that mark; a filler restock did not, so the ticks it spent digging where it stood were counted as walking. `mark_walking(mark, restocking)` drops the mark while a restock is in hand, so it starts again at the restock's end.

### Evidence

- The fault: race 50671188841 lane 1 (mountain-portal, a race copy with `filler_min = 104`) dug 41 blocks in 3,915 ticks and 48 in 15,811 where it stood, and the progress rule turned the way three times in each ("the fix came 3 nearer in 1200 walking ticks"): 13 turns in all, 245 to 305 blocks off its fix from 50,040 to the cap.
- Unit test: lines in `the_filler_restock_ships_off_and_digs_only_safe_ground`. Probe 50690290419 green; CI 50704788833 green on this head (b16b1eff).

### Unverified

- No race has counted it. The copy has carried it since 24155f8f, but the races read on that head (50695237505, 50697594882, both jungle) began no restock at all, so there was nothing for it to act on. The next mountain-portal race on the copy is where restocks happen; the count to read there is progress turns written while a restock is in hand (expected 0).
- It writes no ledger note of its own: its effect reads as the absence of "came N nearer in M walking ticks" turns during a restock.
