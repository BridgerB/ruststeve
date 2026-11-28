---
title: Strict no X-ray
description: Bridger's decision (2026-11-15) that ruststeve never reads an unexposed cell, not even to refuse a site or a dig - danger hidden in rock is met when a dig exposes it.
type: decision
tags: [decision, xray, perception, memory]
aliases: [strict no X-ray, no danger reads, unexposed lava, refusal-only reads]
status: verified
lastUpdated: 2026-11-28
verifiedAgainst: ruststeve@201dfcf
sourceRefs:
  - "ruststeve:crates/plan/src/seen.rs#pub fn joined(w: &World, from: &[Cell]) -> bool {"
  - "ruststeve:crates/plan/src/seen.rs#pub fn sky(w: &World, c: Cell) -> bool {"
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
- Memory: sightings and fluid pools are made only by `Seen::check` and `SeenSource::check` ([[memory-sightings]]).
- The cast's site choice and block count read a cell through `seen`, which returns nothing for a cell inside rock; such a cell counts as rock ([[portal-cast]]).
- Lava hidden behind a frame hole is met when a dig exposes it: the cast sees lava in its room and gives the site up.
- The End's layout is fixed by the seed (the spikes, the arrival platform, the fountain): steering by it through config geography (`config/end.toml`) is allowed, each number commented with where it came from (Bridger, issue 20). The blocks themselves are still acted on only when seen exposed; the crystals and the dragon are entities the server sends.

## "Exposed" means seen (gen-xray, 2026-11-28)
- **The gap**: "a loaded, see-through neighbour" read from chunk data counted the air inside a pocket sealed in rock as seen, because that air is open to its own neighbours. A sealed cave's air was "seen", and an ore whose only open face was that air was exposed to every mine row (`exposed_near`, `cast::seen`). Found by the director while reviewing the iron search's cave seek (generality item B), whose first version read cave-shaped air the same way.
- **The rule now** (`plan::seen`): an open face counts only when its open cell is joined to the bot's eye through open cells (no full block), searched best-first toward the eye's and feet's cells, at most `seen::BUDGET` (512) cells. A search that runs out answers "unseen", so a cost cut can only make the bot see less. `cast::seen` calls `seen::seen`; `exposed_near` calls `exposed_near_seen`, which searches at most `seen::SEARCHES` (24) blocks' faces a call and returns the refused blocks; `Plan::mine` notes each once ("… refused (its open face is unseen air (not joined to the eye, not open to the sky))").
- **The sky** (the same day, CI 46173188753): an open cell open to the sky (every cell over it open, to the top of its loaded column, `seen::sky`) is seen too, joined to the eye or not. It is the world's surface, seen as the bot walks it, never air sealed in rock. Without it a bot shut in its own bunker under the End's floor saw none of the floor it had walked: `spikes::ground` and `spike_for` read nothing, every approach to the crystals went, and five `spikes` tests failed (the dig-out, the strike from a walled stand, the stair floor). Only the face's own open cell is asked, never a cell the search reaches, so a cave or a side pocket off an open shaft stays unseen until it is joined to the eye. The Nether has no sky (its bedrock roof), so there the eye rule alone holds.
- **"Joined" is not line of sight**: a face round a corner of the bot's own tunnel or cave counts (the bot could look there). A pocket sealed in rock never does.
- **Guards**: `crates/plan/tests/seen.rs` (a sealed pocket's ore and air unseen; opened, seen; round a corner, seen; a sealed cave past the budget still unseen; ground open to the sky seen from a sealed pocket, a side pocket off an open shaft not) and `crates/bot/tests/seen_faces.rs` (the whole planner closed loop against the model with sealed caves whose walls hold iron; no target and no `exposed_near` ore may touch them until opened; at least one refusal noted).
- **Not yet covered**: memory's sightings (`Seen::check`, `SeenSource::check`) keep the neighbour rule; a log, table or pool in a sealed pocket would still be recorded. crates/memory is not this item's.

## What would change it
Bridger's call only. The measure to watch is the given-up count in race case files: sites lost to hidden fluid are this decision's cost.

## See also
- [[hist-no-xray]] - the rule's history in the earlier bots.
