Part of #225. A bot that never gets a kill moved its burrow only `burrow_move` (24) blocks from the last one each time, so it stayed in one valley: race 48498567653 lane 0 (jungle) built five burrows within about 40 blocks of each other, saw 793 endermen lately but none in line, provoked once in 87,000 ticks and ended NoProgress at tick 87,280. The wait note now says why no enderman is provoked (a diagnostic, cb2686a6): over 191 waits in race 48518152057, 56% were "no line from M or O" and 22% "beyond provoke_max".

The change: the distance a new site must lie from the burrows moved from grows with the moves made without a kill, `burrow_move` for the first move, twice for the second, three times from the third on (`pearls::move_dist`; a kill resets the count). Each move's note says `a new site 24+/48+/72+ off`. Brain note `pearl-hunt.md` updated.

Evidence (same jungle snapshot `race-48052176584/snapshot-forest-48052176584-race-48052176584-lane-0.tar.zst`, 16 lanes x 1 bot, cap 89,760, seed jungle; main arm = main + the wait note):
- main, race 48533817814: 67 kills in 1,156,240 hunt ticks = 0.58 kills per 10k; 1 lane with 0 kills; 7 NoProgress endings; 1 death (lava); 74 moves.
- fix, race 48557079803 (c5426faa): 86 kills in 1,356,820 hunt ticks = 0.63 kills per 10k; 0 lanes with 0 kills; 1 NoProgress ending; 2 deaths (a piglin spear at tick ~84,700 on lane 0 and lava on lane 15, neither in a burrow move); 82 moves of which 24 were `48+` and 12 `72+` escalations.
- The original stop (the 1/8 NoProgress dig lane of 48498567653 on main) came back on main as 7 NoProgress endings of 16 (idle or dig, hunts that stopped getting kills); the fix cut them to 1.
- Unit test `the_move_distance_grows_with_the_moves_without_a_kill`; CI green on 0c8be0cb: run 48579284541.

Not proved: kills per 10k is up only about 9%, within what two arms of 16 vary by; the NoProgress count (7 to 1) and 0-kill lanes (1 to 0) are the clearer signal. Deaths 1 to 2 are in places the move distance does not touch. The 24 exact-case route did not apply (the wall is a hunt that never gets a line, not a sim-reproducible stop), so this is "Part of".
