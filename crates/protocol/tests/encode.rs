//! Issue 08a: the server model's bytes are a server's bytes. Every packet the model sends decodes
//! back to itself, and a column packs and decodes to the same states cell for cell.

use std::sync::Arc;

use proptest::prelude::*;
use protocol::chunk::{Column, Paletted, Section};
use protocol::{S2c, State, decode};

fn slot() -> impl Strategy<Value = protocol::slot::Slot> {
    prop_oneof![
        Just(protocol::slot::Slot::Empty),
        (0u32..1500, 1i32..65).prop_map(|(item, count)| protocol::slot::Slot::item(item, count)),
    ]
}

fn finite() -> impl Strategy<Value = f64> {
    -3.0e7..3.0e7f64
}

fn name() -> impl Strategy<Value = String> {
    "[a-z0-9_:]{1,16}"
}

fn sections(n: usize) -> impl Strategy<Value = Vec<Section>> {
    proptest::collection::vec(
        (
            // a few distinct states per section, sometimes one
            proptest::collection::vec(0u32..30_000, 1..6),
            proptest::collection::vec(any::<prop::sample::Index>(), 4096),
            0u32..64,
        )
            .prop_map(|(states, picks, biome)| {
                let cells: Vec<u32> = picks
                    .iter()
                    .map(|i| states[i.index(states.len())])
                    .collect();
                Section {
                    block_count: 0,
                    fluid_count: 0,
                    blocks: Paletted::pack(&cells, 4),
                    biomes: Paletted::Single(biome),
                }
            }),
        n..=n,
    )
}

/// Every packet the model sends, with arbitrary fields, and the state it is read in.
fn modelled() -> impl Strategy<Value = (State, S2c)> {
    prop_oneof![
        (any::<[u8; 16]>(), name())
            .prop_map(|(uuid, username)| (State::Login, S2c::LoginFinished { uuid, username })),
        Just((State::Configuration, S2c::SelectKnownPacks)),
        any::<i64>().prop_map(|id| (State::Configuration, S2c::ConfigKeepAlive { id })),
        Just((State::Configuration, S2c::FinishConfiguration)),
        (any::<i32>(), 2i32..32, 2i32..32, 0i32..4, name(), 0u8..4).prop_map(
            |(
                entity_id,
                view_distance,
                simulation_distance,
                dimension_type,
                dimension,
                game_type,
            )| (
                State::Play,
                S2c::Login {
                    entity_id,
                    view_distance,
                    simulation_distance,
                    dimension_type,
                    dimension,
                    game_type
                }
            )
        ),
        any::<i64>().prop_map(|id| (State::Play, S2c::KeepAlive { id })),
        (
            0i32..i32::MAX,
            finite(),
            finite(),
            finite(),
            -180.0f32..180.0,
            -90.0f32..90.0,
            0u32..32
        )
            .prop_map(|(teleport_id, x, y, z, yaw, pitch, flags)| (
                State::Play,
                S2c::PlayerPosition {
                    teleport_id,
                    x,
                    y,
                    z,
                    yaw,
                    pitch,
                    flags
                }
            )),
        (
            any::<i64>(),
            proptest::collection::vec((0i32..4, any::<i64>(), 0.0f32..1.0, 0.0f32..2.0), 0..3)
        )
            .prop_map(|(game_time, clocks)| (
                State::Play,
                S2c::SetTime {
                    game_time,
                    clocks: clocks
                        .into_iter()
                        .map(
                            |(clock, total_ticks, partial_tick, rate)| protocol::ClockUpdate {
                                clock,
                                total_ticks,
                                partial_tick,
                                rate,
                            }
                        )
                        .collect(),
                }
            )),
        (any::<i32>(), any::<i32>())
            .prop_map(|(x, z)| (State::Play, S2c::ForgetLevelChunk { x, z })),
        (
            -33_554_432i32..33_554_432,
            -2048i32..2048,
            -33_554_432i32..33_554_432,
            0u32..30_000
        )
            .prop_map(|(x, y, z, state)| (
                State::Play,
                S2c::BlockUpdate {
                    pos: (x, y, z),
                    state
                }
            )),
        (0.0f32..20.0, 0i32..20, 0.0f32..20.0).prop_map(|(health, food, saturation)| (
            State::Play,
            S2c::SetHealth {
                health,
                food,
                saturation
            }
        )),
        (0i32..1000).prop_map(|size| (State::Play, S2c::ChunkBatchFinished { size })),
        any::<i32>().prop_map(|sequence| (State::Play, S2c::BlockChangedAck { sequence })),
        (0i32..9).prop_map(|slot| (State::Play, S2c::SetHeldSlot { slot })),
        (any::<i32>(), any::<i32>(), 1i32..65).prop_map(|(item, collector, amount)| (
            State::Play,
            S2c::TakeItemEntity {
                item,
                collector,
                amount
            }
        )),
        (0i32..10).prop_map(|window| (State::Play, S2c::ContainerClose { window })),
        (0i32..3, any::<i32>(), 0i16..46, slot()).prop_map(|(window, state_id, slot, item)| (
            State::Play,
            S2c::ContainerSetSlot {
                window,
                state_id,
                slot,
                item
            }
        )),
        (0i32..41, slot())
            .prop_map(|(slot, item)| (State::Play, S2c::SetPlayerInventory { slot, item })),
        (
            0i32..3,
            any::<i32>(),
            proptest::collection::vec(slot(), 0..46),
            slot()
        )
            .prop_map(|(window, state_id, slots, carried)| (
                State::Play,
                S2c::ContainerSetContent {
                    window,
                    state_id,
                    slots,
                    carried: Some(carried)
                }
            )),
        (
            any::<i32>(),
            0i32..50,
            proptest::option::of(0i32..100_000),
            proptest::option::of(0i32..100_000)
        )
            .prop_map(|(entity_id, source_type, cause, direct)| (
                State::Play,
                S2c::DamageEvent {
                    entity_id,
                    source_type,
                    cause,
                    direct
                }
            )),
        (
            any::<i32>(),
            "death\\.attack\\.[a-z]{1,8}",
            "[a-z0-9_-]{1,16}",
            proptest::option::of("[a-z_]{1,12}")
        )
            .prop_map(|(player_id, key, victim, by)| {
                let text = match &by {
                    Some(b) => format!("{key} {victim} entity.minecraft.{b}"),
                    None => format!("{key} {victim}"),
                };
                (
                    State::Play,
                    S2c::PlayerCombatKill {
                        player_id,
                        death: protocol::nbt::Death {
                            text,
                            key: Some(key),
                            victim: Some(victim),
                            by,
                        },
                    },
                )
            }),
    ]
}

