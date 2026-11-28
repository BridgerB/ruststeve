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

/// A creeper 7 off: a route is taken up, noted once (its replans are not); then at 5, inside
/// `NEVER_CLOSE`, the away steps take over, noted as the change.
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
            && first[0].ends_with("Creeper 145 at 7.0"),
        "{first:?}"
    );
    d.notes.clear();
    d.step(&far, &r, 2);
    assert!(paths(&d).is_empty(), "a route in use is not noted again");
    let near = flat_with_creeper(5.0);
    d.step(&near, &r, 3);
    assert_eq!(
        paths(&d),
        vec!["retreat path: away steps, Creeper 145 at 5.0"],
        "{:?}",
        d.notes
    );
}
