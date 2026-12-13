# Under fire: shot dead by skeletons at gear and ready (bot-failure #168, #175)

## The signature

`Bot stops at gear: killed by arrow skeleton` (#168, 11 bots) and `Bot stops at ready: killed by arrow skeleton` (#175, 5 bots), all from wide race 47626280828 on main `d0f47a39`, seeds far-stronghold, badlands, pale-garden, typecraft, cold, shore, far-fortress.

## What the cases show

Read from the race's batches (`batches-47626280828.tar.zst`): the 16 skeleton-arrow deaths' case files and ledgers, the task in hand at each arrow of the final streak.

| bot | arrows in the final streak | the task in hand at each |
|---|---|---|
| rs-l01-b07 | 4, 14.2 to 0 | smelt (collect) |
| rs-l04-b00 | 7, 16.1 to 0 | smelt, eat |
| rs-l04-b13 | 13 | stairs up, eat |
| rs-l06-b01 | 9 | stairs up, eat |
| rs-l02-b02 | 14 | stairs down, eat, a short defend |
| rs-l03-b03 | 5 | eat, craft, dig |
| rs-l07-b00 | 4, 16 to 0 | defend (a zombie), eat, craft, dig the table |
| rs-l06-b10 | 6 | walk, dig, explore |
| rs-l04-b02 | 4 | craft, smelt, a short defend |
| rs-l02-b03 | 8 | escape (in water) |
| rs-l00-b04, rs-l00-b10, rs-l01-b10, rs-l03-b01, rs-l01-b09 | 3 to 9 | defend (melee foes and several skeletons at once) |

rs-l07-b00 is the plainest: it killed a zombie at 16 health with skeleton#4956 6 to 9 blocks off, then ate, placed a table, crafted a furnace and a pickaxe and dug the table up while four arrows took it from 16 to 0 in 180 ticks. No defend began for the skeleton.

## The cause

`defend::foe_except` answers a shooter past `defend_radius` (4) only at `engage_health` (18) or more, the blazes' rule (issue 16), and never one on the ignored list (no way to it). Below 18 the shooter has no answer at all: the defend row is not in force, and only the iron search's `mine` held out of sight (`shot_hold`, and only at 13 or under). One arrow is 2 to 5 health, so the first arrow puts the bot under 18, and from then on every task in hand (a smelt's collect, stairs, a craft at the table, a meal) goes on in the shooter's line until the bot dies.

## The fix

The defend row is also in force **under fire** (`defend::under_fire`): an arrow from a bow shooter (skeleton, stray, bogged) within `UNDER_FIRE_TICKS` (200 ticks), with a live one within `ranged_radius` that has a line to the body. That defend is a Retreat from the start (`Defend::under_fire`), so it is a shooter's retreat to cover: to the nearest cell no shooter sees, and it ends there. It is not a walk toward the skeleton. Its notes are "defend <kind> <id> (under fire)" (with the run's count) and "under fire: ...". Strays and bogged are near shooters in `plan::cover` as well (they were missing, so cover was planned blind to them).

### The second wall: back out of cover

Race 47649430534 (cold stone_pickaxe snapshot, head dbe0a342): the under-fire path fired 21 times in two bots and reached cover each time ("in cover at"). Both bots still died to arrows: once the defend ended in cover, the next task walked straight back into the skeleton's line (rs-l00-b00: 16.1, 12.1, 8.2, 4.3, 1.3 across five retreats). So each under-fire defend now also begins a **hold** (`plan::fire_hold`). While it holds, no task is chosen and only the always-rows run, until health is back to `engage_health`, or no bow shooter has been within `ranged_radius` for 200 ticks, or a minute has passed. Notes: "fire hold: begun" and "fire hold: over, <why>".

Not in this fix: the swarm deaths (several skeletons and melee mobs together, with the defend already running), and the bot in water (the escape row comes before the defend).

### Wall 6: the cover loop; close in on a lone archer (Dec 7)

Wide race 47819125662 (main 7dc5f343, 84 bots) lost 9 bots to skeleton arrows, 118 arrows taken in all. In 7 of the 9 the bot ran retreat-to-cover loops with the archer 2 to 10.4 blocks off: the cover broke as the skeleton walked, the defend ended "in cover" at once, and the next arrow came there (rs-l05-b01 was shot three times in one "in cover" cell; rs-l04-b09 went 16, 13, 9, 5, 2 in 300 ticks through six retreats). Where a fight did begin, it gave the archer up after a second because the straight close-in had no step toward it ("no way to Skeleton 8465 for 20 ticks, 1.5 over the eye at 8.2", at 20 health), and the under-fire retreat took over. A skeleton has 20 health and a sword kills it in 4 or 5 blows: a player closes in.

The fix (`plan::close_in`): under fire from **one** bow shooter that sees the body, within `CLOSE_IN_RANGE` (10), with health over `shooter_retreat_health` (13), the defend is a fight, noted "defend <kind> <id> (close in)" and counted (`Plan::close_ins`). That fight holds to the danger line (8), not the shooter retreat line, so the first arrow on the way in does not hand it back to the loop. A bow shooter within the range that the straight close-in cannot step toward is walked to by a route (`close_in::route`, noted "close in on <kind> <id> by a route"), before it counts as no way. A close-in that still finds no way leaves that archer to the cover for `FAILURE_MEMORY_TICKS` ("close in on ...: no way"). Two archers, health at 13 or under, or an archer past 10 keep the retreat to cover. Blazes keep their own fight.

### Wall 7: cover fails; the line is broken into a pocket, and the bot tunnels away (Dec 12)

The exact case `cases/168-arrow-skeleton` (rs-l03-b04 of sprint 48957518927, cut at 49,200): one skeleton 5.6 to 8.8 off, five retreats to cover in 140 ticks, each "in cover: none of 1 shooters sees the bot" and each followed within 2 to 26 ticks by "under fire: Skeleton sees the bot". 14 health to dead at 50,540, no swing. The bot holds cobblestone, a stone sword, 3 iron ingots, two wooden pickaxes, no wood and nothing to eat (food 10), so it cannot heal. A cover cell is judged from its middle and the shooter walks: the bot chased cover cell to cell in the shooter's sight. A raised shield held bots in that line longer and lost more (shield.md wall 5).

The fix (`plan::line_break`), each step with its own counted note:

- **Cover failed** means: the hold after a retreat from fire is on, no task is in hand, and the same shooter has a line again within 200 ticks of that retreat (or a block is already in). The bot stops walking.
- **To the cell's middle** first ("line broken: to the cell's middle"): over an edge the body is in two or four columns and its pocket is twice the blocks.
- **The line is broken** where it stands: a held block into each cell the shooter's line comes in through, then the rest of the pocket round the body (the shooter's side first, the roof last), one block every 10 ticks, at most 14 a hold ("line broken: block N at <cell>", "line broken: pocket closed", "line not broken: <why>").
- **Sealed in**, a bow shooter with no line to the body is not defended from (`line_break::unseeing`), and at or under the danger line with one still near the hold has no longest.
- **The tunnel away**: 200 ticks sealed with a bow shooter still in range, a covered tunnel 24 blocks straight away from it, back up to the feet's height ("line broken: tunnel away toward <cell>", "line broken: away", "line not broken: no tunnel away", then the pocket is kept).
- **Refused ground**: targets within 16 on the plane of the pocket or of where the shooter stood are refused for 6,000 ticks (`line_break::ground_refuses`).
- A hold at or under the danger line with a bow shooter in range closes the pocket with no line broken first, and leaves the same way.
- With no tunnel taken and the hold over, the side of the pocket away from the shooter is dug open ("line broken: out by <side>", "line broken: opened at <cell>").

