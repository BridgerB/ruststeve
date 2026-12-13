# The lava hunt goes down with no pickaxe makings (bot-failure #167)

The signature is "Bot stops at ready: the cap in stairs" (#167, 18 bots in the wide races 47626280828 and 47668462141). Its top reason, "no exposed None in sight, at its depth", is the lava hunt's last line in `Plan::cast_task`: with no site and no lava target, `mine(w, &[], Some(LAVA_DEPTH))` tunnels level at the lava sea's feet height (y -54). The `None` is the empty block list of that call, not a lost target kind. `docs/problems/pickaxe-reserve.md` (fx-stall, PR #184) is the same signature's ladder and table-carry side; this file is the hunt's.

## Needs
- The hunt never begins or goes on down its own stairs without the makings of further pickaxes, when wood is in sight.
- The makings count only what the bot can use at the sea: a table placed on the surface makes nothing 118 stairs down.
- Every wood step the hunt takes writes a ledger line, and the lines are counted.

## Risks
- A walk to a far log or table (up to 48 blocks on the plane) costs time on a bot that had enough. The gate opens only under six stone pickaxes' digs (786); a log is four pickaxes' sticks.
- A treeless place: no log in sight, the gate writes nothing and the hunt goes on as before.
- A log routed but not reachable to dig: the walk ends, the log is refused a while; at most 16 walks a run, those with no route counted.

## Done (world terms)
From the issue's own snapshot (`race-47668462141/snapshot-gear-47668462141-race-47668462141-lane-2.tar.zst`, seed typecraft), the after arm's bots do not end in the stairs at the lava sea with no pickaxe, against the before arm on the same snapshot, 8 or more bots an arm, and "lava hunt: wood walk to" / "lava hunt: wood dug at" are counted in their ledgers.

## The last recorded failure (race 47668462141, main 584c3496, lane 2, seed typecraft)
- **rs-l02-b00** (cap at 288,000): its last stone pickaxe broke at 119,060 on the hunt's own stairs at y 23; from there to the cap (169,000 ticks) it held no pickaxe (`picks 0` in every senses row) and tunnelled deepslate at y -54 by hand, six cells in 4,260 ticks (355 ticks a cell), 70 legs west in a straight line. At 114,540 the spares row had said "spare pickaxes not makeable (1 of 4)": 9 sticks, 1 plank, no table. Its table was left on the surface at (-216, 64, -704) at 106,660, where the bed's "a lone bed carried for the night" dig was begun in place of the owed "dig the table" (noted twice, never begun).
- **rs-l02-b12** (no-progress at 267,800): no pickaxe from 140,540, 11 sticks held; its table was placed at (-150, 16, 93) for the portal row's bucket craft at 130,440 and never dug again.
- **rs-l02-b03** (cap at 288,000): no pickaxe from 87,240, a table held but its sticks spent to 1; it held a lava bucket and dug at the depth by hand to the cap.
- In the two wide races, 15 of the 57 bots stopped at gear held no pickaxe for their last 10,000 ticks or more (script `cases.ts` over the batches: `picks 0` to the end of the senses).
- **Cause (structural)**: the hunt's descent counts no pickaxe reserve. `spares_wanted` makes spares only from the pack ("a trip for wood is never made for a spare"), the tool reserve (`reserve.rs`) only when the makings are held, and the travel reserve (`travel_reserve_digs`) is read only by the needs planner's gather, which the race's cast path never asks. Nothing between them sends the bot for wood before 118 stairs down.
- **Not this file's (read, left)**: rs-l02-b07 held a pickaxe (76 uses) and ended no-progress shuttling in its own level tunnel at y -54 between x -313 and -290 for 24,000 ticks, each "cut 6 stairs" in 40 to 60 ticks over open cells.

### The fix (this branch)
- `crates/plan/src/hunt_wood.rs`: `hunt_dig_budget` (pickaxes' uses, and 131 a stone pickaxe the held wood and stone make, a table's 8 sticks' worth kept back when none is held) and `Plan::hunt_wood`: in the overworld with no site, under `HUNT_DIGS` (393 at first, 786 since the revision below), a log seen within 48 blocks on the plane is walked to and dug, more while one is near, up to a pickaxe over the mark; at most 16 walks a run. Called in `cast_task` before the hunt's target and stairs. Notes: "lava hunt: wood walk to", "lava hunt: wood dug at", "lava hunt: wood held", "lava hunt: no more wood near", "lava hunt: no walk to the wood at", "lava hunt: wood walks spent".
- Tests (`crates/plan/tests/hunt_wood.rs`): the budget keeps a table back; short of digs with a log in sight the planner walks to it before any stairs; with the digs held, or no log in sight, nothing changes.

### Judge 1 (fa09d576, mark 393, logs only): not cleared
Same snapshot, seed typecraft, 2 lanes of 4 bots an arm, cap 72,000. Before: race 47725505779 on main 5e97f667 (lane 1 marked failed: rs-l01-b01 ended by the harness, "the writer thread stopped", at 56,760 while digging toward a cast's landing; its other bots and lane 0 are whole). After: race 47726293155 on fa09d576. Script `judge.ts`.

| arm | stairs cap or no-progress | ticks with no pickaxe | past gear | wood notes (bots) |
|---|---|---|---|---|
| before | 5 of 8 | 83,020 | 3 | 0 |
| after | 6 of 8 | 71,000 | 3 | 51 (2) |

- **rs-l00-b01** went down from y 66 with four stone pickaxes (over the mark) and wrote its first wood note at y 11, 4,440 ticks later, the mark crossed on the way down: the tree it remembered on the surface had only a `Partial` route from under it, 33 times "no walk to the wood" to the cap. The mark was too low to stop it at the surface, where wood is a walk away.
- **rs-l01-b02** went down from y 64 with 8 sticks and no table: its table was left at (-66, 64, -51) by the bow kit's craft (`bow kit: bow on the way`, then a hut and a relocation), 25 blocks off; no log was in sight, so the gate wrote nothing.
- **rs-l01-b03** fired as meant: "wood dug at (-125, 65, -155)" with 241 digs held, then "wood held" with 765.

### The revision (this branch)
- `HUNT_DIGS` is six stone pickaxes (786): a log is four pickaxes' sticks, so the mark costs a tree at the surface, not a pickaxe at y 11.
- With no table held, a table remembered within 48 blocks is taken back before any log ("lava hunt: table walk to", "lava hunt: table dug at", "lava hunt: no walk to the table at").
- A walk with no route counts against the 16.
- Test `a_table_left_placed_is_taken_back_first`.

### Judge 2 (300f6ce0: mark 786, the table first)
After: race 47736825643 on 300f6ce0, the same snapshot and inputs; against the same before arm (47725505779).

| arm | stopped at gear in stairs | ticks with no pickaxe | past gear (ready, nether, fortress) | wood notes (bots) |
|---|---|---|---|---|
| before | 3 of 8 | 83,020 | 3 | 0 |
| after 1 (fa09d576) | 3 of 8 | 71,000 | 3 | 51 (2) |
| after 2 (300f6ce0) | 3 of 8 | 36,900 | 5 | 67 (5) |

- The pickaxe side holds: the three bots still stopped at gear in stairs held a pickaxe to the end (0, 0 and 220 ticks without one). Three bots dug wood and wrote "wood held"; the rest of the notes are "no walk to the wood" (a tree on the surface remembered from under it, `Partial`), capped at 16 a run.
- **rs-l01-b00** (no-progress at 51,340): from 27,840 its level tunnels at y -54 ended "cut 6 stairs" every 40 to 60 ticks, the feet between (74, -54, -61) and six cells back: the tunnel's far end refused the step, the level plan turned the heading back into its own open tunnel, and the six steps over open cells counted as done (the senses' 2,400-tick rows land on the same phase of the 100-tick shuttle, so they read as standing still). `brain/ruststeve/design/stairs-down.md` names it ("2,727 of 3,711 tunnels ended this way" in race 46130982111); the iron rows had a guard, the lava hunt's tunnel had none.
- **rs-l01-b02** (cap): tunnelled north at y -54 from z 200 to 327 with a wooden pickaxe and no lava seen, a slow hunt, not a stall.
- **rs-l00-b03** (no-progress at 54,500, y 6): its own stairs stood 24,000 ticks around (28, 6, -253) with a stone pickaxe; not read further here.

### The revision (this branch, 2)
- `Stairs::step`: a `level_only` staircase that ends six steps with nothing dug fails `Boxed` ("nothing cut: a level tunnel over its own open cells (N gone)"), however far it walked; the planner turns the heading into fresh rock. Test `a_level_tunnel_that_cut_nothing_fails` (crates/bot/tests/stairs.rs).

### Judge 3 (a75a387b: the level tunnel rule too)
After: race 47748517394 on a75a387b, the same snapshot and inputs, against the same before arm.

| arm | gear, Cap, stairs (the signature) | stopped at gear in stairs | ticks with no pickaxe | past gear |
|---|---|---|---|---|
| before (47725505779) | 1 of 8 | 3 of 8 | 83,020 | 3 |
| after 3 (47748517394) | 1 of 8 | 3 of 8 | 15,800 | 3 |

- The before arm's signature stop, rs-l00-b03, is the traced cause: the hunt's own stairs dug by hand, no pickaxe for 26,200 ticks. After 3's stop, rs-l01-b03, is another shape: "stairs up toward the surface … the kit is made", a pickaxe held all run. No bot of after 3 ended at the lava sea's depth.
- The new paths fired: 30 wood notes in 3 bots (9 "wood dug at", 3 "wood walk to", 3 "wood held", 15 "no walk to the wood"), 1 "no walk to the table", and the level tunnel rule once (rs-l00-b00, "nothing cut: a level tunnel over its own open cells").
- Its other gear stops: rs-l01-b02 "stairs up toward the log" with no pickaxe for 14,600 ticks (#169's shape: a log over the feet, the climb dug by hand); rs-l00-b03 idle no-progress after "stairs down"; rs-l01-b00 a walk to a log through water; rs-l01-b01 drowned (its stairs cut into water).
- On current main the signature reproduces at 1 of 8 from its own snapshot; with the hunt's cause removed it ships as part of #167.

## Wall 2: the hunt dug on dry (race 47819125662, main 7dc5f343, far-fortress)

#167's reproduce case, rs-l02-b09 (lane 2, 288,000 ticks, gear at 22,740, never ready). Its sixteen wood walks were all spent on trees with no route ("no walk to the wood ... Some(None)"), so the hunt went down its own stairs with about 255 digs held and makeable, not 786. It reached the lava sea (y -54) at 58,440 and tunnelled there. It broke its last stone pickaxe at 83,860, holding one stick and no log or plank, so no pickaxe was makeable and the cast's pause (`remake`, which needs the makings) never fired. It found lava at 86,300 and filled its lava bucket ("lava first: filled"). The why probe (run 47924611865, at 86,700 and 87,500) shows the inventory with no pickaxe. The cast stood still and was cut ("cast stalled (no progress for 1200 ticks)") at 87,860, and again at 108,040: the room's deepslate by hand gives no drop. Between and after the stalls, "tunnel (no exposed None in sight, at its depth)" was dug by hand, 54 cells in about 3,660 ticks a task, until the cap at 288,000.

Across the race's 84 bots, 5,903 of 28,619 senses rows (20.6%, about 1.18 million bot-ticks) were stairs, digs or casts with `picks 0`. The hunt's tunnel at its depth was 2,680 of them, the hunt's own stairs down 286, and "stairs up toward the log" 786. A second bot, rs-l01-b02, had the same cast stall right after "lava first: filled" (224,220).

Structural cause: nothing in the hunt checks for a pickaxe. `cast_task` runs once the portal kit's needs are met, and a pickaxe is not one of them. With no makings, every row below it (the cast at a site, the own stairs, the tunnel) digs by hand.

### The fix (fx-ready-dry)

`Plan::hunt_dry` (hunt_wood.rs), first in `cast_task`, overworld only. With no pickaxe held and none makeable, the hunt goes dry ("lava hunt: dry", counted in `reserve.hunt_dry_count`) and stays dry until the digs held and makeable are `HUNT_DIGS` again ("lava hunt: dry ended").

While dry:
- Under rock, it walks back up the hunt's own stairs to where they began (`reserve.own_top`, set where a leg of the own stairs begins under the sky): "lava hunt: dry: back up the own stairs to ...". The walk goes a partial route's hop at a time, and is refused a while after `DRY_HOPS` hops come no nearer ("no walk back").
- Then, or with no way back, the wood choice (`Plan::choose`: a log walked to, an explore, a climb).

Tests: `crates/plan/tests/hunt_wood.rs` (`a_dry_hunt_goes_for_wood_not_down`, `a_dry_hunt_under_rock_walks_back_up_its_own_stairs`, `with_a_pickaxe_the_hunt_is_not_dry`).

## Wall 3: the climb out begun with no pickaxe left (#167's snapshot, race 47924060462, main a435bcbb)

#167's reproduce snapshot (far-fortress, gear, lane 2 of race 47819125662) resumed on main. rs-l00-b02 began at (130, 23, 30) under a dark forest with two stone pickaxes, a wooden one (203 uses) and one stick. It spent them on the coal and iron needs' tunnels, then cut "stairs up toward the log at (115, 75, 41)" from y 28. Its last stone pickaxe broke at 7,780 and its wooden one at 9,520, at about y 57, so the rest of the climb was by hand (stone, 150 ticks a cell, no drop). In the typecraft judge runs (24 bots), "stairs up toward the log" was the largest sink, at 145,880 ticks in 21 bots. In race 47819125662 it was 786 of the 5,903 pickaxe-less digging rows.

Structural cause: a pickaxe's last uses go to whatever digs first. Nothing keeps back the uses the climb to the wood will need, so the climb is begun after they are gone.

### The fix (fx-ready-dry)

The climb reserve, `Plan::climb_reserve` (reserve.rs), first in `reserve_gate`. It holds back a digging task when all of these are true:
- the bot is in the overworld, under rock;
- no pickaxe is makeable;
- the uses left on the held pickaxes are fewer than `climb_digs` (3) a rise up to `climb_to` (y 64), both in `[tool_reserve]` of `config/goals.toml`.

It takes the wood choice (`Plan::choose`) instead, until the feet are under the open sky or the makings are held. Notes: "tool reserve: climb out for wood" (counted in `reserve.climbs`) and "tool reserve: climb out ended". Tests: `short_of_the_climb_the_bot_climbs_out_for_wood`, `with_the_uses_for_the_climb_nothing_is_held` (crates/plan/tests/hunt_wood.rs).

## Wall 4: own stairs boxed on a ledge, the feet drifting a cell a leg (race 47959658911, near-village, rs-l01-b03)

From #167's near-village gear snapshot (cap 54000), rs-l01-b03's cast at a surface pool failed at 19,920 and the target was let go; the hunt began its own stairs down from y 61 toward the lava sea (feet y -54). At (36, 15, 76) every heading's next floor (y 13) was air over a cave, so each leg made its three level steps and failed `Boxed after 0 stairs`. It began 150 such legs from 24,560 to 31,200, from (35, 15, 76), (36, 15, 76) and (37, 15, 76) in turn. The ledge's way out (wall 9 of the old lava hunt: after `OWN_LEGS_STUCK` legs from one cell, walk back up the leg in, else the old hunt) never fired, because the level steps moved the feet a cell each leg and the count was kept per exact cell. It got off the ledge by a relocation at 31,400, reached y -54 at 41,000, and tunnelled there to the cap. rs-l00-b00 of the same race had 67 boxed legs.

Structural cause: the progress invariant counted legs per cell, while a boxed leg moves the feet up to `MAX_LEVEL_STEPS` cells, so a ledge never counted as stuck.

### The fix (fx-ready-ledge)

A leg begun at the same height within `OWN_LEDGE_REACH` (= `MAX_LEVEL_STEPS`) of the ledge's first cell counts with it (lib.rs, the hunt's own stairs). The count is kept on that first cell. The second such leg takes the ledge's way out, and the note "own stairs: legs drift on one ledge" is written when the feet are not on the first cell. Tests: `legs_drifting_on_one_ledge_count_as_one_cell`, `a_leg_begun_off_the_ledge_is_a_new_cell` (crates/plan/tests/hunt_wood.rs).

## Wall 5: the ledge's walk back taken over and over (race 48115460963, main 634ffdcd, #167's fresh-seed gear snapshot, rs-l00-b02)

Judging wall 4's fix on #167's current snapshot (fresh-681612851503269136, cap 36000, 2x4), the before arm's rs-l00-b02 began legs from (-7, 24, -139) that were each `Boxed after 0 stairs` (423 times). From 19,520 to the cap it took the ledge's way out 209 times: "own stairs back to (-7, 25, -140)", a leg down from there onto the same ledge, two boxed legs, and the walk back again. The walk back is meant to happen once, but `own_into` was set again on each new arrival at the ledge cell, so every arrival armed it anew.

### The fix (fx-ready-ledge)

`Plan::own_backed` keeps the cells walked back to. A walk back to a cell taken before is not taken again; the old hunt takes over, with the note "own stairs: back to <cell> spent". Test: `a_walk_back_up_from_a_ledge_is_once_a_cell` (crates/plan/tests/hunt_wood.rs).

Wall 4's fix on the same snapshot (after arm 48115455138, f666ea4c): 0/8 ready in both arms; boxed-after-0 legs 463 before, 27 after; "legs drift" fired 0 (no bot drifted on a ledge in that world).

### Judge (8931814f: walls 4 and 5)

- #167's fresh-seed snapshot (cap 36000, 2x4): before 48115460963 (main 634ffdcd) ready 0/8, 463 legs `Boxed after 0 stairs`, rs-l00-b02 walked back 209 times. After 48129819081: ready 0/8, 7 boxed legs; rs-l00-b02's "legs drift" fired twice (27,880 and 28,200), it walked back once, then the old hunt took over, and it ran to the cap in "stairs up toward the log".
- Near-village snapshot (cap 54000, 2x4): after 48129825984 ready 2/8, fortress 1/8 (race 47959658911, the sky-hold arm, whose new path fired 0 times: 3/8, 2/8; this arm lost 3 bots to mobs). rs-l01-b03, wall 4's bot there, reached the nether. "own stairs: back to … spent" fired 22 times in rs-l01-b00.

## Wall 6: the old hunt boxed in a pocket over a deep cave (race 48129825984, rs-l01-b00; exact case 342-stairs-lane7)

After the walk back was spent at (66, 8, 48), the old hunt's "stairs down" were boxed at (64, 7, 47) and (64, 7, 48) 529 times from 27,900. Every heading's floor at y 5 was air, deeper than `MAX_DROP` (3) to the cave floor. Relocations' walks found no way out, and the bot ended NoProgress (idle) near 51,860. Wall 5 swapped one loop for this one: the bot is no worse off, but it is still held. The cause is structural: a ledge over a cave deeper than a safe drop has no way down that the stairs take (no floor laid going down, never a dig under the feet). The way out has to go up or across: stairs up toward the surface, or a bridge laid level to the cave's wall.

A first fix (b1bcaa48: stairs down boxed over a drop take stairs up, once a cell) fired 0 times in two near-village arms (48155254894, 48173330919), and the stuck snapshot resumed on main (48189952538, 3x1) did not stop there again: it waited for a case that stops there.

The case came on Dec 12: the exact case 342-stairs-lane7 (rs-l07-b00 of race 48629294167, aim portal, cut at 8,400). On main 040c643e and later it stops idle at 33,260 (probe 48948040625; it passes at 24f829cd, and only sim and case-harness merges lie between: the run differs from tick 20,086 by two cobblestone and then meets this wall). From about 28,800 the own stairs "make no way here" at (215, 42, -31) and the old hunt's stairs down are "Boxed after 0 stairs", eight headings "no floor at" (y 40 and 41 open), to the stop. The harness counts progress as a 16-block cube not stood in before, so the bot must leave the pocket to pass.

What the case showed, a probe a try, each with the hunt_wood tests green:

1. The climb alone (6e8ce095, probe 48952092736): fired once, 6 stairs up to (216, 48, -32) with a floor laid; the next own-stairs leg went straight back down the cut stairs to (215, 42, -31) in 80 ticks and was boxed for good. The own stairs spiral down in place.
2. A level tunnel after the climb (d5b959f7, probe 48954089953): both legs failed at once, "the walk onto (216, 48, -31) failed NoPath (its floor Some(Air))". The climb's own laid blocks stand in the cave's air.
3. A walk back up the own stairs, then a walk elsewhere (57bface0, probe 48954987332): the walk reached (210, 56, -24) and had no path to the top at (210, 68, -24): stairs down drop up to `MAX_DROP` blocks, which is one way. The walk elsewhere from under the rock had no path either.
4. Stairs up to the open sky, then a walk elsewhere (beda65cf, probe 48955704825): the case PASSES at 40,780. "stairs down boxed over a drop: stairs up from (215, 42, -31)" once; "boxed over a drop: stairs up to the sky from" 11 times, from (216, 48, -32) by (211, 54, -31) and (211, 60, -25) to the open sky at (200, 71, -25); "boxed over a drop: the descent begins elsewhere" once at 31,100. The new own stairs are at y -20 at (208, -20, 25) by the case's end, with no boxed stairs after the first two.

Fix: `Stairs::over_drop` says where a plain staircase down was boxed with no floor under any heading; `Plan::mine` answers with stairs up, once a cell (`drop_boxed`, `drop_climbed`), and leaves `Plan::drop_away`; the lava hunt (`cast_task`) then cuts stairs up toward the open sky (`stairs_to_surface_for`, at most `DROP_BACK_HOPS` tasks), walks elsewhere and begins its own stairs from there. Tests: hunt_wood.rs (the staircase says where; the climb is once a cell and leaves the climb to the sky owed). Not judged live: one sim case, one cave; no race from a snapshot stops at this wall (the stuck snapshot did not), so the live count of these notes is still 0.

## Wall 7 (open): boxed by lava beside the hunt's own stairs (race 48155254894, rs-l00-b02)

At 25,120 the own stairs down came out at (149, 48, -345) with lava beside every heading. A site at (151, 49, -353) was seen, and "dig toward the landing (153, 49, -351)" failed three times with "nothing cut and nowhere gone". Then the site was gone ("no site"), and the own stairs were boxed by lava beside 542 times, with 42 relocations' explores failing NoPath, to NoProgress. Not fixed; the stuck snapshot on main (48237109335, 3x1) did not stop there again.

## Wall 8: a lone plank counted two sticks (race 48185698354, jungle, rs-l05-b07, #167's newest case)

The bot ended at the 288,000-tick cap at (43, 5, -74) in deepslate. Its stairs tasks took 157,440 ticks: "tool reserve: no pickaxe made" 24 times, then stairs cut by hand at 6 stairs per 5,540 ticks. It held one stick, one jungle plank, a crafting table and 33 cobbled deepslate. `wood_sticks` counted a plank as two sticks (3 in all), so `pickaxe_makeable` said yes. With a pickaxe "makeable", the climb reserve never climbed out for wood. The reserve's round, asked for the stone pickaxe row, found that its next step was no craft (one plank makes no sticks), ended, and was tried again 2,400 ticks later, while the chosen stairs ran by hand.

The cause is structural: sticks are crafted from planks in pairs, so a lone plank is no wood at all. Fixed by counting planks four sticks a pair (`fortress_search::wood_sticks`, and `wood_makes` past the table's four). The climb-out note now names the wood held. Tests `hunt_wood.rs`: `a_lone_plank_is_no_pickaxe_and_the_bot_climbs_for_wood` (1 stick and 1 plank: no pickaxe, the climb out is taken; 2 planks: makeable, nothing held back) and `planks_make_sticks_in_pairs`. To be proven on #167's prewall case when it lands (the director ruled out the 8x1 300k stage-snapshot repro).

## Wall 9: the hotbar out of floor blocks on a ledge (race 48222665856, pale-garden, rs-l02-b03, #167's prewall case)

The prewall snapshot (exact) stops 8/8 on main (48272372823 on 5022e02a; 48326224267 on 414d5da8): every bot stands at (15, 23, 422) to the cap with 254 to 264 stairs "Boxed after 0 stairs". The bot had stairs up from y -5, laying each floor from its hotbar cobblestone (35 to 0); at the ledge one way up is open but its floor must be laid, and each boxed stair says "no floor at … and no block in the hotbar", with 64 cobbled deepslate and 64 dirt in the main inventory. A plain stair's floor comes from the hotbar only since ready-climb.md wall 1 (a pack block swapped through the cursor stalled). Two tries failed: a floor laid out over the drop (the refusal was never the drop), and laying from the pack with slots free (48301308775: 8/8 stopped, the deepslate sat on the cursor 1,600 ticks and the Lay said "no block to lay").

The cause is structural: a stair up spends the hotbar's floor blocks and nothing brings the pack's into the hotbar without the cursor. Fixed by `stairs::hotbar_floor`: a stair up with no `FLOOR_ITEMS` block in the hotbar swaps one from the main inventory into hotbar slot 9 by one number-key click (mode 2, button 8), at most `HOTBAR_SWAPS` (3) a staircase, waiting while it lands; counted in `Stairs::hotbar_swaps`, the end note says "(N floor blocks swapped to the hotbar)". Tests: `hunt_wood.rs` `a_stair_up_swaps_a_floor_block_into_the_hotbar`, `stairs_floor.rs` `a_block_only_in_the_pack_lays_no_floor` (swap first; refused at once with the swaps spent).

Before vs after on the prewall case, 8x1 exact, cap 15,600: main 48272372823 8/8 at the ledge, boxed-after-0 264 a bot; after 48314612985 (444dbe18) 0/8 at the ledge, boxed-after-0 0, 1 to 2 swaps a bot, the bots up to y 59 to 84 and moving at the cap (no log yet in its 15,600 ticks). #287 reverted on the same case (48326217752) is no better than main: 8/8 at the ledge.

Also on the way to this case: a far table out of reach no longer ends the climb out ("tool reserve: the table is out of reach", `Plan::pickaxe_in_reach`).

## The last pickaxe kept in the Nether (#218, race 48222665856, rs-l00-b03)

Four stone pickaxes and the wooden one broke on the fortress search's blind tunnels (ticks 58,020 to 66,720) with no stick or plank held; the bot reached the spawner by walking and could not tunnel home. `Plan::last_pickaxe_kept`: in the Nether, one pickaxe held and no spare or makings in reach, `explore_tunnel` cuts no search tunnel and the search walks; noted "tool reserve: the last pickaxe kept" once a spell, counted in `reserve.last_kept`. Test `fortress_search.rs` `the_last_pickaxe_is_kept_from_a_search_tunnel` (one pickaxe: kept; a spare or the makings: the tunnel is cut). Not proven on a race: #218's prewall snapshot is at the spawner after the pickaxe was gone; it needs an earlier snapshot.
