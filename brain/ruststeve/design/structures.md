---
title: Structures
description: How ruststeve reads a village, a ruined portal, a shipwreck, a desert temple or a bastion from marker blocks it has seen exposed (never from structure data), what the jar's loot tables say its chests hold, when a detour to its chests is worth the walk, and how a pressure plate is never stepped on (issue 84).
type: reference
tags: [structures, loot, memory, plan, traps, no-xray]
aliases: [structure, Structures, ruined portal, village, shipwreck, desert temple, bastion, loot table, detour, markers, Marker, record_marker, structures_gate, StructuresState, trap, pressure plate, structures.toml]
status: verified
lastUpdated: 2026-12-06
verifiedAgainst: ruststeve@d05f168a
sourceRefs:
  - "ruststeve:crates/memory/src/structures.rs#pub fn record_marker("
  - "ruststeve:crates/world/src/structures.rs#pub(crate) fn observe_column_markers("
  - "ruststeve:crates/memory/src/structures.rs#pub const OVERWORLD_MARKERS: [BlockKind; 23] = ["
  - "ruststeve:crates/plan/src/structures.rs#pub fn read(rules: &Rules, dimension: &str, markers: &[Marker]) -> Vec<Seen> {"
  - "ruststeve:crates/plan/src/structures.rs#fn same_place(s: &Seen, kind: StructureKind, at: Cell) -> bool {"
  - "ruststeve:crates/plan/src/structures.rs#pub fn value(rules: &Rules, s: &Seen, want: &Want) -> Value {"
  - "ruststeve:crates/plan/src/structures.rs#pub fn decide(rules: &Rules, s: &Seen, feet: Cell, want: &Want) -> Decision {"
  - "ruststeve:crates/plan/src/structures.rs#pub fn structures_gate(&mut self, w: &World, chosen: Task, tick: u64) -> Task {"
  - "ruststeve:crates/plan/src/structures.rs#pub fn trap(kind: BlockKind) -> bool {"
  - "ruststeve:crates/plan/src/path.rs#k if crate::structures::trap(k) => return Class::Awkward,"
  - "ruststeve:config/structures.toml#kind = \"ruined_portal\""
  - "ruststeve:config/structures.toml#plate = [0, -11, 0]"
  - "ruststeve:crates/plan/tests/structures.rs#fn a_desert_temple_plate_is_never_stepped_on() {"
related:
  - "[[ruststeve/design/_moc|Design]]"
  - "[[memory-sightings]]"
  - "[[chests]]"
  - "[[strict-no-xray]]"
  - "[[portal-cast]]"
---

# Structures

Issue 84. A seed's structures hold early gear: iron in a shipwreck's treasure chest and a village smith's, flint and steel at a ruined portal, bread in every village house. The bot finds them the way it finds anything, by what it has seen.

## Key files
- `crates/memory/src/structures.rs`: the markers memory keeps (`Markers`, `record_marker`, `forget_marker`, `markers_near`).
- `crates/plan/src/structures.rs`: reading markers as structures, the worth of their loot, the detour rule, the gate and the trip, the trap predicate.
- `config/structures.toml`: every structure's markers and weights, its chests, the loot tables' expected counts, each item's worth, the detour's numbers, the desert temple's trap layout.
- `crates/plan/tests/structures.rs`: the plate and the 60-block ruined portal through the gate.

## Markers, seen only
- A marker is a block only a structure places in its dimension: crying obsidian, netherrack, magma, gold blocks and obsidian for a ruined portal; a bell, dirt paths, beds and job blocks for a village; planks with water on a face for a shipwreck; blue and orange terracotta, cut and chiseled sandstone for a desert temple; gilded blackstone and polished blackstone bricks for a bastion; pressure plates and tripwire anywhere.
- `Memory::record_marker` takes a `Seen` (the shared seen path, [[memory-sightings]]): a marker buried in rock is never kept. Never chunk data alone, heightmaps, structure starts or any server structure info ([[strict-no-xray]]). Planks count only with water on a face, so a village's houses mark nothing alone.
- At most `MARKERS_KEPT` (32) cells a kind and chunk column, the first seen, each with its first tick. A cell seen to hold something else leaves the record. Older stores read the record as empty.

