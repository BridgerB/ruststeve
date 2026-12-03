---
title: Strict no X-ray
description: Bridger's decision (2026-11-15) that ruststeve never reads an unexposed cell, not even to refuse a site or a dig - danger hidden in rock is met when a dig exposes it.
type: decision
tags: [decision, xray, perception, memory]
aliases: [strict no X-ray, no danger reads, unexposed lava, refusal-only reads]
status: verified
lastUpdated: 2026-12-02
verifiedAgainst: ruststeve@871b2dfa
sourceRefs:
  - "ruststeve:crates/memory/src/sight.rs#pub fn admit(e: &Eye, c: Cell) -> Option<Source> {"
  - "ruststeve:crates/plan/src/seen.rs#pub fn source(w: &World, c: Cell) -> Option<sight::Source> {"
  - "ruststeve:crates/plan/src/seen.rs#pub fn entity_seen(w: &World, e: &world::Entity) -> bool {"
  - "ruststeve:crates/world/src/lib.rs#pub fn look_round(&mut self) {"
  - "ruststeve:crates/plan/src/lib.rs#pub fn exposed_near_seen(w: &World, kinds: &[data::BlockKind]) -> (Vec<Cell>, Vec<Cell>) {"
  - "ruststeve:crates/bot/tests/seen_faces.rs#fn ore_facing_sealed_air_is_never_a_target() {"
  - "ruststeve:crates/memory/src/lib.rs#pub fn record_source(&mut self, seen: SeenSource) -> bool {"
related:
  - "[[ruststeve/decisions/_moc|Decisions]]"
  - "[[hist-no-xray]]"
  - "[[portal-cast]]"
---

# Strict no X-ray

## The decision
Bridger, 2026-11-15, asked while planning issue 14: ruststeve reads **only cells the eye can see** (a cell with a loaded, see-through neighbour). Not even a refusal (of a cast site, of a dig) may rest on a cell inside rock. The option of refusal-only reads of unexposed fluid was offered and not taken.

## What it settles
`brain/history/hist-no-xray.md` left "danger reads of unexposed blocks" open; v1 left the same question for a decision. This is that decision.

## How it is enforced
- Memory: sightings and fluid pools are made only by `Seen::check` and `SeenSource::check`, each with the source that saw it (below; [[memory-sightings]]).
- The cast's site choice and block count read a cell through `seen`, which returns nothing for a cell inside rock; such a cell counts as rock ([[portal-cast]]).
- Lava hidden behind a frame hole is met when a dig exposes it: the cast sees lava in its room and gives the site up.
- The End's layout is fixed by the seed (the spikes, the arrival platform, the fountain): steering by it through config geography (`config/end.toml`) is allowed, each number commented with where it came from (Bridger, issue 20). The blocks themselves are still acted on only when seen exposed; the crystals and the dragon are entities the server sends.

