# STATE fx-end

## Dec 11 turn 4: AFTER result (run 48858982225, 5fd01c2a, same snapshot and params)
- Crystals left per lane BEFORE 5,10,9,3,6,5,5,7 (48837477707) vs AFTER 4,7,6,10,7,6,10,6; struck 5,1,7,4,5,3 vs 6,3,4,0,3,4,0,4; deaths 3/8 both (all dragon-caused); 0/8 done both. Stub note fired (rate-limited) 200-400 times a lane in 6 of 8 lanes. Result: NEUTRAL, not an improvement. Do not merge 5fd01c2a as a fix; leave the branch.
- AFTER stops: 128 climb stops vs ~66 tops: 60 "dragon not calm" (within 40), 53 "fireball within 64", 15 perch.
- Asked the director (ask.txt) whether the stop radii may be shortened.
## Dec 11 turn 5: director 2:25 PM says shorten the radii, paired
- Branch issue-70-climb-radii (from main, no stub change): CLIMB_NEAR 40->30, FIREBALL_NEAR 64->40. Requests: ci.yml #248, AFTER race #249 (8x1, same End snapshot, cap 60000).
- BEFORE pool (main, 16 bots in 2 races: 48837477707, 48858982225 incl. the stub arm, which was neutral): deaths 3/8 and 3/8 (all dragon-caused), climbs 128 stops vs 66 tops per 8 lanes. Compare AFTER: deaths at the spikes, stops vs tops ("climb stopped" notes), crystals left/struck. Worse deaths = revert and write it down. Count firings from the existing "climb stopped" notes.
## HANDOFF
In flight: #249 (CI #248 green: run 48880301234)  (AFTER race, issue-70-climb-radii). On finish: tally deaths, stops/tops, crystals left vs BEFORE; if deaths not worse and tops up, run a second AFTER race for 16 bots; else revert and write it down in docs/problems/end-crystals.md.
