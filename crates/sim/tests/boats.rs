//! Issue 73: the server's side of a boat, as the 26.1.2 jar has it (config/boat.toml,
//! crates/sim/src/boat.rs): boarding, the vehicle move judge, leaving and the break.

use data::{BlockKind, EntityKind, ItemKind};
use physics::boat::{self, Boat, Keys};
use physics::{Fluid, FluidKind};
use protocol::{C2s, S2c, decode};
use sim::{Config, In, Sim, Wire, flat_world};

const CONFIG: Config = Config {
    view_distance: 2,
    simulation_distance: 2,
    peaceful: true,
};

const FORWARD: Keys = Keys {
    left: false,
    right: false,
    forward: true,
    back: false,
};

fn packets(out: Vec<Wire>) -> Vec<S2c> {
    out.iter()
        .filter_map(|w| decode(w.state, w.id, &w.body).ok())
        .collect()
}

fn send(sim: &mut Sim, p: C2s) -> Vec<S2c> {
    packets(sim.step(&In::Packet(p)).unwrap())
}

fn tick(sim: &mut Sim) -> Vec<S2c> {
    packets(sim.step(&In::Tick).unwrap())
}

/// A pool 7 wide from z -3 to 40, its surface in y 63, in the flat world's grass; the player
/// joined at (0.5, 64, -4.5) on the bank, a boat afloat at z 0.5.
fn pool() -> (Sim, i32) {
    let mut world = flat_world(4, 63).unwrap();
    let water = BlockKind::Water.info().unwrap().default_state;
    for x in -3..=3 {
        for z in -3..=40 {
            for y in 61..=63 {
                world.set_block(x, y, z, water).unwrap();
            }
        }
    }
    world.spawn = [0.5, 64.0, -3.5];
    let mut sim = Sim::new(CONFIG, world).seeded(3);
    for p in protocol::session::opening(775, "model", 0, "rs-test") {
        send(&mut sim, p);
    }
    send(&mut sim, C2s::LoginAcknowledged);
    send(&mut sim, C2s::SelectKnownPacks);
    let id = sim.summon_boat(EntityKind::OakBoat, [0.5, 63.6, -1.5], 0.0);
    send(&mut sim, C2s::FinishConfiguration);
    send(&mut sim, C2s::AcceptTeleportation { teleport_id: 1 });
    send(&mut sim, C2s::MovePlayerStatusOnly { flags: 1 });
    for _ in 0..40 {
        tick(&mut sim);
    }
    (sim, id)
}

fn interact(entity: i32, sneak: bool) -> C2s {
    C2s::Interact {
        entity,
        hand: 0,
        location: [0.0; 3],
        sneak,
    }
}

fn board(sim: &mut Sim, id: i32) {
    let out = send(sim, interact(id, false));
    assert!(
        out.iter()
            .any(|p| matches!(p, S2c::SetPassengers { vehicle, passengers }
            if *vehicle == id && *passengers == [1])),
        "{out:?}"
    );
    let teleport_id = out
        .iter()
        .find_map(|p| match p {
            S2c::PlayerPosition { teleport_id, .. } => Some(*teleport_id),
            _ => None,
        })
        .unwrap();
    send(sim, C2s::AcceptTeleportation { teleport_id });
}

fn fluid(sim: &Sim, x: i32, y: i32, z: i32) -> Option<Fluid> {
    let k = data::block_of_state(sim.state_at(x, y, z)?)?;
    (k == BlockKind::Water).then_some(Fluid {
        kind: FluidKind::Water,
        level: 0,
    })
}

/// The client's loop in a boat: its physics, the report, a server tick.
fn paddle(sim: &mut Sim, at: &mut Boat, keys: Keys, ticks: u32) {
    for _ in 0..ticks {
        let next = {
            let solid = |x, y, z| sim.solid(x, y, z);
            let fluid = |x, y, z| fluid(sim, x, y, z);
            let friction = |_, _, _| Some(0.6);
            boat::tick(&solid, &fluid, &friction, at, keys)
        };
        *at = next;
        let [x, y, z] = at.pos;
        send(
            sim,
            C2s::MoveVehicle {
                x,
                y,
                z,
                yaw: at.yaw,
                pitch: 0.0,
                on_ground: at.on_ground,
            },
        );
        tick(sim);
    }
}

#[test]
fn a_boat_is_boarded_paddled_and_left_with_no_correction() {
    let (mut sim, id) = pool();
    board(&mut sim, id);
    assert_eq!(sim.ridden(), Some(id));
    let mut at = sim.boats[&id].boat;
    let from = at.pos;
    paddle(&mut sim, &mut at, FORWARD, 100);
    assert!(sim.violations.is_empty(), "{:?}", sim.violations);
    assert_eq!(sim.corrections, 0);
    // 100 ticks at 0.4 less the start: over 20 blocks, straight.
    assert!(at.pos[2] - from[2] > 20.0 && at.pos[0] == from[0], "{at:?}");
    send(
        &mut sim,
        C2s::PlayerInput {
            flags: protocol::packets::INPUT_SHIFT,
        },
    );
    let out = tick(&mut sim);
    assert!(
        out.iter()
            .any(|p| matches!(p, S2c::SetPassengers { passengers, .. }
            if passengers.is_empty())),
        "{out:?}"
    );
    assert_eq!(sim.ridden(), None);
}

#[test]
fn a_boat_sent_through_the_bank_is_put_back() {
    let (mut sim, id) = pool();
    board(&mut sim, id);
    let [x, y, z] = sim.boats[&id].boat.pos;
    let out = send(
        &mut sim,
        C2s::MoveVehicle {
            x: x + 4.0,
            y: y - 0.5,
            z,
            yaw: 0.0,
            pitch: 0.0,
            on_ground: false,
        },
    );
    assert!(
        out.iter().any(|p| matches!(p, S2c::MoveVehicle { .. })),
        "{out:?}"
    );
    assert_eq!(sim.boats[&id].boat.pos, [x, y, z]);
}

#[test]
fn a_sneaking_interact_boards_nothing() {
    let (mut sim, id) = pool();
    assert!(send(&mut sim, interact(id, true)).is_empty());
    assert_eq!(sim.ridden(), None);
}

#[test]
fn blows_break_a_boat_into_its_item() {
    let (mut sim, id) = pool();
    let mut blows = 0;
    while sim.boats.contains_key(&id) && blows < 20 {
        send(&mut sim, C2s::Attack { entity: id });
        blows += 1;
        for _ in 0..6 {
            tick(&mut sim);
        }
    }
    // A fist's full blow is 1: 10 damage, 6 of it gone by the next.
    assert!((2..20).contains(&blows), "{blows}");
    let dropped = sim
        .survival
        .items
        .values()
        .any(|i| i.stack.0 == ItemKind::OakBoat);
    assert!(
        dropped
            || sim
                .survival
                .slots
                .iter()
                .flatten()
                .any(|s| s.0 == ItemKind::OakBoat)
    );
}
