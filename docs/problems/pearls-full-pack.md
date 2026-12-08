# #239: the hunt's full pack (fx-late, band:late)

The bot-failure issue #239, "Bot stops at pearls_6: the cap in craft". Owner: fx-late. The hunt's own walls are in `docs/problems/pearls-hunt.md`; this file is the pack's.

## Needs
In the warped forest, before and through the hunt, the bot keeps the 4 free main slots the base asks for (6 for the keep rule's drop), so the base's crafts of the wood picks and the pearls the hunt wins have a slot to land in. The relayed pearls_6 snapshot (`race-47773009954/snapshot-forest-47773009954-race-47773009954-lane-0.tar.zst`, seed fresh-750288815391592359) arrives with 0 free: 296 clay balls (5 stacks), 20 moss blocks, 2 azalea, a moss carpet, 57 furnaces, 11 crimson roots and 107 netherrack among the kit.

## Done (world terms)
From that snapshot, one bot a lane, no craft fails StaleWindow for want of a slot, the pack keeps 4 or more main slots free, and the bot goes on to the hunt (a provoke, a kill, a pearl) instead of standing at the table to the cap.

## Risks
- A stack dropped at the feet of a bot standing in its burrow is picked up again: the keep rule's hold-back (`junk_watch`) bounds it, as everywhere else.
- `equip` also puts on armour and clears the cursor: in the hunt's held step it now does so too, before the hunt's task, one tick at a time.

## Walls

### 1. No row for a lush cave's leftovers, and no drop in the hunt at all (races 47773009954 and 47794666975 on 2e3da02c; 47868711615 and 47883503950 on the fix)
- **What happened**: 3 bots of 14-bot lanes ended at the cap in `craft`, each with 0 free slots and 12 to 14 plank crafts failed StaleWindow in a row ("base: wood picks gave up", "base over: the kit is short"). `rs-l00-b06` dug the floor 12,420 ticks for filler it could not hold and noted "no slot for a pearl" 23 times.
- **Cause, half 1**: keep.toml gives `clay_ball`, `moss_block`, `moss_carpet` and `azalea` no row, and "an item with no row is never dropped". The first fix (70438c8a) gave them `always` rows kept 0. Race 47868711615 (3 x 1) dropped one clay stack a bot at tick 80, then none, with 0 slots free to the cap.
- **Cause, half 2**: the hunt never runs the drop. `pearls_step` is a held step and calls `pearls_task` (and through it `base_task`'s crafts) itself, so `Plan::equip`, which `nether_task` runs first, is skipped for the whole hunt. The drop at tick 80 was the one decision that went through `nether_task` before the held step took over. The probe's `why` at 21,860 (probe 47880465569) shows the pack: 4 clay stacks, moss, roots, quartz, all of them junk, every main slot full.
- **Fix**: d890ad28 runs `equip` in `pearls_step` before the hunt's task, and stands still on a tick it acted. Ledger: `hunt: equip acted (<n> in the run)` (the first and every tenth). Test: `a_full_pack_in_the_hunt_drops_its_clay_first` (crates/plan/tests/pearls.rs), and `a_lush_cave_pack_drops_clay_and_moss` (keep.rs).
- **Result so far**: race 47883503950 (d890ad28, 2 x 1, cap 36,000): 0 StaleWindow crafts (main's bots: 12 to 14 each), 52 drops (12 of them clay), `hunt: equip acted` 6 times, 6 slots free from tick 2,000, and one bot won a pearl. Both ended at the cap inside the hunt (a burrow walk, a filler dig), the hunt's own walls.

## Result: the pair, 8 bots an arm, one bot a lane (cap 36,000, the issue's snapshot)
| arm | runs | free main slots at the end | clay held at the end | StaleWindow crafts | "no slot for a pearl" | pearls won |
|---|---|---|---|---|---|---|
| main c152ddb2 (race-fxl-239a) | 47886571274, 47910808913, 47914777758, 47924562126, 47935800617 | 0 or 1 in 8/8 | 296 in 8/8 | 12 in 2/8 | in 5/8 | 1/8 |
| fix d890ad28 (race-fxl-239b) | 47883503950, 47894604290, 47902443427, 47920624301, 47935806172 | 5 to 7 in 8/8 | 0 to 192 (dropped) | 0 | in 1/8 | 4/8 |

The fix's path fired in 8/8 (`hunt: equip acted` 27 times, the first and every tenth of each run's count). No bot of either arm ended in `craft`: #239's own signature, the cap in craft, reproduced 0/8 on main, so the issue closes by the rule of Dec 6 (3:35 PM) and the fix ships as Part of. All 16 ended at the cap inside the hunt (idle 10, dig 5, explore 1): the hunt's own walls, next.

## Open
- 57 furnaces in one stack: an earlier stage of that relay crafted or picked them up, and one stack under a keep of 1 is never a drop candidate. Not this wall (one slot).