proptest! {
    #[test]
    fn every_modelled_packet_decodes_to_itself((state, p) in modelled()) {
        let (id, body) = p.encode().unwrap();
        prop_assert_eq!(decode(state, id, &body).unwrap(), p);
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(16))]
    #[test]
    fn a_chunk_column_decodes_to_itself(x in -1000i32..1000, z in -1000i32..1000, secs in sections(24)) {
        let column = Arc::new(Column { min_y: -64, sections: secs });
        let p = S2c::LevelChunkWithLight { x, z, column };
        let (id, body) = p.encode().unwrap();
        prop_assert_eq!(decode(State::Play, id, &body).unwrap(), p);
    }
}

#[test]
fn a_packed_container_reads_back_every_cell() {
    let cells: Vec<u32> = (0..4096u32)
        .map(|i| [1, 9, 33, 7000, 2][(i % 5) as usize])
        .collect();
    let p = Paletted::pack(&cells, 4);
    for (i, want) in cells.iter().enumerate() {
        assert_eq!(p.get(i), Some(*want));
    }
    assert_eq!(Paletted::pack(&[5; 4096], 4), Paletted::Single(5));
}

#[test]
fn a_click_predicts_nothing() {
    let (id, body) = protocol::C2s::ContainerClick {
        window: 0,
        state_id: 7,
        slot: 36,
        button: 0,
        mode: 0,
    }
    .encode()
    .unwrap();
    assert_eq!(
        id,
        data::generated::packets::PlayServerbound::ContainerClick.id()
    );
    // window 0, state id 7, slot 36 (i16), button 0, mode 0, no changed slots, an empty cursor.
    assert_eq!(body, [0, 7, 0, 36, 0, 0, 0, 0]);
}

