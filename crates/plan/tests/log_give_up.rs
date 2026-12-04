//! G3 (race 47274016276 lane 2, badlands, main, rs-l02-b08): 68 walks to logs in 36,000 ticks,
//! every one `NoPath`, 15 to one crown log, each retried after a relocation forgot its
//! refusal. A log whose walks failed `NoPath` three times is given up for the run, with a note;
//! other failures and cells that are not logs are not counted.

use std::sync::Arc;

use data::BlockKind;
use plan::walk::Failure;
use plan::{Aim, Plan};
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

fn world() -> World {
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
    w.step(&Event::Packet(S2c::LevelChunkWithLight {
        x: 0,
        z: 0,
        column: col,
    }));
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos: (3, 69, 3),
        state: state(BlockKind::AcaciaLog),
    }));
    w
}

#[test]
fn a_log_whose_walks_fail_no_path_three_times_is_given_up_for_the_run() {
    let w = world();
    let mut p = Plan::new(Aim::IronKit);
    let log = (3, 69, 3);
    p.log_walk_failed(&w, log, Failure::NoProgress, 10);
    p.log_walk_failed(&w, log, Failure::NoPath, 20);
    p.log_walk_failed(&w, log, Failure::NoPath, 30);
    assert!(!p.log_given_up(log), "two NoPath");
    p.log_walk_failed(&w, log, Failure::NoPath, 40);
    assert!(p.log_given_up(log), "three NoPath");
    let said: Vec<&str> = p.events.iter().map(|e| e.what.as_str()).collect();
    assert_eq!(
        said.iter()
            .filter(|s| **s == "log given up for the run: (3, 69, 3)")
            .count(),
        1,
        "{said:?}"
    );
    // Stone is not a log: never counted.
    for t in 0..5 {
        p.log_walk_failed(&w, (3, 10, 3), Failure::NoPath, 50 + t);
    }
    assert!(!p.log_given_up((3, 10, 3)));
}
