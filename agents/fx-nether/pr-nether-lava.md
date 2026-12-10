Closes #328

A bot in the Nether fortress's basalt deltas died in lava after the defend's close-in step on a skeleton or blaze walked it into a two-high basalt wall for 20 ticks: it slid sideways along the wall off the ledge and fell from y 70 into the lava sea at y 29. Cause, read from lane 4's recording (controls `forward` and `jump` toward the foe, events 18539 to 18564) and the blocks round the ledge. A shooter whose foe is out of straight reach was still stepped toward whenever `safe_ahead` held, and the cell ahead was the wall's own basalt.

Fix (`crates/plan/src/defend.rs`): a shooter's close-in step is held, facing the foe, when the foe is more than `STRIKE_REACH` off the eye in height, or when a wall two blocks high (seen full blocks, `walled_ahead`) stands in the cell ahead. The height test alone was not enough: a blaze bobbing about the reach flickered it. New ledger note "close in held: <kind> <id> <n> over the eye, a wall ahead | no straight step", once a foe (`Defend.held_note_at`, serde default). Docs: wall 30 in `docs/problems/fortress-search.md`.

Evidence, #328's exact prewall case (race 48256229448 `rs-l00-b06`), 8 lanes of 1 bot, cap 15,600:
- BEFORE main 8159c177, race 48428556520: lava deaths 3/8 (lanes 0, 4, 7), 5 ran to the cap in stairs.
- Height-only fix 24c65c40, race 48439094756: 1/8 (lane 0), the note fired 0 times.
- AFTER 5bece275, race 48449199071: lava deaths 0/8, all 8 alive at the cap, the note fired 59 times in 8/8 lanes (all "a wall ahead").

Tests: `a_shooter_far_above_the_eye_is_held_not_stepped_toward` and `a_wall_two_high_ahead_holds_the_close_in_step` (crates/plan/tests/ledge_close_in.rs), green on a1bef4ee (probe 48451531241); the plan lib, close_in, foe and volley tests pass (probe 48449194928, apart from the then-unfixed wall test). The branch head 71b4e1d0 merges main; CI 48456933219.

Not fixed here: the 5 to 8 bots that run to the cap in the stairs task after surviving (#313).
