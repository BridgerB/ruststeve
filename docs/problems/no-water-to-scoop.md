# No water to scoop: a bucket held underground, no source and no walk (found by issue 85, not fixed there)

Found while racing issue 85 from a real snapshot. It is main's behaviour (no code of #85 fired in the run), written here so its owner can take it; #85 does not fix it.

## Wall 1. The portal kit's scoop loops underground
- **Run:** race 46891835281 (`race-85-a` at 78d974b8, far-fortress seed), resumed from the real gear snapshot of race 46226837408 lane 1 (`snapshot-gear-46226837408-race-46226837408-lane-1.tar.zst`, a bot at (-113, 13, 123), 13 blocks over bedrock in a cave).
- **What happened:** the bot crafted its bucket at tick 6,260 (the needs planner's step toward `portal`). From tick 6,320 it noted "no water to scoop (no surface source with a way and no explore walk)" 672 times up to tick 23,800, 12 to a round, with "relocate (n of 6)" between the rounds (48 in all), standing at (-120, 13, 191) with 20 health and 30 pickaxe uses. It made no progress for 17,720 ticks. The original run of the same snapshot (commit 07c2a89) reached the Nether at tick 66,720.
- **Needs:** a water bucket for the portal, starting from a bot in a cave with no surface water on record.
- **Risk:** the scoop takes only surface sources (scoop.rs: never cave water, the aquifer trap), the explore finds no walk out of the cave, and the relocation never brings the bot up, so the loop has no end until the no-progress cap.
- **Done in world terms:** a bot underground with a bucket and no surface water on record climbs (stairs up) to the surface and walks on, rather than relocating in the cave.

## Cause (fix-scoop, from the run's ledger)
- The bot tunnelled (level stairs) at y 13 from (-113, 13, 123) to (-120, 13, 191) in search of iron and crafted its bucket there at tick 6,260. The whole run holds no explore walk and no walk back along the trail: in its own tunnel through solid rock no walk routes.
- #101 (gen-seeded) distrusts every seeded water source until it is seen again in the run, so a run resumed from a snapshot starts with no water on record; here none within 96 blocks. The original run of this snapshot (07c2a89, before #101) reached the Nether.
- `Plan::scoop`'s ladder had no vertical move: a surface source within 24, a pool within 96, then an explore walk at the feet's depth. With none, it noted "no water to scoop", a failure counted toward a relocation, and a relocation is the same explore walk: the loop has no exit.

## Fix (fix-scoop)
- Under rock (no open sky), in the overworld, not under its own hut, with no surface source and no pool walk, the scoop cuts a dry staircase up toward the open sky (`stairs_to_surface_for`) before the explore walk. Each stair notes "stairs up toward the surface at …" with the reason "no surface water on record under rock: up to the open sky" (`plan::SCOOP_CLIMB_WHY`), so the ledger counts it.
- Progress invariant: each round either climbs or refuses a heading (`dig_toward`'s three stalls); eight refused headings fall through to "no water to scoop" as before.
- Test: `crates/plan/tests/scoop_climb.rs`.

## Wall 2. The climb's eight tries are spent once for the whole run (#193, fx-ready)
- **Run:** race 47695350599 (main 5e97f667, far-fortress seed), lane 0, `rs-l00-b01`; the case is `rs-l00-b01.case.txt` in `batches-47695350599.tar.zst`. Issue #193 ("Bot stops at ready: no progress in explore", 5 bots in 3 races).
- **What happened:** geared at tick 35,700, the scoop climb cut stairs up from y 10 toward (82, 50, 167); at (96, 36, 162) three stalls in a row ("StepFailed after 0 stairs", ticks 52,620 to 53,000) spent the last of its eight headings. From tick 53,020 every choice was "explore toward … (no surface water in view with a way)" at the feet's depth: four legs at y 8 to 10, 40 to 90 blocks from the spent place, repeated in a cycle of about 1,440 ticks until the no-progress cap at tick 79,440. No climb was tried again.
- **Needs:** surface water for the cast, so the open sky; a bot whose way up failed in one place tries again from another.
- **Cause:** `stairs_to_surface_for` counts refused headings in `surface_tries` and returns `None` at 8; only the clean flow's "surface: up from elsewhere" (gen-g4) and the home climb reset the count. The scoop's climb has no such reset, so its eight are spent once for the run, and the explore walk at depth, which never brings surface water in view, is all that is left.
- **Done in world terms:** a bot under rock with no surface water whose ways up are refused in one place climbs again once it has walked to another.
- **Fix:** the tries are per place. When the eighth is refused, `surface_spent_at` keeps the feet's cell; at the next call from `SURFACE_PLACE_SPAN` (16) blocks or more off it on any axis, the count, target and place clear with the note "surface: tries again from a new place", and the climb begins again. Every caller of `stairs_to_surface_for` gets it (the scoop, the wood climb, the food climb, the clean flow). Tests: `crates/plan/tests/scoop_climb.rs` (`ways_up_spent_elsewhere_are_tried_again_here`, `ways_up_spent_here_are_not_tried_again`, `a_place_is_new_at_the_span_on_any_axis`).
