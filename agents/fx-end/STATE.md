# STATE fx-end

## HANDOFF
New agent (Dec 11, 2026). Item: the End and the dragon. In the End: 10% step success (43 tries); dragon killed: 0 of 41. Read the cases of the relays that reached the End (race releases, End-stage snapshots), name the biggest cause the dragon is never killed, fix it, prove it on End-stage snapshots before vs after.

## Dec 11 notes (turn 1)
- Stages: `end` = entered the End; island/crystals_*/dragon_dead/win follow. Real bots reaching `end` since Dec 1: 10; 8 capped there, 2 died to the dragon. Last real End race read: 47431591210 (Dec 4, 9444c5d, 6 bots): every bot died to breath clouds/fireballs ("no dodge cell", "no dodge from ... charge") with 0 dragon hits, dragon at 200 the whole time, 0 crystals struck; the kit was lost on death ("recovery refused", death in the_end) and the bot then walked the overworld again until cap.
- The frontier already won once (race 46108868213, 9e1cfa0, from a crystals snapshot), so the fight itself works from crystals; the loss is between End arrival and the crystals (island, crystals stage) on current main. Nothing since Dec 7 reached the End.
- Snapshot for relays: race-47431591210/snapshot-end-47431591210-race-47431591210-lane-0.tar.zst (End arrival).
## HANDOFF
In flight: request #196 (race.yml main, 8x1, End-arrival snapshot, cap 60000, minutes 75; #31 failed: cap 84000 needs minutes>=90). When it finishes: read per-bot ledgers, name biggest cause, fix on wip branch, prove before/after.

## Dec 11 turn 3: evidence and fix
- BEFORE: race 48837477707 (main f812e6b, 8x1 from the End-arrival snapshot, cap 60000): 0/8 crystals done; 5 capped with 3-7 crystals left, 3 died (breath 1, fall.assist 2); dragon at 200 all run (never lands for a blow while crystals stand).
- Cause: the crystal pillars. Per lane 27-34 climbs begun, ~9 reach the top; 2/3 stopped by a fireball <=64 off, dragon not holding >=40 off, or the perch. Each stop leaves a stub; lane 3 left 8 stubs at one spike [-13,-40] (97 high) and started a new pillar from the ground on another axis each time ("too few blocks" ~180 a lane); end stone mines at ~40 ticks a block but only when the dragon is not landing, so the stock (39 wanted per pillar) refills slowly.
- Fix (5fd01c2a, branch issue-70-tallest-stub): `chosen_approach` resumes the tallest standing stub, not the first on record; ledger note "spikes: the tallest stub resumed" counts firings. No unit test yet (no builds here): CI is the check.
- Not done: a threshold change for start/stop of climbs (starts at dragon 41 off, stops at 39 off: no hysteresis) — next candidate if the stub fix is not enough.
## HANDOFF
In flight: AFTER race request #212 (CI #211 green: run 48852507204 on 5fd01c2a) (race.yml on issue-70-tallest-stub, same snapshot/params as BEFORE 48837477707). When #212 finishes: compare crystals struck/left, "tallest stub resumed" firings, deaths vs BEFORE. When #211 finishes: fix fmt/clippy/test failures. If the stub fix is not enough, fix climb start/stop hysteresis (spikes.rs CLIMB_NEAR rules). Then write pr-<slug>.md + ready.txt line.