#[test]
fn the_keys_held_are_one_byte_of_flags() {
    use protocol::packets::{INPUT_FORWARD, INPUT_JUMP, INPUT_SHIFT, INPUT_SPRINT};
    // The game's `Input` record: forward 1, jump 16, shift 32, sprint 64, in one byte.
    assert_eq!(
        (INPUT_FORWARD, INPUT_JUMP, INPUT_SHIFT, INPUT_SPRINT),
        (0x01, 0x10, 0x20, 0x40)
    );
    let p = protocol::C2s::PlayerInput {
        flags: INPUT_FORWARD | INPUT_SHIFT,
    };
    assert_eq!(p.state(), State::Play);
    let (id, body) = p.encode().unwrap();
    // `player_input` is serverbound play packet 43 (0x2b) in 26.1.2's packet report.
    assert_eq!(id, 43);
    assert_eq!(
        id,
        data::generated::packets::PlayServerbound::PlayerInput.id()
    );
    assert_eq!(body, [0x21]);
    let (_, none) = protocol::C2s::PlayerInput { flags: 0 }.encode().unwrap();
    assert_eq!(none, [0]);
}

#[test]
fn a_boat_moves_and_paddles_by_its_own_packets() {
    let p = protocol::C2s::PaddleBoat {
        left: true,
        right: false,
    };
    assert_eq!(p.state(), State::Play);
    // Serverbound play packet 35 in 26.1.2's packet report.
    assert_eq!(p.encode().unwrap(), (35, vec![1, 0]));
    let (id, body) = protocol::C2s::MoveVehicle {
        x: 1.0,
        y: 2.0,
        z: 3.0,
        yaw: 90.0,
        pitch: 0.0,
        on_ground: true,
    }
    .encode()
    .unwrap();
    // Serverbound play packet 34: three doubles, two floats, a bool.
    assert_eq!(id, 34);
    assert_eq!(body.len(), 33);
    assert_eq!(body[..8], 1.0f64.to_be_bytes());
    assert_eq!(body[24..28], 90.0f32.to_be_bytes());
    assert_eq!(body[32], 1);
}

#[test]
fn a_player_command_is_entity_action_and_data() {
    use protocol::{C2s, PlayerCommandAction};
    let p = C2s::PlayerCommand {
        entity: 300,
        action: PlayerCommandAction::StartSprinting,
        data: 0,
    };
    assert_eq!(p.state(), State::Play);
    assert_eq!(State::Play.after_send(&p), State::Play);
    let (id, body) = p.encode().unwrap();
    // `player_command` is serverbound play packet 42 (0x2a) in 26.1.2's packet report.
    assert_eq!(id, 42);
    assert_eq!(
        id,
        data::generated::packets::PlayServerbound::PlayerCommand.id()
    );
    // Three varints: 300 is two bytes (0xac 0x02), START_SPRINTING 1, data 0.
    assert_eq!(body, [0xac, 0x02, 1, 0]);
    let (_, stop) = C2s::PlayerCommand {
        entity: 1,
        action: PlayerCommandAction::StopSprinting,
        data: 0,
    }
    .encode()
    .unwrap();
    assert_eq!(stop, [1, 2, 0]);
}

/// Every operation of an attribute's modifiers counts: sprinting is a multiply_total.
#[test]
fn attribute_modifiers_fold_by_operation() {
    let mut w = protocol::Writer::new();
    w.varint(7); // entity
    w.varint(1); // one attribute
    w.varint(3); // its id
    w.f64(0.1); // base: the player's movement_speed
    w.varint(3); // three modifiers
    for (name, amount, op) in [
        ("a", 0.02, 0),
        ("b", 0.5, 1),
        ("minecraft:sprinting", 0.3, 2),
    ] {
        w.string(name).unwrap();
        w.f64(amount);
        w.varint(op);
    }
    let id = data::generated::packets::PlayClientbound::UpdateAttributes.id();
    let S2c::UpdateAttributes { id: 7, attributes } =
        protocol::decode(State::Play, id, &w.buf).unwrap()
    else {
        panic!("not update_attributes");
    };
    let a = attributes[0];
    assert_eq!((a.add, a.multiply_base, a.multiply_total), (0.02, 0.5, 1.3));
    // (0.1 + 0.02) * (1 + 0.5) * 1.3
    assert!((a.value() - 0.234).abs() < 1e-12);
    // Walking speed with the sprint modifier alone: 0.13.
    assert!(
        (protocol::Attribute {
            add: 0.0,
            multiply_base: 0.0,
            ..a
        }
        .value()
            - 0.13)
            .abs()
            < 1e-12
    );
}

