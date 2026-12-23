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

## Wall 9: the walk to cover is three to six arrows long (Dec 23)

The count (eight from-spawn arms on six worlds, 672 bots, the kit gate off; `agents/lead/ask.txt` on the fleet branch, Dec 23 7:26 AM): 34 overworld deaths by a skeleton's or stray's arrow. None of the 34 ever held a shield. 24 had over 12 health 600 ticks before the death; 12 took five or more arrows in those 600 ticks. 21 wrote "in cover at" in those ticks and died anyway; 20 began a fire hold. 21 died underground, 13 at surface height; 14 held the kit, 20 did not. Held at death: a stone sword 14, blocks or nothing 15.

So the retreat to cover does not save a bot a skeleton already has a line on: the cover cell is a walk away, the skeleton looses every 20 to 40 ticks and follows, and "in cover" lasts until it steps round.

The rule (director, Dec 23 7:35 AM): cover is made, not walked to. `cover::wall_block` (pure) gives the cell a shooter's line comes into the body's cells through, or what that cell needs under it first, with partial blocks let through as the under-fire check reads them (wall 8). `Defend::cover_step`, in a defend begun under fire and still seen, places a held shelter block there before any cover is walked to, one a look (ten ticks between two), then the next open line's, at most `survival.fire_wall_blocks` (6: two a shooter, three shooters) in one defend. With no block held, nothing to click, the feet off the ground or the count spent, the walk to cover as before. Ledger notes: "wall placed against <kind> <id>: block N at <cell> …" and "line closed against <kind> <id> after N blocks at <feet>". Unit tests on a hand-built plain: `crates/plan/tests/fire_wall.rs`.

Behind the wall (8a953937): a defend that ended with a wall placed is kept for 600 ticks (`Plan::wall_left`: the shooter, its cell, the tick). At the next choice `Plan::wall_leave` asks `defend::wall_next` (pure): a meal once when safe food is held and the bot is hurt and not full ("eat behind the wall against <kind> <id>"), then, under rock, a level tunnel on `away_heading`, the axis the bot and the shooter are further apart on, so the wall stays between them ("left by a level tunnel heading <dir> away from <kind> <id>"); under the open sky there is no tunnel and the row goes on ("left by the row's own way from the wall against …"). Arm 1 (race 51370327079) ran on 678f2d6f, without this half.

Arm 1's read (84 bots): walls in 5 bots (33 blocks), the line closed in all 5 (17 times), arrow deaths 4 (the eight arms before: 34 in 672). Two of the five lived 600 ticks (one skeleton at 15 and at 5 blocks). Three died within 200 ticks of a closed line, and in all three the first block came one hit and 0 to 20 ticks after the first arrow, so the trigger is not late: rs-l01-b00 and rs-l01-b08 stood 14 blocks apart before the same five skeletons, seen facing them 140 and 60 ticks before the first arrow, and died 80 ticks after it; rs-l00-b13 had one skeleton 1.6 to 4.4 off for 500 ticks, retreated "to cover" seven times at 12 then 9 health (under the 13 that closes in), placed 16 blocks and never swung. The fourth death closed in at 15 health with no shield.

A lone archer at hand (bcf347d2): `close_in::at_hand` and `at_hand_of` (pure): one bow shooter within `AT_HAND` (4.5), the only one that sees the body, health over the danger line. The defend in the radius and the under-fire chain both make it a closing fight held to the danger line (`defend::at_hand_stance` keeps every other retreat), noted "defend <kind> <id> (at hand)", counted in `Plan::at_hands`. A group of archers (d5631f3b): `close_in::group` (pure): in the overworld, two or more bow shooters within 24 with a line to the body, arrows or none yet. The defend row is in force on it (at most every 200 ticks) and answers before the wall: `Defend::from_group`, a retreat out of their sight with no wall, and the nearest one's ground is a danger for 600 ticks. Noted "defend <kind> <id> (a group of archers)", counted in `Plan::group_leaves`. Risk: two skeletons with a line at 20 blocks is common at night on the surface; the count of leaves a bot and the kit tick are read beside the arrow deaths.

Its measure: skeleton arrow deaths a bot-hour in the two overworld phases (202 in 2,354 bot-hours, 0.086), two from-spawn arms a side; and of the bots an arrow hit, how many closed the line and lived 600 ticks.
