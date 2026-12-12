Part of #172 (three sim parity fixes found on #168's shielded bot, and its exact case)

**Cause.** The exact case of rs-l06-b11 (sprint 48957518927: a bot with a shield in its off hand, killed by one skeleton's arrows at 69,400) did not die in the sim: 2 of 16 arrows landed against the recording's 10 of 17. Three errors in the sim, each read from the case's own ledger lines:

- `Sim::sight` took every block with a collision for a whole cube. A pointed dripstone tip (state 27740, top 0.6875) between the skeleton and the bot's eye ended the line, so the skeleton did not shoot.
- `arrow_block` did the same to the arrow in flight: every arrow over that tip "ended in the block".
- `Sim::on_use_item` ignored the packet's hand. The bot's meal (a use of the main hand) raised the off hand's shield and it stayed up: arrows read "stopped by the shield" while the live bot never raised it.

**Change.**
- `Sim::sight_stop` (crates/sim/src/life.rs): the cell that ends a sight line, counted only where the line is under the block's top; `Sim::sight` is `sight_stop(..).is_none()`.
- `arrow_block` (crates/sim/src/arrow.rs): the same test for an arrow's point.
- `Sim::on_use_item(hand, sequence)`: a use of the off hand raises only a shield held there; a use of the main hand raises only a shield in the main hand, then the main hand's uses (eat, throw, place) as before. crates/sim/src/lib.rs passes the packet's hand.
- Reading aids, in a case run only: every 300 ticks the case's ledger says where each skeleton in range stands, whether it ticks and sees the bot, the cell and state that end its sight line, and how many mob arrows were shot and landed (`Sim::shooters_report`); and how each of the first 24 arrows ended (`Life::mob_arrow_ends`: landed, stopped by the shield, ended in a block with its cell and state, met the box and took no health, flew out its life). They are written ahead of the run's own ledger lines, so a failing case's tail is still the bot's tasks. These lines are how the three errors were found.
- Case `cases/168-arrow-shielded` (Part of #168): rs-l06-b11, cut 68,400, recorded death 69,400, status fails. The bot stands at its furnace in a collect-ingots and eat loop with the shield in its off hand, one skeleton 9 blocks off, "no way to Skeleton ... waits 600 ticks while health holds"; it never raises the shield and never leaves the spot.

**Tests.** `a_sight_line_passes_over_a_partial_block_and_not_through_it` and `a_skeletons_arrow_flies_over_a_partial_block_and_not_through_a_cube` (crates/sim/tests/arrow.rs); `eating_does_not_raise_the_off_hand_shield` (crates/sim/tests/life.rs).

**Evidence.** Probe 48993282540 on the same three fixes (then on issue-case-route): sim arrow tests 7 passed, life 7 passed, clippy on sim and bot clean; `case 168-shielded-rs-l06-b11-68400 (#168): Stopped { at: 69120, why: "died", task: "smelt" }`, 6 of 11 arrows landed (recording: 69,400, 10 of 17); `cases/168-arrow-skeleton` still dies at 50,540, unchanged.

**Not in this PR.** The skeleton's inaccuracy stays 10 (easy's value; the 26.1.2 jar gives 14 - 4 x difficulty id, 6 on normal: `AbstractSkeleton.performRangedAttack`). With 6 the shielded case still dies (69,060) and `cases/168-arrow-skeleton` lives on 3.0 health, so the constant goes on its own branch with a re-cut of that case.

**Unverified.** CI on the head (pending below).
