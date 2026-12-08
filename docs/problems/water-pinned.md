# Water pinned (#172 band): afloat under the escape's own seal, a step up the only way out

Owner: fx-stall. Signature `gear|cap|escape` / `gear|no-progress|escape` (band:water, #172's family), reported by fx-ready from the jungle snapshot `race-47778094173/snapshot-armed-rs-l05-b08` (DIRECTOR, Dec 7, 11:05 AM).

## Needs

At the gear stage the bot mines underground (lush caves at y -3). It cuts stairs, meets water, and the water escape takes it to the nearest dry bank.

## Risks

The escape seals water pouring onto the head with a held block. In a pocket one cell wide the seal lands one cell over the head with more water over it, so `lift_lid` never digs it (wall 11: never a lid holding water back). Afloat, the head is held down at the seal, and the way out is a water column one step over whose floor is a block higher than the feet's. Stepping over needs the feet a cell up; the seal forbids that. `in_the_way` digs only head-height walls and lids, so each bank is refused after 40 ticks with nothing dug, and the bot cycles through them for good.

## Last recorded failure

Race 47846948085 lane 0 (1030edce, jungle, from snapshot armed-rs-l05-b08): bots 0, 1 and 2 were held at (-81, -3, -287) for 21,700 of 24,000 ticks, 18 escapes each, "swim up to the lift's height" with feet at -2.80 under the cobblestone seal at (-81, -1, -287), water at (-81, 0, -287). `why --at 5000` (probe 47900984465): deepslate at (-81, -3, -286) south of the feet, water from y -2 up over it to air at y 1; west deepslate at y -3 and -2. Banks (-82, -2, -282), (-81, -1, -282) and others refused in turn, "no nearer in 40".

The same race's bot 3 was held 18,580 ticks the same way at (-31, 31, -291): its seal (cobblestone) at (-31, 33, -291) with water over it, the step out a cobblestone block west at (-32, 31, -291) under a water column (`why --at 8000`, probe 47910544823).

The seal itself is the root. The sim test on the grid (below) showed it: with the step dug, the escape sealed the column it was swimming up at tick 136 (the pour rule seals any water over the head with the eyes under) and stayed under that seal.

## Done (in world terms)

The pinned bot digs the feet-level block one step toward its bank when the two cells over it are open, with the ledger note `escape: step under a lid dug at <cell>`, swims up the column and reaches dry land. On the snapshot, no bot spends more than a few thousand ticks in one escape cycle at that cell. The trap does not arise on main (9852c9be) from the snapshot: 0 of 16 bots reached either cell (races 47901048580 on main, 47908066384 with the step fix), against 4 of 8 on 1030edce; the sim test on the grid is the proof.

## Fix

Two parts. `crates/plan/src/escape.rs` `still_pool_over`: the pour seal is passed over when the water over the head is a source (level 0, so no pour) with air straight up through it, a still pool's column and the way out; a flowing cell (a pour) or a source under rock (an aquifer) is sealed as before (blaze wall 11). Noted once an escape `escape: no seal under a pool's source at <cell>`, only when a seal block is held (a seal would have come), counted in `Escape::pools`.

And `crates/plan/src/escape.rs` `pinned_step` (a full block over the head; the larger cardinal step toward the target first; the block at the feet's level with two open cells over it), the last candidate of `Escape::in_the_way` in water, noted on each firing. Unit test `fill_tests::a_step_under_a_lid_is_dug_toward_the_bank`, on the cells read from the why grid; sim test `crates/bot/tests/escape.rs` `pinned_under_a_seal_the_step_is_dug_and_the_column_swum_up` (the grid moved to y 55, the cell over the feet flowing water at level 1 so the eyes are out as the race's were): main's escape holds the bot at (0.5, 55.2, 0.7) to the end, the fix's digs the step at tick 65 and swims the column out.
