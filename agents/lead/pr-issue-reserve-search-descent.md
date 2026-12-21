## The stronghold search digs past the climb reserve (off by default)

**What changed.** `[tool_reserve] search_digs = 0` (off). With a floor set, the climb reserve no longer holds the search's digs back for a climb out for wood while the bot is at the fix or in the stronghold and holds at least that many pickaxe uses. `search_digs_on(searching, uses, floor)` is pure; each hold is counted (`reserve.search_climbs_kept`) and noted: "stronghold search: no climb out for wood". Nothing changes on main until the number is set.

**Why.** The climb reserve wants 3 uses a block up to y 64 plus 36. At y -30 that is over 300 uses, so a bot that reaches the stronghold's depth with 180 to 340 uses is sent back to the surface for wood in the middle of its search. Counted before the change: 5 of 15 bots that arrived at the fix were held this way (runner requests 1798 lane 1, 1817 lane 2, 1847 lane 3, 1857 lanes 0 and 1; the run ids are in the fleet journal).

**Evidence (race copies, switch at 131).**
- Race 50719279084 (jungle, 3 lone bots): "tool reserve: climb out for wood" after an arrival 0 times in 3 lanes; lane 1 wrote the new note 3 times over 34 holds (313, 250 and 173 uses against 324 to 330 wanted) and searched to the cap.
- Race 50721398164 (mountain-portal, 3 lone bots): lane 0 reached the stronghold with no climb after its arrival; lane 2, under the floor at 117 uses with no wood at all, climbed out as it should.
- Neither race is a paired verdict on passes: the switch stays off here and goes on only with the stronghold set.

**Checks.** Unit test `the_search_digs_past_the_climb_reserve_only_when_asked` (tests/overland_stronghold.rs). Probe run for request 1877: clippy clean, plan tests pass. Full CI on the head 5745eb59: run 50742926219, green.

**Unverified.** No paired race on passes for this switch alone. 131 (a stone pickaxe's uses) is the only floor tried.
