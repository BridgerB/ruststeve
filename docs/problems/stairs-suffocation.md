# Suffocation on the bot's own stairs

## What is seen

Three from-spawn arms on six worlds, 84 bots each, until the Nether (cap 100,000 ticks): main 51278289723, the step-up arm 51319114381, a pre-reserve arm 51314109941.

| | main | step-up | pre-reserve |
|---|---|---|---|
| bots with a "hit in_wall" | 27 | 19 | 30 |
| "hit in_wall" lines | 305 | 154 | 291 |
| bots killed by it (`death.attack.inWall`) | 6 | 3 | 4 |
| wall escape starts | 142 | 75 | 129 |
| of them cutting a stairs task | 111 | 58 | 108 |

The stairs the escape cuts are the ones going up or kept level (main arm and pre-reserve arm): up toward a log 40 and 33, up a bank 21 and 23, "kept dry" 21 and 36, up to the surface 18 and 10. One bot (main arm, rs-l00-b00, the badlands world) took nine hits over 20,000 ticks with no food to heal, and died of the last at tick 48,820 on "stairs up toward the log".

## Needs

A stair never opens a cell that lets a falling block down onto the body.

## Wall 1: a stair up looked over one of its two columns

`stairs::refusal` refuses a stair with "falling block over" a cell when gravel or sand lies over what it opens (iron-kit wall 10). It looked over one cell only: the highest of the stair's cells, the last of them when two are as high. A stair down opens one column, so that was the whole of it. A stair up (`up_step`) opens two: the room over the head, (x, y+2, z), to jump, then the step ahead, (x+dx, y+2, z+dz) and (x+dx, y+1, z+dz). The cell looked over was the step's; gravel or sand over the head's own column was never seen, and cutting the head room brought it down on the bot.

The fix: `stairs::falling_over` (pure) looks over the top of every column opened. Unit tests: `crates/plan/tests/stairs_fall_over.rs`. Its ledger words are the refusal's, unchanged: "falling block over (x, y, z)" in a stairs task's refusals.

## One read by its blocks

Main arm 51278289723, rs-l00-b00 (badlands), tick 48,800, "stairs up toward the log" (probe 51358309115, `why` with the blocks round the head): the bot stands at (-173, 68, -45) at the top of its own stair, which rises south through sandstone from (-173, 67, -49). Sand lies over the sandstone from y 70 up on every side. Over the head there is a shaft of air, (-173, 69..73, -45), one column wide, with sand round it at y 71 to 73: the head room at (-173, 70, -45) was cut under a column of sand, and the column came down through it onto the bot, a block at a time, each dug out by the wall escape. Health 3.6 at that tick; dead of the next at 48,820.

A second, where the ledger showed only cobblestone before the escape (pre-reserve arm 51314109941, rs-l01-b03, "stairs kept dry", probe 51358382296, three ticks): at 18,380 the feet are at (76, 48, -105) in a level cut through stone; (76, 50, -105) over the head is stone and (76, 51, -105), (76, 52, -105) over it are gravel. At 18,400 those three cells are air: the stair up cut its head room at (76, 50, -105) and the gravel is falling. At 18,420 gravel fills (76, 48..50, -105), the bot's own column, and the hits begin. The step ahead's column had stone over it: the one cell the old look took was clear.

## Not known yet

- How much of the table this is. The blocks picked up in the 200 ticks before a wall escape are cobblestone in 51 and 72 of the escapes, sandstone, gravel or sand in 62 and 31: a falling block that buries the head is not picked up, so the items do not say. Probe request 2483 prints the blocks round rs-l00-b00 at tick 48,800.
- Level steps and "kept dry" stairs open one column and were looked over already; their hits (21 and 36 escapes) have another cause, not read.
- A falling block two or more over an opened cell, with a falling block between, comes down as a column: one look over the top covers it; a column that starts higher, over plain rock, does not fall.
