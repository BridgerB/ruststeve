# #70's End bar: deaths in the dragon fight after L5

Issue 70's End bar: knockback and charge deaths lower, wins no worse. L5 (docs/problems/strafe.md) was judged and reverted on 2026-12-02. This file is issue70b's: the next structural causes read from End ledgers, their fixes, and the judgment.

The evidence is from real snapshots only: `race-46101740935/snapshot-crystals_1-46101740935-race-46101740935-lane-0.tar.zst` (seed typecraft, one End world), one bot a lane, cap 48000. That snapshot predates gen-xray (Nov 28), so its bots carry X-ray memory from before the snapshot; both arms share it.

## Needs, risks, done

- **Needs:** a bot in the fight neither walks into the dragon's head nor into a breath cloud's middle.
- **Risks:** a refused walk leaves the bot where it stands; a dodge with no way left gives "no dodge cell".
- **Done in world terms:** over paired End lanes, the new arm's dragon-blow and breath deaths are no more than main's, its wins no fewer, and each new path's ledger line is counted.

## The causes read (18 bundles before this work, then the pair's own)

### L7: the walk to the low stand cuts past the head

`decide`, perched with the flame coming and the next strike the takeoff one (`crossing`), walked to `low_prep_cell` ("to a low stand, through the flame") with no check of the way. From before the head that walk crosses the head's and neck's boxes. Over 18 End bundles (46871105397, 46878662213 and the 16 L5 lanes), 26 of 58 such walks were struck within 40 ticks (35 blows), against 4 of 133 for "out of the flame's way" from the same place; four of the 13 End deaths followed one. The two groups differ in what the bot had struck, so this is not a controlled pair. Main lane 47006114005 of this pair shows it again: at 12700, from 9.6 along and 1.0 across, struck at once, 20 to 14.

**Fix:** the walk begins only where `way_clear` holds from the feet. Else out of the flame first ("out of the flame's way, no clear way to a low stand"), then legs on a ring `FLAME_ROUND` (10.5) round the head's point that keep `FLAME_CLEAR` from it and pass no head ("round the head to a low stand", `low_round_cell`). `around`'s own points lie 5.6 from the head's point, inside the flame, so it could not serve.

### L8: a breath on the feet during the crystals' ground work is never walked out of

`breath_step` returned at once on `spikes_up_high`, which is true for any `Doing::Build`, `Climb`, `Step` or `Strike`, also on natural ground, where the spikes' own "dig down out of the breath" (pillars only) does not run. 46932879253 (19.5 to 1.5) and 46942396186 (20 to 3.4) took three cloud hits each while a ground Stair was built; 6 such episodes, 12 hits, 2 of 13 deaths. Main lane 46994931272 of this pair died the same way: a Stair at (52, 58, 5) refused again and again, a cloud on the feet at 17280, 12.5 to 0.5.

**Fix:** on the ground, off any pillar (`on_pillar`) or spike top, a breath on the feet drops the crystals' step and the walk out runs ("breath: the crystals' step dropped on the ground"). In the air (a climb's jump) and up high nothing changes.

### L9: a dodge begun in a cloud's reach crosses its middle

`dodge_cell_within` kept every cloud off the way except one already on the start, which it let onto the whole way. Charge dodges begun within a cloud's end reach: 9 of 249 over 24 bundles; 3 of those 9 took a breath blow within 40 ticks, against 0 of the other 240. New-arm lane 47006117948 (dc6415e9) died of it: a charge dodge from (35, 58, -55) to (22, 58, -63) through a cloud at (29, 57, -58), 20 to 2 in three blows. Fireball dodges from a reach (54) took none.

**Fix:** a waypoint may come no nearer a start cloud's middle than the start, less `CELL_SLACK` (0.71, a cell's half-diagonal). The dodge notes say "from a cloud's reach, the way kept off its middle" when the start is in one.

### L10: the bunker under the cloud

New-arm lane 47013246692 (dc6415e9): a fireball's cloud at about (10, 62, 6), the bunker at (11, 58, 6) 4 down and 1 off its middle on the plane. `clear_of_breath` passed the bunker cell (the cloud's box is 0.5 high), and "into the bunker" from 5.1 off walked back under the cloud: 14 to 9 to 3, dead.

**Fix:** a bunker nearer the middle of a cloud on the feet than the feet are (on the plane, less `CELL_SLACK`) is refused for the breath, noted "breath: the bunker at B refused, under the cloud"; the walk out runs instead.

### Not fixed here

- A dug pit with no dodge cell (47003262865, dc6415e9): "fireball: no dodge cell from [5, 61, -11]", the cloud on the feet, the walk out NoPath, three blows. The cause-3 shape of the 18 bundles (4 episodes, 14 hits, 2 deaths).
- A cloud on the bunker itself (47006114005, main): "in the bunker, a notch down" with the cloud 0.0 off; the notch is dug inside it.

## Judgment

2026-12-02, 8 paired lanes an arm, one bot each, cap 48000, the crystals_1 snapshot above. Main b3da6e14: 46994931272, 46994935658, 47006114005, 47006110332, 47013242846, 47015769248, 47022706250, 47030696876. New 06868400: 47017248113, 47019965071, 47022702735, 47025439232, 47028086711, 47030692501, 47035212015, 47037703311. Blows are one per 20-tick bucket.

| | main | new |
|---|---|---|
| wins | 3 | 4 |
| deaths: breath | 2 | 2 |
| deaths: dragon blow (mob) | 0 | 1 |
| caps without a win, no progress | 3 | 1 |
| breath blows | 36 | 20 |
| breath blows within 100 ticks of a crystals' note (L8's target) | 22 | 4 |
| mob blows within 40 ticks of a low-stand walk (L7's target) | 8 of 54 walks | 3 of 67 walks |
| dragon mob blows | 27 | 56 |
| dragon mob blows per 10k fight ticks | 1.28 | 2.30 |
| perches seen / takeoffs | 221 / 34 | 289 / 50 |

The new paths fired: "breath: the crystals' step dropped on the ground" 84, "out of the flame's way, no clear way to a low stand" 97, "round the head to a low stand" 89, dodges marked "from a cloud's reach, the way kept off its middle" 32, "the bunker ... refused, under the cloud" 10. No dodge begun in a cloud's reach took a breath blow on either arm in this pair.

**What it says:** each fix's own target is better, breath blows fell by almost half and wins are no fewer. Breath deaths are level: both of the new arm's are late fireball dodges (47019965071: 21 ticks to go, keys L with no sprint; 47025439232: chained dodges after a NoPath walk out), which no fix here touches. #70's bar is not met: knock and charge deaths are 1 against 0.

**The dragon's mob blows doubled, cause unproven.** 34 of the new arm's 56 fall in holding or takeoff (main 14 of 27); 31 lie more than 1,000 ticks from any L7 note, so most are not the new walk's. The new arm reached more perches (289 against 221) and takeoffs (50 against 34); two bots hold 43 of its 88 raw hit lines. Its one dragon-blow death (47035212015) was a perch charge clipping a bot already at 5.2 health from endermen and an earlier wait out of the flame from the head stand, both unchanged paths. With 8 bots an arm in one world this cannot be told from noise; it is the first thing the next pair should count.

**Next:** a fireball dodge that cannot be reached in its ticks (the two breath deaths) and the takeoff's knock (L5's lead) are the open causes; an End snapshot in a second world, and enough lanes to tell the mob-blow rise from noise.
