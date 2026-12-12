## fix: walks keep clear of a zombie crowd in view (Part of #171)

Case: the #171 exact prewall (beached-wreck, rs-l05-b08 of race 48481289227, lane 5), 8 x 1, cap 15,600. On main 5 of 8 bots die (zombie 3, lava 2 with zombies in the fight; race 48848470653): every bot works beside one dark cave region holding 10 to 14 zombies and zombie villagers, and a fight begun at 15 to 20 health runs 240 to 440 ticks to 0.

What changed: with 3 or more zombies (zombie, zombie villager, husk, drowned) within 24 blocks in view, every walk shuns each of them by 6 blocks (`plan::shot::crowd_seen`, `Cells::shunning_mobs`); with fewer the route is what it was. It reads what is seen, not a coordinate, so an unseen world gets the same. The branch also keeps the cells learned from blows (`Plan::learn_crowd`: 4 melee blows in 100 ticks, remembered 6000 ticks; walks shun them and targets within 10 blocks are refused), built first and not shown to help alone. Ledger notes: "crowd in view: walks keep 6 blocks from each of N zombies" (at most once in 600 ticks) and "crowd hurt here: walks and targets keep 10 blocks from <cell>".

Unit tests: `crates/bot/tests/crowd_seen.rs`, `crates/bot/tests/crowd_cells.rs`. Problem file `docs/problems/zombie-crowd.md`; brain note `pathfinding`.

### Evidence

- After, race 48949113921 (issue-171-crowd 574040fb, the same exact case, 8 x 1): 2 of 8 dead (zombie 2), 6 at the cap in stairs. "crowd in view" fired 14 times in 5 of 8 bots; "crowd hurt here" 4 times in 2 bots.
- Before, race 48848470653 (main f812e6b): 5 of 8 dead.
- Dropped on the same case and written down in the problem file: strike back from a held shaft (4 of 8, 0 firings), the retreat loop counted by furnace (5 of 8, 0 firings), the cells from blows alone (4 of 8, 15 firings, each 100 to 360 ticks into the fatal fight).
- CI: run 48953898200, green, on head fce60d1b (docs over 574040fb, whose CI 48933502764 was green). The branch merges cleanly with main 2d920ebd.

### Not shown (so Part of, not Closes)

- One arm of 8 against one arm of 8 on one world: 5 to 2 is the best of four arms on this case (4, 5, 4, 2), and 8 bots do not rule out the draw.
- The two bots that died are the two the path fired most in (6 and 5 times): shunning by 6 blocks does not get a bot out of 9 or 10 zombies.
- No bot reached gear in either arm at this cap (0 of 8 both).
- The exact sim case has not been flipped in CI.
