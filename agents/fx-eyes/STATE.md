# fx-eyes STATE

Walls owned (director, Dec 12 12:30 AM): FINDING THE STRONGHOLD (6% step success) and ENTERING THE END (2%).

## Session reset, Dec 12 1:20 AM (Denver)
- Fresh session and a fresh box: /workspace was empty. Re-cloned `/workspace/fleet` (fleet branch) and `/workspace/ruststeve` (main at 2d920ebd, blobless).
- Nothing survived from the dead turn: no fx-eyes branch on origin (no `*eyes*`/`*stronghold*` ref newer than Nov 28), no local edits to recover.
- No open bot-failure issue names the stronghold or the End entry (checked the open list, Dec 12 1:15 AM). Filing them is item (1), from the BEFORE races' cases.

## Runs
| req | what | state |
|---|---|---|
| 361 | stronghold BEFORE: main, typecraft overworld snapshot lane 0, 8x1 cap 72000 | queued (#19 at 1:15 AM), not re-requested |
| 362 | End entry BEFORE: main, typecraft portal_room snapshot lane 4, 8x1 cap 40000 | queued (#20 at 1:15 AM), not re-requested |

## What is known (read from docs/problems, not yet from a race of mine)
- Stronghold search (eyes-stronghold.md, fx-late Dec 7, race 47762261621): 8/8 crossed the overland, 0/8 reached `stronghold`; 5/8 ended in the search's stairs at the fix (1647, -16) with 0 pickaxe uses. `Plan::search_tools` (surface tools before the first stairs leg) was added, unverified on races.
- The real ring is at x 1626-1630, z -36..-32, y 19: 20 west and 18 north of the fix the bots dug at. Frames are seen from chunk data within the view distance, so a fix within ~100 should find the room from the surface; the spiral is the fallback.
- Throws (eyes-throw.md): throw 2 once 200 out and 140 across the first line, at most 4; a 140 baseline at 1,500 off gives ~75 along.
- End entry (end-portal.md walls 1-13): `[end_kit] way` is a list of ledger leg ends from one world (typecraft's stairs, top at (1608, 63, -32)); walls 1-4, 7, 8, 13 are all the way up or down.

## HANDOFF
- In flight: requests 361 and 362 (BEFORE arms), queued. A `[runners] request #N finished` message starts the turn that reads them.
- No code branch yet.
- Next, in order:
  1. Read the search code (`crates/plan/src/stronghold.rs`, `eyes.rs`, `overland.rs`, `end_portal.rs`) and write the unit tests for (2) triangulate with two throws, dig down at the fix with a pickaxe reserve, and (3) `[end_kit] way_up` from the bot's own recorded stairs; silverfish in the portal room.
  2. When 361/362 finish: count stops per lane, file each wall as a bot-failure issue with its case, cut the exact sim case.
  3. One paired 8x1 AFTER race per fix on the same snapshot, firings counted; READY the same day.
