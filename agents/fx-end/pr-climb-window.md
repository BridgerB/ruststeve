A climb of the End's crystal pillars now begins only when the dragon's closing speed leaves a window long enough to finish it: the climb needs about 10 ticks a block plus 30, against the ticks until the dragon is within CLIMB_NEAR at the speed read from its last two readings (10 or more ticks apart). It refuses only while the dragon closes at 0.05 blocks a tick or more. FIREBALL_NEAR and CLIMB_NEAR are unchanged. A ledger note "spikes: climb window too short" counts refusals; "pillar up from" and "pillar up to" count climbs started and finished. Unit tests in crates/plan/tests/climb_window.rs.

Evidence, paired, 8 bots an arm, the same End-arrival snapshot (race-47431591210 lane 0), cap 60000:
- before (main), two races 48837477707 and 48858982225: deaths 3/8 and 3/8, about 128 stops against about 66 tops per 8 lanes, crystals left averaging 6 to 7, 0/8.
- after (this branch), race 48906790204: deaths 2/8 (breath 1, fall 1), 222 climbs started, 80 finished (36 %, against about 30 %), 137 stops, 364 window refusals, crystals left 10,5,7,6,8,5,8,8, 0/8.
- shortening the radii instead (CLIMB_NEAR 30, FIREBALL_NEAR 40, race 48895315279) raised deaths to 5/8 and was dropped.

Unverified: the rule moves the finish rate a little and deaths did not rise, but no crystal count improved and the dragon is still never hit; it is a "Part of" step. CI green: run 48887464854.
