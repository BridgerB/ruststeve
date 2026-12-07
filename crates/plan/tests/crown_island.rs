//! fx-stall (#192): a bot on a crown over open air (a jungle crown over bamboo) never begins a
//! walk to a log whose route runs out of ground on the crown. Hand-built world.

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

/// Sections from y 0 up: `ground` (16 blocks each) then air; chunks -4 to 4; an oak tree's log
/// 20 blocks off; the bot at (0.5, top, 0.5), the clock at `day_time`.
fn world(ground: &[BlockKind], day_time: i64) -> World {
    let mut sections: Vec<Section> = ground.iter().map(|k| section(*k)).collect();
    sections.extend(std::iter::repeat_n(
        section(BlockKind::Air),
        16 - ground.len(),
    ));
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
    let top = 16.0 * ground.len() as f64;
    for y in 0..4 {
        w.step(&Event::Packet(S2c::BlockUpdate {
            pos: (20, top as i32 + y, 0),
            state: state(BlockKind::OakLog),
        }));
    }
    w.step(&Event::Packet(S2c::SetTime {
        game_time: day_time,
        clocks: vec![protocol::ClockUpdate {
            clock: protocol::OVERWORLD_CLOCK,
            total_ticks: day_time,
            partial_tick: 0.0,
            rate: 1.0,
        }],
    }));
    stand(&mut w, [0.5, top, 0.5]);
    // The sight rule's looks, as the world runs them on the bot's moves: the log is seen by a
    // ray (no X-ray), so the wood gather has it.
    for _ in 0..64 {
        w.look_round();
    }
    w.player.health = Some(20.0);
    w.player.food = Some(20);
    w.player.saturation = Some(5.0);
    w
}

fn stand(w: &mut World, pos: [f64; 3]) {
    w.body = Some(physics::Body {
        pos,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(pos);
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

/// Race 47695350599's rs-l03-b01, b02 and b04 stood on a jungle crown over bamboo: every route to
/// a log ran out of ground on the crown (`Status::None`, replan probe 47774992803), yet each walk
/// was begun and failed NoPath 0 to 20 ticks in, 240 times a bot, until no-progress. On a 3 by 3
/// crown six over the ground the log 20 off is refused with its note, never walked at.
#[test]
fn on_a_crown_over_air_no_log_walk_is_begun_that_runs_out_of_ground() {
    let mut w = world(&[BlockKind::Stone; 4], 1_000);
    for x in -1..=1 {
        for z in -1..=1 {
            w.step(&Event::Packet(S2c::BlockUpdate {
                pos: (x, 70, z),
                state: state(BlockKind::OakLeaves),
            }));
        }
    }
    stand(&mut w, [0.5, 71.0, 0.5]);
    for _ in 0..64 {
        w.look_round();
    }
    let mut p = race_plan();
    for t in 0..3 {
        let mut w = w.clone();
        w.ticks = t;
        let _ = p.step(&w);
    }
    let all = notes(&p);
    assert!(
        all.iter()
            .any(|n| n.contains(": log walk refused: enclosed short of (20, ")),
        "{all:#?}"
    );
    assert!(
        !all.iter().any(|n| n.contains(": walk to log (20, ")),
        "{all:#?}"
    );
}

fn notes(p: &plan::Plan) -> Vec<String> {
    p.events_since(0)
        .iter()
        .map(|e| format!("{}: {} ({})", e.tick, e.what, e.why))
        .collect()
}
