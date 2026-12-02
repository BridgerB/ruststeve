# Structures (issue 84): walls

Issue 84 loots villages, ruined portals, shipwrecks and temples for early gear. The design is in `brain/ruststeve/design/structures.md`. The done condition: two unit tests (a ruined portal seen 60 blocks away is chosen when the bot lacks obsidian; a desert temple's plate is never stepped on), and from spawn on `config/seeds.toml` a lower median of ticks to `iron_kit` and to `nether` than on the previous commit.

## Wall 1. Memory's seen path counts a sealed pocket's faces
- **Needs:** a marker, and a chest, kept only when the bot could have seen it.
- **Risk:** memory's `Seen::check` counts a face open to any non-full neighbour, and the air of a pocket sealed in rock is such a neighbour (gen-xray, `brain/ruststeve/decisions/strict-no-xray.md`, "Not yet covered"). A desert temple's hidden room is such a pocket: its chests and its plate would be "seen" from chunk data alone.
- **Done in world terms:** a temple's room enters memory only once a dig opens it to the bot's eye.
- **Now:** gen-xray's true sight is in main (#95) and the markers go through it: `a_marker_in_a_sealed_pocket_is_never_recorded` passes with no `#[ignore]`. The desert temple's detour stays refused by its rule in `config/structures.toml` (no safe way down into the room is built), noted at every weighing.

## Wall 2. Obsidian in the pack saved nothing (fixed, not raced)
- **Needs:** a ruined portal's obsidian (0.9 a chest, the jar) and its frame to shorten the portal.
- **Was:** the cast poured every frame block from lava and water (`plan::build`, `plan::cast`); no task placed held obsidian, so obsidian was worth 0.
- **Fix** (director's fence, 2026-11-28: build.rs and cast.rs inside marked blocks): held obsidian goes into each frame cell before its pours (`build::with_held_obsidian`); a seen ruined portal's frame is completed in place when it costs fewer ticks than the cast beside lava (`structures::ruin_choice`); every cast says its choice once ("portal: complete the ruin", "place held obsidian" or "cast beside lava", with counts and distances). Obsidian is worth the cast's 546 ticks a cell (issue 83's lane 1: 10 fills in 5,460 ticks).
- **Crying obsidian:** a ruin's crying cell is dug and replaced; its dig (about 834 ticks with an iron pickaxe, `incorrect_for_iron_tool`, no drop) is in the choice. The ruined portal templates hold none (probe 46211509260: 11 to 17 obsidian, 0 crying); the crying cells come at placement: `BlockAgeProcessor.maybeReplaceObsidian` turns an obsidian block crying with `PROBABILITY_OF_REPLACING_OBSIDIAN` 0.15, and `PortalShape`'s `FRAME` predicate is `state.is(Blocks.OBSIDIAN)` alone, so a crying cell never counts as frame (javap, probe 46212205651).
- **Tests:** `crates/plan/tests/ruin_portal.rs`: held obsidian before any pour; the ruin over a lava site 60 blocks off; a crying cell dug and refilled; a frame in rock plans nothing.
- **Not verified:** a real ruin's ground. The plan's room, floors and stair were written for a rock face; a ruin on open ground lays its floors and walls with fillers, untested on a server. The race judges it once the world records markers (wall 3).

## Wall 3. The world recorded no markers (fixed, not raced)
- **Needs:** `World::observe` and `observe_column` to pass each marker seen to `Memory::record_marker`.
- **Was:** those functions are where gen-xray's true sight landed; the hooks waited for it (director, 2026-11-28).
- **Fix** (after #95 in main, the director's fence): `observe_with` and `observe_column_markers` judge a marker's open face with gen's `seen_by`, pend it on the signs' list when no source sees it now, and keep it only through `Seen::check`. Tests: a crying obsidian portal in view is recorded and noted "structure seen"; the same kinds beside a sealed pocket never are.

## Wall 4. Estimates in the data
- Tightened from the jar (probe 46211509260): a village's chests per house pick come from its houses pool's weights and each template's chests (plains 0.149: house 0.069, weaponsmith, fisher and tannery 0.023 each, cartographer 0.011; desert 0.181 and taiga 0.316, both with a toolsmith); a shipwreck's from its 20 templates' chest markers (supply 14, treasure 14, map 16). Still estimates: the 8 houses near the markers seen (a village is about 15), and the plains pool read for every village (the biome is not known from the markers).
- Flint's 400 ticks and the route factor 1.3 (6 ticks a block) are estimates; the trip's ledger lines measure both.
- Gold is worth 0 on main (issue 82's barter is not merged).

## Wall 5. The dig planner did not know the temple's shaft (part fixed)
- `trap_cells` gives the plate, the TNT and the shaft from the blue terracotta, but no dig consults it: a dig of the floor's centre would drop the bot 11 blocks onto the plate. The plate itself is never a landing (`path::classify`), and the temple is never a detour target, so no task of this issue digs there; a mine row toward exposed ore on a temple floor could.
- **Part fixed:** `structures::trap_zone` gives the floor's 3 by 3 over the room, the room's air and the TNT for a temple read from its markers; the gate refuses a `Dig` chosen there and notes "dig refused at ... a desert temple's trap" (`a_dig_over_a_desert_temples_room_is_refused`). Stairs, tunnels and the portal way open cells through `stairs::refusal`, which now asks `trap_refusal` too (director's fence, 2026-11-28; `a_tunnel_past_a_seen_temple_goes_round_its_room`: with no marker the tunnel runs through, with one it goes round). Inert until the world records markers (wall 3).

## Wall 6. A detour was given up on its first search (fixed, re-judged below)
- **Needs:** a detour, once taken, to reach a structure 60 to 130 blocks off.
- **Was:** the trip walked only a found route, and gave the structure up for good on the first search that did not find one. Judge race 46226835620 (47ebc1f2, 4 seeds, 56 bots from spawn): one structure crossed the bar (lane 0 b03, a ruined portal 127 blocks off at confidence 0.76: netherrack 2, obsidian 1), its detour was taken (worth 2,167 ticks against a walk of 1,628) and over in the same tick, "got nothing (no route there, 0 ticks)". The bot was not stuck: 140 ticks later it walked on and explored for the next 2,000 ticks. A far search of 40,000 expansions toward a target 127 blocks off over a forest answers a partial route, which every other far walk (`Walk::route_now` with `Arrive::Goal`) takes as a way.
- **Fix:** the trip walks on what `route_now` answers, found or partial; a walk that ends no nearer, or a search with no way, is a strike (a search with no way is tried again after `FAR_RETRY_TICKS`); the trip ends at `walks` strikes or past `overrun` times its cost. Each walk, strike and wait is noted. Tests: `a_ruin_past_the_far_search_is_walked_on_a_partial_route`, `a_trip_with_no_way_waits_and_ends_at_its_second_strike`.
- **Rarity is the world's, not the gate's:** in those 56 bots no village, shipwreck, temple or bastion marker was seen; the only other sightings were single magma blocks in caves (now unsaid below confidence 0.5) and lone obsidian at 0.2.
