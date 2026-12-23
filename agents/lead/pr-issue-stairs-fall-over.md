fix(plan): a stair up looks over both columns it opens for a falling block

Part of #535

## What changed

`stairs::refusal` refuses a stair with "falling block over …" when gravel or sand lies over what it opens. It looked over one cell: the highest of the stair's cells, the last of them when two are as high. A stair up opens two columns, the room over the head to jump and the step ahead, and the one looked over was the step's. `stairs::falling_over` (pure) now looks over the top of every column opened. The refusal's words are unchanged. Unit tests on a hand-built world: `crates/plan/tests/stairs_fall_over.rs` (gravel over the head's column, over the step, beside and two over, and inside a column). `docs/problems/stairs-suffocation.md` and the brain note `stairs-down.md` carry the read.

## Why

Suffocation is 81 of the deaths over 2,922 from-spawn bots (32 before the kit, 49 holding it). On three from-spawn arms of 84 bots (51278289723, 51319114381, 51314109941) "hit in_wall" lands on 27, 19 and 30 bots, 305, 154 and 291 times, and kills 6, 3 and 4; the wall escape that answers it cuts a stairs task in 111 of 142, 58 of 75 and 108 of 129 starts.

Two read by their blocks:

- Main arm, rs-l00-b00, tick 48,800 (probe 51358309115): the bot at the top of its stair up at (-173, 68, -45) in sandstone, sand from y 70 up, a one-column shaft of air (-173, 69..73, -45) over its head. It died of the next hit.
- Pre-reserve arm, rs-l01-b03, ticks 18,380 to 18,420 (probe 51358382296): stone over the head at (76, 50, -105) with gravel at y 51 and 52 over it; twenty ticks on the three cells are air; twenty more and gravel fills the bot's own column. The step ahead's column had stone over it.

## Evidence

Probe 51358336532 green on cce59d88 (clippy, plan tests, brain-check). CI 51367737955 green on de7eb518 (the code plus the two block reads in the problem file).

## What is not shown

No race yet: how many of the hits and deaths this removes is not counted. Its measure is suffocation deaths a bot-hour in the two overworld phases and "hit in_wall" per arm against the three arms above, with "falling block over" refusals as the path's own count. Level steps and stairs down open one column and were looked over already; hits there have another cause, not read.
