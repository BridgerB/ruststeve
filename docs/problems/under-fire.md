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

## #168: two archers and low health: dig in

Race 48334006171 (`414d5da8`) resumed rs-l02-b02's prewall case (near-wreck, 8 lanes of 1 bot) and lost 2 of 8 bots to skeleton arrows:
- rs-l01-b00 was at 4.9 to 8.9 health.
- rs-l04-b00 was at 4.0 health.
- Each under-fire retreat walked to a cover cell 1 block off, noted "retreat to cover … 2 shooters see the bot". The two skeletons moved, saw it again and closed in to 3.3, and the next arrow killed it.

**Fix.** A shooter retreat with two or more shooters in line on the body (any health), or one under the danger line, takes the swarm's dig-in (`dig_in`: a shaft 3 deep, sealed over the head), because arrows do not reach a sealed pocket. It holds there for the dig-in's bound, eating when hungry.
- A pillar (where no shaft is safe) is refused, since it raises the bot into the archers' line.
- A retreat out of a trial chamber is left alone.

The dig-in is noted "dig in from archers" and counted in `Defend::archer_dig_ins`. Test: `crates/plan/tests/under_fire.rs`.

The first arm of the fix (48361204358) had 3/8 deaths against the base's 2/8, with 1 firing:
- rs-l04-b00's dig-in failed 20 ticks in, because an arrow's knock-back moved its feet off the shaft ("the feet left the shaft").
- rs-l00-b00 met 4 archers. They took it from 16 to 1 health between cover cells a block apart, and it was under the danger line only for its last arrow.

So two shooters in line start the dig-in at any health, and a dig-in from archers that fails is begun again where the feet are, up to `ARCHER_DIG_TRIES` (3).
