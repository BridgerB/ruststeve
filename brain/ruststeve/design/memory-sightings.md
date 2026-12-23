---
title: Memory and sightings
description: How ruststeve remembers watched blocks (logs, tables, furnaces, nether bricks, spawners, obsidian, nether portals, a stronghold's frames, bricks and infested blocks, pumpkins, and gold for the barter) as append-only sightings with time, only when seen with an exposed face, indexed by position and chunk column; how the world decides what to look at.
type: reference
tags: [memory, sightings, no-xray, facts, world]
aliases: [Memory, Sighting, Seen, watched kinds, BARTER_WATCHED, gold watched, nether gold ore, exposed face, memory crate, facts with time]
status: verified
lastUpdated: 2026-12-22
verifiedAgainst: ruststeve@5695786 clojurecraft@be85a92
sourceRefs:
  - "ruststeve:crates/memory/src/lib.rs#/// A block seen with an exposed face. Only `Seen::check` makes one."
  - "ruststeve:crates/memory/src/lib.rs#pub fn record_source(&mut self, seen: SeenSource) -> bool {"
  - "ruststeve:crates/memory/src/lib.rs#pub fn record(&mut self, seen: Seen, at_tick: u64) -> bool {"
  - "ruststeve:crates/memory/src/lib.rs#pub fn record_sign(&mut self, seen: &Seen) -> bool {"
  - "ruststeve:crates/memory/src/lib.rs#pub struct ChestSeen {"
  - "ruststeve:crates/memory/src/sight.rs#pub struct Trail {"
  - "ruststeve:crates/memory/src/sight.rs#pub fn passes(state: Option<u32>) -> bool {"
  - "ruststeve:crates/world/src/lib.rs#fn seen_by(&mut self, cell: memory::Cell, flood: bool) -> Option<memory::sight::Source> {"
  - "ruststeve:crates/world/src/lib.rs#fn observe_column(&mut self, at: ChunkPos) {"
  - "ruststeve:crates/world/tests/properties.rs#fn a_buried_log_is_seen_only_once_uncovered() {"
  - "clojurecraft:src/clojurecraft/memory.clj#defn watched?"
  - "ruststeve:crates/memory/src/lib.rs#const BARTER_WATCHED: [BlockKind; 3] = ["
related:
  - "[[ruststeve/design/_moc|Design]]"
  - "[[cc-world-memory]]"
  - "[[hist-no-xray]]"
  - "[[world-value]]"
---

# Memory and sightings

The `memory` crate (core, no I/O) is clojurecraft's sighting store in Rust ([[cc-world-memory]]): facts with time, never retracted.

## How it works
- A `Sighting { dimension, pos, state, at_tick }` is appended only when the state differs from the latest sighting at that position; a dug log becomes a newer fact of air, and the history stays.
- Indexes: the latest sighting by position, and positions by dimension and chunk column. Since issue 07a also every block kind ever sighted (`has_seen`), so the stage ladder asks "seen nether bricks?" without a scan. `refold_latest` rebuilds the index from the log; the property test holds them equal.
- **Only watched kinds start a record**: the `logs` block tag, crafting table, furnace, nether bricks, spawner, obsidian, and (issue 15c) nether portal, a lit portal to walk back to; (issue 19b) end portal frame and end portal (the portal room's frames face its air, so chunk data shows them within the view distance), stone bricks and their mossy, cracked and chiseled kinds (a stronghold's walls), and the seven infested kinds (`memory::INFESTED`: never dug); (issue 80) pumpkin, sheared in place by the End kit for the carved pumpkin it wears (its carving then followed as a change at the position); (issue 85) brewing stand, the one the bot places and opens again for each brew ([[potions]]); (issue 20b) in the End only (`memory::watched_in`, `END_WATCHED`), end stone (the island's ground and the dragon-immune pillar block), iron bars (two spikes' cages) and bedrock (the spikes' tops, the exit portal). Bedrock floors every Overworld and Nether chunk and roofs the Nether: watched there it put every column on record, and the heading's seen-columns count stopped meaning anything (CI 45868182237, `a_way_only_back_over_the_cut_is_refused_and_said`). Frames, the End portal, stone bricks, the infested kinds, iron bars and bedrock are in the kind index (`INDEXED`) for the stage ladder's look every second; end stone is not (the island's whole surface). `memory::frame_has_eye(state)` reads a frame's `eye` property from the generated table: the frontier's 12 frames on record read as RCON did (probe 45863427332: one eye). A position on record is then followed through every change, whatever it becomes.
- **Gold** (issue 82, `BARTER_WATCHED`): nether gold ore, the gold block and gilded blackstone, for the piglins' barter. They follow the same rule: only a block seen with an exposed face, by a source (below), is remembered (`gold_is_watched_and_remembered_only_when_exposed`: an ore sealed in netherrack never enters memory, an air-faced one does). They sit in a list of their own, beside `WATCHED`, so lists other issues grow do not meet in one line. Before this no snapshot's memory held any gold (82-jar's census), so a resumed bot forgot every ore it had seen.
- **Chests** (issue 77): `chest` is a watched kind. When a cell's recorded kind becomes a chest, `Memory::chests` gets a `ChestSeen` for it, and when the kind changes away from a chest the entry is dropped. That covers a chest the bot placed (the block update after the place) and one seen exposed. Its `contents` are `None` until the chest's window shows them, and `chest_contents` takes window contents only for a chest already on record ([[chests]]).
- **No X-ray by construction**: a `Sighting` needs a `Seen`, and only `Seen::check` makes one, when a neighbour is loaded and its collision (generated from the game, [[datagen]]) is not a full cube, and (gen-xray) a `sight::Source` saw it. An unloaded neighbour does not count; an exposed face no source saw makes none.
- **What the world looks at** (`World::observe_column`, `observe_around`): when a column loads, its sections whose palette may hold a watched kind, the positions already on record in it, and the facing edge cells of loaded neighbouring columns; after a block change, the cell and its six neighbours.

## gen-xray: seen by a source
- **The rule** ([[strict-no-xray]], `memory::sight`): an exposed face is not enough. `Seen::check` and `SeenSource::check` take the source that saw the cell (`Ray`, `Flood`, `Walked`), and `None` makes nothing. The world judges each cell with `World::seen_by` (`sight::admit`): a ray from the eye through the actual cells to the cell or a face of it, the eye's flood (512 cells, within 24 of the eye), or the trail. Issue #82's gold kinds (`BARTER_WATCHED`, watched beside `WATCHED`) follow the same rule.
- **What sight passes** (`sight::passes`, as a player sees in vanilla): air, water and every shapeless cell, and the blocks of the vanilla tags in `sight::SEE_THROUGH` (`leaves`, `impermeable`: glass, stained and tinted glass, barrier; `config/seen.toml` `see_through`). Datagen exports no occlusion flag, so the tags are the game's data, not a hand list. Lava stops sight (its surface is seen, nothing under it), and a lava source a ray stops on is recorded as a source seen. Every other shape stops it. With leaves stopping sight the walk measure's "no log in view" went from 1 to 26 of 320 landings (CI 46203350507 against the stack's 46185070521). Tests: `memory::sight` `a_log_behind_leaves_is_seen`, `a_log_behind_a_solid_block_is_unseen`, `ore_at_a_lake_bottom_is_seen_through_the_water`, `ore_under_lava_is_unseen_and_the_lava_top_is_seen`.
- **Seeded memory** (gen-seeded, `Memory::distrust_seeded`, [[strict-no-xray]]): a snapshot's sightings, sources and signs are untrusted at seed, out of every index, until a source of this run admits them (`untrusted`, `admitted_seeded`, both accreted); the bot's own acts stay (opened chests, its own lit portal by its trail, the trail, the crystals). `plan::seeded` notes the counts, the held cells and each admission.
- **The trail** (`sight::Trail`, accreted to `Memory`): the cells the bot stood in or beside (each tick, the feet's 12 cells) and the cells its looks' rays stopped on, by dimension and chunk column, at most 1,024 each, the first ones. `Trail::walked_columns` lists a dimension's walked chunk columns (fx-late, 2026-12-06: the overworld walk for animals heads for ground not walked, [[overworld-arrival]]).
- **Looks round** (`World::look_round`; the hook in `step`, `seen_hook`: every 20 ticks, and at once on a teleport): a fan of 512 rays out to the view distance (128), a ray to every cell within 6 with an open face, and the **pending** faces judged again, nearest first. Each cell a ray stopped on is observed as seen by a ray, and each fluid source a ray passed. At a column's load or a block change a cell is judged while the tick's 4,096 rays last; a cell with a face no source saw waits on its kind's pending list (`sight::Pending`, closed): watched cells on `World::sight_pending` (256 a column, 256 judged a look, the nearest 16 with the flood), fluid sources on `sight_pending_sources` (256, 128, 8; only a source memory would keep once seen waits, `memory::source_exposed`: lava with an air neighbour, water with air over it, so the cells inside a river's or a lava lake's body never take a look's share from a surface source in sight, docs/problems/lean-gate.md wall 10) and biome signs on `sight_pending_signs` (256, 256, rays only; at 64 a column only the first rows scanned waited, and a nylium floor gave no pearl anchors by the bot), each dropped with its column. A look judges the nearest half of its cap and a window of the rest that turns each look (`World::sight_looks`), so near faces no source will ever see (a pillar's far side) never starve a far one a ray reaches (the pillar's spawner, probe 46197202457). Apart, a lava sea's sources or a soul sand floor never crowd out a fortress's bricks (probe 46189238352: "a soul sand flat", bricks not on record). With no body, or an eye past the world border or build range (`sight::in_bounds`), there is no eye: only the trail admits, and the rest waits for the first look.
- **Fixtures** (probe 46195475078): a wall's bricks or spawner "in view" must be in view by the rule. Bricks in a pocket shut in the rock were seen only through the rock; such walls now open a sight line, one wide so it is no walk (`stair_cut`'s crack, `bot/tests/tunnel.rs` `sight_line`), or put the target where a ray reaches it (`pillar_in_the_sea`'s spawner on the platform's near corner, the deck hid it further in), or are met when a tunnel opens on them (the search tunnel's gallery).
- **Counts** (`Memory::admitted`): each new sighting and pool cell counts under its source; the planner's run note reads them ("seen cells admitted: eye flood N, ray N, walked N").
- **The cost**: a landmark out of every ray and past the flood (a stronghold room round corners, a fortress hidden behind a hill) is recorded only when the bot comes near. The races measure it.
- **Entities** (issue 76, the sight rule, [[strict-no-xray]]): memory keeps no entity sightings; an entity is judged at the moment a picker asks, by the same sources (`plan::seen::entity_seen`: its feet cell or the one over it admitted by `seen::source`, so the trail and the looks' rays count). The helper lives in `plan::seen`, not here, because memory cannot depend on plan.

## Gotchas
- Water and lava are not watched as cells: clojurecraft found a fact per fluid cell froze a forest run (600,000 water cells). Fluids are per-chunk pools (below).

## Limits
- Intentions and server answers (clojurecraft's other facts) are not here yet.
- A live 2-minute session recorded 339 sightings in 329 columns.

## Issue 14b: fluid pools
- Water and lava are kept as **pools**, not cells: per dimension, chunk column and fluid, at most `POOL_CELLS` (32) exposed sources, the first seen. One fact per fluid cell froze clojurecraft's forest run (600,000 water cells).
- Only `SeenSource::check` makes one: **water** with air straight over it (a surface a bucket reaches; water under a ceiling is the aquifer trap), **lava** with an air neighbour. A source buried in rock never enters memory (strict no X-ray, Bridger 2026-11-15).
- The world scans a column's fluid sections top first on arrival, stopping once a pool is full, and re-checks a cell and its neighbours on every block change; a cell that holds no source now is forgotten.
- `sources_near` answers the scoop task ([[buckets-and-fluids]]) and, in 14c, the cast's site choice.

## Issue 17b: biome signs and seen columns
- **Biome signs** (`Memory::record_sign`, `Sign`, `sign_of`): an exposed face of warped nylium, warped wart block, warped stem or hyphae (warped forest), crimson nylium or nether wart block (crimson forest), soul sand or soul soil (soul sand valley), basalt or blackstone (basalt deltas) is kept by dimension, chunk column and sign, at most `SIGNS_KEPT` (64) cells each, so a soul sand valley stays a small record. Signs are not sightings: they do not enter the log, and a sign is never retracted (evidence of where the biome grew).
- **A known forest** (`forest_known`, `forests`): a Nether column with `FOREST_SIGNS` (12, clojurecraft's nylium threshold) warped signs, kept in the order known and after the column unloads. `biome_signs_in_column(cx, cz)` counts a Nether column's signs.
- **A known soul sand valley** (`soul_valley_known`, `soul_valleys`): a Nether column with `SOUL_SIGNS` (12, the forest's threshold by analogy) soul sand or soul soil seen; the first target of issue 17 (the valley 32 blocks west of the frontier's spawner). Soul soil the bot placed itself counts too (it carries 50): a known gap.
- **Sign kinds through the kind index**: `indexed_in_column` answers a sign kind (soul sand, soul soil, warped nylium and the rest of `SIGN_KINDS`) from the sign record (exposed cells, at most 64 a kind and column), so `stage::kind_near` gets exact cells with no scan. A cell seen to hold something else leaves the record (`forget_sign`, from `World::observe`); a column known as a forest or a valley stays known.
- **The world's scan** (`World::observe_column_signs`): a column's sections tested by palette (`is_sign`), each sign cell's six faces read inside the section where it can, a sign whose record is full skipped. A changed block is checked by `observe`. Faces on the edge towards an unloaded column are not re-checked when it loads (the watched kinds' edge pass does not cover signs).
- **Seen columns** (`seen_columns(dimension)`): the column keys of `by_column` for one dimension, by a range of the index (issue 17d's heading counts seen columns).
- Bridger, 2026-11-24 ([[strict-no-xray]]): the planner may know biomes only from its feet and from these signs, never from an unseen column's biome.

## Issue 20 part 2: crystals destroyed

- `crystals_destroyed` (`record_crystal_destroyed`): the End's spikes (centre columns, `world::stage::SPIKES`) whose crystal was seen destroyed, a removal with its blast at its spot (the world decides, `World::crystal_removed` and `crystal_blast`), or a spike seen bare for `CRYSTAL_ABSENT_TICKS` (400) running with the bot within 60 of the fountain (`crystals_absent_tick`: a development start's RCON kill). It lives in memory so a snapshot's resume keeps the count; older stores read it as empty. The stages `crystals_5`, `crystals_1` and `crystals` count from it, never from the crystals tracked (race 46044026128: a resume's re-send read as "5 left" on tick 40 in every lane).

## Issue 84: structure markers
- `Memory::record_marker` (`memory::structures`) keeps blocks only a structure places (crying obsidian, a bell, dirt paths, beds, blue terracotta, gilded blackstone, pressure plates, planks with water on a face), each from a `Seen` only, at most `MARKERS_KEPT` (32) a kind and column, with its first tick. A cell seen to hold something else leaves the record (`forget_marker`). The planner reads structures from them ([[structures]]). Markers are not sightings: they do not enter the log. The world records them through the seen rule as it does signs: `World::observe_with` (a marker kind, planks only with water on a face, `memory::structures::wants`, asked before any ray) and `observe_column_markers` (`crates/world/src/structures.rs`, the sign scan's shape) judge each open face with `seen_by`, a face no source sees waiting on the signs' pending list, whose look round only judges the cell again (`a_marker_in_a_sealed_pocket_is_never_recorded`, `markers_in_view_are_recorded_and_the_structure_noted`). The two share the signs' per-column pending cap. A column's markers are judged after its ores, and by ray only while more than `MARKER_RAYS_LEFT` (half `LOAD_RAYS`) of the tick's load rays are left; past that a marker face waits for the look round, counted (`markers_deferred`, the ledger's "structure markers left to the look round"), so markers never take the ores' rays.

## See also
- [[hist-no-xray]] - why the rule.
- [[entities-and-inventory]] - the other half of 04b.
