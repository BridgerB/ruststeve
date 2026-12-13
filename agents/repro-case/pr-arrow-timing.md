# fix(sim): a skeleton's bow goal keeps its wait across sight; cases 168-arrow-three and 168-arrow-jungle (168)

Part of #172 (exact cases), issue #168 (death by a skeleton's arrow).

**What changed.** The sim's skeletons in a case replay (`Sim::tick_skeletons`) dropped a skeleton's timer whenever its sight broke and began a fresh 20-tick draw when sight came back, so one skeleton could put two arrows 21 ticks apart. Each now keeps a `BowGoal` (`attack_time`, `see_time`, the draw) as `RangedBowAttackGoal.tick` does in the 26.1.2 jar (bytecode 46-100: seeTime reset to 0 when sight changes, then +1 a tick in sight and -1 out of it; 398-486: a draw is let go only after 60 ticks unseen, and is loosed on a tick with sight after 20 of use, setting attackTime to attackIntervalMin, 40 off hard; 489-526: attackTime counts down every tick the bow is not drawn, in sight or not, and a draw starts at 0 or under). One skeleton's arrows are now 60 ticks apart at the least, and a break in sight neither ends a draw nor shortens the wait. The goal still starts on the first tick with the player in sight within 15 and ends when the mob dies, leaves 15, or goes 60 ticks unseen (the server's target goals, read in probe 49052199994, take the target with sight within follow range and keep it up to 60 unseen ticks; their random take and the 16 of follow range are not modelled).

**How it was found.** rs-l04-b02 of sprint 48983295016 (cut 12,000) lived in the sim to 19,200 where its bot died at 13,200. The sim's hurt lines (probe 49030947603) showed its bot's second arrow 29 ticks after the first, from the same skeleton 7648; the recorded bot's came about 40 ticks after. The sim's bot gave the fight up on that second arrow 36 ticks early, reached cover on 7 health, and lived; the recorded one was still in the open and took two more.

**Test.** `a_break_in_sight_does_not_shorten_a_skeletons_wait` (crates/sim/tests/arrow.rs): after the first arrow a cube stands in the line for 3 ticks; the second arrow comes exactly 60 ticks after the first.

**Cases.** Two new, both status "fails", both inside the 600-tick bar:
- `cases/168-arrow-three`: rs-l04-b02, cut 12,000, stop 13,200. Dies 13,240 (40 after its bot). It lived to 19,200 without the fix.
- `cases/168-arrow-jungle`: rs-l05-b09, cut 32,400, stop 33,520. Dies 33,880 (360 after its bot). It died 34,020 (500 after) without the fix.

Every #168 case with the fix (pre-CI probe 49055514979, release): `168-arrow-stairs` died 55,580 (was 56,000: 40 after its bot, was 460 after); `168-arrow-bamboo` died 42,360 (unchanged, 80 before its bot); `168-arrow-shielded` died 68,640 (unchanged, 760 before its bot, not counted: its parity gap stands); `168-arrow-skeleton` Passed 56,520 (unchanged, as marked).

**Brain.** `brain/ruststeve/design/server-model.md`: a bullet on what a case's skeletons model (the bow goal's timing, aim, spread, base damage, partial blocks and bamboo) and what they do not; lastUpdated and the ruststeve pin bumped. brain-check's `touches` also names `critical-hits`, whose source lines (`Life::crit`) this does not change.

**Pre-CI probe** 49055514979 on 6f300a80: `cargo test -p sim` all green (arrow 10 passed), clippy -D warnings exit 0, brain-check exit 0, the two cases cut and the six #168 cases as above.

**CI.** Run 49065119811 (request 672) on 1551081ebd0a6353af145250f1ab2d1504a01de2 (main 31dfa817 + this branch): success, every job green. Its two cases shards ran 19 cases, each as its case.toml expects: `168-arrow-three` Stopped died 13,240, `168-arrow-jungle` Stopped died 33,880, `168-arrow-bamboo` died 42,360, `168-arrow-stairs` died 55,580, `168-arrow-shielded` died 68,640, `168-arrow-skeleton` Passed 56,520; 173-surface-explore, 342-stairs-lane7, 342-stairs-up, 172-water-ladder, 173-water-pocket, 187-idle, 342-stairs-underground, 343-idle-boxed-falling Passed; 186-escape-noprogress, 188-table-dig, 395-nether-entry-b07, 395-nether-entry-b13, 218-rods-idle Stopped. No case outside #168 changed outcome (395-nether-entry-b07 stops at the same 72,000 with its last task `explore` where CI 604 had `idle`).

**Unverified.** Main has moved since (b71b9f7e, #437: the escape planner, and `186-escape-noprogress` now marked passes). The branch merges into it with no conflict; probe request 693 (wip-merge-check-timing d5047dcc = main b71b9f7e + 1551081e) runs the six #168 cases and 186-escape-noprogress on the merged result.
