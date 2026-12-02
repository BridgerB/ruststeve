---
title: Entities and the inventory
description: How the world folds entities (adds, moves, syncs, teleports, metadata, removals) and window 0, the player's inventory (content, slot and player-inventory packets, menu slots, truncated slots); what is counted rather than invented.
type: reference
tags: [world, entities, metadata, inventory, slots]
aliases: [seen_vel, seen velocity, kills, struck, air, on fire, uses_finished, Entity, entities map, Inventory, window 0, menu slots, set_player_inventory, MetaValue, Slot, truncated slot, health index 9]
status: verified
lastUpdated: 2026-12-02
verifiedAgainst: ruststeve@e49ef40d clojurecraft@be85a92
sourceRefs:
  - "ruststeve:crates/world/src/lib.rs#pub fn item(&self) -> Option<(ItemKind, i32)> {"
  - "ruststeve:crates/world/src/lib.rs#pub fn admiring(&self) -> bool {"
  - "ruststeve:crates/world/src/lib.rs#pub fn seen_vel_now(&self, now: u64) -> Option<[f64; 3]> {"
  - "ruststeve:crates/world/tests/seen_vel.rs#fn a_walk_at_4_blocks_a_second_is_seen_as_0_2_a_tick() {"
  - "ruststeve:crates/world/src/lib.rs#pub struct Pickup {"
  - "ruststeve:crates/world/src/lib.rs#fn fold_chest(&mut self) {"
  - "ruststeve:crates/world/tests/acts.rs#fn holding_and_pickups() {"
  - "ruststeve:crates/world/src/lib.rs#pub struct Bobber {"
  - "ruststeve:crates/world/src/lib.rs#pub fn own_bobber(&self) -> Option<(i32, &Entity)> {"
  - "ruststeve:crates/world/tests/food.rs#fn the_bots_bobber_bites_and_hooks() {"
  - "ruststeve:crates/world/src/lib.rs#pub fn menu_slot(index: i32) -> Option<i16> {"
  - "ruststeve:crates/world/src/lib.rs#fn place_entity(&mut self, id: i32, [x, y, z]: [f64; 3], flags: u32, sync: bool) {"
  - "ruststeve:crates/protocol/src/metadata.rs#pub fn read_metadata(r: &mut Reader<'_>) -> Result<Vec<(u8, MetaValue)>, ParseError> {"
  - "ruststeve:crates/protocol/src/slot.rs#pub fn read_slot(r: &mut Reader<'_>) -> Result<Slot, ParseError> {"
  - "clojurecraft:src/clojurecraft/packet.clj#defn read-slot"
  - "clojurecraft:src/clojurecraft/packet.clj#[:play :s2c :move-entity-pos] [[:entity-id :varint] [:dx :i16] [:dy :i16] [:dz :i16]"
related:
  - "[[ruststeve/design/_moc|Design]]"
  - "[[world-value]]"
  - "[[wire-entity-metadata]]"
  - "[[wire-slots]]"
  - "[[chests]]"
---

# Entities and the inventory

## Entities
- `World::entities: BTreeMap<i32, Entity>`: one entry per id by construction, never the player's own id. `Entity { kind, pos, metadata, first_seen, last_seen }`, times in server ticks.
- `add_entity` inserts (id, uuid, type, position, and since issue 19b its velocity at spawn, an LpVec3, kept as `spawn_velocity` apart from `velocity` so the fireball readers still take `velocity` as sent since; the rotations and data are an ignored tail), `remove_entities` drops, `move_entity_pos` and `move_entity_pos_rot` add deltas of 1/4096 block, `entity_position_sync` sets the position, `teleport_entity` sets it with relative flags as `player_position`'s. A move or data for an id the world does not hold is counted in `unknown_entity_updates`, never invented.
- `set_entity_data` merges skimmed metadata ([[wire-entity-metadata]]); `Entity::health` reads index 9, `flags` index 0.
- Non-finite coordinates are a `ParseError` at the boundary, and the fold ignores any that a built packet slips in.
- A change of dimension drops every entity.

## The inventory (window 0)
- `World::inventory: Inventory { slots: BTreeMap<menu slot, (ItemKind, count)>, state_id, carried, truncated }`: only slots holding at least one item are present, so no count is ever zero or negative.
- `container_set_content` (window 0) replaces it, `container_set_slot` sets one menu slot, `set_player_inventory` sets one by inventory index, mapped by `Inventory::menu_slot`: 0-8 → 36-44, 9-35 stay, 36-39 armour (feet to head) → 8-5, 40 → 45.
- Since issue 10a: `held` (the hotbar slot, set by `Act::Hold` and by the server's `set_held_slot`), `click` (the one pending click, cleared when window 0's state id moves, [[wire-container-click]]) with `clicks_sent`/`clicks_answered`, and `pickups`: the bot's own `take_item_entity`s (item entity, amount, tick), a ring of recent ones. `Entity::item` reads an item entity's stack at metadata index 8. `container_close` from the server drops the pending click. `set_cursor_item` (10b) sets the cursor; a click empties it first ([[wire-container-click]]). `window` (11a): a window besides the inventory, its last 36 slots mirrored into window 0's view ([[table-window]]). Since issue 77 a window also records the block it was opened from (`Window::block`, taken from the last `Act::UseOn` via `World::used_on`). A chest's window (`generic_9x3`/`generic_9x6`) passes its own slots to memory's chest record on every content and slot packet (`fold_chest`, [[chests]]).
- Slots read the components clojurecraft reads (`max_stack_size`, `max_damage`, `damage`, `repair_cost`, `unbreakable`); any other ends the frame as `Slot::Truncated` (the item and count still right) and is counted in `truncated` ([[wire-slots]]).

