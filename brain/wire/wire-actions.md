---
title: Acting on the world
description: The client packets that dig, place, use items and attack in 775, their fields and enum values, and the attack-packet trap that dealt zero damage.
type: reference
tags: [wire, actions, attack, dig, use-item]
aliases: [use_item, release use, LpVec3, set_entity_motion, attack packet, interact, player-action, use-item, use-item-on, swing, 0x01, melee does nothing]
status: verified
lastUpdated: 2026-12-02
verifiedAgainst: clojurecraft@be85a92 ruststeve-v1@9e1567f ruststeve@5b49ec3
sourceRefs:
  - "ruststeve:crates/world/src/lib.rs#pub enum Act {"
  - "ruststeve:crates/protocol/tests/encode.rs#fn a_dig_carries_its_sequence() {"
  - "ruststeve:crates/protocol/tests/encode.rs#fn a_player_command_is_entity_action_and_data() {"
  - "clojurecraft:src/clojurecraft/packet.clj#;; an attack on an entity, its id alone: 775 split attacking out of interact, which is a"
  - "clojurecraft:src/clojurecraft/packet.clj#[:play :c2s :player-action] [[:status :varint] [:pos :position] [:face :i8] [:sequence :varint]]"
  - "clojurecraft:src/clojurecraft/packet.clj#;; right-click with the held item, aimed by look: a bucket fills or pours here, not through"
  - "ruststeve-v1:src/bot/mod.rs#// Sync our current position+look to the server BEFORE attacking. send_position otherwise"
related:
  - "[[wire/_moc|Wire]]"
  - "[[wire-packets-as-data]]"
  - "[[mc-blaze]]"
---

# Acting on the world

Everything the bot does to the world is one of a few client packets. Several carry a **sequence** number the server acknowledges with `block-changed-ack`.

## Key files
- clojurecraft `src/clojurecraft/packet.clj`: the play c2s specs and `values`.
- ruststeve v1 `src/bot/mod.rs`: `attack`.
- ruststeve `crates/world/src/lib.rs`: `Act` (`Dig { step, pos, face }`, `Hold`, `Click`, `CloseWindow`, `Swing`, `Resync`, `UseOn`, `Attack`, `UseItem`, `ReleaseUse`, `Respawn`, `UseOffHand`: `use_item` with hand 1, a shield raised until `ReleaseUse`) is an input event; the world turns it into the packet, counting the dig sequence (`sequence_sent`) and folding `block_changed_ack` into `sequence_acked` (the highest seen). Live on a local server (2026-11-12): START then FINISH 3 s later on a grass block drew the block update to air, `block_changed_ack 2` and the pickup into hotbar slot 36.

## How it works

| Packet | Fields | Use |
|---|---|---|
| `player-action` | status (varint), position, face (i8), sequence | dig: status 0 start, 1 abort, 2 finish; 5 release the use key (lower a shield) |
| `use-item-on` | hand, position, face, cursor x/y/z (f32), inside-block, world-border-hit, sequence | right-click a block face: place the held block or open a container |
| `use-item` | hand, sequence, yaw, pitch | right-click aimed by look: a bucket fills or pours here, not through `use-item-on` |
| `attack` | entity id (varint) | melee |
| `swing` | hand | arm animation |
| `set-carried-item` | slot (i16) | select a hotbar slot |
| `client-command` | action (0 respawn) | respawn after death |
| `player-input` | flags (one byte: forward 1, backward 2, left 4, right 8, jump 16, shift 32, sprint 64) | the keys held, sent when they change; the only way a server learns of a sneak since 1.21.2 (`player-command` no longer carries it) |
| `player-command` | entity id (varint), action (varint: 0 stop sleeping, 1 start sprinting, 2 stop sprinting, 3/4 start/stop riding jump, 5 open inventory, 6 start fall flying), data (varint, 0) | issue 56: the sprint's start and stop, the only way the server sets the sprint flag and speed modifier (ids from `ServerboundPlayerCommandPacket$Action` by javap, probe 46115273200); issue 79: 0 stop sleeping as `Act::LeaveBed`, a bot up from a bed when the night will not pass ([[beds]]) |

Faces: down 0, up 1, north 2, south 3, west 4, east 5. Hands: main 0, off 1. ruststeve sends `use-item-on` as `Act::UseOn` (issue 11a, [[placing]]).

## Issue 12a in ruststeve
- `C2s::Attack { entity }` is 775's own packet; `C2s::UseItem { hand, sequence, yaw, pitch }` starts eating (the world's `Act::UseItem` bumps the sequence and sends the look: the controls' yaw, and their pitch when set, a bucket aimed, else the server's last); `Act::ReleaseUse` is `player_action` status 5.
- `Act::Respawn` sends `client-command` 0 (`C2s::ClientCommand`), clears the death and drops the body until the server's next position.
- Attacking an item, an experience orb or an arrow gets the client kicked (`invalid_entity_attacked`): strike only living mobs (found by the parity table, a cow's orb).
- `set_entity_motion` is an `LpVec3`: a zero first byte means zero; else 48 bits, the scale in the low 2 bits, a continuation flag at bit 2, the three 15-bit components at 3, 18 and 33 (`protocol::bytes`).

## Gotchas
- **In 775 melee is the dedicated `attack` packet, entity id only.** `interact` became right-click only and requires a trailing hand field. ruststeve v1's "melee deals zero damage" wall was an interact with mouse 1: it decoded and did nothing; without the hand field it got the bot kicked.
- v1 also had to send its position and look *before* the attack, or the server judged reach and angle against a stale pose, and to pace swings by wall clock ([[hist-v1-load-bearing-fixes]]).
- A dig FINISH sent too early aborts the break; the timing rule is in [[mc-dig-timing]].

## See also
- [[mc-dig-timing]] - when to send FINISH.
- [[wire-container-click]] - acting inside windows.
