//! Wardens are never fought (the fleet's safety fix, issue 70's lead): race 46214366003, main
//! 3cc8fc5b's arm of #78's relay, pale-garden lane 2, logged "defend Warden 9725 (Fight)" for
//! rs-l02-b10 at 44,180 and rs-l02-b11 at 44,320, and both died.

use std::sync::Arc;

use data::{BlockKind, EntityKind};
use plan::defend::{Defend, Stance, foe};
use plan::home;
use plan::make::{Goals, Table};
use protocol::S2c;
use protocol::chunk::{Column, Paletted, Section};
use world::{Act, Event, World};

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

/// Stone to y 63, air over it, full health, the feet at (8.5, 64, 8.5), a warden `at` east.
fn warden_at(at: f64) -> World {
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
        id: 9725,
        uuid: [0; 16],
        kind: EntityKind::Warden.id(),
        x: 8.5 + at,
        y: 64.0,
        z: 8.5,
        velocity: [0.0; 3],
    }));
    w
}

/// A warden in reach at full health is a foe backed away from, never fought: the stance is
/// Retreat, no swing is sent, and the retreat's usual note is written.
#[test]
fn a_warden_in_reach_is_retreated_from_never_fought() {
    let r = rules();
    assert!(r.never_fight.contains(&EntityKind::Warden));
    let w = warden_at(2.0);
    assert_eq!(foe(&w, &r, &[]), Some((9725, EntityKind::Warden)));
    let mut d = Defend::new(&w, 9725, EntityKind::Warden, &r, 0);
    assert_eq!(d.stance, Stance::Retreat);
    for tick in 1..=40 {
        let (_, act, _) = d.step(&w, &r, tick);
        assert!(
            !matches!(act, Some(Act::Attack { .. })),
            "tick {tick}: a swing at the warden: {:?}",
            d.notes
        );
        assert_eq!(d.stance, Stance::Retreat, "tick {tick}");
    }
    assert_eq!(d.swings, 0);
    assert!(
        d.notes
            .iter()
            .any(|n| n.starts_with("Warden 9725 at 2.0: away steps, never struck")),
        "{:?}",
        d.notes
    );
}
