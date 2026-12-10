## fix: the water escape refuses a bank whose way leaves a ledge (Part of #326)

The swim relocate (`Escape::swim`, walked by `Escape::step`) steers straight at its bank. From the prewall snapshot of rs-l01-b00 (race 48445167687, beached-wreck) the bot walks from (78, 47, -31) off a 14-block drop to (82, 33, -35): health 20 to 8 in one step ("hit fall"), and the zombies at the foot finish it. The task ends are "swim" and "craft" in the issue's own cases.

Change: on land (not in water, on the ground, not yet there) with a water-escape target, `ledge_ahead` looks 0.8 and 1.6 blocks along the yaw for a column with no floor and no water within 3 cells under the feet; if it finds one the bank is refused, the target dropped and another chosen. Each firing writes the ledger note "escape: a ledge ahead, the bank refused" (counted as `Escape.ledges`). `Task::Swim` now drains the escape's notes into the ledger (before, a swim's escape notes were never written, so any path there read as fired 0 times). Test: `crates/bot/tests/escape_ledge.rs` (a pit ahead is a ledge; a floor and water under the way are not).

### Evidence (same exact prewall snapshot, `race.yml -f start=snapshot -f exact=true -f seed=beached-wreck`, 1 bot a lane, cap 4000)

- main (75fbbcd family), 8 bots: races 48459259373 (4/4 died to a zombie, 3 with the 20 to 8 fall) and 48466994119 (2 falls; 2 zombie deaths and 1 arrow): damaging falls 5/8, deaths 7/8.
- this branch, 8 bots: races 48470589817 (4/4 reached the cap) and 48475300673 (3 cap, 1 arrow death; its one "hit fall" was a 0-damage fall at tick 8960, before the swim): damaging falls 0/8, zombie deaths 0/8, deaths 1/8.
- New path fired: "a ledge ahead, the bank refused" 2 times in each of 7 bots' ledgers (6 of 8 reached the swim in the second batch; race 48470589817 gave 8, race 48475300673 gave 6 = 14 firings in total).
- CI: run 48475330087, green, on head 506a5b4d.

### Not shown

- The issue's signature is zombie_villager at gear; it never reproduced (0/8 in two arms at its own snapshot), so this is "Part of #326", not "Closes". The deaths fixed here are plain zombies after the fall at the same stage.
- 4 and 8 bots from one snapshot (one world); the first after-arm race (48462811159) had no firings visible because swim notes were not drained.
