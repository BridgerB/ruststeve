# A dig-in that never digs in: killed by zombies at gear (bot-failure #171)

## The signature

`Bot stops at gear: killed by mob zombie` (#171, 7 bots), wide race 47626280828 on main `d0f47a39`, seeds cold, typecraft, far-fortress, far-stronghold and pale-garden. Each died in a defend, among 2 to 4 zombies (several of them with a skeleton shooting too).

## What the cases show

From the race's batches, every bot's ledger:

- 16 dig-ins began (`dig in: N melee foes within 6 ...`), and 14 of them failed with "the feet left the shaft for ..." (9) or "the feet left the pillar for ..." (5). The other two were refused at the start. None got as far as "dug in at", "sealed in" or "on a pillar".
- 7 of the 14 failed within the second they began, and the rest within 20 to 60 ticks, mostly with zombie blows landing in between.
- rs-l06-b05: three zombies, a dig-in at 20 health at tick 20,560 under (13, 120, 84). Two blows, then at 20,620 "the feet left the shaft for (12, 120, 84)", and the fight went on in the open. 20 health to 5.4 in 140 ticks, dead at 20,920.

## The cause

`DigIn` takes the feet's cell when it begins as the shaft's mouth, and fails the moment the feet leave that column. The body is rarely still then: the retreat that came before was moving it (a sprint slides about a third of a block after the keys are let go), and each zombie blow knocks it back. So the dig-in ends before its first block breaks, and the defend marks it failed (`dig_in_failed`) and does not try again in that fight.

## The fix

Knocked into a cell beside the mouth (within 1.5 of its middle) before anything is dug or placed, the dig-in steps back in for up to `STEP_BACK_TICKS` (40), and keeps the dig under way: "dig in stepped back: knocked to ...". The first try, which began again at every new cell, made five fresh mouths in 40 ticks for race 47647520810's rs-l00-b00, which was knocked back and forth across one cell edge, so nothing got dug. Farther off: when the feet leave the mouth before anything is dug (or, for a pillar, before anything is placed), the dig-in begins again from the feet's new cell, at most `dig_in::MOVES` (6) times. Each restart is noted: "dig in moved: the feet left the <shaft|pillar> at <c> for <f> before it began; again there (n of 6)". Once a cell is dug or a block placed, a move still ends the dig-in as before. `until` (the dig-in's ticks) still bounds the whole thing.

## Done, in world terms

On the issue's own snapshots (race 47626280828's stone_pickaxe snapshots of the lanes these bots died on), a bot in a zombie swarm gets dug in (a "dug in at" or "on a pillar" note), and the zombie deaths fall from main to this branch over 8 or more bots an arm, with the "dig in moved" notes counted.

## Evidence

Paired on the issue's reproduce snapshot (`race-47668462141/snapshot-stone_pickaxe-47668462141-race-47668462141-lane-2.tar.zst`, typecraft), 2 lanes of 4 bots an arm, cap 36,000:

| arm | run | zombie deaths | other endings | "a window left open closed" (defend) | "dig in stepped back" | "dig in moved" | "dug in at" |
|---|---|---|---|---|---|---|---|
| main `5e97f667` | 47726410368 | 0/8 | 2 skeleton arrow, 1 drown, 5 cap | (no such path; the eat's own guard closed 2) | - | - | - |
| this branch `1b2dd135` | 47728557679 | 1/8 | 1 skeleton arrow, 1 drown, 1 lava, 4 cap | 5 (4 bots) | 1 | 0 | 0 |

- #171 does not reproduce on its own snapshot on main (0/8), so it closes by the non-reproduction rule (brain/ruststeve/design/triage.md); these fixes ship as Part of #171.
- The window path's 5 firings: each defend it began ended "defended" (no death), 2 of them with 5 and 6 blows landed. On main the same defend would have held the open window and swung 0 times, as rs-l02-b06 did. Main left windows open in 2 of 8 bots too (closed later by the eat's guard), so the state is common.
- The branch's zombie death (`rs-l00-b02`, tick 20,880) is not either path's: a Fight at 20 health with a stone pickaxe against 2 zombies, 20 to 8.2 in 120 ticks, then a dig-in at 6.3 with both within 3; it stepped back in once and died 20 ticks later. The next wall: the dig-in (or the retreat) comes at the danger line, too late against two zombies' blows of 3 each 20 ticks; see "Next" below.

## Next

Two zombies at once with no sword and no armour take 6 health a second. The danger line (8) leaves under 30 ticks: less than a 3-deep shaft takes to dig. A Fight against 2 or more melee foes should begin the dig-in (or the retreat) while health still covers the dig, from the blows due, not from a fixed line.

## A second cause: the window a cut task left open

Race 47668462141 (main `584c3496`), lane 2, `rs-l02-b06`: at tick 9860 a stash put a cache chest down and sent its open (`UseOn`), and a zombie 4 off cut the stash in the same tick ("end #91 stash after 0 ticks"). The chest's window then opened with no task to close it. Every weapon hold (`hold::toward`) waits while a window is open, and so does the dig-in's, so the defend returned `Hold::Wait` on every tick: the case says "held chest", "swings sent 0, landed 0", and the body stood still through 7 blows, 20 health to dead in 140 ticks. The dig-in at 9940 waited the same way.

The fix: a running defend first closes any window open with no click in flight, and notes it: "a window left open closed (window N, menu M): the weapon cannot be held with it open". The same rule the bed's settle (beds) and the eat (85, wall 19) already keep for their own tasks. Test: `crates/plan/tests/open_window.rs`, a zombie 2 off, a chest window open and the chest in hand: the window is closed once, then the sword is held.

The structural point: the stash's close sits in its own `step`, which never runs once the task is cut, so a cut container task leaves its window for whatever comes next.
