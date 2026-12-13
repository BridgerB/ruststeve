# test(cases): the exact case of #167 (ready, the cap in stairs)

Part of #167. Adds `cases/167-cap-rs-l04-b00`, status `fails`, a cap case (`stage_by = 72000`). Cases only, no code.

The source: rs-l04-b00 of race 49023496239 (main 8d962a1c, cold, from spawn, cap 72,000), hal's cut at 57,600. The bot held no pickaxe and could make none ("tool reserve: climb out for wood", 0 uses left), climbed "stairs up toward the log" to a log it had no walk to, sheltered the night, and was in the same stairs at the cap. Its last stage was gear at 18,000. The recorded end: task stairs at (-166.46, 58.00, -419.40).

Evidence: probe 49105824728 on main 8b7f1fd4: `case 167-cap-rs-l04-b00 (#167): Stopped { at: 72000, why: "no stage past the case's by tick 72000", task: "stairs" }`, expected Fails. The sim's bot follows the same story (the reserve's climb for wood at 53,166 with 0 uses, the night shelter at 60,763, the stairs to the log at 71,400) and its body at 72,000 is (-166.456, 58.0, -419.40), the recorded end place.

Parity gap (not in this PR): the other cut of the same race, rs-l05-b13 at 45,600, passes in the sim ("reached ready" at 59,400). Both follow the same escape-wall loop to about 48,740, but the real bot takes `in_wall` hits from falling gravel (health 20 to 10 by 48,840, gravel picked up) and ends wedged at (-302, 44, -85) to the cap; the sim has no falling blocks and no suffocation (no gravity on gravel or sand in crates/sim), so its bot digs (-304, 43, -85) instead and climbs out from 49,200. That is the old #197 gravel gap, now taken.

CI: run 49108254551 (request 784), green on the head 97e4de50: all 23 cases as their files say; `case 167-cap-rs-l04-b00 (#167): Stopped { at: 72000, why: "no stage past the case's by tick 72000", task: "stairs" }`, expected Fails.

k of n (counted from CI 49108254551's case lines; 149 open bot-failure issues at 6:25 AM): 5 of 149 once merged: #167, with #168 (168-arrow-three, 168-arrow-stairs), #188, #218 and #395. #186 no longer counts: its case passes on main since 34e50985 (fx-stall's pocket fix).
