//! G3 (route and walk, docs/problems/iron-search.md): a log in a tree's crown, nearer on the
//! plane, is not chosen before a log at the feet's height a few blocks farther. Badlands arm
//! 47186668970 rs-l00-b07 walked to azalea crown logs 5 up 22 times before its first dusk, each
//! failing NoPath, with the trunk's foot logs seen beside them.

use std::sync::Arc;

use data::BlockKind;
use protocol::S2c;
use protocol::chunk::{Column, Paletted, Section};
use world::{Event, World};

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

/// Stone to y 63, the bot at (0.5, 64, 0.5) by day. A log at the feet's height at (10, 64, 0);
/// a crown log at (8, 70, 3), nearer on the plane, over a stone stair (x 4 to 7 along z 3) that
/// a walk can climb to stand beside it.
fn world() -> World {
    let mut sections: Vec<Section> = (0..4).map(|_| section(BlockKind::Stone)).collect();
    sections.extend(std::iter::repeat_n(section(BlockKind::Air), 12));
    let col = Arc::new(Column { min_y: 0, sections });
    let mut w = World::new();
    w.step(&Event::Packet(S2c::Login {
        entity_id: 1,
        view_distance: 8,
        simulation_distance: 3,
        dimension_type: 0,
        dimension: "minecraft:overworld".to_owned(),
        game_type: 0,
    }));
    for x in -4..=4 {
        for z in -4..=4 {
            w.step(&Event::Packet(S2c::LevelChunkWithLight {
                x,
                z,
                column: Arc::clone(&col),
            }));
        }
    }
    let mut put = |pos: (i32, i32, i32), k: BlockKind| {
        w.step(&Event::Packet(S2c::BlockUpdate {
            pos,
            state: state(k),
        }));
    };
    put((10, 64, 0), BlockKind::OakLog);
    for (i, x) in (4..=7).enumerate() {
        put((x, 64 + i as i32, 3), BlockKind::Stone);
    }
    put((8, 70, 3), BlockKind::OakLog);
    w.step(&Event::Packet(S2c::SetTime {
        game_time: 1_000,
        clocks: vec![protocol::ClockUpdate {
            clock: protocol::OVERWORLD_CLOCK,
            total_ticks: 1_000,
            partial_tick: 0.0,
            rate: 1.0,
        }],
    }));
    let pos = [0.5, 64.0, 0.5];
    w.body = Some(physics::Body {
        pos,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(pos);
    for _ in 0..64 {
        w.look_round();
    }
    w.player.health = Some(20.0);
    w.player.food = Some(20);
    w.player.saturation = Some(5.0);
    w
}

fn race_plan() -> plan::Plan {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let goals: plan::make::Goals = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let mut p = plan::Plan::with_table(
        plan::Aim::Race,
        Arc::new(plan::make::Table::new(&goals).unwrap()),
    );
    p.stocked = true;
    p
}

#[test]
fn the_rise_past_the_reach_is_measured() {
    // Feet at 64: a log at 66 is within the reach (PICKUP_RISE 2), one at 70 is 4 past it.
    assert_eq!(plan::log_rise(64.0, 66), 0);
    assert_eq!(plan::log_rise(64.0, 64), 0);
    assert_eq!(plan::log_rise(64.0, 70), 4);
    assert_eq!(plan::log_rise(64.9, 70), 4);
}

#[test]
fn a_log_at_the_feet_is_taken_before_a_nearer_crown_log() {
    let w = world();
    // Both logs are seen (by rays, no X-ray), or the test proves nothing.
    let seen = |c: (i32, i32, i32)| {
        w.memory
            .in_column(
                "minecraft:overworld",
                c.0.div_euclid(16),
                c.2.div_euclid(16),
            )
            .iter()
            .any(|s| s.pos == c)
    };
    assert!(seen((10, 64, 0)) && seen((8, 70, 3)));
    let mut p = race_plan();
    for t in 0..3 {
        let mut w = w.clone();
        w.ticks = t;
        let _ = p.step(&w);
    }
    let all: Vec<String> = p
        .events_since(0)
        .iter()
        .map(|e| format!("{}: {} ({})", e.tick, e.what, e.why))
        .collect();
    let first = all.iter().find(|n| n.contains(": walk to log ("));
    assert!(
        first.is_some_and(
            |n| n.contains("walk to log (10, 64, 0) (") && n.contains("0 past the reach")
        ),
        "{all:#?}"
    );
}
