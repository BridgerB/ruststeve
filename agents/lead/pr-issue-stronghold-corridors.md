## The stronghold search reads its level from the bricks its stairs expose, and walks the corridors (both off)

### What ships

Nothing changes behaviour as merged: `[stronghold] search_floor = 30` (equal to `search_y`) and `corridor_walks = 0` keep the search as it is on main, and `tools_wood_reach = 24` is the trip home's reach as before.

With `search_floor` under `search_y`, the stairs at the eye fix go on down while no stone brick is seen exposed. The number is only the bound (the lowest safe level), never the depth: a stone brick seen 8 or more under where the stairs began ends the descent at that height and the spiral is made there. With none seen to the bound the spiral is made at the bound, then 24 higher each round. The level is a pure function over what the stairs exposed, and each choice is a ledger note (`stronghold search at depth y N (level picked: stone bricks seen at … from the stairs begun at y M)`, `stronghold search steps up to y N`).

With `corridor_walks` over 0, inside the masonry the search walks the open corridors before it tunnels (nearest standing cell on stone-brick masonry not yet stood at, with a route), and five rules that stopped loops seen in races come on with it:

- `wall_left`: a brick the tunnel ends at with the wall breaks spent is refused, not aimed at again (note `stronghold wall left at`).
- `tools_step`: on the surface with no pickaxe uses left the search makes pickaxes again instead of asking for stairs.
- `wood_reach`: the wood for those pickaxes may be `tools_wood_reach` off, only while the search wants them.
- `stairs_dir`: a stairs leg asked for again from the same cell turns a quarter each time.
- `leg_left`: a spiral leg asked for more than 6 times in a row from one cell is left for the next (note `stronghold search leg left at`).

### Evidence (race copies with the switches on, 1 bot a lane; never this head as merged)

- Jungle snapshot, race 50615546019: lane 2 picked "y -38 (level picked: stone bricks seen at (87, -37, -1620) …)", made 39 corridor walks and passed stronghold and portal_room (12 frames seen at 69,200; the cap came in portal_room > armed). Lane 0 picked y -26 from bricks at (100, -26, -1641). `wall_left` fired 78 times with no loop.
- Mountain-portal snapshot, race 50623928562: lane 1 picked "y -16 (level picked: stone bricks seen at (-495, -17, -2411) from the stairs begun at y 65)". The bound -40 was not used on either world.
- So the level comes from sight on two strongholds at different depths (jungle y -26 and y -38, mountain-portal y -16).
- Unit tests in `crates/plan/tests/overland_stronghold.rs` for each pure function; probe 50631717713 green on 1bdb5151; CI on this head.

### Unverified

- overworld > stronghold on these copies: jungle 16 bots, 5 arrived at the fix, 4 inside, 2 passed; mountain-portal 0 passes. Most bots still fail before the fix (the overland walk), which this PR does not touch.
- On mountain-portal the bot stalled inside after the pick: 4 wall breaks each "dig failed: Uncollected", "corridor walk has no way", then one spiral leg asked for 420 times, each stairs Boxed under a falling block. `leg_left` is the fix for the last of these and has only its unit test: no race has run it yet.
- The wall-left refusals expire and the same bricks are refused again (about 12 bricks, 35 times each in that race).
- The no-brick path (spiral at the bound, then step up) has its unit test and no race: both worlds showed bricks on the way down.
- The copies also carried config this PR does not have (netherrack keep 256, bridge_max 96, hold_near, filler, the roof and pocket branches), so the arrivals above are not this branch's alone.
- No paired on/off race: the switches stay off until one is run.
