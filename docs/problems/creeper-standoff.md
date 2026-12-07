# Creeper standoff (#178)

Issue #178, "Bot stops at gear: killed by creeper (explosion)": 3 bots of race 47626280828 (d0f47a39), each in a defend.

## The cases, from their ledgers

- **rs-l06-b09 (pale-garden)**: defend #200 began at 13620 as "retreat way out: dig (6, 140, 96), Creeper 3716 at 7.8" and ran **7,540 ticks** to the death at 21160. `why` on the recording (probe 47686083572) at 13700, 15500 and 18500: the bot at (7.3, 142.0, 95.3), the creeper still at (13.1, 137.0, 96.5), 7.7 to 10.9 off; "retreat way out: none (4 tries spent)". The block slice at 15500 shows the bot in a dead-end nook, stone on three sides. Its keys flipped between back and forward into the wall ("strafe: retreat backs off facing the creeper", 40 flips) and "retreat path: straight" pressed it into the stone. Health stayed at 19 the whole time. At 20300 it finally moved, to (10.7, 139.4, 96.3); the creeper had come round to (4.7, 142.7, 96.6), with a skeleton's arrows landing beside it. Fuse at 3 at 21140, dead at 21160.
- **rs-l01-b13 (far-stronghold)** and **rs-l07-b08 (shore)**: both died within 260 ticks of their defend's start, after skeleton arrows (b08: 9.5, 5.5, 3.6) and a spider had worn them down, and then a creeper's fuse. These are the multi-threat case; #168's cover under fire (PR #185) changes the arrows half of it, and they are judged after it merges.
- Not the cause: food. In the final defends the only sprint refusals were wall, drop and footing (b09 food 6 to 13, b13 9, b08 17).

## The structural cause

A retreat from a never-fought kind ends only past `flee_clear` (20: a creeper follows from 16, iron-kit wall 29). Wall L6's stall bound (`retreat_stall_ticks`) skips never-fought kinds, "there the retreat is the only answer". So in a dead end, with an idle creeper 8 to 10 off that neither came on nor went away, nothing ended the retreat: no progress invariant. The bot stood 6,700 ticks into the night until the creeper wandered round to its side.

## The fix

