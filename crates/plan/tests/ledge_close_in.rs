//! #328 (docs/problems/fortress-search.md): a shooter out of straight reach in height is never
//! stepped toward by the defend: the step ends in a wall or a drop (a bot slid off a basalt
//! ledge to lava, race 48428556520 lane 4).

use std::sync::Arc;

use data::{BlockKind, EntityKind};
use plan::{Aim, Plan, Task};
use protocol::S2c;
use protocol::chunk::{Column, Paletted, Section};
use world::{Event, Hit, World};

fn state(k: BlockKind) -> u32 {
    k.info().map(|i| i.default_state).unwrap_or(0)
}

fn section(k: BlockKind) -> Section {
    Section {
        block_count: if k == BlockKind::Air { 0 } else { 4096 },
        fluid_count: 0,
        blocks: Paletted::Single(state(k)),
        biomes: Paletted::Single(0),
    }
}

fn goal_table() -> Arc<plan::make::Table> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let goals: plan::make::Goals = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    Arc::new(plan::make::Table::new(&goals).unwrap())
}

fn carve(w: &mut World, c: (i32, i32, i32)) {
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos: c,
        state: state(BlockKind::Air),
    }));
}

/// Stone to y 63; a two-high tunnel along x from 0 to 14 at z 0, feet at y 20, with a side
/// pocket at x 1, z 1 out of the tunnel's line; the feet at (0.5, 20, 0.5), health `health`.
fn tunnel(health: f32) -> World {
    let mut w = World::new();
    w.step(&Event::Packet(S2c::Login {
        entity_id: 1,
        view_distance: 8,
        simulation_distance: 3,
        dimension_type: 0,
        dimension: "minecraft:overworld".to_owned(),
        game_type: 0,
    }));
    let mut sections = vec![section(BlockKind::Stone); 4];
    sections.extend(std::iter::repeat_n(section(BlockKind::Air), 12));
    let col = Arc::new(Column { min_y: 0, sections });
    for x in -3..=3 {
        for z in -3..=3 {
            w.step(&Event::Packet(S2c::LevelChunkWithLight {
                x,
                z,
                column: Arc::clone(&col),
            }));
        }
    }
    for x in 0..=14 {
        carve(&mut w, (x, 20, 0));
        carve(&mut w, (x, 21, 0));
    }
    carve(&mut w, (0, 20, 1));
    carve(&mut w, (0, 21, 1));
    let pos = [0.5, 20.0, 0.5];
    w.body = Some(physics::Body {
        pos,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(pos);
    w.player.health = Some(health);
    w.player.food = Some(20);
    w.session.server_ticks = 1_000;
    w
}

fn skeleton(w: &mut World, id: i32, pos: [f64; 3]) {
    w.step(&Event::Packet(S2c::AddEntity {
        id,
        uuid: [0; 16],
        kind: EntityKind::Skeleton.id(),
        x: pos[0],
        y: pos[1],
        z: pos[2],
        velocity: [0.0; 3],
    }));
}

fn arrow(w: &mut World, at_tick: u64) {
    w.hits.push(Hit {
        at_tick,
        damage_type: "arrow".to_owned(),
        cause: Some(EntityKind::Skeleton),
        direct: None,
    });
}

fn plan_on(w: &World) -> Plan {
    let mut p = Plan::with_table(Aim::IronKit, goal_table());
    let _ = p.step(w);
    p
}

#[test]
fn a_shooter_far_above_the_eye_is_held_not_stepped_toward() {
    let mut w = tunnel(20.0);
    skeleton(&mut w, 40, [4.5, 20.0, 0.5]);
    arrow(&mut w, 990);
    let mut p = plan_on(&w);
    assert!(matches!(p.task, Task::Defend(_)), "{:?}", p.task.name());
    // The archer is now up out of reach (race 48428556520 lane 4: 7.9 over the eye).
    skeleton(&mut w, 40, [4.5, 26.0, 0.5]);
    for _ in 0..6 {
        let c = p.step(&w);
        assert!(!c.forward, "stepped toward a shooter out of reach: {c:?}");
    }
    assert!(
        p.events
            .iter()
            .any(|e| e.what.starts_with("close in held: Skeleton 40")),
        "no held note: {:?}",
        p.events.iter().map(|e| e.what.clone()).collect::<Vec<_>>()
    );
}

#[test]
fn a_wall_two_high_ahead_holds_the_close_in_step() {
    let mut w = tunnel(20.0);
    skeleton(&mut w, 40, [8.5, 20.0, 0.5]);
    arrow(&mut w, 990);
    let mut p = plan_on(&w);
    assert!(matches!(p.task, Task::Defend(_)), "{:?}", p.task.name());
    // A wall rises in the way after the defend began.
    for y in [20, 21] {
        w.step(&Event::Packet(S2c::BlockUpdate {
            pos: (1, y, 0),
            state: state(BlockKind::Stone),
        }));
    }
    for _ in 0..6 {
        let c = p.step(&w);
        assert!(!c.forward, "stepped into a wall: {c:?}");
    }
    assert!(
        p.events
            .iter()
            .any(|e| e.what.contains("close in held: Skeleton 40")
                && e.what.contains("a wall ahead")),
        "no held note: {:?}",
        p.events.iter().map(|e| e.what.clone()).collect::<Vec<_>>()
    );
}
