# #213: the hunt's standoff with an angry enderman (fx-late)

fx-late's wall file for the bot-failure signature `pearls_6|no-progress|idle` (issue #213, band late). The hunt's table is in [`pearls-hunt.md`](pearls-hunt.md); this file holds only the standoffs that ended a bot `NoProgress` in `idle`.

## Needs
A bot in the burrow with one angry enderman near keeps the hunt going: it strikes the enderman from B when it is at O, or seals and later reopens the mouth, and never sits 20 game minutes with nothing changing.

## Done (world terms)
On the issue's own pre-wall snapshot (`race-48052176584/snapshot-forest-48052176584-race-48052176584-lane-0.tar.zst`, seed jungle, one bot a lane, cap 36,000), no bot ends `NoProgress` in `idle` with an angry enderman parked at the mouth, 8 or more bots an arm, before against after.

## Risks
- The mouth dug open with an angry enderman at O: B is two high, so it cannot step in; the strike from B reaches it at O (the hunt's geometry test).
- A resync of window 0 every 200 ticks while a click is unanswered could hide a click that is slow for a reason; it is noted each time.

## Walls and causes

1. **The fight cut the reopen** (main arm 48115458398 lane 3, the signature): enderman 14 stood at O behind a seal that was over. "breach: sealed and calm" cleared the seal, but with an angry enderman present the fight row ran first and cut `pearls_task`'s reopen dig every tick; the line to its torso stayed shut, so it was "parked", sealed again (already whole), "calm" 1,200 ticks later, and round again: ten rounds over 16,000 ticks, 0 "burrow reopened" notes, `NoProgress` at 26,420. Fix: the fight and the angry hold wait while the bot is in B and the mouth is shut; the reopen digs first (note "fight: the mouth reopened first").
2. **A click with no answer** (long-cap race 47953082320 lane 0, `why` probe 48115701138): two stone pickaxes of 131 uses (slots 35 and 44, 44 held). `weapon_slot` broke the tie by the lower slot, so the fight sent a number-key swap of like for like. The server answers a click only with what changed, so nothing came back: `w.click` stayed pending, and every gate on it (the strike, `hold::toward` for the seal block) waited for good. Enderman 53 stood at 2 off with 34 health for 23,000 ticks, "breach: sealed ... Building" x39. Fixes: `weapon_slot` keeps the weapon in hand on a tie (note "weapon tie: the one in hand kept"); `Plan::click_watch` resyncs window 0 after a click is unanswered 200 ticks (note "resync an unanswered click").

## Evidence
- Main 634ffdcd (race-fxl-213a), arm 1, 48115458398: 1/4 the signature (lane 3), 1 death in fire, 2 at the cap.
- Fix 0eb14757 (race-fxl-213c), arm 1, 48136649821: 0/4 the signature, 4 at the cap; "fight: the mouth reopened first" fired in 2 bots, each followed by the two reopen digs, the fight from B and the enderman hit within 20 to 600 ticks; 1 park each against lane 3's 10.
- The second arm each side: see the PR.

## Not fixed here
The hunt's rate: a bot gets 2 to 8 pearls in 33,600 ticks from this snapshot, and every bot of both arms ends at the cap in the forest. That is the next wall of the stage, not this signature.
