# A zombie crowd on the way (#171, gear: killed by zombie)

Status: shipped as Part of #171. Deaths on the exact case 5/8 on main, 2/8 with the crowd in view shunned; the stop is not gone.

## The case
The exact prewall of rs-l05-b08 (beached-wreck, race 48481289227 lane 5), 8 x 1, cap 15,600. On main (race 48848470653, f812e6b): 5 of 8 dead (zombie 3, lava 2 with zombies in the fight), 3 at the cap, gear 0 of 8. Every bot works beside one dark cave region (y -18 to -34, x -50 to -114, z -49 to 80) at ticks 22,000 to 25,400 and sees 10 to 14 distinct zombies and zombie villagers there, with skeletons and creepers. Fights begin at 15 to 20 health and run 240 to 440 ticks to 0, 7 to 30 swings: a horde, not a duel.

## What did not work (dropped, written down)
- **Strike back from a held shaft or pillar** (issue-171-reach 72799bc7): 4/8 deaths, 0 firings in 8 bots (race 48869592310).
- **The retreat loop counted by furnace, not by foe** (41fceb80): 5/8 deaths, 0 firings (race 48885176855).
- **Cells learned from blows alone** (issue-171-crowd 1961e96f): 4/8 deaths, "crowd hurt here" 15 times in 7 of 8 bots (race 48929634358), each 100 to 360 ticks into the fatal fight: a region learned from blows cannot save a bot already in the horde.

## What is built
- `plan::shot::crowd_seen`: 3 or more zombies (zombie, zombie villager, husk, drowned) within 24 blocks in view make every walk shun each of them by 6 blocks (`Cells::shunning_mobs`); fewer, the plain route. Seen, not felt: it acts before the first blow. No coordinate: an unseen world gets the same.
- The cells learned from blows stay (`Plan::learn_crowd`: 4 melee blows in 100 ticks, remembered 6000 ticks, walks shun them, targets within 10 refused).
- Ledger: "crowd in view: walks keep 6 blocks from each of N zombies" (once in 600 ticks), "crowd hurt here: walks and targets keep 10 blocks from <cell>".
- Tests: `crates/bot/tests/crowd_seen.rs`, `crates/bot/tests/crowd_cells.rs`.

## Raced
Race 48949113921 (issue-171-crowd 574040fb, the same exact case, 8 x 1): 2 of 8 dead (zombie 2, lanes 0 and 4), 6 at the cap in stairs, gear 0 of 8. "crowd in view" 14 times in 5 of 8 bots (lanes 0: 6, 4: 5, 1, 3, 5: 1 each); "crowd hurt here" 4 times in 2 bots (the two that died). Main 5 of 8.

## Not shown
- One arm of 8 against one arm of 8, one world: 5 to 2 is the best of four arms on this case (4, 5, 4, 2) but 8 bots do not rule out the draw.
- The two bots that died are the two the path fired most in: shunning by 6 blocks does not get a bot out of 9 or 10 zombies.
- No bot reached gear in either arm (cap 15,600).
- The exact sim case has not been flipped in CI.
