# Full-pack craft: three signatures on one snapshot (#257, fx-stall, Dec 10)

Parked after nine rounds. This file is where the next person starts. Every number is from one world: seed `near-village`, `race-48433277383/snapshot-iron_kit-48433277383-race-48433277383-lane-4.tar.zst`, 8 lanes x 1 bot, exact, cap 20000.

## The wall

From that snapshot main ends 7/8 lanes at the cap inside `craft birch_planks` ("the needs planner's next step toward nether-kit"), 0/8 at the nether (race 48548655082, main 4f3b89b). The ledger reads `craft birch_planks failed: StaleWindow` 12 times, then `stuck`. The pack is full (0 free main slots) and the keep rule drops nothing ("full pack: no wait, nothing the keep rule drops": dirt, cobblestone, granite, deepslate are kept as stone).

## What the window does (read from race 48644387320 lane 2, probe 48655983461, `why` at ticks 64300 and 64650)

- The server answers the clicks: 197 sent, 196 answered. It is not a dead window.
- The grid does not empty. Window 0 at both ticks: slot 0 (result) `BirchPlanks x4`, slot 1 `BirchLog x1`, 42 stacks held, no free slot.
- The unanswered click is a shift-click, of grid slot 1 (tick 64457, state 876; again 64812, state 881). A shift-click with nowhere to go moves nothing and the server sends no reply (`craft.rs`: "a click that changes nothing draws no reply"). Settle and Take both shift-click, so both stall; 60 ticks a click, three misses, `StaleWindow`.

## Three lane signatures

1. **Shift-click into a full pack (StaleWindow).** The above. Seen on main (race 48548655082, 7/8 lanes) and on the free-a-slot arms for the lanes the free did not reach.
2. **Stone sink.** race 48557168811 lane 0: 62 furnaces pressed from stone to the cap (`press stone into a furnace`), the keep rule's stone over the junk. Capped by `issue-press-cap` (`PRESS_STACKS`/`press_furnaces_max`, wip-fxpress-a); not enough alone (race 48644387320, 4/8 caps).
3. **A stack on the cursor with no slot (Missing at 0 ticks).** race 48670497631 (the window-drop arm, wip-fxnoroom-a 8df1f354): 89 `craft birch_planks failed: Missing`, 88 of them "missing with every ingredient held", `on cursor: birch_log 1` right after, 8/8 stuck; the new window drop fired 0 times in lane 0. `put_down` has no empty slot and no same-kind stack with room, so it returns `Missing` at once. The existing `full pack: number-key swap from slot N` note (9 in the run) precedes the first failure; the cursor log most likely comes from the swap or from Place. Unconfirmed by a replay.

## Rounds (all the same snapshot, 8x1)

| arm | craft caps | nether reached | note |
|---|---|---|---|
| main | 7/8 | 0/8 | race 48548655082 |
| wip-fxcraft-a v1 (drop a sacrifice kind from the pack, `a main slot freed`) | 4/8 | 0/8 | 135 firings; lane 0 then pressed 62 furnaces |
| v2 | 3-4/8 | 1/8 | best nether count of any arm |
| v3-v6 | 3-4/8 | 0/8 | variants of where and what to free |
| wip-fxpress-b (press cap + free a slot) | 4/8 | 0/8 | race 48644387320: 162 frees, 1 zombie death |
| wip-fxnoroom-a (check room, drop a junk stack in the window, else `NoRoom`) | 8/8 | 0/8 | race 48670497631: fired 0 in lane 0; failure moved to signature 3 |

Freeing slots in the pack never stuck: the dig keeps picking rubble up (items 2 blocks away in the 64300 `why`), and 3 to 4 lanes still fail after hundreds of frees.

## Where to start

- Replay lane 0 of race 48670497631 at tick ~71600 (`why --at`) and name where the cursor log comes from (the number-key swap, `lib.rs` near "full pack: number-key swap", or the craft's Place).
- Then the cursor-with-no-slot case in `craft.rs::put_down`. Do not click slot -999 on the craft's own ingredient: that loses the log and the next craft has none. A swap with a junk slot and a drop of that is the alternative; not built (director: park).
- Any fix is judged on this snapshot: craft caps below 7/8 and nether reached above 0/8, firings counted in the ledger.
