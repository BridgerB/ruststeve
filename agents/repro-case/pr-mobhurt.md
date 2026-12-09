## Cases play the mob blows the recording shows

A case never played a mob's attack (zombie melee, skeleton arrow, creeper blast), so every "killed by ..." issue's prewall case passed in the sim. The case now carries the health each mob blow cost the bot after the cut (a damage event naming a mob as cause or direct, plus the health drop that follows it, so armour is already in it), and the sim plays each at its world tick through `Sim::replay_blow`. Older cases load unchanged (`CaseWorld.hurts` defaults to empty).

Proof, probe 48431535273 on this branch, the four death cases that passed before (k-of-n table, all "Passed" on main), cut from the races' prewall snapshots with `replay case --prewall`:

| issue | bot (run 48258574611) | recorded stop | now |
|---|---|---|---|
| #203 ready, zombie | rs-l00-b05 | 59520 | died at 59520 |
| #171 gear, zombie | rs-l02-b06 | 19580 | died at 19580 |
| #168 gear, arrow | rs-l04-b12 | 22380 | no progress for 1980, ending 24740 (stall starts 22760, within 600) |
| #175 ready, arrow | rs-l02-b12 | 50040 | no progress for 3240, ending 55440 (stall starts 52200: still elsewhere) |

3 of 4 replay their stop where 0 of 4 did. CI 48421831138 green on 193f8b0d. Unit test: `a_replayed_blow_costs_its_health_and_can_kill`.

Part of #172 (no issue closes here: this makes cases measure death issues, it fixes no bot behaviour).
