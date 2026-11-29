# Food: the opening hunt, and renewable food (issue 78)

Issue #78's walls. The design is on the issue (the lead's plan comment); the jar's numbers and the baseline are in [`food-observe.md`](food-observe.md).

## Wall 1 (G1): the opening hunt spends 18,000 ticks on every seed

From `docs/problems/seeds.md` G1 (the seeds relay on 4a1bda89, first leg race 46124595679).

### Needs
The first stocking (`Plan::clean_flow`, at stage `log`, before the table) looks for animals while the safe food held is under `food_reserve` 48, for up to `provision_ticks * 3` = 18,000 ticks. The median run tick to `table` is 18,300 to 18,900 on all seven seeds that reached it, typecraft included. rs-l04-b00 (cold) explored from tick 1,860 to 18,200 at "provisions 0 of 48" and was "stocked (12 logs and 0 food points held after 18184 ticks)": 15 game minutes for no food.

### On stack (b27b335, relay 46175459562: from spawn, 8 seeds, 14 bots each, cap 72,000)
Since #77 the table comes early (median run tick 1,200 to 3,860), so the look now sits between the table and `stone_pickaxe`, whose median is 18,900 to 20,080 on every seed but typecraft's 19,500. Read from every bot's ledger and senses (lead-78-runs/opening-46175459562.tsv):
- 111 of 112 bots wrote "stocked" between ticks 17,060 and 19,160 (median per seed 18,100 to 18,300): the clock, not food, ended the look. One (rs-l00-b13, typecraft) reached 48 at 8,600.
- Food points held at "stocked": median 0; 95 of 112 held 0. Cold, badlands and shore bots hunted nothing before it (0 hunts on cold and shore). rs-l04-b00 (cold) walked "provisions 0 of 48: look for animals" from 3,880 to 17,840, between the same two targets, (28, 70, -97) and (-2, 70, 16), about every 220 ticks.
- Hunger came later: the fraction of senses rows under `hungry_below` 14 was 4.2% over the race (1,426 of 34,228), badlands 13.7%, cold 10.0%; five cold bots reached food 0 (820 to 4,920 ticks starving), with nothing to hunt.
- What the overworld leg spends: over 67 bots that did not die, 25 points at spawn less the last bar plus all food eaten is a median 0.125 food points a thousand ticks, p90 0.30, max 0.66 (lead-78-runs/spend2-46175459562.tsv). The whole opening leg to `ready` (some 66,000 ticks) spends about 20 points at p90, against 11 the spawn's bar holds above `hungry_below`.

### The structural cause (confirmed by the lines above)
1. **The wrong leg's number.** 48 is the Nether's reserve, sized for healing at the blaze spawner (overworld-leg wall 4). It is asked at the start of the overworld's first leg (log, table, stone, iron kit, `ready`), which begins with a full bar (20) and saturation 5 and spends little but healing.
2. **Asked twice.** The second stocking at `ready` asks for its own stock (`meat_stock` 30 pieces, cooked) before the descent, so the opening's 48 is not what the Nether leg holds either.
3. **A look with no progress invariant.** The look is an explore walk whose only end is the clock. Nothing in it counts animals seen or food gained per tick, so an empty place costs the whole clock (AGENTS.md section 6: fail fast when it stops getting closer).

