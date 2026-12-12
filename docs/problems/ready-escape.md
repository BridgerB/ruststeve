# Water escapes on the ready leg (fx-gear): #234, #186

**Needs.** A bot shut in water on the way from `gear` to `ready` comes out onto dry footing and goes on. fx-gear took this while the water band had no agent (fx-water idle from Dec 6, 10 PM).

**Done, in world terms.** On #234's own gear snapshot (`race-47778094173/snapshot-gear-47778094173-race-47778094173-lane-0.tar.zst`, typecraft), before vs after, 8 bots an arm: no run ends in an escape held to the cap or to no-progress.

**The record** (scoreboard race 47778094173, main 2bebb32c): of 59 geared bots short of `ready`, about 10 spent 14,000 to 22,500 ticks in escapes. Two shapes, one start: stairs up toward the surface or a bank cut into a lake from under it ("its stairs cut into water", about 130 times in the race), and the bot was held in the pit it had cut:

- one escape held to the end: rs-l00-b08 17,260 ticks, rs-l01-b08 14,540, rs-l04-b09 15,640, rs-l06-b09 22,100, rs-l07-b05 22,500 (no-progress);
- escapes cut by the 1,200-tick task cap and begun again, 15 to 18 times: rs-l02-b01, rs-l02-b13, rs-l04-b08, rs-l04-b12, rs-l05-b08.

## Wall 1: a lake's seagrass taken for dry banks

`why` at 50000 on rs-l07-b05 (probe 47811050176): the feet at (-489, 56, 419) in water two cells high, cobblestone sealed over at (-489, 58, 419), the lake from y 58 up, its floor dirt and gravel with seagrass and tall seagrass. The trail: target (-487, 59, 420), no nearer in 40, refused; target (-484, 59, 419), refused; and so on, the refused list cleared at `MAX_REFUSED` and begun again, for 22,500 ticks with the body still.

Cause: seagrass, tall seagrass and kelp have no collision, so `path::classify` calls them `Clear`, and `Cells::standable` took a seagrass cell on the lake floor, water over it, for a dry bank. `escape::is_water` did not count them either, so the water's top (`surface`) and the notch's "wet" test read a seagrass column as air. Every bank the search offered was under the lake.

**Fix (fx-gear-escape).** `escape::is_water` counts seagrass, tall seagrass and kelp as water (as `stairs::fluid` does); `Escape::footing` takes no cell with water or a water plant at the feet or the head. Each search whose old pick was a water plant nearer than the bank now chosen is counted in the escape's report ("N seagrass banks passed over") and the first noted ("escape: seagrass is no bank"). Test: `crates/plan/tests/water_escape.rs` `seagrass_under_water_is_no_bank`.

**Unverified.** With the phantom banks gone, a pocket under a lake may still have no dry bank in reach; the escape then tries a notch, a far bank, or swims on. Whether that frees rs-l07-b05's shape is what the judge says.

**Judge.** #234's snapshot pair above: escape-ended runs, ticks in escapes a bot, the plant-bank count, ready k/n.

**Judged** (2 lanes x 4 bots an arm):

- #234's own snapshot (lane 0, typecraft, cap 36000): before 47818681016 (main 59de0553) 0/8 held in an escape, 4,720 escape ticks; after 47820463674 (28f5deb7) 0/8, 1,120; the path fired 0 times. #234 was closed on that 0/8.
- the shore gear snapshot (lane 7, cap 40000): before 47808102153 (main 59de0553) 2/8 held, 49,180 escape ticks; after 47831242622 (28f5deb7) 2/8 held, 29,440 escape ticks; "escape: seagrass is no bank" noted 3 times. Deaths 1 vs 3, all three in defend (a creeper, two arrows); rs-l01-b01, whose escapes noted the seagrass at 22,760 to 26,440, was shot at 35,600.

The seagrass banks are gone where they fired, but the held escapes of lane 7 are another shape, wall 2.

## Wall 2: a pocket at (-57, 35, 390) with every bank out of reach

Both lane-7 arms hold a bot at (-57, 35, 390) for 13,000 to 22,700 ticks: banks at (-64, 35, 386) and (-65, 35, 386), then far banks 20 blocks off at (-54, 35, 367), (-53, 36, 367), (-52, 38, 367), each "no nearer in 40" and refused, the list cleared and begun again; the body does not move. To be read with `why` (probe 47842992192 on 47808102153 lane 0, rs-l00-b02, ticks 7000 and 28400).

Read (`why` at 28400): the feet at (-56.70, 35.20, 390.30) float in a pocket of water at the bottom of a shaft from the lake above (y 37 to 40), its top shut by the bot's own cobblestone seals. The banks it picks, (-64, 35, 386) and (-65, 35, 386), are in a dry cave one stone block west: (-58, 35, 390) and (-58, 36, 390) are stone, (-59, 35, 390) is air. `in_the_way` only tries the diagonal step's head cell (-58, 36, 389), which has the lake on top of it, so it is held back as water and nothing else is tried; each bank is refused in 40 ticks and the list goes round. The structural cause: a refused bank never looks at the straight wall toward it, and the only wall it looks at is the one wet cell.

Fix (`escape::wall_door`): stuck with nothing in the way to dig, the escape digs the cardinal wall toward the bank (the larger step first) when it is one cell thick with open space past it at the feet's height, the head's cell then the feet's; never a cell holding water back, never with water or lava past it. Each firing is a ledger note `escape: wall door dug at` and the escape's report counts `wall doors`. Test `a_wall_one_block_thick_with_air_behind_is_dug_through` builds the pocket from the `why` map. Judge: lane-7 shore snapshot, 2x4, cap 40,000, before 47831242622 (held 2/8), after 47856349507.