## Reading a structure
- `read`: for each rule of the dimension, the markers it names inside its y band, oldest first, each joined to the first structure of that kind whose first marker is within `radius`, else a new one. A rule with `chain` (a village) joins a marker within `radius` of the markers' span so far, and two chains that grow to meet become one. The centre is the markers' mean.
- A shipwreck within a village's margin (16) is dropped: planks in its pond are its own. A place gone to or weighed is known by its span (`same_place`), never by its first marker, which changes as the columns in view do.
- Confidence is 1 minus the product of (1 minus weight) over the distinct marker names seen: crying obsidian alone is 0.9, a bell 0.95, a dirt path 0.6.
- The planner notes each structure once when first seen ("structure seen: ...", with its markers) and once when its confidence passes the bar (0.6).

## Loot and worth
- The expected count of each item in one chest is read from the 26.1.2 jar's loot tables (probe 46208059851): mean rolls times weight share times mean count. A shipwreck's treasure chest holds 8.1 iron ingots and 12 nuggets; a weaponsmith's 1.5 ingots; a ruined portal's 0.6 flint and steel, 1.5 flint, 0.9 obsidian.
- An item is worth `ticks` while the run is short of `want` before the stage `until`. Iron is 1,380 ticks an ingot until `ready` (docs/problems/seeds.md G3); food 375 ticks a hunger point until `ready` (G1). Armour, tools and buckets count as their ingots (`counts_as`). Obsidian is worth the cast's 546 ticks a frame cell: the cast puts held obsidian into its frame before any pour, and a seen ruined portal's frame is completed in place when cheaper ([[portal-cast]]). Gold is worth 0 until something spends it (#82's barter is not merged).
- A rule's `table_needs` counts a table only once its marker is seen (wall 13): a village's weaponsmith chest needs a grindstone, the fisher's a barrel, the cartographer's a cartography table; otherwise every village was worth their iron unseen.
- A structure's worth is its confidence times the sum, over the items short, of the expected count capped at the shortfall times each item's worth.

## The detour
- `structures_gate` runs after the stash gate as the planner chooses an idle task, every 20 ticks. A chest task, an `Enter` or a defence already chosen is left alone; nothing is weighed under danger.
- Cost: the straight distance to the centre times 6 ticks a block times 2 (there and back), plus 100 ticks a chest, plus the survey's stops (each a walk of 16 blocks at 6 ticks). Taken when the worth is more; one note per decision, taken or refused, with both numbers and each item's share. A structure is weighed again only after the stage changes, and never once visited.
- The trip: each chest memory holds within the structure's radius or its span's margin, never opened and never tried by a trip, is fetched from once with issue 77's `Fetch`, taking every useful kind. With none seen, the bot walks to the centre on whatever way the far search answers, a found route or a partial one toward it (a ruin 120 blocks off is past the far search's budget), each walk noted "structure walk". The trip's progress invariant: a walk that ends less than `nearer` blocks closer than the nearest a walk began from, or a search with no way at all ("structure walk: no way yet", searched again after `FAR_RETRY_TICKS`), is a strike; at `walks` strikes, or past `overrun` times its cost in ticks, the trip ends. On arrival, or at its end, a note says what it got. While a trip is in hand nothing else is weighed. Under danger it waits (noted once) and the planner's own choice goes ahead. The structure walk is an `Explore`, so its end counts as an explore (the explored list, a far walk's fail count).
- The survey (wall 9): once the feet reach the centre the trip never walks back to it; it walks to the structure's own seen markers, the rarest kind first (a lectern or a bed marks a room; paths are many), then the nearest, none within 8 blocks of the feet or of a stop made, up to the rule's `survey` stops (village 8, shipwreck 4, ruined portal 2). A village's chests stand inside its houses, out of sight from the centre. Each stop is noted "structure survey"; a stop with no way is counted and the next tried; the trip ends when none is left or its budget is spent, saying the stops made. A rule's `survey_first` markers go before the rarest (wall 11): a village's smithing table, grindstone and blast furnace, the job blocks beside the toolsmith's, weaponsmith's and armorer's chests, where its iron is.
- A sunk deck (wall 12): a structure chest still unopened and out of reach after its fetch, with a water cell at or beside its column whose wooden block above has air over it, and from which a floating body would reach the chest, gets a hole in that deck block (`deck_over`): a walk to the deck, then a dig (wood, no pickaxe), each noted "structure chest: to the deck" / "open the deck", at most 3 tries (`DECK_TRIES`), then one more fetch. Wreck chests sit under the deck in a sunk hull and the walk does not dive; the path search does not step from a full block onto the slab deck, so the fetch with no route steps straight into the hole's water ([[chests]]). Nine iron nuggets count as an ingot (`counts_as` with `per`), so a ruin's or a wreck's nuggets are taken.
- A deep chest (wall 12a): `deck_over` also counts a deck up to 12 blocks over the chest when a cell of the water column under it reaches the chest by a dive (ranked after every floating cell), and a fetch that dives or plunges is in the water on purpose (`in_deck_work`), so a water trap waits for it; the dive's own air check brings it up ([[chests]]).
- Food only when short (wall 13): a structure's food is worth its points only while the bot is hungry (`[food] hungry_below`) or from the ready stocking on (`[food] from = "gear"`), so a village is not walked to for bread on a full stomach at spawn.
- A dug way: a chest the trip went to that is still unopened and out of reach gets `Plan::tunnel_toward` it, at most `DIG_WAY_TRIES` (3) legs with 10 pickaxe uses to spare, each leg followed by one more fetch ("structure chest: dig a way to").
- The judge's switch: `[detour] enabled = false` takes no detour and completes no ruin (`ruin_choice`); structures are still read and noted.
- Refused by rule: a desert temple (its room is sealed and the only way in drops onto the plate) and a bastion (its brutes). Issue 82 wall 21 lifts the bastion's bar for a barter-ready bot (a piglin-safe piece worn, past the rods), only while `[barter] enabled` is on; it is off on main since #82 was parked.

## The trap
- From `DesertPyramidPiece.postProcess` (javap, probe 46208059851): under the blue terracotta at the floor's centre, a 3 by 3 shaft of air runs 11 down; the stone pressure plate is at its bottom's centre; 9 TNT lie two under the room's floor; the four chests stand two out from the plate. `trap_cells` gives those cells.
- `path::classify` makes every pressure plate and tripwire `Awkward`: never a feet cell, never a landing.
- A dig chosen on the floor over a temple's room, in the room's air or on its TNT is refused at the gate (`trap_refusal`, noted "dig refused at ..."), the cells from a temple read from markers seen (its blue terracotta). `stairs::refusal` asks it too, so stairs, tunnels and the portal way go round the room. Inert with no blue terracotta marker on record near (checked before the rules are read).

## The ruined portal's frame
- `PortalShape`'s frame is obsidian alone (`FRAME` is `state.is(Blocks.OBSIDIAN)`); ruined portals age 15% of their obsidian into crying obsidian at placement (`BlockAgeProcessor`, probe 46212205651; the templates hold none, probe 46211509260). `ruins` finds a seen frame, `ruin_choice` completes it when cheaper than a cast beside lava, crying cells dug and refilled ([[portal-cast]]).

## Limits
- The world records markers through gen-xray's seen rule (`observe_with`, `observe_column_markers`): a face judged by `seen_by`, pending on the signs' list until a look round's ray sees it. A marker in a sealed pocket is never recorded.
- Village chest counts per structure are estimates; docs/problems/structures.md has the walls.

## See also
- [[chests]] - the Fetch the trip uses.
- [[memory-sightings]] - the seen rule.