- An `end_crystal` removed is held in `crystals_removed` for `CRYSTAL_BLAST_TICKS` (20): an `explode` within `CRYSTAL_BLAST_NEAR` (1.0) of it, before or after (the server removes, then explodes: `EndCrystal.hurtServer`), is its destruction, recorded in memory against the spike within `CRYSTAL_SPIKE_NEAR` (2.0). A removal with no blast is an untracking, never a destruction (issue 20 part 2). A spike seen with no crystal for `CRYSTAL_ABSENT_TICKS` (400) running, the bot within 60 of the fountain and its column loaded (`crystals_absent`), is recorded gone too: a resume's re-send ends within about 80 ticks.

## Tests
`crates/world/tests/acts.rs`: digs count their sequence and acks raise it; a click waits for the window to move; holding and pickups. `crates/world/tests/properties.rs`: any sequence of adds, moves, syncs, teleports, data, removals, inventory packets, chunks and block updates folds without panic; no entity holds the player's id; every position is finite; every count is at least 1.

## Death and hits
- `World::death`: the server's death message for the bot's own id (`player_combat_kill`, [[wire-nbt-text]]); the race ends the run there.
- `World::hits`: `damage_event`s naming the bot, the damage type by name and the cause and direct entities by kind when the world holds them; kept for a minute of server ticks (`HITS_KEPT_TICKS`), the window a case file reports.

## Air, fire, food and kills (issue 12a)
- The bot's own `set_entity_data`: index 1 is the air supply (`Player.air`), index 0 bit 0 burning (`on_fire`) and bit 0x08 sprinting (`Player.sprinting`, the server's word on the sprint we reported, issue 56); `set_health` carries food and saturation.
- `set_entity_motion` (an `LpVec3`) sets the body's velocity: the server's knockback.
- `entity_event` 9 for the bot counts a finished use (`uses_finished`); 3 marks an entity dead, and counts a kill when the bot had struck it (`Act::Attack` sets `struck`). Deaths in view the bot did not cause are not kills.

## Limits
- A live session so far ran with an empty inventory (a fresh player); inventory folding is shown by the tests.

