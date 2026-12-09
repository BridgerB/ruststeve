//! Trial chambers (#168; docs/problems/trial-chamber.md). Race 48173091290 on #168's
//! beached-wreck snapshot lost 2 of 8 bots inside an active trial chamber: each fought one
//! skeleton while the spawner made more, then backed into cover the next archer saw, and was shot
//! dead within 300 ticks of the spawner's first sign. A trial spawner shown by its own particles,
//! at a block with a face to the air, makes a shooter defend a retreat away from it, and the
//! planner's choice the stairs up and out. A spawner hidden in rock, or a sign a minute old, is
//! no alarm.

use std::sync::Arc;

use data::{BlockKind, EntityKind};
use plan::defend::Stance;
use plan::{Aim, Plan, Task, trial};
use protocol::S2c;
use protocol::chunk::{Column, Paletted, Section};
use world::{Event, World};

/// The spawner's `particles_trial_spawner_detect_player` level event.
const DETECT_PLAYER: i32 = 3013;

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

fn put(w: &mut World, c: (i32, i32, i32), k: BlockKind) {
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos: c,
        state: state(k),
    }));
}

/// Stone to y 63; a two-high tunnel along x from 0 to 14 at z 0, feet at y 20; the feet at
/// (0.5, 20, 0.5), full health, the server clock at 1,000.
fn tunnel() -> World {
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
        put(&mut w, (x, 20, 0), BlockKind::Air);
        put(&mut w, (x, 21, 0), BlockKind::Air);
    }
    let pos = [0.5, 20.0, 0.5];
    w.body = Some(physics::Body {
        pos,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(pos);
    w.player.health = Some(20.0);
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

/// A trial spawner at `c` and its detect-player particles there, at the server's tick now.
fn spawner_sign(w: &mut World, c: (i32, i32, i32)) {
    put(w, c, BlockKind::TrialSpawner);
    w.step(&Event::Packet(S2c::LevelEvent {
        event: DETECT_PLAYER,
        pos: c,
        data: 0,
        global: false,
    }));
}

fn plan_on(w: &World) -> Plan {
    let mut p = Plan::with_table(Aim::IronKit, goal_table());
    let _ = p.step(w);
    p
}

#[test]
fn an_archer_by_an_active_trial_spawner_is_left_not_fought() {
    // Without the spawner: a skeleton 3 off at full health is fought.
    let mut w = tunnel();
    skeleton(&mut w, 40, [3.5, 20.0, 0.5]);
    let p = plan_on(&w);
    let Task::Defend(d) = &p.task else {
        panic!("no defend: {:?}", p.task.name());
    };
    assert_eq!((d.foe, d.stance), (40, Stance::Fight));

    // The same, with the trial spawner's sign 8 off: a retreat, noted, and away from the
    // spawner, never into cover.
    let mut w = tunnel();
    spawner_sign(&mut w, (8, 20, 0));
    skeleton(&mut w, 40, [3.5, 20.0, 0.5]);
    let a = trial::alarm(&w, [0.5, 20.0, 0.5], w.session.server_ticks).expect("the alarm");
    assert_eq!(a.cell, (8, 20, 0));
    let mut p = plan_on(&w);
    let Task::Defend(d) = &p.task else {
        panic!("no defend: {:?}", p.task.name());
    };
    assert_eq!((d.foe, d.stance), (40, Stance::Retreat));
    for t in 1..=3 {
        w.session.server_ticks = 1_000 + t;
        let _ = p.step(&w);
    }
    let noted = p
        .events
        .iter()
        .filter(|e| {
            e.what
                .starts_with("trial: away from the spawner at (8, 20, 0)")
        })
        .count();
    assert_eq!(
        noted,
        1,
        "noted once a defend: {:?}",
        p.events.iter().map(|e| &e.what).collect::<Vec<_>>()
    );
    assert!(
        !p.events
            .iter()
            .any(|e| e.what.starts_with("retreat to cover")),
        "no cover in the chamber"
    );
}

#[test]
fn with_no_foe_the_choice_is_the_stairs_out() {
    let mut w = tunnel();
    spawner_sign(&mut w, (8, 20, 0));
    let p = plan_on(&w);
    assert!(
        p.events
            .iter()
            .any(|e| e.what == "trial: leave the chamber"),
        "{:?}",
        p.events.iter().map(|e| &e.what).collect::<Vec<_>>()
    );
}

#[test]
fn a_hidden_or_stale_spawner_is_no_alarm() {
    // In rock, no face to the air: never seen.
    let mut w = tunnel();
    spawner_sign(&mut w, (8, 25, 0));
    assert_eq!(trial::alarm(&w, [0.5, 20.0, 0.5], 1_000), None);
    // Seen, but the sign is older than `ALARM_TICKS`, or past `ALARM_RANGE`.
    let mut w = tunnel();
    spawner_sign(&mut w, (8, 20, 0));
    assert!(trial::alarm(&w, [0.5, 20.0, 0.5], 1_000).is_some());
    assert_eq!(
        trial::alarm(&w, [0.5, 20.0, 0.5], 1_000 + trial::ALARM_TICKS + 1),
        None
    );
    assert_eq!(trial::alarm(&w, [0.5, 20.0, 40.5], 1_000), None);
}
