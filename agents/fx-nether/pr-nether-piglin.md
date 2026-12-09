Closes #302

Piglin arrows were never counted as being under fire, so a bot tunnelling in a fortress took them with no defend (lane 5 of the BEFORE race went 16.3 to 1.0 hp). `defend::under_fire` now counts an arrow hit whose cause is a piglin, and the nearest piglin in ranged_radius with a line is the foe. `Defend.fired_on` (serde default) keeps that shooter for reach and cover_step; without it the defend ended at once past defend_radius 4 and the bot sprinted back into lava.

Evidence, exact prewall case rs-l01-b04, 8 lanes x 1 bot:
- BEFORE main cd1beb81, race 48378750778: deaths 2/8 (1 piglin arrow, 1 lava), 42 piglin arrow hits in 6/8 lanes, 0 under-fire notes.
- AFTER 53f8c94c, race 48413432489: deaths 0/8, 9 hits in 5 lanes, note "defend Piglin N (under fire)" fired 5, retreat to cover 13, 8/8 alive at the cap with hp 19-20.

Tests: a_piglin_bolt_with_the_piglin_in_line_is_under_fire, a_piglin_bolt_defend_walks_to_cover_and_does_not_end_at_once. Wall 29 in docs/problems/fortress-search.md is added; its Judged line is not filled in yet.