#[test]
fn a_dig_carries_its_sequence() {
    let (_, body) = protocol::C2s::PlayerAction {
        status: 2,
        pos: (1, 64, -1),
        face: 1,
        sequence: 5,
    }
    .encode()
    .unwrap();
    assert_eq!(body[0], 2);
    assert_eq!(*body.last().unwrap(), 5);
    assert_eq!(body.len(), 1 + 8 + 1 + 1);
}

#[test]
fn lpvec3_round_trips_within_its_precision() {
    for v in [
        [0.0, 0.0, 0.0],
        [0.4, 0.36, -0.4],
        [-2.5, 0.0, 7.25],
        [0.0001, -0.0001, 0.0],
    ] {
        let mut w = protocol::bytes::Writer::new();
        w.lpvec3(v);
        let mut r = protocol::bytes::Reader::new(&w.buf);
        let back = r.lpvec3().unwrap();
        let scale = v
            .iter()
            .fold(0.0_f64, |m, x| m.max(x.abs()))
            .ceil()
            .max(1.0);
        for i in 0..3 {
            assert!(
                (back[i] - v[i]).abs() <= scale / 16000.0 + 1e-4,
                "{v:?} -> {back:?}"
            );
        }
    }
}

/// Issue 19b: `add_entity` carries the entity's velocity at spawn (a thrown eye's first motion),
/// read back within the LpVec3's precision; a still mob's is the zero vector.
#[test]
fn add_entity_carries_its_spawn_velocity() {
    for v in [[0.0, 0.0, 0.0], [0.3, 0.2, -0.45]] {
        let p = S2c::AddEntity {
            id: 9,
            uuid: [1; 16],
            kind: 40,
            x: 10.5,
            y: 70.0,
            z: -3.5,
            velocity: v,
        };
        let (id, body) = p.encode().unwrap();
        let S2c::AddEntity { velocity, x, .. } = decode(State::Play, id, &body).unwrap() else {
            panic!("not add_entity");
        };
        assert_eq!(x, 10.5);
        for i in 0..3 {
            assert!((velocity[i] - v[i]).abs() < 1e-3, "{v:?} -> {velocity:?}");
        }
    }
}

// >>> barter (82)
/// Issue 82: a right-click on an entity is 26.1.2's `ServerboundInteractPacket` (javap, probe
/// 46181340289): entity id, hand, the hit point as an LpVec3, the sneak flag; packet id 26.
#[test]
fn an_interact_carries_its_entity_hand_point_and_sneak() {
    let (id, body) = protocol::C2s::Interact {
        entity: 300,
        hand: 0,
        location: [0.0, 1.0, 0.0],
        sneak: false,
    }
    .encode()
    .unwrap();
    assert_eq!(id, 26);
    let mut r = protocol::bytes::Reader::new(&body);
    assert_eq!(r.varint().unwrap(), 300);
    assert_eq!(r.varint().unwrap(), 0);
    let at = r.lpvec3().unwrap();
    assert!(
        (at[1] - 1.0).abs() < 1e-3 && at[0].abs() < 1e-3 && at[2].abs() < 1e-3,
        "{at:?}"
    );
    assert!(!r.bool().unwrap());
    assert_eq!(r.remaining(), 0);
}

/// Issue 82: one held item dropped is `player_action` status 4 (`DROP_ITEM`, the action enum's
/// ordinal in 26.1.2; the server's `drop(false)` takes one from the selected slot), its block
/// position and face unread.
#[test]
fn a_drop_of_one_is_player_action_four() {
    let (_, body) = protocol::C2s::PlayerAction {
        status: 4,
        pos: (0, 0, 0),
        face: 0,
        sequence: 0,
    }
    .encode()
    .unwrap();
    assert_eq!(body, vec![4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
}
// <<< barter
