//! The retreat's path, noted when it changes (issue 70, docs/problems/sprint.md wall L3's
//! coverage): race 46157448809's ledgers named only the first away step, so whether a routed
//! flee or a straight one moved a bot could not be read.

use std::sync::Arc;

use data::{BlockKind, EntityKind};
use plan::defend::{Defend, Stance};
use plan::home;
use plan::make::{Goals, Table};
use protocol::S2c;
use protocol::chunk::{Column, Paletted, Section};
use world::{Event, World};

fn rules() -> plan::make::SurvivalRules {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let goals: Goals = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    Table::new(&goals).unwrap().survival
}

fn section(k: BlockKind) -> Section {
    Section {
        block_count: if k == BlockKind::Air { 0 } else { 4096 },
        fluid_count: 0,
        blocks: Paletted::Single(k.info().map(|i| i.default_state).unwrap_or(0)),
        biomes: Paletted::Single(0),
    }
}

/// Stone to y 63, air over it, the feet at (8.5, 64, 8.5), a creeper `at` east.
fn flat_with_creeper(at: f64) -> World {
    let mut sections = vec![section(BlockKind::Stone); 4];
    sections.extend(std::iter::repeat_n(section(BlockKind::Air), 12));
    let col = Arc::new(Column { min_y: 0, sections });
    let mut w = World::new();
    w.step(&Event::Packet(S2c::Login {
        entity_id: 1,
        view_distance: 8,
        simulation_distance: 3,
        dimension_type: 0,
        dimension: home::OVERWORLD.to_owned(),
        game_type: 0,
    }));
    for x in -3..=3 {
        for z in -3..=3 {
            w.step(&Event::Packet(S2c::LevelChunkWithLight {
                x,
                z,
                column: Arc::clone(&col),
            }));
        }
    }
    let pos = [8.5, 64.0, 8.5];
    w.body = Some(physics::Body {
        pos,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(pos);
    w.player.health = Some(20.0);
    w.player.food = Some(20);
    w.step(&Event::Packet(S2c::AddEntity {
        id: 145,
        uuid: [0; 16],
        kind: EntityKind::Creeper.id(),
        x: 8.5 + at,
        y: 64.0,
        z: 8.5,
        velocity: [0.0; 3],
    }));
    w
}

fn paths(d: &Defend) -> Vec<&str> {
    d.notes
        .iter()
        .filter(|n| n.starts_with("retreat path:"))
        .map(String::as_str)
        .collect()
}

/// A creeper 7 off: a route is taken up, noted once (its replans are not); then at 4, inside
/// `route_held_within`, the away steps take over, noted as the change.
#[test]
fn a_creeper_retreat_notes_its_route_then_its_away_steps() {
    let r = rules();
    let far = flat_with_creeper(7.0);
    let mut d = Defend::new(&far, 145, EntityKind::Creeper, &r, 0);
    assert_eq!(d.stance, Stance::Retreat);
    d.step(&far, &r, 1);
    let first = paths(&d);
    assert_eq!(first.len(), 1, "{:?}", d.notes);
    assert!(
        first[0].starts_with("retreat path: routed (route ")
            && first[0].ends_with("steps, open run 3), Creeper 145 at 7.0"),
        "{first:?}"
    );
    d.notes.clear();
    d.step(&far, &r, 2);
    assert!(paths(&d).is_empty(), "a route in use is not noted again");
    let near = flat_with_creeper(4.0);
    d.step(&near, &r, 3);
    assert_eq!(
        paths(&d),
        vec!["retreat path: away steps, Creeper 145 at 4.0"],
        "{:?}",
        d.notes
    );
}

/// Race 46157448809 rs-l00-b13 at 5600 (wall L3's flip): the creeper came and went at 5.9 to
/// 8.0, and one line at 6 swapped the route for away steps and back 8 times in 82 ticks. Now a
/// route in use is held inside `NEVER_CLOSE` down to `route_held_within`, and the hold is
/// noted once, with its ticks, when the away steps take over.
#[test]
fn a_creeper_about_six_off_never_flips_the_route() {
    let r = rules();
    assert!(r.route_held_within < plan::defend::NEVER_CLOSE);
    let far = flat_with_creeper(7.0);
    let mut d = Defend::new(&far, 145, EntityKind::Creeper, &r, 0);
    d.step(&far, &r, 1);
    assert!(d.flee.is_some(), "routed: {:?}", d.notes);
    d.notes.clear();
    for (tick, at) in [(2, 5.9), (3, 6.1), (4, 5.9), (5, 6.0), (6, 5.9)] {
        d.step(&flat_with_creeper(at), &r, tick);
        assert!(d.flee.is_some(), "the route is held at {at}: {:?}", d.notes);
    }
    assert!(paths(&d).is_empty(), "no swap, no note: {:?}", d.notes);
    assert_eq!(d.away_steps, 0);
    d.step(&flat_with_creeper(4.0), &r, 7);
    assert_eq!(
        paths(&d),
        vec![
            "retreat path: route held 4 ticks inside 6.0, then away steps, Creeper 145 at 4.0",
            "retreat path: away steps, Creeper 145 at 4.0",
        ],
        "{:?}",
        d.notes
    );
    assert_eq!(d.route_held, 0);
}

/// Stone from (-2, 63, -2) to (30, 67, 42), carved two high at the feet's height (64): a
/// tunnel east from (8, 64, 0) that ends at x 24, and, when `north`, one north from (10, 64, 0)
/// to z 40. The feet at (8.5, 64, 0.5), a creeper at the origin, 8 off: past `NEVER_CLOSE`, so
/// the retreat routes. Its range is 21 (`flee_clear` 20 less `CLEAR_MARGIN` 4, plus 4 and 1).
fn tunnels(north: bool) -> World {
    let mut w = World::new();
    w.step(&Event::Packet(S2c::Login {
        entity_id: 1,
        view_distance: 8,
        simulation_distance: 3,
        dimension_type: 0,
        dimension: home::OVERWORLD.to_owned(),
        game_type: 0,
    }));
    let mut put = |x: i32, y: i32, z: i32, k: BlockKind| {
        let pos = world::BlockPos::new(x, y, z);
        let state = k.info().map_or(0, |i| i.default_state);
        w.overlay.entry(pos.chunk()).or_default().insert(pos, state);
    };
    for x in -2..=30 {
        for y in 63..=67 {
            for z in -2..=42 {
                put(x, y, z, BlockKind::Stone);
            }
        }
    }
    let mut air = |x: i32, z: i32| {
        put(x, 64, z, BlockKind::Air);
        put(x, 65, z, BlockKind::Air);
    };
    for x in 8..=24 {
        air(x, 0);
    }
    if north {
        for z in 0..=40 {
            air(10, z);
        }
    }
    let pos = [8.5, 64.0, 0.5];
    w.body = Some(physics::Body {
        pos,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(pos);
    w.player.health = Some(20.0);
    w.player.food = Some(20);
    w.step(&Event::Packet(S2c::AddEntity {
        id: 3147,
        uuid: [0; 16],
        kind: EntityKind::Creeper.id(),
        x: 0.5,
        y: 64.0,
        z: 0.5,
        velocity: [0.0; 3],
    }));
    w
}

/// Race 46157448809 rs-l00-b12 (wall L3): a smelt cut by a creeper never reaches the retreat
/// loop's walk-out, so the defend's own flee asks for ground that runs on past its range
/// (`Goal::AwayOpen`). The plain way away ends at the east tunnel's dead end; the open one goes
/// north, and the note says which.
#[test]
fn the_defends_flee_takes_the_open_tunnel_not_the_pocket() {
    let r = rules();
    let w = tunnels(true);
    let mut d = Defend::new(&w, 3147, EntityKind::Creeper, &r, 0);
    assert_eq!(d.stance, Stance::Retreat);
    d.step(&w, &r, 1);
    let noted = paths(&d);
    assert_eq!(noted.len(), 1, "{:?}", d.notes);
    assert!(
        noted[0].starts_with("retreat path: routed (route ")
            && noted[0].ends_with("steps, open run 3), Creeper 3147 at 8.0"),
        "{noted:?}"
    );
    let end = d
        .flee
        .as_ref()
        .and_then(|(walk, _)| walk.waypoints.as_ref()?.last().copied());
    // The goal's range is `path::flat_distance`: octile on the plane (`DIAGONAL_COST` 1.414 a
    // diagonal) plus the height, not the straight line. Up the north tunnel from the creeper's
    // cell (0, 64, 0), (10, 64, 16) is 14.14 + 6 = 20.14, inside the range of 21, and (10, 64, 17)
    // is 21.14, past it, with its run of 3 on to z 20: the first cell the goal takes there.
    let foe = (0, 64, 0);
    let range = 21.0;
    assert!(plan::path::flat_distance((10, 64, 16), foe) <= range);
    assert!(plan::path::flat_distance((10, 64, 17), foe) > range);
    assert_eq!(
        end,
        Some((10, 64, 17)),
        "up the north tunnel, not the east pocket"
    );
}

/// With only the dead end, no route runs on past the range: the plain way away is taken as
/// before, and noted as the fallback.
#[test]
fn with_no_open_run_the_flee_falls_back_to_the_plain_way_away() {
    let r = rules();
    let w = tunnels(false);
    let mut d = Defend::new(&w, 3147, EntityKind::Creeper, &r, 0);
    d.step(&w, &r, 1);
    let noted = paths(&d);
    assert_eq!(noted.len(), 1, "{:?}", d.notes);
    assert!(
        noted[0].starts_with("retreat path: routed (route ")
            && noted[0].ends_with("steps, no open run: plain away), Creeper 3147 at 8.0"),
        "{noted:?}"
    );
    assert!(d.flee.is_some(), "the plain route is walked");
}