## Issue 16e: what the world keeps that it used to drop
- **Wear**: `Inventory.wear` holds each slot's `damage`/`max_damage` from its components, and `Inventory::uses_left(slot)` is max damage (the component, else `item_props::max_damage`) less damage; `None` for an item that does not wear. A pickaxe wearing out was invisible to the planner before (blaze wall 7). `Inventory.truncated_by` counts slots cut short by the component that stopped them.
- **Potions** (issue 85): `Inventory.potions` holds the potion each slot's stack names (a `minecraft:potion` registry id; `Inventory::potion_at(slot)` gives its name), `Inventory.carried_potion` the cursor's, and `Window.potions` an open window's slots' (a brewing stand's bottles). A water bottle, an awkward and a fire resistance potion are all `Potion`; only this tells them apart.
- **Entities** keep their `uuid`, the `velocity` the server last set (a fireball's heading), the newest 4 entity-event `statuses`, and the newest 4 damage events on them (`hurts`: type, and whether the bot dealt it). A real server sends no hurt animation for a mob, so a damage event naming the bot is how a swing is known to land.
- **Seen velocity** (issue 76, the bow's lead): `Entity::seen_vel` is blocks a server tick, over the position samples of the last `SEEN_VEL_WINDOW_INTERVALS` (3) intervals of the kind (`seen_track`, oldest first; `update_interval` is `EntityType.updateInterval`, 3 for most mobs, from the generated table), counted in `World::ticks` (the server's own clock steps only at `set_time`, 20 at a time). A move is a sample, and so is an `entity_position_sync` (the server sends one on an on-ground change, `ServerEntity.sendChanges`, probe 46172939137); a `teleport_entity` starts the history again (the server sends it only to riders, `Entity.sendTeleportTransitionToRidingPlayers`), as does a speed over `SEEN_VEL_MAX` (4 b/tick, over a fall's 3.92). When every gap in the window is near a whole interval (moves on the cadence) the span is rounded to whole intervals, so a packet a tick late or early costs nothing; a stream with shorter gaps (a move a tick: `needsSync`, dirty data) takes the span as it is. `seen_vel_at` is the tick it was taken (its age). `Entity::seen_vel_now(now)` is zero once no move has come for 2 intervals (no move is sent for a position that did not change). A shooter leads from `pos + vel * (age + 1)`: the sample's age, and the tick the release goes out before the look.
- **Entity data cut short** ends the packet's entries with `MetaValue::Unread(serializer)`; the world counts it in `metadata_unread` and keeps the value the entry would have replaced. Since issue 20b a `PARTICLE` entry of an area effect cloud reads whole (`MetaValue::Particle`: `dragon_breath` with its power, `entity_effect` with its colour), so the dragon's breath and fireball clouds are not cut short; any other particle kind still stops the read.
- **What a mob shows**: `head_yaw` (`rotate_head`; `Entity::faces(target, degrees)` asks whether the head points at a position, yaw 0 toward +z, 90 toward -x), `equipment` by slot (`set_equipment`: 0 main hand, 1 off hand, 2-5 feet to head), `swung_at` (`animate` 0, the main-hand swing's tick), `power` (`projectile_power`, a fireball's), `passengers`, and `effects` and `attributes` by name (an attribute is the game's value from its base and every modifier, `protocol::Attribute::value`: the adds, then the base-multipliers, then each total-multiplier, so sprinting's multiply_total 0.3 on `movement_speed` shows; issue 56). `Entity::blaze_charged` reads a blaze's metadata index 16, bit 0.
- **A body's yaw** (issue 20g): `Entity::yaw` is set by `move_entity_rot`, `move_entity_pos_rot` (`S2c::MoveEntity::yaw`, a 1/256-turn byte) and `teleport_entity` (relative under flag bit 3); `None` until one comes (`add_entity` and `entity_position_sync` are not read for it yet). The perched dragon's facing comes from it (`plan::dragon`).
- **The bot's own**: `Player.effects` (amplifier and the server tick it ends; a duration of -1 never ends), `attributes`, `in_combat`, `experience`; `World::hurt_from` is its last hurt flash (tick and the yaw the blow came from).

## Issue 82: piglins
- `Entity::piglin`, `baby`, `admiring` and `aggressive` read a piglin's state from its metadata and off hand ([[wire-entity-metadata]] has the indices). The barter plan needs them so it never trades with a brute, a baby or an angry piglin, or with one already admiring. A brute is `EntityKind::PiglinBrute`.
- The thrown trade arrives as ordinary item entities (`Entity::item`, index 8), like a pearl's drop.
- `World::drops_sent` and `interacts_sent` count `Act::DropOne` and `Act::Interact` ([[wire-actions]]).
- `World::item_takes` keeps every `take_item_entity` of the last minute, whoever the collector is: (tick, item entity, collector). A piglin taking back what it threw shows there; `pickups` stays the bot's own.
## Issue 78: the bobber, the rod and love
- **A fishing bobber** comes as `S2c::AddFishingHook` (a `fishing_bobber`'s `add_entity`, read to its end): the world adds it as any entity and sets `Entity::bobber` to `Bobber { owner, hooked, biting }`, the owner from the packet's data (the angler's entity id, `FishingHook.getAddEntityPacket`; the hook's own id when it has none, read as no owner). Its `set_entity_data` then reads `hooked` at index 8 (`DATA_HOOKED_ENTITY`, an int sent as id + 1, 0 for none) and `biting` at 9 (`DATA_BITING`, a boolean), the two after `Entity`'s eight, `Projectile` defining none (probe 46204458717, the jar's static initialisers). `World::own_bobber` is the bobber whose owner is the player.
- **The rod** is `Act::UseItem`, one press, never held (`FishingRodItem.use`: a cast with no hook out, a retrieve of the one out). With a rod in the main hand the world records the use (`World::last_rod`: `RodUse { at_tick, reeled }`) and counts `rod_casts` and `rod_reels`; `World::reeled(id)` says that bobber's reel has gone, so a second use before the server's removal comes back does not cast again.
- **Love**: entity event 18 (`EVENT_LOVE`, `Animal.setInLove`'s hearts) on a creature (the generated mob table's `Creature` category) sets `Entity::in_love_until` to the server tick plus `LOVE_TICKS` (600, `inLove`); `World::in_love` asks it. The server sends 18 for a parent just after a birth too (`spawnChildFromBreeding`, after `resetLove`), so a pair that has just bred reads in love; the hearts are the client's own particles, no particle packet comes. Breeding itself (an `interact` with the food) waits for #82's packet.
- Crop ages are `World::crop_age` ([[world-value]]). Tests: `crates/world/tests/food.rs`, `crates/protocol/tests/food.rs`.

## See also
- [[world-value]] - the world these live in.
- [[memory-sightings]] - the other half of 04b.
