# Trial chamber (#168)

#168 was reopened (Dec 8, director) with this case: race 48173091290 on main 249909d6 resumed #168's beached-wreck stone_pickaxe snapshot (`race-48090188041/snapshot-stone_pickaxe-48090188041-race-48090188041-lane-5.tar.zst`), 2 lanes × 4 bots. It lost 3 of 8 bots to skeleton arrows, and 2 of those 3 were inside an active trial chamber.

## The cases, from their ledgers

- rs-l00-b03, at tuff bricks and waxed copper, y 11. At 3960 a stairs dig opened into the chamber: the trial spawner spawned skeleton 1065 at 8 and the defend fought it, "a hostile within 4", at 20 health. Skeletons 1068 and 1073 spawned at 10 and 6 in the next 40 ticks. Each arrow took 3 to 5. The fight was given up at 13, and "retreat to cover" found a cell that one of the 3 shooters saw. The bot fell from 20 to dead between 3980 and 4120.
- rs-l01-b02: a vault woke at 6420, the spawner detected the player at 6460 and spawned from 6500. The bot was dead at 6760: 1 fight, 4 under-fire retreats.
- rs-l00-b00 heard its lane-mate's spawner at 4020 but died at 13280 on the surface, to an archer at 3.8 in a Fight. That is not this wall.

## The structural cause

The plan has no idea of a trial spawner. A spawner that detects a player spawns a wave and keeps spawning until the wave is dead. The defend answers each skeleton as if it were alone: it fights the one within 4, then takes cover from all of them, while the spawner adds more. At stone tools, with 3 archers in a closed room, both answers lose.

## The fix

`plan::trial`. Its sign is a `particles_trial_spawner_*` level event (`spawn`, `detect_player` and its ominous form, `become_ominous`), which the game sends at the spawner's own block. That block must hold a trial spawner with a face to the air (`escape::exposed`): what a player sees, never X-ray. The sign counts within `ALARM_RANGE` (18) and for `ALARM_TICKS` (1,200).

- A shooter defend under an alarm is a retreat (`stance_for`, and each tick in `Defend::step`). It takes no cover. Its flee runs from the spawner, not the archer, to `trial::CLEAR` (20). Noted "trial: away from the spawner at (x, y, z) d off, <kind> <id> not fought", once a defend, counted in `Defend::trial_turns`.
- At a choice under rock with an alarm: the stairs up toward the open sky, the same way the warden leave works (#201). Noted "trial: leave the chamber", or "trial: no way up".
- Tests: `crates/plan/tests/trial.rs`. They cover an archer by an active spawner retreated from with no cover, the same archer with no spawner fought, the leave with no foe, and a hidden or stale spawner giving no alarm.

## Done (in world terms)

On the beached-wreck snapshot, no bot dies to arrows inside a trial chamber. Bots that wake a spawner leave, and the new notes are counted.

## Risks

- A bot may never reach the stairs-out if it is pinned in the chamber's corridors. Then the defend's flee from the spawner is all it has.
- Another bot of the same lane that wakes a spawner raises the alarm for every bot within 18 of it. That is a real danger too.
