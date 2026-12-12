# STATE fx-end

## Dec 11 turn 4: AFTER result (run 48858982225, 5fd01c2a, same snapshot and params)
- Crystals left per lane BEFORE 5,10,9,3,6,5,5,7 (48837477707) vs AFTER 4,7,6,10,7,6,10,6; struck 5,1,7,4,5,3 vs 6,3,4,0,3,4,0,4; deaths 3/8 both (all dragon-caused); 0/8 done both. Stub note fired (rate-limited) 200-400 times a lane in 6 of 8 lanes. Result: NEUTRAL, not an improvement. Do not merge 5fd01c2a as a fix; leave the branch.
- AFTER stops: 128 climb stops vs ~66 tops: 60 "dragon not calm" (within 40), 53 "fireball within 64", 15 perch.
- Asked the director (ask.txt) whether the stop radii may be shortened.
## Dec 11 turn 5: director 2:25 PM says shorten the radii, paired
- Branch issue-70-climb-radii (from main, no stub change): CLIMB_NEAR 40->30, FIREBALL_NEAR 64->40. Requests: ci.yml #248, AFTER race #249 (8x1, same End snapshot, cap 60000).
- BEFORE pool (main, 16 bots in 2 races: 48837477707, 48858982225 incl. the stub arm, which was neutral): deaths 3/8 and 3/8 (all dragon-caused), climbs 128 stops vs 66 tops per 8 lanes. Compare AFTER: deaths at the spikes, stops vs tops ("climb stopped" notes), crystals left/struck. Worse deaths = revert and write it down. Count firings from the existing "climb stopped" notes.
## Dec 11 turn 6: director 3:15 PM — do NOT shorten the radii; start a climb only when the window is long enough
- Radii branch issue-70-climb-radii is dropped (CI #248 green, race #249 may still run: ignore its result, never merge). Reason: director 3:15 PM.
- New branch issue-70-climb-window (from main): `window_refusal` in spikes.rs (needs blocks x 10 + 30 ticks; window = (dist - CLIMB_NEAR)/closing speed from the dragon's last two readings 10+ ticks apart; refuses only when closing >= 0.05 a tick); unit tests crates/plan/tests/climb_window.rs; ledger "spikes: climb window too short" counts refusals; climbs started = "pillar up from", finished = "pillar up to". Requests: ci.yml #264, AFTER race #265 (8x1, End snapshot, cap 60000).
- BEFORE for the pair: 48837477707 and 48858982225 (main-equivalent; ~128 stops vs ~66 tops per 8 lanes, 3/8 deaths each).
## Window arm result (run 48906790204): deaths 2/8 (not up), starts 222, tops 80 (36% vs ~30%), stops 137, window refusals 364, crystals left 10,5,7,6,8,5,8,8, 0/8. Ready as Part of #70 (ready.txt, pr-climb-window.md).
## Dec 11 10:45 PM director: stay on the dragon; window rule to READY (done: ready.txt line, Part of #70), then the next cause.
- Hypothesis for the next cause: the End-arrival kit has a bow but 0 arrows (bow kit left the overworld "0 string, arrows 0 of 16"), so every one of the 10 crystals (8 open, 2 caged) needs a 25-40 block pillar, ~1 in 3 climbs finish, and blocks refill at 1 per 40+ ticks: 0/24 bots finished crystals in 60,000 ticks on main. With arrows the open crystals need no climb (end-bow.md: 3 arrows, 3 hits).
- Test: request #346, race.yml on main, 8x1 from config/frontier-bow.toml's island snapshot (bow + 12 arrows), cap 60000. If the open crystals fall quickly and the fight reaches the perch, the fix is arrows in the End kit (the bow kit before the End: night/no hut, string, flint); else read why the arrows are not used.
## HANDOFF
In flight: #346. On finish: per lane, crystals shot ("bow: crystal N gone by arrow"), arrows left, deaths, dragon health (any below 200?), dragon blows. Then trace which overworld step loses arrows (bow_armed 68 tried; kit "night, no hut" gave up) and fix that, paired 8x1 on an armed snapshot (config/frontier-bow.toml's source: race-45882199358 lane 0 armed snapshot).
