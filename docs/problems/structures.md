# Structures (issue 84): walls

Issue 84 loots villages, ruined portals, shipwrecks and temples for early gear. The design is in `brain/ruststeve/design/structures.md`. The done condition: two unit tests (a ruined portal seen 60 blocks away is chosen when the bot lacks obsidian; a desert temple's plate is never stepped on), and from spawn on `config/seeds.toml` a lower median of ticks to `iron_kit` and to `nether` than on the previous commit.

## Wall 1. Memory's seen path counts a sealed pocket's faces
- **Needs:** a marker, and a chest, kept only when the bot could have seen it.
- **Risk:** memory's `Seen::check` counts a face open to any non-full neighbour, and the air of a pocket sealed in rock is such a neighbour (gen-xray, `brain/ruststeve/decisions/strict-no-xray.md`, "Not yet covered"). A desert temple's hidden room is such a pocket: its chests and its plate would be "seen" from chunk data alone.
- **Done in world terms:** a temple's room enters memory only once a dig opens it to the bot's eye.
- **Now:** markers use the shared seen path only (director, 2026-11-28); the desert temple's detour is refused by its rule in `config/structures.toml`, noted at every weighing. The sealed-room guard test goes in with the world hooks, `#[ignore]`d until gen-xray's true sight is in main, then un-ignored.

## Wall 2. Obsidian in the pack saves nothing yet
- **Needs:** a ruined portal's obsidian (0.9 a chest, the jar) and its frame to shorten the portal.
- **Risk:** the cast pours every frame block from lava and water (`plan::build`, `plan::cast`); no task places held obsidian. Counting it would value a detour on loot nothing uses.
- **Now:** obsidian's worth is 0. A ruined portal is chosen before the Nether on what is used: flint and steel (its ingot and flint), flint and food. The unit test says so.
- **Done in world terms:** the cast puts a held obsidian block into its frame instead of a pour, and obsidian's worth becomes the cast's ticks a block (to be measured from the cast's ledger).

## Wall 3. The world records no markers yet
- **Needs:** `World::observe` and `observe_column` to pass each marker seen to `Memory::record_marker`.
- **Risk:** those functions are where gen-xray's true sight lands; two changes there conflict (director, 2026-11-28).
- **Now:** the memory record, the planner and its tests are in; in a live run no marker is recorded, so the gate never fires and the race judge cannot run. The hooks follow gen-xray's merge into main.

## Wall 4. Estimates in the data
- Village chests near the markers seen (1.5 house, 0.25 weaponsmith, 0.15 toolsmith, 0.1 armorer, 0.25 temple, 0.2 butcher) and a shipwreck's chests (0.7, 0.7, 0.5) are estimates. A probe can count chests per structure on the seeds (development knowledge for the data only, never a bot input).
- Flint's 400 ticks and the route factor 1.3 (6 ticks a block) are estimates; the trip's ledger lines measure both.
- Gold is worth 0 on main (issue 82's barter is not merged).

## Wall 5. The dig planner does not know the temple's shaft
- `trap_cells` gives the plate, the TNT and the shaft from the blue terracotta, but no dig consults it: a dig of the floor's centre would drop the bot 11 blocks onto the plate. The plate itself is never a landing (`path::classify`), and the temple is never a detour target, so no task of this issue digs there; a mine row toward exposed ore on a temple floor could.
