# STATE fx-end

## Dec 11 turn 4: AFTER result (run 48858982225, 5fd01c2a, same snapshot and params)
- Crystals left per lane BEFORE 5,10,9,3,6,5,5,7 (48837477707) vs AFTER 4,7,6,10,7,6,10,6; struck 5,1,7,4,5,3 vs 6,3,4,0,3,4,0,4; deaths 3/8 both (all dragon-caused); 0/8 done both. Stub note fired (rate-limited) 200-400 times a lane in 6 of 8 lanes. Result: NEUTRAL, not an improvement. Do not merge 5fd01c2a as a fix; leave the branch.
- AFTER stops: 128 climb stops vs ~66 tops: 60 "dragon not calm" (within 40), 53 "fireball within 64", 15 perch.
- Asked the director (ask.txt) whether the stop radii may be shortened.
## HANDOFF
Nothing in flight. Next: climb stop/start rules in crates/plan/src/spikes.rs (CLIMB_NEAR 40, FIREBALL_NEAR 64): e.g. start a climb only when the dragon's holding-circle phase leaves a window >= the climb's ticks (10 ticks a block), or time-to-impact for fireballs instead of distance. Needs a unit test on a hand-built world and the same 8x1 End snapshot race (race-47431591210/snapshot-end-...lane-0, cap 60000, minutes 75, via run-request). BEFORE to beat: 48837477707.
