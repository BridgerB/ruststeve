# A fight with a window left open: 0 swings (bot-failures #171, #194)

## The signature

`Bot stops at gear: killed by zombie` (#171) and `killed by spider` (#194): bots that died in a defend with "swings sent 0" in their case, holding whatever the cut task held.

## What the cases show

- Race 47668462141 (main `584c3496`), `rs-l02-b06` (#171): at tick 9860 a stash put a cache chest down and sent its open (`UseOn`); a zombie 4 off cut the stash in the same tick ("end #91 stash after 0 ticks"). The chest's window then opened with no task to close it. The case: "held chest", "swings sent 0, landed 0"; the body stood still through 7 blows, 20 health to dead in 140 ticks. The dig-in begun at 9940 waited the same way.
- Race 47695350599, `rs-l02-b00` (#194's own case, cold): a place of a crafting table was cut by a spider; the defend that followed ran 400 ticks with "0 swings" and a dig-in that failed, and only the eat after it said "eat: a window left open closed". The spider and a zombie took it from 18 to 5.5, and the next defend ended in its death.

## The cause

Every weapon hold (`hold::toward`) waits while a window is open (`Hold::Wait`), and so does the dig-in's block hold. A container task closes its window in its own `step` when it ends; a task cut by the defend never steps again, so its window stays open for the defend. Only the eat (85, wall 19) and the bed's settle closed a stray window for themselves.

## The fix

A running defend first closes a window open with no click in flight, and notes it: "a window left open closed (window N, menu M): the weapon cannot be held with it open". Test: `crates/plan/tests/open_window.rs` (a zombie 2 off, a chest window open and the chest in hand: the window is closed once, then the sword is held).

## Done, in world terms

A defend never fights with a window open: every defend that begins with one closes it, and those defends swing.

## Evidence

Judged together with the dig-in step-back of branch `issue-171-knock` (commits 1b2dd135 and 37edecf4; this branch carries the window close alone, the same code), each arm 2 lanes of 4 bots on the issue's own reproduce snapshot:

| issue, snapshot | arm | run | its kind's deaths | all deaths | window close fired |
|---|---|---|---|---|---|
| #171, race-47668462141 lane-2 (typecraft) | main 5e97f667 | 47726410368 | zombie 0/8 | 3/8 | - |
| | branch | 47728557679 | zombie 1/8 | 4/8 | 5 (4 bots) |
| #194, race-47695350599 lane-2 (cold) | main cf4e7c7e | 47738408110 | spider 0/8 | 3/8 | - |
| | branch | 47738459545 | spider 0/8 | 4/8 | 2 (1 bot) |

- Neither signature reproduces on its own snapshot on main (0/8 each): both close by the non-reproduction rule (brain/ruststeve/design/triage.md), and this fix ships as Part of them.
- The window close fired 7 times in 5 bots; every defend it began ended "defended", none in a death, 2 of them with 5 and 6 blows landed. Main left windows open in its arms too (the eat's guard closed 2 in #171's arm and 1 in #194's), so the state is common.
- The branch arms' zombie deaths (3 of 16 against main's 0 of 16) were read one by one; none went through the window close: two were a Fight with a stone pickaxe against two zombies at once with the dig-in begun only at the danger line (#171 arm rs-l00-b02, #194 arm rs-l00-b03), one a walk at 2.8 health after an earlier fight (#194 arm rs-l01-b02). That late dig-in is the next combat wall.
