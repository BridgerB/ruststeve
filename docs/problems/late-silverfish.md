# Silverfish in the portal room with no pickaxe (fx-late)

Open. Found 2026-12-07 while judging seeds wall 5.

## Needs

From the portal room, with the End kit begun and no pickaxe, the bot climbs out to the surface alive and with its eyes.

## Risks

- Every silverfish hit calls the others out of infested blocks near it (vanilla `SilverfishEntity` wakes infested blocks around a hurt one), so a fight in the stronghold's corridors grows instead of ending.
- A hand-dug shaft or stairs is slow (no pickaxe) and keeps the bot in the infested ring for thousands of ticks.
- A death in the room drops the eyes there, and the recovery is refused near silverfish, so the run cannot finish.

## Done (world terms)

From `typecraft`'s portal_room snapshot (race 45800967549 lane 4: pickaxes 0, a stone sword, 3 sticks, no wood), most one-bot runs reach the surface with their 13 eyes and no death.

## Last recorded failure

Race 47774788181 (21edd714, 3 lanes of 1 bot, cap 96,000):

- Lane 1: the dry stairs up failed every 20 ticks from 2,900 to 3,160, then the shaft fallback at (1626, 18, -32). From 3,240, silverfish woke 2 or 3 at a time at 5 to 8 off ("particles_mobblock_spawn"), and "small swarm fought: 3 foes a shaft does not keep out". Dead at 6,380 (`death.attack.mob`, silverfish).
- Lane 2: dead at 5,600 (`death.attack.onFire.player`, silverfish, by lava). Recovery of the 13 eyes refused (silverfish).
- In both lanes the respawn at the world's spawn was taken for the End kit's own way; fixed by 3aa67f5f (the record is broken by a respawn).
- Race 47755558830 (a25c76c3, the same snapshot, 1 bot) survived its fights, and hand-dug from y 17 to the surface by 29,580, reaching the End at 72,000.

Not yet explained: why the first fight starts. Was a block the stairs or the shaft dug infested (the stronghold's `infested_blocks_are_never_opened` holds for its own descent; is the End kit's climb under the same rule)? Read lane 1's ledger from 2,900 with `why` at 3,240.
