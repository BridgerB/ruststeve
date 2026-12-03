# The End kit's way down: a ping-pong at the portal room (fix-kit-down)

Found while racing issue 80 (the carved pumpkin) from a real snapshot. The kit's Down phase is main's, the pumpkin's or not.

## Wall 1. Point 0 and the stronghold's last steps hand the bot back and forth
- **Run:** race 46932593422 (main 515852e1, `race-80-on`), resumed from the typecraft `portal_room` snapshot of race 45800967549 lane 3, cap 72,000.
- **What happened:** the kit ran Up, Wood, Row, Cook, Eat, Bow and Pumpkin (the first carved pumpkin worn in a race, tick 47,480), and the way down reached its point 0 at (1620, 17, -36) at tick 51,420, four blocks from the room. From there to the cap, 1,660 times: "end kit: down at point 0", "stronghold last steps: dug toward (1624, 17, -36) (the tunnel's end)" (the feet a block on), then "end kit: down its own way from point 0" and a walk back to (1620, 18, -36). No progress for 13,400 ticks; the End never entered.
- **Cause:** `end_way_down` set `down_at = None` and returned `None` at point 0, so `end_kit_down` handed the call to `stronghold_task`; the next call found `down_at` empty, chose the nearest point again (point 0, now 3 off) and walked back to it. Nothing marked the way spent, and the Down phase has no clock (it is exempt from `phase_ticks`).
- **Needs:** the bot at the room's edge after its way down goes on into the room.
- **Done in world terms:** a bot that has come down its own way to the room is taken the rest of the way by the stronghold's approach, and never walked back up its way.

## Fix
- `EndPortalState::way_spent`: set once, with the note "end kit: own way down spent: the stronghold's approach from here", when the last point is reached or skipped; a spent way is never begun again. Reset with `down_at` (the cobwebs' return to the room).
- The way down's progress invariant: the nearest the feet came to the room (octile on the plane plus the height) and the tick it was first that near; no block nearer in `[end_kit] down_stall_ticks` (2,400) spends the way with the same note and why.
- Test: `crates/plan/tests/kit_down.rs`.

## Wall 2. The pumpkin's numbers were under `[iron]`, so `pumpkin = false` did nothing
- **Run:** race 46932976930 (8dacb98a, `race-80-off`: main with `pumpkin = false`), the control of race 46932593422. Its bot made shears (tick 27,920), carved a pumpkin (47,120) and wore it (47,860), as the pumpkin arm did.
- **Cause:** 8f26631f (2026-11-28) put the iron search's block, with its `[iron]` header, above the pumpkin's keys in `config/goals.toml`. Serde drops unknown keys and fills missing ones from the defaults, which equal the file's numbers: what ran was unchanged, but no change to those keys (`pumpkin`, `shears_first`, `dragon_helmet`, `whom` and the rest) took effect.
- **Consequence:** race 46943280938 (`race-kd-off`) is a second pumpkin arm too, not a control. Any comparison made since 2026-11-28 by editing one of those keys compared a thing with itself.
- **Fix:** the pumpkin's block moved back under `[end_kit]`, no number changed. Test `the_kits_keys_are_under_end_kit` in `crates/plan/tests/kit_down.rs`: every key of `[end_kit]` and `[iron]` is one its rules hold, and `pumpkin = false` reaches them.

## The re-race: the way spent once in each bot, then two other walls (no End)
Two bots on bf1e1d8a from the same snapshot (cap 96,000), both with the pumpkin on (wall 2): races 46943275877 and 46943280938. "own way down spent" fired once in each (ticks 48,500 and 49,140, both "its last point skipped"), and neither went back to point 0, against 1,660 and at least 687 (by tick 64,760) times in main's two bots, races 46932593422 and 46932976930. Neither had entered the End (46943280938 read at tick 72,000).

## Wall 3. The last steps pace under a brick straight overhead
- **Run:** race 46943280938, from tick 57,240: at (1632, 13, -30), the brick at (1632, 17, -30), four over the feet. Over 2,000 each of "stronghold wall step: walk to (1633, 13, -30)" and the walk back; no progress for 14,760 ticks by 72,000.
- **Cause (read at the ledger's lines 57,240 to 57,320):** `axis_toward` answers east for a brick on the feet's own column, so the wall step walks a block off; from there the axis is west, and it walks back. The tunnel has 0 steps (its end is within reach), and the stairs up, which would take the height, come after the wall step and were never reached. Nothing counted the walks.
- **Fix (80b):** a brick straight overhead is not the wall step's ("stronghold wall step: brick overhead"): the caller's stairs up take it. And the wall step's progress invariant: more than `[stronghold] wall_stalls` (8) steps no nearer the brick leave it ("stronghold wall step stalled"). Test `a_target_straight_overhead_is_left_to_the_stairs` in `crates/plan/tests/kit_down.rs`.

## Wall 4. Sealed in with the silverfish
- **Run:** race 46943275877. The bot came back to the portal room (tick 51,800, "down over, over next"). At 52,960, with 3 melee foes within 6, the defend dug in and sealed over its head at (1632, 14, -39). Health went 19 to 0 from 52,960 to 53,480 by silverfish, with four porkchops eaten; death "mob silverfish".
- **Cause:** the swarm rule (issue 75) turned three silverfish into a retreat and a dig-in, with 0 cells dug (the bot dropped to its depth through cells already open). A silverfish is 0.4 wide, and a one-wide cell leaves 0.4 beside the body's 0.6: two came down with it, at 1 block in the ledger the whole time, and it ate while they bit (4 health of food, 23 of bites).
- **Fix (80b):** `footwork::fits_beside` (silverfish, endermite) are no part of the swarm, so they are fought ("small swarm fought: N foes"); a dig-in with one within `dig_in_within` is refused ("dig in refused: ... fits beside"), and a held shaft with one within 1.0 is left ("dig in broken"), where a retreat strikes above the danger line. Tests in `crates/bot/tests/footwork.rs`.

## The re-race on walls 3 and 4 (80b, a932efa0)
- **ON, race 46977586034** (from the same `portal_room` snapshot, pumpkin on, cap 96,000): shears at 26,300, the pumpkin carved at 47,620 and worn at 48,060, the way down spent once (49,100), "small swarm fought" twice by the room (51,940 and 52,100: three silverfish each, fought, no dig-in, no death), into the End at 57,620: the first bot to wear a carved pumpkin into the End. Island at 72,960, `crystals_5` by the cap. Neither wall 3's note nor its stall fired: this bot's way in had no brick overhead.
- **OFF, race 46986826160** (`pumpkin = false`, now a real switch): no pumpkin phase, back in the room at 60,980, then ended "stuck" at 66,520 (below).

## Wall 5. Crafts that fail twelve times in a row end the run
- **Runs:** race 46986826160 (OFF): twelve "craft crafting_table failed: StaleWindow" in the bow-room row, "stuck" at 66,520. Race 46975049219 (the fix from the stuck snapshot of 46943280938): six "craft oak_planks missing with every ingredient held" with dirt on the cursor ("cursor put down (Dirt 7)" twice), "stuck" at 12,860.
- **Not confirmed:** what fills the cursor or stales the window (a full pack is a guess). **Not fixed here.**