- `Defend::standoff_ends`: for a never-fought foe, a mark (the tick, the distance). Only new ground marks again: the distance grown `retreat_stall_gain` (1 block) past the mark's, the foe on new near ground (more than the gain under the nearest it came: it is coming on), or the foe inside `standoff_min`. A shuttle's lows repeat and never mark again. (Second version, 056c741f, race 47695483525: "standoff left: Creeper 667 at 7.8, never past 17.1", a creeper that had walked in from 16.1.) Motion is not progress (first version: the feet moving a block, or the foe closing a block, marked again; its first arm, race 47689762507 on 217aa447, fired 0 times while rs-l00-b04 shuttled 10,000 ticks between two spots 5 apart, (-9.7, 55, -17.7) and (-5.7, 56, -20.7), from Creeper 4222). `standoff_ticks` (1200) from the mark with none ends the retreat, noted "standoff left: …", and keeps the nearest the foe came in that time.
- Inside `standoff_min` only a still foe (moved no more than the gain in the window) is left, never inside `fuse_range` plus the gain (4): its hold also breaks the moment it moves. Third version, ddbdd720, race 47706391904 (far-stronghold): rs-l00-b09 backed off 23,800 ticks (9900 to 33720) from Creeper 1592 standing still at 5.2 to 5.3, with no way to the bot (vanilla `SwellGoal` lights the fuse only within 3), and the standoff never fired.
- `Plan::standoff_holds` (`plan::standoff`): the foe is held for `FAILURE_MEMORY_TICKS`. `defend::foe_except_held` does not flee it while it stays past that nearest less the gain, and past `standoff_min` (6, a creeper's blast reach: vanilla `Explosion` hurts within twice its power, 3). Inside that line the hold breaks at once, noted "standoff hold broken: …", and it is fled from again. The creeper's `dangers` entry (work within 20 of its ground waits 600 ticks) stands as before.
- Counted: `standoffs` and `standoff_breaks` in the plan, each with its note.

## Done (in world terms)

A bot in a dead end with a creeper that does not come on stops retreating into the wall within a minute and gets on with work away from the creeper's ground; a creeper that comes on is fled from as before. Judged on #178's snapshots (the stone_pickaxe snapshots of race 47626280828's lanes 1, 6 and 7), main against this branch, 8 or more bots an arm, the "standoff left" and "standoff hold broken" notes counted, and no rise in creeper deaths.

## Risks

- The held creeper comes on while the bot walks back to work: the hold breaks inside 6.05 (or its line), and the retreat resumes from inside the fuse's reach plus 3. If the pairs show creeper deaths after a "standoff hold broken", the line moves out.
- A creeper that follows at the bot's walking pace on open ground (no sprint) gains the bot no ground: the standoff ends that retreat after 1200 ticks, and the hold breaks as soon as it closes a block, so the retreat begins again. Watch for creeper deaths after "standoff hold broken".

## Last recorded failure

rs-l06-b09, race 47626280828, d0f47a39: 7,540 ticks of retreat, then the explosion.

## Evidence (b34b7fa4, Dec 6)

Each race lane is one server world shared by its 14 bots, so one creeper decides an arm; arms on the same snapshot are separate world draws.

Far-fortress gear snapshot (race-47626280828 lane 2, the world where the cause bites), 14 bots, cap 72000:

| arm | creeper-retreat ticks | retreats of 1200+ ticks | ended NoProgress in a defend | creeper deaths | standoff left / hold broken |
|---|---|---|---|---|---|
| main 688c29b7, race 47685903856 | 210,720 | 26 in 8 bots | 8 (7 on a creeper) | 2 | - |
| main + #168, race 47685907144 | 138,060 | 16 in 10 bots | 6 (5 on Creeper 1388) | 0 | - |
| fix b34b7fa4, race 47713144360 | 15,400 | 8 in 2 bots | 0 | 0 | 8 / 5 |

Stage funnel, fix arm: 1 nether, 3 ready, 1 iron_kit, 9 gear (main + #168: 5 nether, 1 iron_kit, 8 gear); 3 fix bots ended NoProgress on stairs, a separate wall.

#178's own stone_pickaxe snapshots, 14 bots each, cap 36000, creeper deaths main ddd805f4 / fix: pale-garden 0 / 1 (fix ddbdd720, b05: a fuse at 3 in a silverfish swarm, no standoff), far-stronghold 0 / 1 (fix b34b7fa4, b04: arrows to 3.8 while swimming, then a fuse; no standoff), shore 0 / 0 (fix ddbdd720). #178 does not reproduce on current main (0/42) and was closed by the non-reproduction rule; this ships as Part of #178.

Unverified: whether a held still creeper ever blows a bot that walks past it inside the blast reach (the hold breaks at its line; 5 breaks, 0 deaths so far).

## Wall: the far creeper (#178, Dec 7)
Wide race 47819125662 (main 7dc5f343) rs-l04-b06, cold, tick 53,920: the defend's foe was creeper 25557; it fell behind to 17 blocks while the retreat went on from it ("retreat path: straight, Creeper 25557 at 17.6"). Creeper 25559, seen at 8 from tick 53,480, followed; the defend turned to it once (53,520) but a zombie "pressing the bot" took the defend back (53,560), and the retreat was again from 25557. 25559 lit its fuse at 2 (53,880) and the bot died at 53,920 with full health. The turn to a never-fought foe within `flee_radius` asked only whether the defend's foe was a fought kind; a creeper foe far out of the radius kept the defend while another walked in.

Fix: a retreat from a never-fought foe out of `flee_radius` (or gone) turns to the nearest never-fought foe within it: `defend turned to Creeper <id> at <d> from Creeper <id> (out of the radius)`. Out of the radius against inside it cannot flip back and forth, the flaw of the nearer-by-a-margin turn (wip-200-creepers, held back). Tests: `crates/plan/tests/retreat_path.rs` `a_far_creeper_retreat_turns_to_a_creeper_inside_the_radius`, `two_creepers_inside_the_radius_never_flip_the_foe`.
