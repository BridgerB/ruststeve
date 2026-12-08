# A wall door onto a drop (bot-failure #279)

## The signature

`Bot stops at ready: died of fell.accident.generic` (#279): 3 bots by Dec 8 (typecraft 2, fresh-873028209426158055 1), the task at the end escape 2, stairs 1.

## What the cases show

- Race 48017291753 (main `634ffdcd`), `rs-l00-b00` (typecraft, the issue's reproduce snapshot): afloat at (142, 51, -87), its bank (131, 52, -94) refused for no way nearer, the escape dug a lid at (142, 53, -87), then wall doors west at (141, 52, -87) and (141, 51, -87) (`escape::wall_door`). Why probe 48136660697 at 50,540: past the door, (140, 51, -87) is air and so is the column under it, from y 50 down past 46: a cave. The bot went through the door at 50,600 and died of the fall at 50,660, at full health.
- `rs-l00-b07` (same race): a different path, own stairs down at (166, -27, 69) over air ("its floor Some(Air)"), boxed at (166, -44, 69) after a fall: not this fix.

## The cause

`wall_door` asked only that the far cell and the one over it be neither water nor lava: an air cell over a cave passed, so a door opened onto a drop.

## The fix

`wall_door` also asks a full block within `DOOR_DROP_MAX` (3, a fall with no damage) under the far cell. A door refused only for that is noted "escape: wall door refused at … (a drop past it, …)" (`door_over_a_drop`). Test: `escape.rs` `a_wall_one_block_thick_with_air_behind_is_dug_through`, extended with the drop and a floor 3 down.

## Done, in world terms

The escape never cuts a door it would fall through; with no floor past the wall the bank is refused and the next one tried.

## Evidence

(to fill: #279's reproduce snapshot, main against the fix, 8 bots an arm; firings of "wall door refused".)
