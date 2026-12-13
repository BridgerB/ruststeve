# test(cases): 186-shelter-box, boxed under water at its own night shelter

Part of #186. Adds `cases/186-shelter-box` with status `fails`. It is a cap case (`stage_by = 55000`). The PR adds cases only, no code.

The source is rs-l00-b00 of fx-stall's req 680, run 49126459247: main b363550c, seed shore, run exact from the #176 prewall rs-l03-b06 of race 48433277383 lane 3, 8x1, to tick 55,000. All 8 lanes ended the same way: at the cap, at stage gear, at (-64.55, 33.0, 416.5), with task idle and "12 tasks failed in a row with none done". The story in each lane:
- the air guard's swim;
- a night hut round (-65, 33, 416) from 39,960;
- the bed cell (-85, 15, 438) dug and refused;
- "stairs kept dry ... Boxed after 0 stairs (5 turned from water beside)", then relocations until the cap.

The case is cut at 39,600, the checkpoint before the hut.

Evidence: on main b363550c (probe 49130661899) the case reports `Stopped { at: 55000, why: "no stage past the case's by tick 55000", task: "idle" }`, expected Fails. It hits the same wall: the bed cell refused, then "stairs failed: Boxed after 0 stairs (10 turned from water beside)".

Parity gap, open and written in the case's comment: the sim's night hut is not the recorded one. The sim puts 21 blocks round (-65, 27, 417) from 40,428; the real bot put 6 round (-65, 33, 416) at 39,960. The case also ends about 6 blocks off, at (-70.5, 35.0, 418.3) against (-64.55, 33.0, 416.5). The director took the case as READY on that basis (Dec 13 9:15 AM).

CI: run 49132153527 (request 838) is green on d279b7b1. All 24 cases match their files; `case 186-shelter-box (#186): Stopped { at: 55000, why: "no stage past the case's by tick 55000", task: "idle" }`, expected Fails. The head 55d7652e adds only the parity-gap wording in the case's comment.

k of n (152 open bot-failure issues, the director's count at 8:50 AM): 6 of 152 once merged. #186 counts again with this case, alongside #167, #168, #188, #218 and #395.
