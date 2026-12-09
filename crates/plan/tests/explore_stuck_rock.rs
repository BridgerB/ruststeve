//! fx-stall (#173, docs/problems/rock-pocket.md wall 2): explore legs that fail from a pocket
//! under rock in the overworld, the feet swapping between two cells 8.9 apart, are counted
//! stuck, and the next leg is stairs up instead. Race 48259709703 lane 6 failed 115 legs west
//! and east from (181, 68, 285) and (183, 75, 290), each routed then lost NoPath, until the cap.

use std::sync::Arc;

use data::BlockKind;
use plan::explore_stuck::{STUCK_LEGS, STUCK_NEAR, STUCK_NEAR_OVERWORLD, Stuck};
use plan::{Aim, Plan, Task, make};
use protocol::S2c;
use protocol::chunk::{Column, Paletted, Section};
use world::{Event, World};

const A: [f64; 3] = [181.3, 68.0, 285.5];
const B: [f64; 3] = [183.7, 75.0, 290.5];

fn section(k: BlockKind) -> Section {
    Section {
        block_count: if k == BlockKind::Air { 0 } else { 4096 },
        fluid_count: 0,
        blocks: Paletted::Single(k.info().map(|i| i.default_state).unwrap_or(0)),
        biomes: Paletted::Single(0),
    }
}

/// Stone to y 95 when `rock`, else to y 63, air over it, round x 160 to 207 and z 272 to 303.
fn world(rock: bool) -> World {
    let stone = if rock { 6 } else { 4 };
    let mut sections = vec![section(BlockKind::Stone); stone];
    sections.extend(std::iter::repeat_n(section(BlockKind::Air), 16 - stone));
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
    for x in 10..=12 {
        for z in 17..=18 {
            w.step(&Event::Packet(S2c::LevelChunkWithLight {
                x,
                z,
                column: Arc::clone(&col),
            }));
        }
    }
    w.player.health = Some(20.0);
    w.player.food = Some(20);
    w
}

fn stand(w: &mut World, pos: [f64; 3]) {
    let cell = (
        pos[0].floor() as i32,
        pos[1].floor() as i32,
        pos[2].floor() as i32,
    );
    for dy in 0..2 {
        w.step(&Event::Packet(S2c::BlockUpdate {
            pos: (cell.0, cell.1 + dy, cell.2),
            state: 0,
        }));
    }
    w.body = Some(physics::Body {
        pos,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(pos);
}

fn table() -> Arc<make::Table> {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../config/goals.toml"
    ))
    .unwrap_or_default();
    let goals: make::Goals = toml::from_str(&text).unwrap_or_else(|e| panic!("goals.toml: {e}"));
    Arc::new(make::Table::new(&goals).unwrap_or_else(|e| panic!("table: {e}")))
}

fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt()
}

/// The two cells are farther apart than the Nether's `STUCK_NEAR` and within the overworld's.
#[test]
fn legs_swapping_between_two_cells_are_counted_in_the_overworld() {
    let d = distance(A, B);
    assert!(d > STUCK_NEAR && d <= STUCK_NEAR_OVERWORLD, "{d}");
    let mut nether = Stuck::default();
    let mut over = Stuck::default();
    for i in 0..STUCK_LEGS {
        let feet = if i % 2 == 0 { A } else { B };
        nether.failed(feet);
        over.failed_within(feet, STUCK_NEAR_OVERWORLD);
    }
    assert!(!nether.is_stuck(), "{nether:?}");
    assert!(over.is_stuck(), "{over:?}");
}

/// Stuck under rock: stairs up, noted, and the run ended; under open sky or not stuck, nothing.
#[test]
fn stuck_explore_legs_under_rock_cut_stairs_up() {
    for rock in [true, false] {
        let mut w = world(rock);
        let mut p = Plan::with_table(Aim::Race, table());
        stand(&mut w, A);
        assert!(p.unstick_overworld(&w, 0, "test").is_none());
        for i in 0..STUCK_LEGS {
            stand(&mut w, if i % 2 == 0 { A } else { B });
            p.explore_leg_failed(&w);
        }
        assert!(p.travel.stuck.is_stuck());
        let t = p.unstick_overworld(&w, 0, "test");
        if !rock {
            assert!(t.is_none(), "{t:?}");
            continue;
        }
        let notes: Vec<String> = p.events.iter().map(|e| e.what.clone()).collect();
        assert!(matches!(t, Some(Task::Stairs(_))), "{t:?} {notes:?}");
        assert!(
            notes
                .iter()
                .any(|n| n == "explore legs stuck under rock: stairs up instead"),
            "{notes:?}"
        );
        assert_eq!(p.travel.stuck.switched, 1);
        assert!(!p.travel.stuck.is_stuck());
    }
}