The ladder on the case, one probe a rung (the case test, sim only), on main f8896d83 with the case's route merged in. On main from 09a986f9 on (the lean gate #415 and the case route #417) this case's bot no longer dies with no line break at all, so the ladder is a record of that base, not a claim about main now, and the case is no longer this fix's before:

| version | what it added | the case |
|---|---|---|
| main f8896d83 | | died 50,540 |
| v1 | blocks on the line | died 51,640: one block, hit again, out of the wall at 4 health after 1,200 ticks |
| v2 | close on the lone skeleton first; a hurt hold lasts 6,000 | died 56,400: closed on at 11 health from 6.6 off, an arrow 9 ticks on, fight given up at 7 with 0 swings; out of the wall at 3 health |
| v3 | no close-in; the wall first | died 50,720: the skeleton walked round four blocks to 2.8 off |
| v4 | the whole pocket, closed in the hold | died 56,700: over an edge, 14 blocks placed and a cell still open |
| v5 | the cell's middle first; the sealed hold stays | no progress at 74,060: sealed at 8 health, the skeleton stood within 4 for 24,000 ticks and a melee retreat began every 1,200 against the pocket's own walls, to food 0 and 1 health |
| v6 | unseeing shooters left; the tunnel away | died 58,640: the tunnel ended 4 under the pocket, a dead end, and the walk to a log went back up it |
| v7, v8 | the tunnel comes back up 24 off; crowd cells | died 54,900: out at 8 health, "walk to log (150, 111, -46)", a tree on the hill over the pocket |
| v9 | refused ground on the plane | **passes**: alive and moving at 56,520 (probe 48985457510) |

