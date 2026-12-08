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

## Judged

#207's own snapshot (race 47819125662 lane 0 gear, seed fresh-148479403761008845), 2 lanes x 4 bots an arm, cap 48000: before 47898888762 (main 448cd109) vs after 47920970401 (2cedb8da).

- Full pack (0 or 1 main slot free at the end): 3/8 before (l00-b00, l00-b02, l01-b02, each with 63 or 64 furnaces, the press stopped), 0/8 after (fewest free 6).
- Junk picked up again: 17 before, 9 after.
- Stage: before 8/8 at gear; after 1/8 reached the nether (l00-b00), 7/8 at gear.
- Firings after: `press stone past a stack of furnaces` 36 (l01-b01: 99 furnaces, 9 slots free at the cap), `junk thrown clear` 10, `junk dropped at the feet` 68 (no heading open, mostly 1x1 shafts and stairs), `junk throw let go` 0.
- Ended stuck in a craft: 0/8 in both arms. The original stop came at tick 60,840, past this cap, so the pair judges the full pack that leads to it, not the stop itself.

**Still open.** Most drops are made in a 1x1 shaft or a stair, where no heading is open (68 of 78), so they land at the feet. Wall 2's press keeps the pack from filling with stone, but other junk (granite, andesite, diorite, tuff, clay) is still dropped there.