## "Exposed" means seen (gen-xray, 2026-11-28)
- **The gap**: "a loaded, see-through neighbour" read from chunk data counted the air inside a pocket sealed in rock as seen, because that air is open to its own neighbours. A sealed cave's air was "seen", and an ore whose only open face was that air was exposed to every mine row (`exposed_near`, `cast::seen`). Found by the director while reviewing the iron search's cave seek (generality item B), whose first version read cave-shaped air the same way.
- **The rule now** (`memory::sight::admit`, the one rule for the planner and for memory): a cell is seen only when a source admits it.
  - **Ray**: a ray from the eye through the world's actual cells, stopping at the first cell that blocks sight; that cell's face is seen (a ray to a block's centre, or to a point a hair outside one of its faces toward the eye, `face_ray`). What passes is what a player sees through in vanilla (`sight::passes`, director's ruling 2026-11-28): air, water and plants (no collision shape, the jar's table), and leaves and glass from the vanilla tags `leaves` and `impermeable` (datagen exports no occlusion flag); lava and every other shape stop it. Out to the view distance (`RANGE` 128, config/seen.toml), at most 8 rays a judgement.
  - **Flood**: the cell's open side joined to the eye's or the feet's cell through open cells, best-first, at most 512 cells. A flood that runs out answers "unseen". "Joined" is not line of sight: a face round a corner of the bot's own tunnel counts; a pocket sealed in rock never does. Lava stops the flood as it stops a ray (`sight::floods`, fix-flood-lava, 2026-12-02): lava has no collision shape, so the flood once ran through it, and bricks behind a lava wall were joined to the eye through a crack once a surface walk came within the flood's reach (the gen-xray guard `bricks_seen_only_through_lava_are_unseen_and_unplanned`). A face open only to lava is no way in; a lava cell's own face toward the bot's air is still seen.
  - **Walked**: the cell is on the trail (`memory::sight::Trail`, kept by the world in `Memory`): the cells the bot stood in or beside, and the cells its looks' rays stopped on. A bot shut in its bunker under the End's floor knows the floor it walked by.
- **The world** (`World::seen_by`, `look_round`): every sighting and pool cell needs a source (`Seen::check`, `SeenSource::check` take it). At a column's load or a block change a cell is judged while the tick's rays last (4,096), the flood only within 24 of the eye; each tick the feet's cells go on the trail; every 20 ticks, and at once on a teleport, a look round casts a fan of 512 rays out to the range (turned each look), a ray to every cell within 6 with an open face, and judges again the faces of watched cells, signs and fluid sources that no source saw when they loaded (the pending list, nearest first). A far landmark (a fortress across open air) is recorded when a ray reaches it; one round a corner past the flood, or buried, waits until the bot comes near. The director accepted that the fortress, stronghold and portal-room searches may get worse; the races measure it, and a drop is a cost, never fixed by loosening the rule.
- **Rejected: the sky** (c396ad6d, 2026-11-28): "an open cell open to the sky is seen" was chunk knowledge, not sight (the director). It is gone; the five End `spikes` tests that needed it pass through the trail.
- **The planner** (`plan::seen`): `cast::seen` and `exposed_near` ask `seen::source`; `exposed_near_seen` judges at most 24 blocks a call and returns the refused; `Plan::mine` notes each refused block once ("… refused (its open face is unseen air (no ray reaches it, not joined to the eye, not on the trail))").
- **Counts**: memory counts what each source admitted (`Memory::admitted`); `Plan::close` writes one note a run: "seen cells admitted: eye flood N, ray N, walked N", with the ore the mine weighed by source and the refusals.
- **Guards**: `crates/memory/src/sight.rs` (rays stop at the first block; an ore behind one block of rock three off unseen; the trail remembers; the fan); `crates/plan/tests/seen.rs` (a sealed pocket's ore and air unseen; opened, seen; round a corner, seen; a sealed cave past the budget unseen; a ravine floor open to the sky with no ray unseen; an ore behind one block of rock three off unseen; a fortress across open air seen and recorded; the two ray traversals agree; config/seen.toml holds the numbers); `crates/bot/tests/seen_faces.rs` (the closed loop with sealed caves; and a ravine open to the sky beside the bot's chamber, no ravine ore a target before a ray or a join).

## Entities: a target only when seen (the sight rule, issue 76, 2026-11-28)
- **The gap**: the server tracks mobs through rock, so the world's entity list holds cave mobs the bot cannot see. A target picker that took the nearest by straight distance chose them: race 46220686534 lane 0's bow kit hunted four spiders 23 to 40 blocks under its feet in sealed caves, every hunt "NoPath", 0 swings (probe 46226098800, `why` with positions).
- **The rule** (main's decision): choosing an entity as a goal needs sight, under the blocks' rule. `plan::seen::entity_seen(w, e)` is true when the entity's feet cell or the cell over it is admitted by `seen::source` (trail, rays, flood); `entity_id_seen(w, id)` by id. One helper, in `plan::seen` beside `source`, because memory cannot depend on plan.
- **The pickers routed** (add-only `>>> sight` blocks): the food hunt (`hunt::prey`), the end kit's bow-line hunt, its drop pickup and the carved pumpkin's pickup (`end_portal`), the enderman approach (`endermen`), and the defend's choices (`defend::foe_except`, `defend::pressing`): a shooter chosen at range only when seen; a near foe only when seen or already in reach (`STRIKE_REACH`) within hearing, struck where the bot stands, never walked to. Already sight-checked, left: the pearl hunt's provoke (`line_open`, eye to eye). Left as they are: the End crystals' `bow_targets` (open air; the shot's flight check stops on an unseen cell).
- **Own acts are known**: the bot's own kill's drops (the hunt's collect, within `DROP_RANGE` of where its prey died), the block it broke (`Dig::drop_entity`, within `DROP_RANGE` of the cell), the eye it threw (`eyes`): no sight asked, so a drop fallen into a sealed cell is still collected.
- **Safety reactions are exempt within hearing**: `seen::HEARING` 16 (the jar's `SoundEvent.getRange`, config/seen.toml `[entity] hearing`). A flee, a wall-off, a cover, a wait or a hold reacts to a mob it hears; none walks toward one.
- **Notes**: `Plan::note_unseen` writes "not in sight, never a target: <Kind> <id>" once per entity (every 20 ticks at most) at each picker.
- **Guards**: `crates/plan/tests/sight.rs`: a mob sealed in a cave unseen, on the surface or down an open shaft seen; each picker family refuses the sealed one and takes the seen one; the sweep of sealed caves round the bot with a mob of every picked kind, no picker returning one; the own drop fallen into a sealed cell still collected.

## A snapshot's seeded memory is untrusted until seen (gen-seeded, 2026-11-28)
- **The hole**: a race seeds a snapshot's memory at its first tick (`bot::run`). A snapshot from before gen-xray held sightings no source ever admitted: probe 46229738153 on race 46220689423 found six spawners 74 to 135 blocks off, deep in rock at y -19 to 31, held as known. Any planner reading memory could act on them: an X-ray inherited through the seed.
- **The rule** (`Memory::distrust_seeded`, main's option (c)): at seed, before the run's first checkpoint, every seeded sighting, fluid source and biome sign leaves the indexes for `untrusted`; no planner can act on one. A source of this run seeing the cell admits it (`record`, `record_source`, `record_sign`), and the fresh sighting is used.
- **Kept, as the bot's own acts**: chests it opened, and their cells; a lit portal its own walked trail passes within 3 of (`PORTAL_TRAIL_NEAR`: within 2 of the frame), with that frame's obsidian; the trail; the crystals it saw destroyed. Another bot's portal on the same server is untrusted until seen. Snapshots from before gen-xray have no trail, so none of their portals is trusted.
- **Notes**: "memory: seeded memory: N sightings, N sources, N signs untrusted until seen; N lit portals trusted …", the first 64 held cells ("memory: seeded sighting untrusted (<kind> at <cell>, not seen yet this run)"), each admitted ("memory: seeded sighting admitted (<kind> at <cell>)"), and at the close the count never seen.
- **Guards**: `crates/memory/tests/seeded.rs`, `crates/plan/tests/seeded_memory.rs` (a seeded spawner sealed in rock never found; another bot's lit portal through rock refused; the bot's own portal 60 off, out of sight, the way home).

## What would change it
Bridger's call only. The measure to watch is the given-up count in race case files: sites lost to hidden fluid are this decision's cost.

## See also
- [[hist-no-xray]] - the rule's history in the earlier bots.
