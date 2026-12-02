# No water to scoop: a bucket held underground, no source and no walk (found by issue 85, not fixed there)

Found while racing issue 85 from a real snapshot. It is main's behaviour (no code of #85 fired in the run), written here so its owner can take it; #85 does not fix it.

## Wall 1. The portal kit's scoop loops underground
- **Run:** race 46891835281 (`race-85-a` at 78d974b8, far-fortress seed), resumed from the real gear snapshot of race 46226837408 lane 1 (`snapshot-gear-46226837408-race-46226837408-lane-1.tar.zst`, a bot at (-113, 13, 123), 13 blocks over bedrock in a cave).
- **What happened:** the bot crafted its bucket at tick 6,260 (the needs planner's step toward `portal`). From tick 6,320 it noted "no water to scoop (no surface source with a way and no explore walk)" 672 times up to tick 23,800, 12 to a round, with "relocate (n of 6)" between the rounds (48 in all), standing at (-120, 13, 191) with 20 health and 30 pickaxe uses. It made no progress for 17,720 ticks. The original run of the same snapshot (commit 07c2a89) reached the Nether at tick 66,720.
- **Needs:** a water bucket for the portal, starting from a bot in a cave with no surface water on record.
- **Risk:** the scoop takes only surface sources (scoop.rs: never cave water, the aquifer trap), the explore finds no walk out of the cave, and the relocation never brings the bot up, so the loop has no end until the no-progress cap.
- **Done in world terms:** a bot underground with a bucket and no surface water on record climbs (stairs up) to the surface and walks on, rather than relocating in the cave.
