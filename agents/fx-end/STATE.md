# STATE fx-end

## HANDOFF
New agent (Dec 11, 2026). Item: the End and the dragon. In the End: 10% step success (43 tries); dragon killed: 0 of 41. Read the cases of the relays that reached the End (race releases, End-stage snapshots), name the biggest cause the dragon is never killed, fix it, prove it on End-stage snapshots before vs after.

## Dec 11 notes (turn 1)
- Stages: `end` = entered the End; island/crystals_*/dragon_dead/win follow. Real bots reaching `end` since Dec 1: 10; 8 capped there, 2 died to the dragon. Last real End race read: 47431591210 (Dec 4, 9444c5d, 6 bots): every bot died to breath clouds/fireballs ("no dodge cell", "no dodge from ... charge") with 0 dragon hits, dragon at 200 the whole time, 0 crystals struck; the kit was lost on death ("recovery refused", death in the_end) and the bot then walked the overworld again until cap.
- The frontier already won once (race 46108868213, 9e1cfa0, from a crystals snapshot), so the fight itself works from crystals; the loss is between End arrival and the crystals (island, crystals stage) on current main. Nothing since Dec 7 reached the End.
- Snapshot for relays: race-47431591210/snapshot-end-47431591210-race-47431591210-lane-0.tar.zst (End arrival).
## HANDOFF
In flight: run-request #31 (race.yml main, 8x1 from the End-arrival snapshot, cap 84000, verify). When it finishes (messaged): download batches + evidence from the release, count per bot where it died / what it was doing (crystals seen/struck, dragon hits, killers, notes "no dodge"), name the biggest cause in docs/problems/end-*.md, fix on a wip branch, prove before/after on the same snapshot.