Judged: on the lane-7 snapshot the after arm 47856349507 (79b7c21b) held 0/8 (escape ticks 1,560 against 29,440), but the door fired 0 times: no bot went into the pocket, so the arm proves nothing for the door. On #186's lane-2 snapshot (far-fortress) main 63224924 put 0/8 in escape (47856970384; #186 closed by non-reproduction), and the after arm 47856978684 held two bots at the cap, one of them wall 3.

## Wall 3: a nook a cell down, jump held over it

Race 47856978684 lane 0 bot 2 (`why` at 35300, probe 47869725910): afloat at (134.30, 55.20, 247.70) in a pocket roofed by dirt and its own cobblestone, the bank (134, 54, 245) a two-high nook of air 2.2 off on the plane, a cell under the feet's, with dirt over its top cell (134, 56, 245). The escape holds jump whenever the eyes are in water, so the body stays at y 55.2 and its 1.8 never fits under that dirt; no nearer in 40 ticks, refused, chosen again, 5,440 ticks to the cap. Fix (`escape::sinks_to`, `LOW_BANK_REACH` 2.5): toward a bank under the feet's cell within reach, jump is let go and sneak held (vanilla sinks the body), and the drop left counts toward progress so the sinking is not read as no nearer. Counted as "sink ticks" in the report, the first noted `escape: sink to the bank under the feet`. Test `a_near_bank_a_cell_down_is_sunk_to`. Judge: lane-2 after2 47874479684 against 47856978684, lane-7 after2 47874485812.

## Wall 4: a flooded pocket with no bank or notch, trod in for good (issue 186)

Race 48815558272 lane 4 bot 9 (cold; `why` at 28990 to 30600, probe 48960088749): its stairs up from y 36 cut under a frozen ocean's gravel floor four times; at 29,140 it is afloat at (-167.50, 47.20, -483.30), feet cell (-168, 47, -484), the sea coming down the column at (-168, 47 to 49, -485), its own cobblestone seal at (-168, 49, -484) holding the head down (47.20 is the lid less the body's 1.8; the sea is over the seal, so it is never dug). The one bank, (-168, 44, -483), is a turn of its own stairs below, under stone; it is refused after 40 ticks, and from then on every search says "no bank or notch" and the escape holds forward and jump in place. The stall watchdog restarts the same escape every 1,200 ticks, 17 times, to the no-progress end at 50,580, with 20 health, a stone pickaxe and 149 cobblestone held. The exact case in the sim (`cases/186-escape-noprogress`, probe 48966605678) ends the same way at another cell of the same stairs, (-169, 41, -478): "no bank or notch" from 30,011 to the stop at 49,920. The issue's two other cases stand 0.20 over a floor under a lid two over the feet as well (race 48481289227 lane 0 bot 4, lane 1 bot 0).

Cause: the water escape ends in "nowhere yet: rise and keep going" when it has no bank, notch, far bank or water door, and in a pocket of the bot's own digging there is nowhere to keep going to. Nothing counts the searches that found nothing.

Fix (`escape::burrow_dir`, `Escape::burrow_step`): after `BURROW_AFTER` (5) searches with no bank or notch from one feet cell, with two blocks held, the escape burrows: a cardinal direction whose next two cells, two high, are rock or dry air with a full floor, a full roof that is not gravel or sand, and no fluid beside, over or past them; the four cells are dug (from the floor when the eyes are out), the body walks into the far cell, and the door cell is shut behind it with two held blocks, feet's first. Cut off, the water left in the far cell drains and dry land holds. Notes, each counted: "escape: burrow begun from", "escape: burrow shut at", "escape: burrow given up from" (`BURROW_TICKS` 2,400, `MAX_BURROW_CLICKS` 12, `MAX_BURROWS` 2 an escape). Tests: `a_burrow_goes_into_dry_rock_two_deep` (the cells of the `why`), `a_flooded_shaft_with_nowhere_to_swim_is_burrowed_out_of_and_shut` (stepped with the physics).

Dropped: a first fix that dug the wall over the low bank's shaft (`sink_wall`, 1adb3c35) fired 0 times on the exact case and would have dropped the bot down its own stairs with the sea behind it; reverted.

Wall 4, the first live arm (race 49021258274 on 70825f99, lane 2): one burrow begun at 29,240 from (-157, 46, -488), its four cells dug by 29,400, the escape over at 29,420 (out of that pocket; the door was not shut, the trap cleared first). Later the same bot sat 7,900 ticks at (-158.49, 52.20, -479.30) in a pool inside an iceberg (`why` at 33800, probe 49026325113: packed and blue ice with sea water in every gap, an air stair of its own from y 53 up, the nearest standable cell (-158, 55, -482) two over the bank search's top): no burrow, since every cell there has water beside it, and no note said so. Added: "escape: no burrow from" (counted, once at the fifth search). The iceberg pool is open: a bank above `BANK_RISE` reached by its own stairs, not a burrow.

Wall 4, the two stalled lanes of the main arm (race 49019209745, `why` at 31000, probe 49027337244), worked by hand against `burrow_dir`: lane 3, feet (-170, 45, -478): north qualifies (granite and air, then gravel two deep, stone roofs at y 47, no water beside); west has a gravel roof under the sea, south and east are the sea. Lane 5, feet (-170, 46, -478), one cell higher in the same shaft: no direction, every roof at y 48 is the sea floor's gravel or the sea itself; a level down the north burrow is lane 3's. Open: a burrow begun a level under the feet (the feet's floor dug first) for that shape, with the eyes under water while it digs; not built here, the air has to be kept first. The exact case's bot meets a third pocket of this kind later, at (-175, 47, -485) from 34,699 (15 "no burrow" notes to 52,700), past the case's pass tick.