**Tried and dropped: closing on the lone skeleton when cover fails** (v2). An arrow is 3 to 4 and the walk in costs one; under 13 health (`close_in::lone`'s own line) the close-in ends as a retreat begun nearer the shooter.

What the pass is and is not. The pocket and the tunnel hold: one arrow taken (11 to 8) where main takes five, and the bot is out of range at 8 health at 54,611. After that the v9 run still passed within 4 of the skeleton on a walk to a farther log (132, 112, -59), was shot to 4 health, got out of its sight and lived to the pass line at 4 health with food 8 and no wood. The refused ground stops the target, not the route. The sim's skeleton never leaves its ground and never burns; a real one may. The case is one world; the paired race is the judge.

**The pair, and what it could not say** (the exact prewall of the case's own bot, `snapshot-prewall-rs-l03-b04` of race 48957518927, badlands, 8 x 1, cap 15,600; before 49015121886 on main f8896d83, after 49015325085 on 847560bb):

| | before | after |
|---|---|---|
| dead | 0 of 8 | 2 of 8 (both a drowned's tridents, swimming on an explore leg) |
| at the cap, iron_kit reached | 8 | 6 |
| arrow hits, all bots | 0 | 0 |
| under-fire defends, fire holds | 0 | 0 |
| "line broken" and "line not broken" notes | | 0 |
| walks routed through water | 25 | 21 |
| tridents heard thrown | 0 | 7, in the two bots that died |

No arrow landed on any of the 16 bots: on a live server the prewall does not lead to the skeleton the sim case summons, so the line break never had its precondition and fired 0 times. The two deaths in the after arm are trident drowned met on a swim (14 to 10 to 2 in 20 to 40 ticks); no line-break state was set in either bot, and both arms swam as often. The pair is no evidence for the fix and none against it. **Not yet counted on a real server**: the fix waits for a case that stops on current main and a race where arrows land.

**No tunnel without a pickaxe; the stairs case is "no death, held"** (Dec 13). `cases/168-arrow-stairs` (rs-l03-b06 of sprint 48957518927, cut 55,200, died 55,540 under arrows on its stairs) is the case the director named for this fix once it reached main (issue-case-arrow-bamboo, #435). On the merged head 7cc80ccf (probe 49140258290) the line broke at the wall: to the cell's middle, 7 blocks, "pocket closed" at 3 health (food 8). The tunnel away then sat at step 0 for 560 ticks beside the skeleton and opened on its side; dead at 56,380 (probes 49141961465, 49142802694). The case's kit has no pickaxe and no food: the tunnel was dug by hand. Now, with a shooter near and no pickaxe held, no tunnel begins ("line not broken: no tunnel away, no pickaxe"; test `sealed_with_no_pickaxe_the_pocket_is_kept_and_no_tunnel_begins`). On a773f294 (probe 49143437252): "line broken" 9 times, the new note once, and **no death**: the bot is held sealed at 3 health to the case's end, stopped "no progress for 24000 ticks" at 79,320. The sim's skeleton stands 1.9 off the pocket with no sight for all 24,000 ticks, so the sealed hold (no longest while a shooter is near) never ends; whether a real one would wander off is a sim-parity question (asked of repro-case). The case does not flip: it is written as "no death, held", and the fix is Part of #168. A bot held sealed 6,000 ticks or more in a race counts against the fix like a stop (director, Dec 13 11:20 AM); a way out of the sealed pocket comes next if the race shows it.

## Done, in world terms

On the issue's own snapshots (the stone_pickaxe and gear snapshots of race 47626280828's lanes), the bot shot by a skeleton goes to cover and lives, and the arrow deaths fall from main to this branch over 8 or more bots an arm, with the "(under fire)" notes counted.

## Evidence

Paired races from race 47626280828's snapshots, 14 bots an arm, cap 36,000:

- cold `stone_pickaxe` lane-4 (this signature's lane): main d0f47a39 (47650886100, 47664666760) had **5 of 28** arrow deaths and 9 at gear. Head a5bcfd01 (47658125047, 47663231412) had **1 of 28** and 10 at gear. Under fire fired 24 times in 4 bots, and 16 holds ran (12 ended healed). The remaining death (rs-l00-b06) was shot during an escape from water, which comes before the defend.
- the first head dbe0a342 on the same cold snapshot (47649430534), with no hold: 2 arrow deaths, after 21 retreats to cover in two bots (the second wall above).
- far-fortress `gear` lane-2: 0 arrow deaths in both arms. Head 6 of 14 past gear, main 1 of 14.
- cold `gear` lane-4: 0 arrow deaths in both arms, all 14 at gear.

## Wall 8: arrows land past a partial block, and no shooter is named (Dec 12)

rs-l06-b11 of sprint 48968079296 (the bot `cases/168-arrow-shielded` is cut from; the case is on issue-case-shielded and reaches main as issue-case-sight) stood at its furnace in a smelt's collect and eat loop until it died at 69,120. 6 of 11 arrows landed, the shield was in the off hand, and no defend under fire ever began. The first step was a note that says what the check sees when arrows land and `under_fire` names nobody ("arrows land, no shooter named", `defend::fire_unanswered`, at most once in 200 ticks). On the case (probe 49021461860, the note alone) it read: every hit is an arrow whose cause is the skeleton; Skeleton 19861 is 9.2 off, 5 under the feet, a ranged kind, in range 16; "seen by the check: false, its line to the eye stops at ((661, 0, -122), PointedDripstone)". Health went 15.3, 8.8, 5.5, dead in the smelt.

The cause: `cover::entry` stops a sight line at any cell whose collision is not empty, and a partial block has no footprint in the data (`Collision::Partial { top }`, a pointed dripstone, a fence, a slab's upper half). The skeleton shoots past the dripstone's thin column; the check calls the bot unseen, so `under_fire` is None and every always-row that asks it stays quiet while the arrows land.

The fix: an arrow that landed is the proof of the line. `under_fire` (which already needs a bow shooter's hit within 200 ticks) asks `cover::seen_body_thin`: the same line, stopped only by full blocks. The retreat that follows (`Defend::cover_step` while `fired_on`) judges its own cell and looks for cover the same way (`cover::cover_cells_thin`), so it does not end "in cover" behind the block the arrows pass. Every other caller keeps the plain check. When the shooter named is one the plain check does not see, the ledger says "under fire past a thin block: <kind> <id>" with the run's count (`Plan::fire_thin`).

Unit tests (`crates/plan/tests/under_fire.rs`): arrows that land with no shooter named are said with what the check sees; a shooter past a pointed dripstone whose arrow landed is under fire.

Read on the case (probe 49022281539, this branch with issue-case-shielded merged in a scratch branch, the sim with the shield fix b6dc421b): Passed, "alive and moving 6000 ticks past the stop" at 85,240, where the same case stopped as the bot did before. "under fire past a thin block" 4 times by 70,291 (the read was cut at 70,940), each followed by "defend Skeleton 19861 (under fire)", a retreat to (669, 5, -127) or (670, 5, -127), "in cover", a fire hold ended "healed" after 28 to 112 ticks, and the smelt again. Health did not go under 9.8 in the part read.

Read on the real head (probe 49052891237, main 338bfbea merged, with the case and the jar's arrow model from main): Passed at 75,400, "alive and moving 6000 ticks past the stop"; "under fire past a thin block" 16 times, 16 defends under fire, 13 fire holds, each ended "healed"; the case is set to "passes". The case's own file says its sim bot dies 760 ticks before the recorded one, outside the 600 tick bar, so it is not a reproduced stop: its flip is evidence for the sight rule, not the recorded death turned around.

What is left, said plainly: the bot goes back to the same furnace after each hold and takes the next arrow there (17.0 each round in the part read); it lives on the cover, the meal and the shield's blocks, the skeleton is not killed and the furnace is not moved. "arrows land, no shooter named" still writes while the bot is in cover behind a full block with a hit under 200 ticks old; the note now also says whether the shooter sees past partial blocks. Not yet counted on a real server: no race has run on this branch.
