# Nether entry, phase C: from the kit to the portal (fx-gear, Part of #312)

Walls 1 to 3 (a stair over a cave floor; stairs cut into cave water; a lit portal left for the nether kit's wood) were judged and dropped on issue-fx-gear-ledge, issue-fx-gear-wetcut and issue-fx-gear-litportal (this file there carries them). This branch is on main with cast-first (#455).

## Wall 4: the time from the kit to lava, and the climb for logs in it

- Seen: sprint 49131515250 (main b363550c, 112 bots from spawn on the 8 scoreboard worlds, cap 72,000): 30 in the Nether or further. Bots that entered and bots that did not spend the same ~31,000 ticks after the `iron_kit` stage (director/sprint-49131515250.md).
- Where the time goes, from the ledgers (medians, bots holding the kit; the tick of the `iron_kit` stage, "cast first: logs before the descent", "cast first: no second stocking", the first senses row at y -40 or under, the first cast):
  - the rest of the kit (more iron, smelting, a water bucket, flint): 9,580 ticks, kit to the cast-first gate (65 bots);
  - **the climb for logs: 5,700 ticks** (56 bots), gate to "no second stocking": the kit is made under rock (y 10 to 35) and cast first wants 4 logs held, so the bot goes up to the surface (y 60 to 160) for them;
  - the descent: 8,120 ticks (52 bots), "no second stocking" to y -40, by own stairs from where the logs were cut (the surface), about 120 stairs;
  - depth to the first cast: 6,900 (entrants, 19) and 7,800 (missed, 9);
  - the cast to the Nether: 4,460 (entrants, 24).
- Cause of the climb: the gate counts logs only. `world::stage::READY_LOGS` is "a table and sticks for a dozen stone pickaxes" (32 sticks' worth, the lava hunt's measure in `hunt_wood`), but at the kit tick the bots held a median of 21 sticks, 0 planks, 1 log, and most carried a table: the needs planner turns the stocking's 14 logs into sticks early (968 "craft stick ... toward gear-lean" starts in the sprint). At the gate, 23 of the 70 bots it sent up already held the worth in logs, planks, sticks and a table (the same 23 whether counted in planks or sticks' worth); their 21 trips summed 154,800 ticks (median 5,600), and each then cut stairs down from the surface, not from the kit's depth.
- Fix (issue-fx-gear-castwood 6d6b4df4): the gate passes on the wood held in any form, `hunt_wood::cast_wood` (`fortress_search::wood_sticks` and a held table's 8) against `READY_LOGS` x 8; noted "cast first: the wood held is the logs' worth" when it passes with fewer than 4 logs. Tests: crates/plan/tests/cast_first.rs (a table and 24 sticks pass and are noted; a table and 20 do not; 4 logs held, silent).
- Not touched: the other 47 bots were short of the worth at the gate (their sticks spent between the kit and the gate, on ladders and the portal's rows) and still climb. The stick overmaking is the next cut if this one holds.
- Gate before a race: cases cut at the gate tick from rs-l06-b04 (15,800) and rs-l04-b09 (22,760) of the sprint's recordings (probe 875); the new path must fire in the sim and the bot go down from where it stands.
