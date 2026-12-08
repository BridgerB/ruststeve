# A full pack that cannot be emptied (fx-gear, #207)

**Needs.** A geared bot on its way to the kit (`ready`) crafts at a table: planks, sticks, a stone pickaxe. Every craft needs a main slot free. A full pack drops its junk (`Plan::equip`, `config/keep.toml`), and the drop must stay dropped.

**Risks.** A bot that stands still to craft, facing the table or a wall, drops a stack that hits the block and falls at its feet. After the 40-tick pick-up delay the stack is back. The kind is then held back (`junk_watch`, `JUNK_BACK_TICKS`), nothing else may go, the pack stays full, and each craft fails (`Missing` with every ingredient held, or `StaleWindow`) until twelve failures in a row end the run "stuck".

**Done, in world terms.** On #207's own gear snapshot (race 47819125662 lane 0, seed fresh-148479403761008845), no bot ends stuck in a craft with a full pack, and the drops it makes stay on the ground: "junk picked up again" falls against main on the same snapshot, 8 bots an arm.

## Wall 1: the drop lands at the feet

**Last recorded failure.** Race 47819125662 (main 7dc5f343), three of #207's eight bots, all at the gear stage with 0 free slots and 64 furnaces (the stone press, `press_recipe`, stops at one slot of them):

- `rs-l00-b00`, at (-39, -34, -167): andesite 64 dropped at 60460 and 64 held again at 60540; 11 "junk picked up again" in the run; `craft spruce_planks failed: Missing` 13 times from 60300; ended stuck at 60840.
- `rs-l04-b03`: 6 pick-ups again; `craft stone_pickaxe failed: StaleWindow` from 61100; stuck at 62320.
- `rs-l04-b04`: `craft spruce_planks failed: Missing` to the cap at 64120.

**Cause.** A drop (ctrl+Q over a slot, or the cursor clicked outside) throws the stack along the body's look: 0.3 blocks a tick from 1.32 above the feet, about 2.7 blocks in the open. The pick-up reach is 1.3 blocks from the body's centre. A craft looks at its table, so the stack hits the table and falls inside the reach. The keep-rule note listed this as open: "only a drop that lands out of reach would end it".

**Fix.** `plan::toss` (`Plan::toss_gate`, in `Plan::step` after the task): a drop's click is held one tick while the body, standing still, looks level along the most open of the four headings (feet and head cells free, at least `TOSS_OPEN` = 2), then sent the next tick under that look. A tick's look goes out with its move, after its acts, so a click sent in the same tick as its look would be thrown along the old one. With no heading open, the drop goes at once, as before. Notes: `junk thrown clear: <Kind>`, `junk dropped at the feet: <Kind>`, `junk throw let go` (the slot changed under the look). Tests: `crates/plan/src/toss.rs`.

**Judged.** See the end of this file.

## Wall 2: the stone press stops at one stack of furnaces

**Last recorded failure.** The same three bots. `why` at tick 60450 (probe 47897718480) put `rs-l00-b00` in a 1x1 shaft at (-39, -34, -167): deepslate on all four sides at the feet and the head, its table beside the head at (-39, -33, -166), and the dropped items at 0.0 blocks, on its feet. Wall 1's throw finds no open heading there. The bot held 64 furnaces and about 400 cobbled deepslate and cobblestone, seven slots of stone the press would not take.

**Cause.** `press_recipe` refused at 64 furnaces, so that the furnaces would fill one slot only. Past it every block a stair dug filled the pack again.

**Fix.** The press goes on into a stack of furnaces already begun, and opens a new stack only with `PRESS_AT` (64) stone over the keep (a slot of stone for a slot of furnaces), up to `PRESS_STACKS` (4) stacks. A press past the first stack notes `press stone past a stack of furnaces at the table <cell>`. Test: `the_press_goes_past_one_stack_of_furnaces`.

## Wall 3: by-products with no keep row are never dropped