### Done (world terms)
- The opening leg asks for the food that leg is expected to spend, from the jar's exhaustion and the measured spend per 1,000 ticks, set against the bar, saturation and the pack. Covered, the bot goes on to the table at once and says so in the ledger (`food plan`).
- With a gap, the bot goes for the cheapest cover it has seen (an animal in view, a village's crops, water to fish at), and a look that sees nothing and gains nothing for a set number of walks ends with a note (`food look over`).
- Animals seen on the way are still hunted (the hunt row's provisioning).
- From spawn on `config/seeds.toml`: no run ends `starved`, and the fraction of time under `hungry_below` is lower than on the previous commit.

### Risks
- **Hungrier later.** Ending the opening hunt early can leave the bot lower on food at `ready` and in the Nether. The done bar (time under `hungry_below`) measures exactly this, so the food plan must cover each leg, not only skip the opening's.
- **One world per snapshot.** A fix judged from one snapshot is judged on one place: judge from spawn on every seed.

### Last recorded failure
rs-l04-b00, cold, relay 46175459562 lane 4 on b27b335: 30 look walks for no food, stocked at 18,060 holding 0, then starving from 49,660 (820 ticks at food 0).

### The fix (issue-78-food)
`food::plan` for the `opening` leg in `Plan::opening_food`; the look's invariant `food::Look` (`look_dry_walks` 4); the clock stays the outer cap. Tests in `crates/plan/tests/food.rs`. Not yet raced.

## Wall 2: hungry underground with nothing held, and no plan for it

### Needs
On stack (b27b335, relay 46175459562), hunger is an underground problem, not an opening one. Of the 1,426 senses rows under `hungry_below` 14, 1,242 (87%) were below y 55, and the tasks running were defend (379), stairs (314), walk-to-log toward ore (284), escape (147) and explore (120). In the first 24,000 ticks only 2 of 13,438 rows were under 14. Five cold bots reached food 0 between ticks 42,780 and 50,320 with no hunt in the whole lane (cold has no animals near spawn); rs-l04-b12 starved from 42,780, stood at health 1.0 and was killed by a zombie at 48,000.

The eat row needs food held, and the hunt row needs prey in view: a bot mining underground with an empty pack has neither, and nothing in the plan sends it up for food. The leg underground (table, stone, iron gear) has no food plan of its own.

### Done (world terms)
- A bot underground whose food plan for the leg ahead has a gap and no cover in sight goes up to the open sky for food (the cover the surface shows: animals, crops, water to fish at), with a ledger note, instead of mining on until it starves.
- No run ends `starved`; the time under `hungry_below` falls against the previous commit (the issue's done condition).

### Risks
- **Up and down again.** Going up costs a stair cut each way; a bot that goes up on a seed with no animals (cold) gains nothing. The cold seed needs a renewable cover (fishing at the frozen ocean, crops) to make the trip worth it.
- **Never a death as a plan.** Starving on Normal takes health to 1, where any hit kills; the trip up must start before the bar empties.

### Last recorded failure
rs-l04-b12, cold, relay 46175459562 lane 4: starving from tick 42,780, killed by a zombie at health 1.0 at 48,000.

### The fix (issue-78-food)
`Plan::food_leg` (crates/plan/src/food.rs), at the top of `Plan::decide`: a choice reaches it only with no always-row in force (escape, defend, eat, hunt), and it also stands down with a foe in range (`defend::foe`) or health at `danger_health`. In the overworld, hungry with nothing safe held, no animal in the hunt's reach, and not at dusk:
- **Under rock** (`food::under_rock`) is judged from what the bot walked and saw, never from unseen chunk data: the feet more than `under_rock_margin` (8, `config/food.toml`) below where the run began (`Plan::origin`, its own start on the surface), and the block over the head solid and not a tree (it touches the air the head is in, so its face is seen). The existing `world::stage::open_sky`, which reads the loaded column above the feet, is not used here.
- Under rock: stairs up (`food_stairs`, `stairs_to_surface`'s targets kept apart in `food::Up`), "food: up for food", the stairs' reason "up for food: hungry under rock with nothing safe held". Each choice on the way up must gain height: `up_stall_tasks` (4) choices with none end the trip, "food: no way up", and no new trip for one `provision_ticks`.
- Out from under rock: the best cover seen (ripe crops, an animal beyond the hunt's reach), else the look with its invariant ("food look over", then a rest of one `provision_ticks`).
- Fed again: "food: fed again" with the ticks the trip took.
Tests in `crates/plan/tests/food.rs`: the trip up, a zombie in range answered first with no food note, the stall ending the trip. Not yet raced.

## Wall 3: the food plan's walk toward a far animal had no end

### Needs
The paired race (from spawn, typecraft, cold, badlands, jungle, 14 bots a lane, cap 24,000) judged 9c0a56e0 (race 46203958484) against its base, stack e51a7cf1 (race 46203964850). The opening's `stone_pickaxe` came earlier at the p25 (8,520 against 19,140) but the median barely moved (17,640 against 19,560), and 22 bots died against 2 (counted by lead-78-scripts/paired.ts from both releases' batches). The cause, in the ledgers:
- **No invariant on the walk toward.** The cover "food: walk toward" (an animal beyond the hunt row's radius) returned before the look's counter, so the look never ended. 2,395 such walks; 28 of the 40 looks that ended did so on the 18,000-tick clock.
- **A flip between two targets.** rs-l01-b07 (cold) walked toward one polar bear 37 off and another 59 off in turn, every 160 ticks, from 3,220 to the clock.
- **Prey that fights back.** A polar bear drops fish, so `hunt::game` counted it as game. Polar bears killed four cold bots.
- **No dusk stop.** rs-l02-b13 (badlands) walked toward far rabbits from 12,140 into the night; a creeper killed it at 13,580.

### Done (world terms)
Every walk the look makes counts in its invariant (dry unless food was gained), the look ends at dusk, it holds one animal until that animal is caught, gone or no longer a cover, and no animal that fights back is ever a cover or the hunt row's prey.

### The fix
`food::Look::target` (held), `Plan::cover_walk` (the held animal first, then the covers in rank order), every walk through `Look::walk`, `dusk_near` before any walk ("food look over (...; dusk)"), and `config/food.toml [plan] fights_back = ["polar_bear"]` read by `food::covers` and by `hunt::prey` (one marked line in hunt.rs). **A change to stack's behaviour:** the hunt row no longer hunts polar bears anywhere, opening or not. The look notes "hunt: skip polar_bear (fights back)" once per kind in view. Tests in `crates/plan/tests/food.rs`: b07's bears as no cover and no prey, the held target, walks toward counted dry, the look ending at dusk.

### Last recorded failure
rs-l01-b07, cold, race 46203958484 lane 1: two polar bears in turn from 3,220 to the clock; killed by a polar bear at 19,180.

## The paired re-race (bb413a50 against stack e51a7cf1)
Race 46210141401 (issue-78-food bb413a50) against race 46210143770 (stack e51a7cf1): from spawn on typecraft, cold, badlands and jungle, 14 bots a lane, cap 24,000, revive on. Counted by lead-78-scripts/paired.ts and deaths-phase.ts from both releases' batches.

| | bb413a50 | stack |
|---|---|---|
| `stone_pickaxe` k/n | 38/56 | 36/56 |
| `stone_pickaxe` median tick | 6,860 | 19,360 |
| typecraft / cold / badlands / jungle median | 9,640 / 4,640 / 13,280 / 6,320 | 19,420 / 19,260 / 19,220 / 19,340 |
| opening look, median ticks | 460 | 6,740 |
| "food: walk toward" walks | 52 | - |
| looks ended: invariant / dusk / clock | 23 / 21 / 0 | - |
| "hunt: skip polar_bear (fights back)" | 14 | - |
| runs starved | 0 | 0 |
| deaths (at night) | 38 (35) | 22 (18) |

Walls 1 and 3 hold in world terms: the table-to-stone wait is gone on every seed, and the look ends on its own invariant or at dusk.

## Wall 4 (risk, not #78's to fix): more of the cap spent mining, more deaths there
Before `stone_pickaxe` the two arms die at the same rate (0.016 against 0.015 deaths per 1,000 bot-ticks). After it, bb413a50 spends 596,000 bot-ticks against stack's 177,000, because it gets there 12,500 ticks sooner, and 26 bots die there against 4 (20 skeleton arrows, 7 creepers, 5 witches across the arm). The hypothesis: the stage after `stone_pickaxe` is as dangerous as it was (the skeleton cave of docs/problems/strafe.md's shooting gallery, issue #70), and the bot now lives more of the first night in it. None of these are food deaths; none starved. A second sample of the same base differed widely (2 deaths in race 46203964850, 22 in 46210143770), so the gap is not yet measured well. The seed relay from spawn at cap 72,000 is the judge for #78's own bar (starved, time under `hungry_below`).
- **Badlands at night, seed relay wave 1** (race 46213510644 against main's 46213513160, cap 72,000): 17 deaths on badlands against 11 (ours: husks 6, five of them spears; parched 3; creepers 2; skeletons 2; drowned 2), all 17 before `stone_pickaxe` (where and by night is a hypothesis until each is read); pre-stone deaths per 1,000 bot-ticks over the wave 0.023 against 0.015. The owner is night safety (#79 beds, #70), not #78.
