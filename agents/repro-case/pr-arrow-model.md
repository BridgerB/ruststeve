Part of #172 (the sim's skeleton arrows as the server has them: four parity fixes found on #168's bots, and two exact cases)

**Cause.** No exact case of a bot killed by a skeleton's arrows died in the sim at its bot's tick. Read from the cases' own ledgers, four errors in the sim's mob arrow model:

- `Sim::sight` took every block with a collision for a whole cube. A pointed dripstone tip (state 27740, top 0.6875) between the skeleton and the bot's eye ended the line, so the skeleton did not shoot (rs-l06-b11: 2 of 16 arrows landed against the recording's 10 of 17).
- `arrow_block` did the same to the arrow in flight: every arrow over that tip "ended in the block".
- `Sim::on_use_item` ignored the packet's hand. The bot's meal (a use of the main hand) raised the off hand's shield and it stayed up: arrows read "stopped by the shield" while the live bot never raised it.
- A mob's arrow had a flat base damage of 2 (about 3 health a hit) and easy's inaccuracy. The recorded bots lost 3, 4 and 5 to single arrows (rs-l04-b02 of sprint 48983295016: 5, 5, 3, 3, 3), and each sim bot was shot at the recorded place and tick and left a few health short of dead (rs-l03-b06: on 1.0 for 820 ticks; rs-l04-b02: on 4.0 at its bot's death tick).

**The jar's numbers** (26.1.2, `javap -c -p -constants` of `META-INF/versions/26.1.2/server-26.1.2.jar`; probes 48993493866 and 49012274008):
- Inaccuracy: `AbstractSkeleton.performRangedAttack`, bytecode 115 to 139: `shoot(dx, dy + horizontal * 0.2, dz, 1.6f, (float)(14 - level.getDifficulty().getId() * 4))`. `Difficulty` ids: peaceful 0, easy 1, normal 2, hard 3. The races run normal (config/race.toml): 6. The sim had 10.
- Spread: `Projectile.getMovementToShoot`: the unit aim plus `random.triangle(0, 0.0172275 * inaccuracy)` on each axis, times the speed. `RandomSource.triangle(mode, deviation)`, bytecode 0 to 17: `mode + deviation * (nextDouble() - nextDouble())`.
- Base damage: `AbstractArrow.setBaseDamageFromMob(float power)`, bytecode 0 to 33: `setBaseDamage(power * 2.0f + random.triangle(getDifficulty().getId() * 0.11, 0.57425))`, called by `ProjectileUtil.getMobArrow` (bytecode 42). Power: `RangedBowAttackGoal` (bytecode 441 to 473) passes `BowItem.getPowerForTime(getTicksUsingItem())`; `getPowerForTime`, bytecode 0 to 26: `f = t / 20; (f*f + 2f) / 3`, capped at 1: 1.0 at the goal's 20 ticks of draw. On normal: base 1.65 to 2.79.
- The hit: `AbstractArrow.onHitEntity`, bytecode 14 to 110: `Mth.ceil(Mth.clamp(velocity.length() * baseDamage, 0, 2147483647))`: 3, 4 or 5 at a skeleton's range.

**Change.**
- `Sim::sight_stop` (crates/sim/src/life.rs): the cell that ends a sight line, counted only where the line is under the block's top; `Sim::sight` is `sight_stop(..).is_none()`.
- `arrow_block` (crates/sim/src/arrow.rs): the same test for an arrow's point.
- `Sim::on_use_item(hand, sequence)`: a use of the off hand raises only a shield held there; a use of the main hand raises only a shield in the main hand, then the main hand's uses as before. crates/sim/src/lib.rs passes the packet's hand.
- `Arrow::base`: an arrow carries its base damage. A mob's is `2 + 2 x 0.11 + 0.57425 x (a - b)`; the player's own stay 2. `MOB_INACCURACY` is `14 - 2 x 4`; the spread is the jar's triangle. Each constant's comment names its class and method.
- Reading aids, in a case run only: every 300 ticks the case's ledger says where each skeleton in range stands, whether it ticks and sees the bot, the cell and state that end its sight line, and how many mob arrows were shot and landed (`Sim::shooters_report`); and how each of the first 24 arrows ended (`Life::mob_arrow_ends`). They are written ahead of the run's own ledger lines, so a failing case's tail is still the bot's tasks. These lines are how the errors were found.
- Case `cases/168-arrow-stairs` (Part of #168): rs-l03-b06 of sprint 48957518927 (main e01fdeed, lean), cut 55,200 while cutting stairs on health 10.0, before its first arrow; recorded death by a skeleton's arrow 55,540; status fails.
- Case `cases/168-arrow-shielded` (Part of #168): rs-l06-b11 of the same sprint, cut 68,400, recorded death 69,400, shield in the off hand; status fails. Not counted as #168's stop replayed (below).

**Tests.** crates/sim/tests/arrow.rs: `a_sight_line_passes_over_a_partial_block_and_not_through_it`, `a_skeletons_arrow_flies_over_a_partial_block_and_not_through_a_cube`, `a_skeletons_arrow_takes_three_to_five_health_and_not_always_the_same` (12 seeds). crates/sim/tests/life.rs: `eating_does_not_raise_the_off_hand_shield`.

**Evidence.** Probe 49012259591 (this code on main 09a986f9, before the unit test for the damage was written): cargo test -p sim exit 0; `case 168-arrow-rs-l03-b06-55200 (#168): Stopped { at: 56000, why: "died", task: "defend" }`, health 10, 6, 3, dead: 460 ticks after its bot (with the flat damage on main: 56,780, 1,240 late, probe 49005233771). `case 168-arrow-shielded (#168): Stopped { at: 68640, why: "died", task: "smelt" }`.

**Parity gaps left, said plainly.**
- parity gap: #168 168-arrow-shielded diverges at tick 68,640: the sim's bot is dead, the recorded one ate through 13 hits until 69,400. It stops "died" under its skeleton 760 ticks early (280 early before the model): outside the 600 tick bar, so it is kept as "fails" and not counted; the line is in its case.toml.
- The stale `cases/168-arrow-skeleton` (rs-l03-b04 cut 49,200, marked "passes" by issue-main-green-168): parity gap: #168 168-arrow-skeleton diverges at tick 49,200 on main: the merged planner (#414, #415) explores for animals where the recorded bot cut stairs up into the skeleton's sight. A stale case, not #168 fixed.
- Sprint 48983295016 gives no case yet: rs-l04-b02 cut 12,000, rs-l05-b02 cut 42,000 and rs-l07-b07 cut 28,800 live with this model too (probes 49012259591, 49012266705); in the first, one of three skeletons gets a sight line where the recording has several shooting. The next gap to close.

**Pre-CI probe and CI.** Pending (probe request 579 on b39e8698; the one CI after main with issue-main-green-168 is merged in).
