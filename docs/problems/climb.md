# Climbing (issue 72)

## Needs
- The bot goes up and down by ladders and vines it finds, instead of pillaring up (blocks and pickaxe uses) or digging down (a stand in the open). Later (72b): it places ladders for a planned climb and uses scaffolding as a tower it can descend.

## Risks
- A wrong ladder shape: the server checks a move against its own collision ("moved wrongly"). A ladder is a 3/16 slab against its wall; the old model took it for a full cube (the generated collision table's `Partial { top: 1.0 }`), so no route or body could enter a ladder's cell.
- A climb with no hold: let go on a ladder, a body slides at 0.15 a tick; with sneak it holds.

## Done (in world terms)
- Parity rows: up a 10-high ladder, down it, hold on it by sneaking, a vine climb (72a); a scaffolding tower up and down (72b).
- Unit tests: a route through a ladder shaft (72a); a planned climb places ladders when it holds them (72b).
- In the iron-kit race the bot leaves caves by an existing ladder or vine when one is seen: climbs counted in the ledger above zero, and cave escapes cost fewer blocks than on the previous commit.

## Measured (probes 46823358099 and 46899754293, `javap -c -p -constants` of the 26.1.2 client jar)
Every number is in `config/climb.toml` with its class and method.
- Climbable is `BlockTags.CLIMBABLE` at the feet's cell: ladder, vine, scaffolding, weeping, twisting and cave vines and their plants (`LivingEntity.onClimbable`).
- On one, before the move: the horizontal velocity clamped to ±0.15, the fall to 0.15; sneaking (not in scaffolding) holds: a fall becomes 0 (`handleOnClimbable`). After the move: pressing into something or jumping sets vy to 0.2 (in water only pressing).
- A ladder's box is the 3/16 against its wall, by `facing` (`LadderBlock`).
- Scaffolding collides as a full top only from above and not sneaking (`ScaffoldingBlock.getCollisionShape`): 72b.

## What changed (72a)
- `physics`: `Solid` is a trait with `boxes_at` (a closure still gives its one box); `Shaped` gives a ladder's thin box by facing from the surface oracle; `Surface.climb` (`Climb::Ladder(Facing)`, `Vine`, `Scaffolding`); the climb's clamp, hold and 0.2 lift in `step_fed`; a climb resets the fall. The sim's collision check uses the same ladder boxes.
- `path`: a ladder's cell is clear; with the walker's cells a climbable cell with the head clear is a node (`hangable`), `MoveKind::Climb` goes one cell up or down, and a drop may land on one.
- `walk`: up a climb waypoint, jump held; down, no key. Notes: "walk: route climbs" (cells per route), "walk: climb" (once a walk).
- Parity rows `p05-ladder-up`, `p05-ladder-down`, `p05-ladder-hold`, `p05-vine-up`.

## Races (72a; seeds jungle and pale-garden, 1 lane x 14 bots each, start spawn, goal iron-kit, cap 36,000)

| run | commit | arm | iron_kit | jungle | pale-garden | deaths | climbing walks (ended ok / NoProgress / NoPath / other) |
|---|---|---|---|---|---|---|---|
| 46927377910 | 515852e | base | 23/28 | 12/14 | 11/14 | 2 | none |
| 46946714845 | 515852e | base | 17/28 | 4/14 | 13/14 | 2 | none |
| 46927370190 | f3a50b1 | new | 18/28 | 10/14 | 8/14 | 1 | 31 / 9 / 23 / 0 |
| 46933812470 | e16b01c | new | 20/28 | 8/14 | 12/14 | 7 | 31 / 6 / 0 / 0 |
| 46945164524 | 5185302 | new, the code judged | 23/28 | 13/14 | 10/14 | 0 | 29 / 11 / 6 / 1 |

- **Each new run is a different commit, each fixing what the one before showed**: f3a50b1 left two jungle bots on a vine over bamboo (fixed in e16b01c); e16b01c left a canopy bot standing 23,000 ticks (fixed in 5185302). Only 5185302 is judged: 23/28 against the two base runs' 40/56, so no loss shown; the base's own spread (jungle 12/14 and 4/14) is too wide to claim a gain. Pale-garden never fires a climb, so its rows are noise.
- **Climbs fire**: at 5185302 the jungle lane has 47 "walk: climb" and 53 "walk: route climbs", "cut back off a climb" 0. The ledger's counts are from the evidence files, which end a little before the lane does; the stage counts are from `summary.md`.
- **Not shown: leaving a cave by a ladder or a vine.** Every climbing walk at 5185302 is a `walk-to-log` in the jungle; none started under y 60 (5 did at e16b01c). Blocks placed in the jungle: 85 new, 97 and 47 in the bases; "stairs up toward the log" 23 against 66 and 26. No fall in cost is shown.
- **The jungle's log is slower at 5185302** (median 1,420 ticks; base 520 and 200; new 340 and 320 at the two commits before). The next stages are level with base (table 2,640 against 2,280 and 1,760; stone pickaxe 4,480 against 4,220 and 3,520). A dig ended `Uncollected` in the first nine tasks of 8 of the 14 ledgers, 3 of 14 in base 46927377910. No cause confirmed.

## The 72a log regression, explained (72b)
- **What was seen**: at 5185302 the jungle's log median was 1,420 ticks (base 520 and 200; 320 and 340 at the two commits before), and a dig failed `Uncollected` before the first log in 8 of 14 jungle ledgers (0 of 14 at e16b01c, 3 and 1 of 14 in the bases).
- **Cause, confirmed** (why probe 47051607451 on race 46945164524, rs-l00-b13 at 570 and 620): the bot stood on oak leaves at (18, 64, -49) and dug a canopy log at (20, 65, -47) from a failed walk's end ("the walk failed NoPath with the block within reach"). The column under the log was air down to y 58; the drop fell to (20.0, 58.0, -47.1), 7 blocks down, out of the dig's `DROP_RANGE` 3 from the block. The collect looked for its drop only within that range, so it saw none, never walked, and stood its 300 ticks. 5185302 had the search keep its best partial node to one with a floor: a partial walk toward a canopy log now ended on the leaves under it, in reach, where before it had ended on a vine and been cut back to the start (a quick `NoPath` and another log).
- **Fix** (64ded1fc): the collect follows its own drop by its entity once it has seen it, wherever it falls (the bot's own drop is known as its own act, as `tests/sight.rs` already had it), noted "dig: drop followed out of range". Test: `the_own_drop_fallen_past_the_dig_range_is_followed`.

## What changed (72b)
- `physics`: scaffolding collides by the body (`ScaffoldingBlock.getCollisionShape`): a floor with the feet over its top and no shift key, else nothing (`Shaped.feet`, `Shaped.descending`). The sim's collision check and its server move use the same oracle. Parity rows `p05-scaffold-up`, `p05-scaffold-stand`, `p05-scaffold-down` (parity 47054838104: 7 of 7 climb rows, 0 moved wrongly).
- `path`: `MoveKind::Ladder`, one cell up a full block's side on a held ladder laid first (`Cells::laddering`, `LADDER_MIN` 2, `LADDER_COST` 4).
- `walk`: lays the rungs (stand off the wall, hold a ladder, click the wall's side, sneak on a rung), then climbs; a route laying more than are held less one is planned again with none.
- `sim`: a ladder is laid by the clicked side, only on a full block, refused when its box meets the body.
- `plan::ladders` and the `ladders` row (six): made ahead at a table at hand from the pack, never a trip for wood.
- `config/climb.toml [switch] on`: false and no route climbs a ladder or vine and none lays one; the race's climb-off arm (race-72b-off).
- Tests: `a_planned_climb_lays_ladders_when_it_holds_them` (a pit six deep, nine ladders, the walk lays and climbs out), `ladders_are_due_at_a_table_from_the_pack_only`, `the_climb_switch_is_the_files`.
- Not done: scaffolding is not placed or planned by the bot (bamboo and string are rare on the route; the physics and parity are in place for it).
- `walk`: no rung is laid with a shooter in range (`cover::shooters`), noted "walk: no ladders under a shooter" (0f9c6708): rs-l00-b08 of race 47071064151 laid six rungs in 500 ticks under one skeleton, every walk ending `NoPath`, and was shot from 20 to 0. Test `no_ladder_is_laid_with_a_skeleton_in_range`.

## Races (72b; seeds jungle, pale-garden, badlands, 1 lane x 14 bots each, start spawn, goal iron-kit, cap 36,000)
| arm | run | commit | iron_kit jungle | pale-garden | badlands | all | deaths | no-progress |
|---|---|---|---|---|---|---|---|---|
| dig follow + vines, no ladders | 47056591081 | 1ee4684 | 10/14 | 7/14 | 4/14 | 21/42 | 11 | |
| ladders + vines (ON2) | 47071064151 | 5c156f1 | 7/14 | 10/14 | 4/14 | 21/42 | 10 | 6 |
| climb off (OFF2, paired with ON2) | 47080795415 | f4f3272 | 5/14 | 8/14 | 4/14 | 17/42 | 6 | 15 |

- Medians to iron_kit, ON2 against OFF2: jungle 13,280 / 12,920, pale-garden 12,480 / 12,460, badlands 15,180 / 14,460. Log: jungle 14/14 at 800 against 10/14 at 280.
- Firings, ON2 (jungle / pale-garden / badlands): "walk: ladder laid at" 100 (13 bots) / 57 (11) / 26 (5); "ladders: made ahead" 24 / 19 / 10; climbs started under y 60 69 / 11 / 8 (0 in the no-ladder race); "walk: route lays too many ladders" 40 / 3 / 10; a ladder not laid 6 / 6 / 0; "dig: drop followed out of range" 35 / 30 / 14. OFF2: no climb.
- Cave escapes (a bot's feet from under y 55 to y 63 or over; `72b-scripts/escapes.ts`, from each run's senses rows and ledger; blocks = stairs cut + blocks placed + ladders laid), median blocks and ticks per escape: ON2 9 / 2 / 4 escapes at 3 / 0 / 0 blocks, 400 / 200 / 200 ticks; OFF2 2 / 0 / 0 at 9 blocks, 1,600 ticks; the no-ladder race 4 / 3 / 2 at 6 / 2 / 3 blocks, 800 / 800 / 400 ticks.
- Deaths: ON2's jungle lost 6 to skeletons' arrows and 2 to zombies, against 1 in the no-ladder race; one (b08) was laying ladders under fire, hence the shooter guard. The 21,000-tick idle stalls (b07, l02-b03) occur in the no-ladder race too.
- With the shooter guard (ON3 47089310021, ebabde1, same seeds and bots): iron_kit 11 / 8 / 2 = 21/42 (medians 14,880 / 13,700 / 8,760); deaths 6 (3 zombie, 1 husk, 1 zombie in water, 1 warden), none to an arrow (ON2 6); no-progress 4. The guard fired 30 / 16 / 0 times (5 / 3 / 0 bots); "walk: route lays too many ladders" 0 / 5 / 0 (ON2 40 / 3 / 10); ladders laid 43 / 46 / 27. Cave escapes 3 / 2 / 5 at 0 / 6 / 6 blocks, 200 / 400 / 600 ticks. Pooled, the two ladder races' 25 escapes cost 3.2 blocks and 362 ticks each on average, the two without ladders' 11 escapes 4.2 blocks and 1,236 ticks.
- Cave climbs on climbables the bot did not lay itself (`72b-scripts/existing.ts`; one lane's 14 bots share a world, so another bot's ladder counts): ON2 32 / 2 / 0, ON3 1 / 5 / 0.

## Wall: the rung over the head (#193, fx-ready)
- **Run:** race 47722087854 (main 5e97f667, pale-garden seed), lane 0, `rs-l00-b04`; the case is `rs-l00-b04.case.txt` in `batches-47722087854.tar.zst`. Issue #193 ("Bot stops at ready: no progress in explore").
- **What happened:** geared, at the top of its scoop climb on grass at y 157, the bot's explore walks for surface water each planned a ladder up the wall south of (247, 157, -252). The first rung (the feet's cell) was laid at tick 62,560; the rung over it, (247, 158, -252) on the north face of (247, 158, -251), was clicked 8 times and refused, the walk failed NoPath, and the next heading's route began with the same rung: 330 walks, 24,000 ticks, to the no-progress cap at tick 86,340. The body stood at z -251.35, 0.35 from the wall's face.
- **Cause:** the server refuses a block whose box meets the body (`BlockItem.canPlace`). A ladder's box is the 3/16 against its wall; a body 0.3 wide either side whose centre is under 0.4875 from the wall meets it. `Walk::ladder` stood the body off the wall only to lay the feet's own cell; on a rung, the rung over the feet holds the head, and the body was never moved off the wall for it.
- **Done in world terms:** a bot on a rung against the wall lays the rung over it and climbs on.
- **Fix:** `Walk::ladder` stands off for the head's cell too: on a rung, laying the cell over the feet, the body sneaks to the same stand (`LADDER_STAND_OFF` 0.15 past the cell's centre, away from the wall) before it clicks, for at most `LADDER_HEAD_STAND_TICKS` (40), noting "walk: off the wall for the rung at" once a rung. Test: `crates/plan/tests/climb.rs` (`on_a_rung_hugging_the_wall_the_body_steps_off_for_the_rung_over_it`).
- **Judge 1** (pale-garden, the issue's snapshot `race-47722087854/snapshot-gear-47722087854-race-47722087854-lane-0.tar.zst`, 2 lanes x 4, cap 36,000): before, race 47768442689 on main 853d1d15: 7 rungs refused in 4 of 8 bots, #193's signature 0/8. After, race 47777181512 on 12e30824: "walk: off the wall for the rung at" in 6 of 8 bots, no rung refused in 7 of 8; but `rs-l00-b00` stood 0.16 from the stand at (50, 52, 273), never within the 0.12 reach in 40 ticks, and was refused that rung on 40 walks in a row.
- **The loop itself** is the structural fault: a refused rung was forgotten with its walk, so every heading turned planned it again. **Fix 2:** the walk reports the rung refused (`More::refused_rung`); the planner keeps it in `Plan::unladdered` for `UNLADDERED_TICKS` (6,000), noting "rung refused at … : no ladder laid there", and hands the set to each walk it steps (`More::no_ladder`, `Cells::unladdering`). `Cells::ladder_room` refuses those cells, so `Walk::stale` finds a route through one stale and plans round it, or fails `NoPath` at once. Test: `a_refused_rung_is_planned_by_no_route`.
- **Why `rs-l00-b00` never reached the stand** (probe 47786986858, `why` at ticks 3,600 to 3,760): the body stood at (50.50, 51.00, 273.51) on the rung below, unmoved for 120 ticks with the keys pressed. Its only support was the ladder's 3/16 plate against the wall, and the stand-off holds sneak, whose edge back-off keeps a body on what it stands on. At z 273.51 its box ends 0.0025 short of the new rung's plate on paper; the server refused it all the same. Left as it is: the refused rung is now kept (fix 2) and planned round, which ends the loop whatever the cause of a refusal.
