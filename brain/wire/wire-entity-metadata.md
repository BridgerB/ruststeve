---
title: Entity metadata
description: How set-entity-data is laid out, which serializer ids are which, why the serializer table's order is load-bearing, and how to skim metadata safely.
type: reference
tags: [wire, entities, metadata]
aliases: [set-entity-data, piglin metadata, aggressive flag, mob flags, entity data serializers, read-metadata, index 255, health index 9]
status: verified
lastUpdated: 2026-11-28
verifiedAgainst: clojurecraft@be85a92 steve@46c1264 ruststeve@b27b3358
sourceRefs:
  - "clojurecraft:src/clojurecraft/packet.clj#\"How the metadata values the bot steps over are written, by serializer id: the game's"
  - "clojurecraft:src/clojurecraft/packet.clj#(def metadata-end 255)"
  - "clojurecraft:src/clojurecraft/dodge.clj#The blaze's charge flag (metadata index 16) is set 1.4 to 3.5 s before its fireballs spawn, with no direction in it."
  - "clojurecraft:src/clojurecraft/packet.clj#\"An entity's metadata as {index value}: entries of [index u8][serializer varint][value] up to"
  - "steve:CLAUDE.md#typecraft entity-metadata ordering is load-bearing"
  - "ruststeve:crates/protocol/src/metadata.rs#fn a_thrown_potions_stack_reads_whole() {"
related:
  - "[[wire/_moc|Wire]]"
  - "[[wire-slots]]"
  - "[[cc-entities]]"
---

# Entity metadata

`set-entity-data` is a varint entity id followed by entries `[index u8][serializer varint][value]`, ended by index 255. The value's layout depends entirely on the serializer id.

## Key files
- clojurecraft `src/clojurecraft/packet.clj`: `metadata-readers`, `read-metadata`, `metadata-end`.

## How it works
- Serializer ids are the game's `EntityDataSerializers` **in registration order**: 0 byte, 1 int (varint), 2 long (varlong), 3 float, 4 string, 7 item stack (a slot), 8 boolean, 12 direction (varint), 15 optional block state (varint, 0 = none), 20 pose (varint). Those are the ones clojurecraft reads.
- `read-metadata` skims: it reads entries until index 255, and at the first serializer it has no reader for it stops and keeps what it has, as a frame's unread tail is ignored.
- Indices the bot uses: 0 shared flags (a bitfield: on fire, sneaking ...), 8 a dropped item's stack, 9 a living entity's health (a float), an enderman's 16 carried block and 17 creepy flag. Health is readable because everything before it (flags, air, pose, frozen ticks) is readable; only a custom name (index 2, a component) hides it.

## Gotchas
- **The serializer order is load-bearing.** One missing or extra entry shifts every later id. steve's `CLAUDE.md` records that one off entry in typecraft's index table desyncs the stream and drops the connection. A skim that stops at the first unknown serializer, as clojurecraft's does, cannot desync; a reader that guesses a width can.
- A blaze's "charging" state (its volley wind-up) is **not** the shared on-fire bit of index 0: clojurecraft reads it from the blaze's own metadata index 16, set 1.4 to 3.5 s before its fireballs spawn ([[mc-blaze]]). `CombatFrame.target_charging` ([[brain-events]]) must read that index, whatever the guide's wording.

## Limits
The full serializer list (components, particles, block positions, variants) is not here; clojurecraft never reads past them.

## Issue 16e
- Readers for COMPONENT and OPTIONAL_COMPONENT (network NBT, kept as plain text), ROTATIONS, BLOCK_POS, OPTIONAL_BLOCK_POS, OPTIONAL_LIVING_ENTITY_REFERENCE, BLOCK_STATE, OPTIONAL_UNSIGNED_INT, VILLAGER_DATA, the varint state enums (sniffer, armadillo, copper golem, weathering copper, humanoid arm), OPTIONAL_GLOBAL_POS, VECTOR3 and QUATERNION. Still unread on purpose: PARTICLE(S), RESOLVABLE_PROFILE and the mob variants held by registry or inline, whose widths were not confirmed.
- A stop is no longer silent: the list ends with `MetaValue::Unread(serializer)`, and coverage counts stops by serializer.

## Issue 77: ITEM_STACK stops were potions
- **The cause**: the coverage row's "entity data cut short at ITEM_STACK" had one cause: an item stack whose `potion_contents` the slot reader could not step over. The read of a stack that ends `Truncated` ends the entries with `Unread("ITEM_STACK")`.
- **The evidence**: `replay cuts` on CI (probe 46152583531) re-read the recordings and matched each lane's coverage exactly. In race 46140744043 lane 2, 131 ITEM_STACK stops were 131 stacks cut at `potion_contents`, mostly thrown splash potions. In race 46124595679 lane 0 they were 44, matching its coverage, and that lane also had 8 inventory slots (tipped arrows).
- **The fix**: `potion_contents` is now stepped over ([[wire-slots]]), and the test `a_thrown_potions_stack_reads_whole` uses a splash potion's real entity data.
- After the fix (probe 46154529546, re-read at 045a313a) those lanes show no ITEM_STACK stop. The same lanes stop at `PARTICLES` (581 and 177, the same before and after). That stop is on purpose and listed apart in the coverage row (`SKIPPED_SERIALIZERS`), not a `!!`.

## Issue 82: a piglin's state
- **The indices** come from 26.1.2's `defineId` order (javap, probe 46181340289). Entity has 0-7 and LivingEntity 8-14. Mob has 15 (`DATA_MOB_FLAGS_ID`, a byte; bit 4 is aggressive). AbstractPiglin has 16 (immune to zombification, a boolean). Piglin has 17 (baby), 18 (charging a crossbow) and 19 (dancing), all booleans. A brute is its own kind (`EntityKind::PiglinBrute`) and defines nothing more.
- **What the world reads**: `Entity::piglin` (a piglin or a brute); `Entity::baby` (a piglin's 17); `Entity::admiring` (a piglin with anything in its off hand, equipment slot 1: `PiglinAi` holds what it admires there and is otherwise empty-handed there); `Entity::aggressive` (a piglin's or brute's Mob flags bit 4).
- **Anger is not sent.** The piglin's `ANGRY_AT` is brain memory. What the server sends is its sign: `PiglinAi.updateActivity` calls `setAggressive(brain.hasMemoryValue(ATTACK_TARGET))` every tick, so bit 4 is set once it has picked a target. A piglin angry at someone out of its sight shows nothing.

## See also
- [[entities-and-inventory]] - ruststeve's skim (`protocol::metadata`): serializers looked up by name in the generated table, stopping at the first without a reader.
- [[datagen]] - ruststeve's serializer ids (`data::generated::metadata::ENTITY_DATA_SERIALIZERS`), read from `EntityDataSerializers` by the JNI probe, never hand-ordered.
- [[wire-slots]] - the item-stack serializer.
- [[cc-entities]] - what clojurecraft folds from these.
