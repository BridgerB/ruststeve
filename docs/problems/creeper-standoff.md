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

## Wall 2: a retreat from one creeper backs into another (#200)

### Needs
Issue #200 (`ready|death|death.attack.explosion.player creeper`, 7 bots). Case race 47744845996 `rs-l04-b00` (typecraft, d07c5463, health 16.9, food 20): defend retreated from creeper 32242 at 4.6 to 5.4 (way out spent, "straight") while creeper 32245 came from 9 (98040) to 8 (98060) to 2 (98100, primed); dead at 98120. Every retreat branch (route, `away_step_open`, straight) runs from `Defend::foe` alone, and the L4 turn to a never-fought foe fires only when the defend's own foe is not one. Of #200's three listed cases, `rs-l02-b02` (47722087854) ran on 5e97f667, before #191's standoff fix; `rs-l01-b04` (47744845996) is one creeper with a zombie pressing and the way out spent (4 tries), a separate shape.

### Done (world terms)
With two creepers near, the retreat runs from the nearer; on #200's snapshot (beached-wreck gear, race 47744845996 lane 1) creeper deaths do not rise against main, and the turn's note is counted.

### The fix
A retreat whose foe is never-fought turns to another seen never-fought foe within `flee_radius` that is `NEARER_BY` (1 block) nearer (defend.rs, after L4's turn). Note "defend turned to the nearer <kind> <id> at <d> from <kind> <id> at <d>". Test `a_retreat_turns_to_a_nearer_creeper` (crates/plan/tests/retreat_path.rs).

### Judged (Dec 7): held back
- Main 59de0553 on the snapshot, race 47819355316: 0/8 creeper deaths (6 cap, zombie 1, skeleton 1); #200 closed by the non-reproduction rule.
- Fix e476c5e7, race 47837185590: 8/8 cap, no deaths; the turn fired 0 times (two creepers inside a block of each other's reach is rare).
- Replan probe 47849174774 on rs-l04-b00's recording at 98,040 (open loop, the mobs still): the turn fires (step 25: to 32245 at 7.9 from 32242 at 11.0), then turns back 16 steps later (to 32242 at 8.0 from 32245 at 11.0). Between two creepers on opposite sides a retreat from the nearer alternates its way; main's planner ran straight from 32242 to 17.8.
- No count in a race and a flip in the probe: not shipped.
- Next lead: the away step and the straight way judged against every seen never-fought foe within `flee_radius` (the gain from the nearest of them), so one retreat way serves both, with no turn.
