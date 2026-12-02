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
