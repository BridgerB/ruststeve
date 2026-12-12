# The climb to the open sky before the cast (gear -> ready leg, fx-ready)

After the kit is made under rock, `Plan::clean_flow` sends the bot up to the open sky for the second stocking (`stairs_to_surface`, "the kit is made: up under the open sky before the cast"): stairs up 24 at a time, `SURFACE_TRIES` 8 headings refused before a walk elsewhere (`SURFACE_MOVES` 3), then "not ready: on to the cast as it is". The nightly scoreboard race 47778094173 (main 2bebb32c, 112 bots, 8 seeds) had 63 bots at gear and 4 at ready; 35 of the 63 began this climb and one of them was ever ready (script `fx-ready-scripts/skyclimb.ts`). The 35 spent 212,100 ticks in the climb's stairs and 695,900 in all from its first stair to the end (`skysink.ts`).

## Needs
- A bot under rock with the kit made reaches the open sky in ticks proportional to the rock over it, and keeps its climb's tries for headings that are really closed.
- Every new path of the climb writes a ledger line, counted.

## Risks
- A block laid where the server refuses it (the body's own box, a mob in the cell): the Lay stage's own guards (walk to the cell's middle first; a block not shown in 40 ticks fails the staircase).
- Blocks spent: one cobblestone a stair at most where the floor is open; the bots hold hundreds.
- Laying out over a drop: never; `lays` wants ground within `LAY_OVER` 6 under the floor.

## Done (world terms)
From the pre-wall snapshot `race-47778094173/snapshot-armed-rs-l05-b08-47778094173-race-47778094173-lane-5.tar.zst` (seed jungle, tick 37,240, the bot at (-90.5, -31, -292.7) with the kit made, in the cave where its stairs failed), the after arm's bots reach the open sky (or ready) more often and sooner than the before arm on the same snapshot, the stairs' "floor Some(Air|CaveAir)" step failures fall, and "floors laid under stairs up" is counted in their ledgers.

## Wall 1: a stair up over a cave's air (the walk onto it fails NoPath)

### The last recorded failure (race 47778094173, main 2bebb32c)
- Of the climbs' 1,180 task ends after the kit, 444 were "stairs failed: StepFailed … the walk from A onto B failed NoPath (its floor Some(Air))" (or CaveAir), against 498 "cut 6 stairs" (`fx-gear-scripts/upends.ts`).
- **rs-l05-b08** (lane 5, jungle): 77 climb tasks, 42 of them that failure; from y 0 it never rose over y 19 in 36,000 ticks. At 36,080-36,620 it stood at (-67, 0, -275) and failed onto (-68, 1, -275) and (-67, 1, -274), "its floor Some(Air)", 12 times in 540 ticks; at 37,360-37,440 at (-89, -31, -293) onto (-88, -30, -293), floor CaveAir, four tasks of 0-20 ticks; a relocation followed each run of them.
- **rs-l00-b08** (lane 0): from (212, 6, -191) onto (211, 7, -191) and (212, 7, -192), floor Air, 15 tasks in 500 ticks (49,040-49,520), then "surface: up from elsewhere (8 ways up refused from (212, 6, -191))".
- Ten bots had 20 or more of them (l00-b01, l00-b08, l00-b10, l02-b05, l05-b03, l05-b07, l05-b08, l06-b00, l06-b01, l06-b04, l07-b05).

### Cause (structural)
`Stairs::plan` for a plain stair up checked the cells to cut and the floor's hazards (`refusal`), never that the floor was there. In a cave the block ahead at the feet's height is air: the stair was "planned", its cells were already open, and the walk onto it failed NoPath. Each failure ended the task (one heading a task), and each target refused in `stairs_to_surface_for` spent one of the climb's 8 tries: a cave spent them all in a few hundred ticks. The travel tunnel's stairs (`plan_route`) already laid such a floor (`stairs::lays`, `StairStage::Lay`); plain stairs never did.

### The fix (fx-ready-stairs)
- `crates/plan/src/stairs.rs`: in `Stairs::plan`, a stair up whose floor is open is laid first (`floor_lays`: `lays`, with no fluid beside and a block held), as the tunnel's is; with nothing it may lay, the heading is refused in the same plan ("no floor at …") and the next heading tried, a level step along the cave's floor where all four refuse. `Stairs::floors` counts the floors laid; the end note says "(N floors laid under stairs up)".
- Tests `crates/plan/tests/stairs_floor.rs`: from a cave floor with cobblestone held, the stair's floor is laid first and clicked; with none held, all four headings are refused for their floor and a level step is taken.

### Judge 1 (1d159b78, lay from anywhere in the pack): worse, revised
Same snapshot, 2 lanes x 4 bots, cap 24,000, before main 7dc5f343 (race 47822578426) vs after 1d159b78 (race 47831720043):
- Floor-air step failures 112 -> 1; floors laid 1 in 5 bots.
- Open sky 2/8 -> 0/8; four after bots never rose above y -30 (-31, -30, -12, -10); two died to a zombie at ~2,300.
- Why: every stalled stair began its Lay and then stood `STAND_TICKS` 1,200 with no dig: the cobblestone was in the main inventory, `hold::toward` picked it up onto the cursor for the swap into slot 44, and the swap never finished (ledger "on cursor: cobblestone 64" at the stall's start, "cursor empty" when it failed; `why` at 4,300 of rs-l00-b03: no cobblestone in any slot, the pack near full, junk drops running beside it). Ten stalls a bot.
- Revision: a plain stair's floor is laid only from a block already in the hotbar (`FLOOR_ITEMS`: cobblestone, cobbled deepslate, netherrack, dirt; `floor_item`), held by `Act::Hold` alone, with no cursor; otherwise the heading is refused at once ("no floor at … and no block in the hotbar"). The Lay stage carries the item (`StairStage::Lay::item`; a tunnel's stays `lay_item` from anywhere). Test `a_block_only_in_the_pack_lays_no_floor`.

### Judge 2 (1030edce, hotbar only): better, the path uncounted
After2 race 47846948085 against the before above, same snapshot and inputs:
- Open sky 2/8 -> 4/8 (at 7,340, 12,080, 12,100, 13,220; before 12,320 and 23,140); the climb's stairs 112,700 ticks -> 33,060; floor-air step failures 112 -> 3; floors laid 0.
- All four lane-0 bots spent ~20,000 ticks in one water escape at (-81, -3, -287) ("swim up to the lift's height", 16 escapes a bot): the water band's wall, not this one; none of the before's bots went there.
- The refusal ("no floor at … and no block in the hotbar") reached the ledger only as a task's last refusal, so the turns were not counted: `Stairs::floor_turns` now counts them, the end note says "(N turned from no floor)". Judge 3 counts it.

### Judge 3 (ee53a92a = a3ba12d8 with main 63224924): cleared on the snapshot
Before3 race 47857228283 (main 63224924) and after3 race 47857235498 (ee53a92a), same snapshot and inputs. With pair 2 (1030edce, the same laying), 16 bots an arm (script `skyclimb.ts`; floors and turns counted from the stairs' end lines):

| | before (47822578426 + 47857228283) | after (47846948085 + 47857235498) |
|---|---|---|
| bots at the open sky by 24,000 | 6/16 | 12/16 (8/8 in after3, at 6,140 to 15,120) |
| ticks in the climb's stairs | 205,580 | 81,700 |
| steps failed on an open floor | 197 | 6 |
| floors laid under stairs up | 0 | 177, in 16/16 bots |
| "turned from no floor" | - | 0 |
| a laid block that did not show | 0 | 8 |

- The four after bots that missed the sky are pair 2's lane 0, all in one water escape at (-81, -3, -287) for ~20,000 ticks (the water band's wall; after3's lane 0 climbed clear, 4/4).
- One after3 bot died to a pillager's arrow at 16,660, under the open sky; none of the before's died.
- Ready stays 0/16 both: a 24,000-tick cap ends the stocking that follows the climb. One world judged it (seed jungle, lane 5's cave).

## Wall 2: the floor's block under it is a table (a laid block "did not show", #188)

### The last recorded failure (race 48853954802, main f812e6ba, exact prewall rs-l00-b02 of race 48700650329)
- 8/8 bots ended at the Cap at one cell (143, -36, -418), task "stairs up toward the log" at (138, 67..73, -418) (a log 100 blocks up, "enclosed"), no progress for ~13,800 ticks (79,960 to 93,600). Lane 0 (why replays 79,900 / 80,300 / 81,500 / 85,000, probe 48914599647 and 48915432264): two stone pickaxes (131 uses) and a wooden one held, 73 furnaces made at a table placed at (143, -37, -418); every stairs task then failed `StepFailed after 0 stairs (1 floors laid under stairs up) (last refusal: a block laid at (143, -36, -418) did not show)`, then "dig the table (take the table along)", and again; at 84,248 the feet stood on the table.

### Cause (structural)
`stairs::lays` clicks a floor onto the top of the block under it. Under the floor (143, -36, -418) is the crafting table at (143, -37, -418): the click opens its menu and no block is laid (#342 handled this for a furnace under the *feet*, `side`, not under the floor). The step fails, the heading turns, the planner digs the table and carries it, the next stair places it again at the same feet's floor.

### The fix (issue-188-table-floor)
- `crates/plan/src/stairs.rs` `lays`: when the block under the floor opens a menu (`place::OPENS`), the floor is clicked onto a plain full block beside it at its own level (not the cell the feet are in), with the face toward the floor; otherwise as before.
- Tests `crates/plan/tests/stairs_floor.rs`: `a_table_under_the_floor_is_not_clicked`, `a_plain_block_under_the_floor_is_still_clicked_on_top`.
