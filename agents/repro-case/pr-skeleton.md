Part of #172 (sim parity: skeletons draw and shoot in a case, #175)

The exact sim case did not model skeleton arrows: sim skeletons were `Still`, so the #175 cases (175-band-l00, 175-arrow-l05b09) never saw a shot, and stopped for another cause (a stairs stall).

- `Sim::tick_skeletons` (crates/sim/src/arrow.rs), on only in a case replay (`Life::mobs_shoot`): a skeleton or stray with the player in sight within 15 blocks draws 20 ticks, looses an arrow at 1.6 with inaccuracy 10 (normal difficulty, assumed), and waits 40 ticks before the next draw (`RangedBowAttackGoal`). It stands where the recording's track puts it; no strafing.
- Mob arrows fly (drag 0.99, gravity 0.05), end on a block, and hit the player's box as `arrow` damage, `ceil(speed x 2)`, after armour, a raised shield stopping it. The damage event names the shooting skeleton as its cause, as the server sends it, so the bot's under-fire logic fires.
- The case replay no longer plays the recording's own `arrow` blows when the sim shoots (they would double).

Tests: `a_skeleton_in_sight_shoots_the_player_in_a_case` (5+ shots in 400 ticks, a hit, health down, the damage event's cause is the skeleton, `hurt_by` has `arrow`) and `a_skeleton_does_not_shoot_unless_the_case_lets_it` (crates/sim/tests/arrow.rs).

Evidence (probes 48835976906, 48837502937 on this code plus the two #175 case commits from wip-175-case): in 175-band-l00 the sim skeletons shot 3 arrows and 1 landed at about server tick 144800 (real: first arrow 144680), and the bot answers as the real one did ("under fire from one archer ... to cover"). The case does NOT yet replay the death at 146700: the bot then takes cover and survives, because its path diverges from 144920 (real: walk to log; sim: stairs up toward the log, a world/knowledge gap) and the real death's skeleton 734 is not among the sim's mobs. 175-arrow-l05b09 still stops at 71900 with a stairs stall and its skeleton never has sight. Parity: #175 replays 0 of 2; the shooting gap is closed, the next gaps are named above.

Unverified: the shot spread at the races' difficulty; no strafing or backing off.
