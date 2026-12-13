---
title: Stairs down
description: How the bot goes underground safely (plan::stairs, a port of the core of clojurecraft's stairs.clj) - a stair opens three cells one block ahead and down and is walked onto, the block under the feet is never dug, every cell is checked for water, lava, an unloaded column and a floor before anything is dug, refusals turn a quarter, level steps when boxed in, done after six stairs.
type: reference
tags: [plan, stairs, mine, safety, underground]
aliases: [Stairs, StairStage, refusal, Boxed, level step, STAIR_DEPTH, never dig under the feet, stairs-down, mine stone, exposed_near]
status: verified
lastUpdated: 2026-12-13
verifiedAgainst: ruststeve@817fab4c clojurecraft@be85a92
sourceRefs:
  - "ruststeve:crates/plan/src/stairs.rs#pub fn refusal(w: &World, cells: &[Cell], floor: Cell) -> Option<String> {"
  - "ruststeve:crates/plan/src/stairs.rs#fn plan(&mut self, feet: Cell, w: &World) -> Result<StairStage, StairsFailure> {"
  - "ruststeve:crates/plan/src/lib.rs#pub fn exposed_near(w: &World, kinds: &[data::BlockKind]) -> Vec<Cell> {"
  - "ruststeve:crates/plan/src/explore_stuck.rs#pub fn unstick_explore(&mut self, w: &World, tick: u64, why: &str) -> Option<Task> {"
  - "ruststeve:crates/bot/tests/stairs.rs#fn water_lava_and_drops_refuse_a_stair() {"
  - "ruststeve:crates/plan/src/lib.rs#pub fn stairs_to_bank(&mut self, w: &World, source: Cell, tick: u64) -> Option<Task> {"
  - "ruststeve:crates/plan/tests/bank_same.rs#fn two_sources_of_one_lake_by_turns_are_given_up_after_three_stalls() {"
  - "clojurecraft:src/clojurecraft/stairs.clj#Going down safely: the :stairs-down intent, which cuts a staircase one stair at a time in the"
  - "clojurecraft:src/clojurecraft/stone.clj#(def search-radius 24)"
related:
  - "[[ruststeve/design/_moc|Design]]"
  - "[[mc-water]]"
  - "[[digging]]"
  - "[[goal-table-and-needs]]"
  - "[[iron-search]]"
---

# Stairs down

Issue 11b. The mine act (`mine-stone`) digs the nearest **exposed** block of its kinds the bot can stand beside, and when none is in sight cuts stairs down. Blind drops into lava killed clojurecraft's siblings, so the stairs never dig under the feet.

## Key files
- `crates/plan/src/stairs.rs`: `Stairs`, `refusal`.
- `crates/plan/src/lib.rs`: `exposed_near`, `Plan::mine`.
- `crates/bot/tests/stairs.rs`, `crates/bot/tests/stone.rs`.

## How it works
- **Exposed** means a face open to air, read from the loaded terrain within 24 blocks and 12 up or down (clojurecraft's `search-radius`, `search-height`): stone is most of the world, and only what is exposed now is worth a route. The search goes ring by ring outward and stops at 8 found (a whole-radius scan cost 0.4 s in one tick); the nearest 3 not refused are routed with the pickup goal and the first with a way is dug ([[digging]]). No block without an open face is ever chosen: no X-ray.
- **A stair**: from the feet F along the heading (dx, dz), open (F+dx, y+1), (F+dx, y) and the new feet (F+dx, y−1), top first, each by the dig task (its drop collected: digging stone stairs gives cobblestone), then walk onto the new feet. The block under the feet is never dug.
- **Before any cell is dug** (`refusal`): an unloaded column, water or lava in a cell, lava beside a cell, no full block under the new feet, a chest (the pickaxe cache) or a bed (the bed at the work, issue 81) in a cell refuses the stair; the heading turns a quarter. All four refused: a level step (two cells along, a floor under them), at most 3, then `Boxed`.
- A magma block is no floor (blaze wall 23): `refusal` answers "magma under" for it and a short drop never lands on it, as `path::classify` never stands on it. Stairs planned onto magma in the Nether failed `StepFailed after 0 stairs` for ever, nothing refused and no heading turned.
- **Done** after 6 stairs (`stair-depth`): the planner looks again. Judged by the feet having moved, never by a packet sent.
- A stair that fails makes the planner turn its heading for the next.

## Evidence
- `crates/bot/tests/stairs.rs`: a clear stair is taken; water in a cell, lava beside one, a missing floor and an unloaded column each refuse it.
- Sim measure from the `table` start: 195 of 200 landings make a stone pickaxe and sword in 12,000 ticks.

## Limits
- A floor to lay is clicked onto the top of the block under it, except where that block opens a menu (table, furnace, chest, barrel: `place::OPENS`): then it is clicked onto a plain full block beside the floor at its own level (#188: a table under the floor made "a block laid at … did not show" for 13,800 ticks in eight bots).
- Gravel or sand overhead is not checked (it falls on the bot); the stairs do not go up again (clojurecraft's stairs-up), nor lay a floor over a cave (its cast floor). Air underwater and drowning are issue 12.

## Issue 13b
- A mine row's `depth`: past it, `Stairs::level` tunnels along instead ([[veins-and-flint]]).

- **Short drops** (wall 17): a stair may land up to 3 below where it was cut (a cave under it); the step is done where the feet land, deeper refused.
- **Falling blocks**: a cell with gravel or sand over it is refused (it falls on the bot).
- Stair digs collect nothing: the stairs never stop for a drop.

## A stair's hand-overs run on in their tick (fx-gear, Dec 7)
- `Stairs::step` runs `step_once` again, up to `CHAIN_MAX` (4) more times, while a pass ends with nothing pressed or sent and moved the staircase on (its stage, its dig's cell, tries or stage, cells dug, stairs cut): a dig confirmed begins the next cell's dig in the same tick, a stair stepped onto plans and begins the next. A tick was lost at each of a stair's five or six hand-overs, some 8 of the 75 ticks a stair took in wide race 47722087854, where stairs were 37% of the gear leg (`docs/problems/gear-smelt.md`). The count is `Stairs::chained`, in the end note as "(N chained)".
- Evidence: `crates/bot/tests/stairs.rs` `six_stone_stairs_chain_their_digs` (six stone stairs with a stone pickaxe on the model, every hand-over chained, under 60 ticks a stair).

## gen-xray: exposed means seen
- `exposed_near` takes a block only when a source sees it (`plan::seen::source`: a ray from the eye, the eye's flood, or the bot's trail; [[strict-no-xray]]); ore facing only a sealed pocket's air, or on a ravine floor no ray reached, is refused, and `Plan::mine` notes each refused block once ("… refused (its open face is unseen air (no ray reaches it, not joined to the eye, not on the trail))") and counts the ore it weighed by source for the run's note. At most 24 blocks' faces are searched a call ([[strict-no-xray]]).

## A level tunnel walks its own tunnel (generality item B)
- A level step at a face it may not cut turns a quarter inside the task, and an open cell is never refused, so a `Stairs::level` turns back into its own tunnel and walks it, six steps counted as six stairs and "done" (the "nothing cut and nowhere gone" test fails it only when it ends within a block of its start). In race 46130982111, 2,727 of 3,711 tunnels ended this way in under 100 ticks. The iron rows go round it in [[iron-search]] (a strip only into fresh rock, turned after two tunnels no further along). Since fx-ready (#167) stairs.rs fails such a tunnel too: a `level_only` staircase that ends its six steps with nothing dug fails `Boxed` ("nothing cut: a level tunnel over its own open cells") however far it walked, and the planner turns the heading. The lava hunt's tunnel at the sea's depth has no iron row's guard: race 47736825643's rs-l01-b00 walked six cells each way every 40 to 60 ticks for its last 23,500 ticks (`docs/problems/ready-wood.md`).

## See also
- [[mc-water]] - why water and lava are refused.
- [[digging]] - the dig each cell is.

## Issue 16: stairs up toward what was seen
- `Plan::dig_toward` cuts `Stairs::up` toward a target more than a block over the feet, three digs without coming nearer refusing it. Two callers send a bot underground up to what it saw: the scoop's bank over the feet (`stairs_to_bank`, blaze wall 5) and a log more than 3 blocks over the feet with no walk, under a rock roof (`stairs_to_log`, blaze wall 6: a cave bot with the trees 40 blocks up explored level for three hours). A third: a far pool (24 to 96 blocks) more than 3 over the feet, from under rock, gets stairs up to its bank before any walk (`roofed_below`, blaze wall 9: cave bots walked at the same three pools over a hundred times each, every walk NoPath). The bank's stall count is kept by the cell aimed at, so a bank within `BANK_SAME` (4) of the one held is taken as that one (fx-gear, docs/problems/ready-leg.md wall 1: scoreboard race 47778094173's rs-l07-b08 aimed at two sources of one lake 3 apart by turns from 34 blocks under them, the count began again each task, and it cut 487 stair tasks in 24,240 ticks); a bank given up refuses the pool round it (`stalled_area`, `AREA_RADIUS`) and writes "bank given up".

## Issue 16: the travel tunnel (`plan::tunnel`)
- **When**: `fortress_task`, nether bricks seen and no found walk to them. It replaces the stairs `dig_toward` cut there (down six from the lava sea's level, beside lava: `docs/problems/nether-tunnel.md`).
- **The route**: `tunnel::route` searches feet cells from the feet to within 5 of the target brick or any brick within 12 of it, each move a level step, a stair up or a stair down (`tunnel::opened` gives the cells and the floor, the same cuts as above). A weighted A*, at most 60,000 nodes.
- **What it may read** (no X-ray): open cells, blocks with an open face, and fluid whose column's top has one. Anything else is rock: diggable, a floor. What rock hides is left to `refusal` one step ahead.
- **Costs steer it**: a step under y 40 (`SAFE_Y`) costs 6 more, so a long route climbs first and comes down at the far end; a step in the open costs 4 more than a cut; a laid block 2. A portal's blocks, obsidian and bedrock are never opened.
- **Cutting it**: `Stairs::along(stretch)` takes six steps of the route. A refusal ends the stretch (no heading is turned); the planner (`Plan::travel_tunnel`) reads where the feet are on the route, notes the refusal ("tunnel step to … refused", with the reason: lava beside, magma under, no floor, a falling block), blocks that cell and searches again. A stretch that ended short twice at one cell with nothing refused blocks it too.
- **Laid stairs**: a stair up with nothing to step onto (a cavern's floor, the air under a roof) lays held netherrack or cobblestone first: the cell under the step, clicked onto the side of the block the feet stand on, then the step on top of it (`stairs::lays`, `StairStage::Lay`).
- **Progress invariant**: 16 stretches begun with the feet no nearer the target on the plane give the tunnel up and refuse the target a while.
- **A staircase that did nothing fails**: six steps with nothing dug that end within a block of where they began fail `Boxed` ("nothing cut and nowhere gone"), not "cut 6 stairs". A level tunnel with nothing dug fails wherever it ended (above). Test: `a_level_tunnel_that_cut_nothing_fails` (crates/bot/tests/stairs.rs).
- **Looking at a recorded world**: `survey <file.rsr> --at <ticks> --slab|--line …` prints slabs and sections; `--route x,y,z,tx,ty,tz` prints the route the search finds there and the steps today's world would refuse.
- **Raced** (race 45337739022, 3079a6b): 3 of 3 bots from the Nether snapshot reached `fortress` by the tunnel alone, one went on to `spawner`; 23 to 25 routes, 58 or 59 stretches and 22 refusals a bot.
- **Suspect rock**: a step into rock within 3 of a blocked cell costs 8 more, so a route leaves a bad face instead of trying it cell by cell.
- **`Plan::tunnel_toward`** (pub): the tunnel to one cell, ending only at it; `dig_toward` hands it any Nether target more than 8 blocks off (`TUNNEL_FROM`).
- **Every failure names its reason**: a step (the cells, the walk's failure, the floor's block), a dig, and `Boxed` (each heading's refusal).

## Issue 16: dry stairs (overworld-leg wall 7)
- **`Stairs::dry`**: water beside a cell a stair or level step opens refuses it too ("water beside", the heading turns), as lava beside does for every staircase. Set by the lava hunt's own stairs (`Plan::own_stairs`) only: a leg at y 55 cut beside an aquifer, the water ran in and the bot was held in it 20,000 ticks (race 45343519424 lane 2). The ending note counts the turns ("cut 6 stairs (N turned from water beside)"). Test `a_dry_staircase_turns_from_water_beside` (bot).
- **`Stairs::rock`** (issue 19d, the way home's climb): with a start cell set, once the feet are more than `ROCK_FROM` 4 from it on the plane, a cell a stair or level step would cut that is already open is a cave ("cave at", the heading turns). The home climb sets it, with `dry`, to where the climb began (the overworld portal's room is open). The ending note counts the turns ("turned from a cave ahead"). Test `the_climbs_stairs_turn_from_a_cave_ahead` (plan home).
- **Back from a ledge** (overworld-leg wall 9): two own-stairs legs from one cell that left the feet there walk the bot back up the leg that led to it, once (`Plan::own_into`, "own stairs back to …"); the next leg from there turns from that heading (`own_back`, "own stairs turned from … to …"). Legs begun at the same height within `OWN_LEDGE_REACH` (= `MAX_LEVEL_STEPS`, 3) of the ledge's first cell count as begun from it (fx-ready, #167, `docs/problems/ready-wood.md` wall 4): a boxed leg's level steps move the feet a cell, and race 47959658911's rs-l01-b03 began 150 legs from three cells side by side at y 15 with the per-cell count never past one. Note "own stairs: legs drift on one ledge"; tests `legs_drifting_on_one_ledge_count_as_one_cell`, `a_leg_begun_off_the_ledge_is_a_new_cell` (`crates/plan/tests/hunt_wood.rs`). The walk back is once a cell (`Plan::own_backed`, wall 5: race 48115460963's rs-l00-b02 took it to one cell 209 times); a cell walked back to before hands over to the old hunt, note "own stairs: back to … spent", test `a_walk_back_up_from_a_ledge_is_once_a_cell`.
- **Boxed over a drop** (fx-ready, `docs/problems/ready-wood.md` wall 6, case 342-stairs-lane7): a plain staircase down boxed where it began with "no floor at" under all four headings stands over a cave deeper than `MAX_DROP` (`Stairs::over_drop`). No stairs down, level step or walk leaves such a pocket (the own stairs above it have one-way drops), so `Plan::mine` cuts stairs up once a cell ("stairs down boxed over a drop: stairs up from"), and the lava hunt then cuts stairs up toward the open sky (`Plan::drop_away`, "boxed over a drop: stairs up to the sky from", at most `DROP_BACK_HOPS` tasks), walks elsewhere ("boxed over a drop: the descent begins elsewhere") and begins its own stairs from there.
- **Plain stairs up lay their floor too** (fx-ready, `docs/problems/ready-climb.md` wall 1): a `Stairs::up` stair whose floor is open (a cave's air at the feet's height) is laid first (`stairs::floor_lays`, `StairStage::Lay`), as a travel tunnel's is, from a block already in the hotbar only (`FLOOR_ITEMS`, `floor_item`: a swap from the pack through the cursor stalled 1,200 ticks a stair in race 47831720043); with no ground within `LAY_OVER`, fluid beside or no such block in the hotbar, the heading is refused in the same plan ("no floor at …") instead of a walk failing NoPath a task later. Scoreboard race 47778094173: 444 of the climbs' ends before the cast were that walk failing, one heading a task, the climb's eight tries spent in a cave. The end note counts both ("N floors laid under stairs up", "N turned from no floor"). Tests `crates/plan/tests/stairs_floor.rs`. A furnace, table or chest under the feet is never clicked to lay a floor (its menu opens; `place::OPENS`): `stairs::lays` clicks the top of the stone under the cell instead, counted "N laid round a block that opens" (fx-late #342: lane 0 of race 48629294167 stood on its own furnace in a tunnel, 102 laid blocks "did not show", 23,000 ticks to the no-progress end; exact case `cases/342-stairs-underground`, test `a_furnace_under_the_feet_is_not_clicked_to_lay_a_stair`). Boxed on a ledge on every heading (gravel over the top cell, or no floor over a drop; stairs failed Boxed four times with no stair cut): `Plan::boxed_dig_down` digs the rock under the feet, one cell at a time up to `BOXED_SHAFT_MAX` (8), never over gravel, sand or a fluid (`shaft_cell_ok`), noted "boxed: dig down" (fx-late #197: lane 3 of race 48629294167 stood 24,000 ticks on a ledge over a gravel cave; exact case `cases/343-idle-boxed-falling`, test `the_boxed_shaft_digs_rock_over_no_gravel_or_fluid`).
- **Laid stairs need ground**: only with ground within 6 under the step (`LAY_OVER`), never out over a drop; a block that has shown leaves the list and the next gets its own click.
- **A staircase is bounded**: one stair's cells take at most 8 digs (`MAX_CUT_TRIES`) and the feet stay in one cell at most 1,200 ticks (`STAND_TICKS`); a travel tunnel's step whose walk fails is steered straight (the end note counts blocks laid and steps steered).
- **A stair whose cell stays a fluid refuses its target** (issue 186, `Stairs::fluid_stayed`): when the cell still standing after the 8 digs is water or lava (it flows back in), the planner refuses the stairs' target as an escape's cut does (`water_cuts`, "refused <target>" with why "its stairs met a fluid that stayed at <cell>"), so the next climb turns to another heading. Race 49114926312 lane 0: five stairs toward one surface target under a frozen sea each failed this way, and the escape after each began with the task already ended, so the target was never refused. Each new stairs cut into the same sea a stair higher, until the bot boxed itself into a hole of its own for 11,000 ticks. Test `a_stair_whose_cell_stays_water_refuses_the_target`. A target whose stairs cut into water, by an escape's cut or by a fluid that stayed, is refused `WATER_CUT_MEMORY_TICKS` (6,000), and so is every target within `AREA_RADIUS` of it (`Plan::refuse_water_cut`). Plain refusals last `FAILURE_MEMORY_TICKS` (600): in race 49133224001 lanes 0 and 1 the logs of a few trees over that sea came round every 600 ticks, and the bots made 84 stairs cuts into it.
- **An empty cursor** (`Plan::cursor_watch`, issue 19): a stack left on the cursor with no window and no click pending for `CURSOR_STUCK_TICKS` 100 is put down in a free main slot, noted (race 45715674818 lane 0: netherrack on the cursor, a tunnel's stairs stood 1,200 ticks twice with no dig begun).
- **Infested blocks** (issue 19f, the stronghold): a cell to open that is an infested kind (`stairs::infested`, read from chunk data as lava beside is) is refused ("infested at …"), and the travel tunnel's route reads it as a wall: a silverfish woken is a fight under no-heal health.
- **No bricks seen, in the Nether**: `Plan::explore_tunnel`, a search on a held compass heading, 48 blocks a leg, before any explore walk. Each leg is first walked (`Plan::search_walk`: a found route with no bridge, else a far walk laying 48 at most, a leg's length, so a cavern on the leg is crossed in the open where rays reach 128; 3 tries a leg) and tunnelled only when neither has a route; its target height is the feet clamped into the fortress band 54 to 62 (`[fortress_search]`, wall G4, docs/problems/fortress-search.md: a tunnel sees only its walls, and race 46818615337's at y 69 to 74 passed over bricks at 58). Before a leg, with under 20 pickaxe uses and under two sticks' worth of wood, a stem or log seen within 24 is walked to and dug, up to 16 sticks' worth (`Plan::search_wood`), so the tool reserve can make more pickaxes.
- **Explore legs stuck** (`plan::explore_stuck`, fortress-search.md wall 6): at the fortress with no spawner seen, explore legs that fail 4 in a row with the feet within 8 of where the run of failures began give way to the search tunnel (race 47126571691: 10 of 14 bots failed 252 to 365 legs from one pocket to the cap). The corridor walk keeps its own list of bricks tried, so the dig toward a brick and the breach are not blinded by its misses.
- **Floors before pillars, once the search runs long** (`plan::fortress_floor`, fortress-search.md wall 23): after 48 corridor walks and digs with no spawner (`Travel::corridor_walks`, `CORRIDOR_FLOOR_WALKS`), the corridor walk orders the bricks not yet stood near floors first (two cells over the brick pass sight, and two of its four level neighbours the same: no roof rail), nearest first within each, and the dig after a refused walk takes the same first brick; noted once `fortress search: the floors first`. Floors first from the start sent a fresh seed's bots away from the spawner (0 of 3 against 4 of 6). On the far-stronghold fortress the pillars under the deck were always nearer, and the bots walked them 40,000 ticks while the spawners stood on the deck 100 blocks west (probe 47837217172). Its walks read `a floor brick not yet stood near`.
- **Raced again** (race 45344386490, d4422d4): 2 of 3 at `fortress`, refusals 7 a bot (22 before); the third died to a ghast on the portal ledge at tick 240, before its first stretch.
