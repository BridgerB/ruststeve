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

### The third wall: healed is not safe (the reopened #168)

Wide race 47722087854 (6 seeds, on 5e97f667, the hold merged) lost 7 bots to skeleton arrows and the pipeline reopened #168 and #175. The hold fired but did not hold: 168 of its 179 holds ended "healed", 100 of them within 20 ticks. An under-fire defend begun at or near full health is healed the tick it starts, so the next task walks straight back into the same skeleton's line. rs-l03-b00 (near-portal, a skeleton 3.6 below the eye it could not reach) went to cover and back to its iron ore 9 times, took two arrows walking out, and died later among three skeletons. rs-l04-b03 did it 55 times in water by its table. Health says nothing about the line; a shooter still within `ranged_radius` does. So healed now ends a hold only on a tick with no bow shooter near; with one near, the hold runs to clear (200 ticks without one) or long (a minute), and notes "fire hold: healed, kept (a shooter near)" once a hold.

### The fourth wall: cover at the edge of sight

#168's own snapshot on main (race 47756993593, near-village stone_pickaxe lane-2, 8 bots) lost **3 of 8** to skeleton arrows, with one healed exit among them: a different shape. rs-l01-b01 took nine arrows in 900 ticks, all inside defends. Each retreat ended the first tick the body was unseen, at the edge of the skeleton's sight and short of the cover cell it had chosen; the next tick a small move showed the body again and the planner began another defend (five defends of 0 ticks in 40). Also, 65 of 451 cover retreats in the two races (47722087854, 47756993593) chose the cell the body stood in ("retreat to cover at X from X"): it was unseen at the cell's middle but the body, off-centre, was seen, and a walk to its own cell goes nowhere. Now a cover walk in hand goes on to its cell even once the body is unseen (note "cover walk kept past the edge", once a walk), and the feet's own cell is never chosen as cover.

#### Judged: no gain on the target (held back)

On #168's own snapshot (race 47722087854's near-village `stone_pickaxe` lane-2), 2 lanes of 4 bots an arm, cap 36,000:

| arm | runs | arrow deaths | arrows taken | own-cell retreats | other deaths |
|---|---|---|---|---|---|
| main b75b1a25, 853d1d15 | 47756993593, 47773791637 | **3 of 16** | 29 | 9 | 1 creeper |
| both fixes 32687da8, eb51c971 | 47767104105, 47776909556 | **3 of 16** | 20 | 0 | 2 zombie, 1 witch, 1 spider |

(The healed fix alone, 8014724b, 47761512164: 2 of 8.) The new paths fire ("cover walk kept past the edge" 9 times, "fire hold: healed, kept" once) and the own-cell retreats are gone, but the arrow deaths did not fall, and the other deaths rose. So neither ships yet.

### The fifth wall: a shooter that moves finds a new line

The deaths left (47767104105 rs-l01-b00, rs-l01-b03; 47776909556 rs-l00-b01) begin under 8 health, shot while digging or on stairs. Each retreat reaches a real cover cell; then the skeleton, 4 to 5 below, walks and finds a new line, and the bot walks to the next cell: (11, 8, 16), (15, 9, 16), (15, 9, 15), (16, 9, 15), (16, 9, 16), an arrow each time or two, to death. A cover cell is cover only from where the shooter stands now. What holds against a moving shooter is a closed line: a block into the cell the line comes in through (`cover::shelter_block`, which `take_cover` already places in the Nether when no cover cell has a route), or a nook walled shut.

The fix: under fire again in a hold that has already gone to cover (`fire_hold::SEAL_AFTER`, 2 under-fire defends in the hold), the planner puts a held block into the cell the line comes in through (`Plan::fire_seal`, through `cover::shelter_block`) instead of another retreat, up to `SEAL_MAX` (6) a hold. Note "fire seal <n> at <cell>". Test: `under_fire_again_in_a_hold_the_line_is_sealed`.

Judged on the same snapshot, 2 lanes of 4 an arm: the seal head cd002848 (47795491495, 47801501773) had **2 of 16** arrow deaths against main's 3 of 16; 4 of 16 deaths of any kind in both (seal: 2 zombie, 1 creeper with the 2 arrow; main: 1 creeper with the 3 arrow). "fire seal" fired 10 times in 4 bots; "cover walk kept past the edge" 10, "fire hold: healed, kept" 4; no own-cell retreats. The seal placed fewer blocks than it noted: rs-l01-b03 (47795491495) noted 6 seals and spent 2 cobblestone, three at one cell (87, 5, 23) and two at (86, 4, 24), a cell the bot then walked into; it came into the streak at 11 health and died. A placement that did not land is not yet told from one that did.

Where it stands: the skeleton-arrow rate on this snapshot is low on main (3 of 16; 0 of 8 on 853d1d15 alone), and the three fixes take it to 2 of 16, too few to say the snapshot no longer stops here.

Not in this fix: the swarm deaths (several skeletons and melee mobs together, with the defend already running), and the bot in water (the escape row comes before the defend).

## Done, in world terms

On the issue's own snapshots (the stone_pickaxe and gear snapshots of race 47626280828's lanes), the bot shot by a skeleton goes to cover and lives, and the arrow deaths fall from main to this branch over 8 or more bots an arm, with the "(under fire)" notes counted.

## Evidence

Paired races from race 47626280828's snapshots, 14 bots an arm, cap 36,000:

- cold `stone_pickaxe` lane-4 (this signature's lane): main d0f47a39 (47650886100, 47664666760) had **5 of 28** arrow deaths and 9 at gear. Head a5bcfd01 (47658125047, 47663231412) had **1 of 28** and 10 at gear. Under fire fired 24 times in 4 bots, and 16 holds ran (12 ended healed). The remaining death (rs-l00-b06) was shot during an escape from water, which comes before the defend.
- the first head dbe0a342 on the same cold snapshot (47649430534), with no hold: 2 arrow deaths, after 21 retreats to cover in two bots (the second wall above).
- far-fortress `gear` lane-2: 0 arrow deaths in both arms. Head 6 of 14 past gear, main 1 of 14.
- cold `gear` lane-4: 0 arrow deaths in both arms, all 14 at gear.