**Last recorded failure.** Race 48044024988 (main 634ffdcd, walls 1 and 2 merged), `rs-l03-b02` on shore, a badlands shore at (424, -11, -239): gear at 51600, then the pack full from 56940 to the cap (17 "full pack: tasks wait for the junk drop"), 0 free slots, and `craft stone_pickaxe failed: Missing` with every ingredient held, twelve in a row, to "stuck" at 93860. The pack (from the ledger's item counts): 248 clay balls (four slots), seven terracotta kinds (red 32, plain 25, light gray 19, white 16, brown 15, orange 13, yellow 11), moss block 12, rooted dirt 12, coarse dirt, big dripleaf, azalea; none of them ever dropped. The only drops in the run were the stone kinds, which have rows.

**Cause.** `config/keep.toml`: "An item with no row is never dropped." The table lists the by-products met so far (stone kinds, the hunt's leftovers); a badlands shore or a lush cave fills the pack with kinds it has never met, and the rule ranks them Unlisted, kept for good. Nothing in the ledger named them: the run read as a craft that failed.

**Fix.** Rows with no need (dropped to 0) in `keep.toml` and the `[survival]` junk list in `goals.toml`, kept equal: terracotta and its sixteen colours, rooted and coarse dirt, big and small dripleaf, flowering azalea, hanging roots, pointed dripstone and dripstone block (clay ball, moss block and carpet and azalea got their rows from fx-late #239, merged into main the same day; the judged after arm had them from this branch). And a structural check so the next unknown kind names itself: on a full pack, every kind with no row in two main slots or more is noted once a full episode, `full pack: no keep row for <Kind>` (`keep::unlisted`, `UNLISTED_SLOTS`). Kinds that stack to 1 (spare tools) and furnaces (the press's store) are held on purpose and not named: the first after arm named only those, 40 times. Test: `the_badlands_by_products_have_rows_and_unlisted_kinds_are_named`.

## Wall 4: a 2x2 craft clicks into another task's window

**Last recorded failure.** Race 48044024988 (main 634ffdcd), `rs-l05-b13` on near-portal at (214, 92, 372): `craft birch_planks failed: StaleWindow` twelve times in a row (the bed's planks, then the stone pickaxe's) to "stuck" at 127860, with 1 main slot free and a pack of listed stone (cobblestone 200, diorite 70, granite 63, dirt 55, andesite 42) that was never dropped. `why` at 127590 to 127700 (probe 48115143314): a furnace window open (window 23, menu 14, size 39, its block at (214, 89, 374)), and a click in flight to slot 44 of that window, unanswered since it was sent.

**Cause.** A 2x2 craft (`Craft::new`, no table) clicks window 0's slot numbers, but a click goes to the window open. A smelt's furnace was left up; the craft's click to slot 44 (the log, in window 0) went to the furnace's window, which has 39 slots, so the server never answered. Each craft waited out its misses and failed `StaleWindow`; with a window open the junk drop never ran either. The place and the meal already close a window left open (fx-stall #195, issue 85 wall 19); the craft did not.

**Fix, held back.** On branch `fx-gear-window` (6b7f9491): in `Plan::step`, a 2x2 craft (`Craft::in_window0`) with any window open closes it first, even with a click in flight (the close drops it), noted `craft: a window left open closed`; unit test `crates/plan/tests/craft_window.rs` (probe 48121189359 green). Not shipped: on #207's lane-5 gear snapshot (near-portal) neither arm met the wall (before 48120319618 on main 634ffdcd: 0 StaleWindow, 0/8 stuck in a craft; after 48121183471: 0 firings), so the path has no count yet. It ships when a race shows it firing.

## Judged (walls 3 and 4)

#207's reproduce snapshot (race 48044024988 lane-3 gear, seed shore, `rs-l03-b02`'s wall), 2 lanes x 4 bots an arm, cap 48000: before 48115552764 (main 634ffdcd) vs after 48121177454 (6b7f9491).

- Ended stuck in a craft: 1/8 before (l00-b00 at 42,600, 0 free slots), 0/8 after.
- 0 main slots free at the end: 2/8 before (l00-b00, l01-b02), 0/8 after (fewest free 4).
- `craft * failed`: 15 before, 1 after. Junk picked up again: 73 before, 42 after.
- The before packs were wall 3's: l00-b00 held 121 terracotta, 120 clay balls and six more terracotta kinds; l01-b02 256 clay balls.
- Firings after: clay balls dropped 51 times, orange terracotta 37, light gray 32, white 31 (and the other kinds); `full pack: no keep row` 40, all for furnaces and spare stone pickaxes (since left out of the note).
- Not this wall: 2/8 after died to zombies in defend at 7,480 and 9,100 ticks, with 7 slots free (combat band); 1/8 before died in stairs.

#207's lane-5 gear snapshot (near-portal, `rs-l05-b13`'s wall 4), cap 40000: before 48120319618 (main 634ffdcd) 0/8 stuck in a craft, 0 StaleWindow; after 48121183471 0/8, 0 StaleWindow, 1 bot to the Nether. Wall 4 did not reproduce, so it is not judged.

## Judged (walls 1 and 2)

#207's own snapshot (race 47819125662 lane 0 gear, seed fresh-148479403761008845), 2 lanes x 4 bots an arm, cap 48000: before 47898888762 (main 448cd109) vs after 47920970401 (2cedb8da).

- Full pack (0 or 1 main slot free at the end): 3/8 before (l00-b00, l00-b02, l01-b02, each with 63 or 64 furnaces, the press stopped), 0/8 after (fewest free 6).
- Junk picked up again: 17 before, 9 after.
- Stage: before 8/8 at gear; after 1/8 reached the nether (l00-b00), 7/8 at gear.
- Firings after: `press stone past a stack of furnaces` 36 (l01-b01: 99 furnaces, 9 slots free at the cap), `junk thrown clear` 10, `junk dropped at the feet` 68 (no heading open, mostly 1x1 shafts and stairs), `junk throw let go` 0.
- Ended stuck in a craft: 0/8 in both arms. The original stop came at tick 60,840, past this cap, so the pair judges the full pack that leads to it, not the stop itself.

**Still open.** Most drops are made in a 1x1 shaft or a stair, where no heading is open (68 of 78), so they land at the feet. Wall 2's press keeps the pack from filling with stone, but other junk (granite, andesite, diorite, tuff, clay) is still dropped there.
