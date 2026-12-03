//! The retreat loop (issue 70, docs/problems/sprint.md wall L1), on a hand-built flat world.
//! Race 46142641530 rs-l00-b00 went back to its furnace four times with a zombie standing by
//! it, each return cut by "defend Zombie 713 (Retreat)", and died. One return is allowed
//! (`retreat_returns`); the next holds the furnace with the batch kept, walks the bot out past
//! `flee_clear`, and lifts when the zombie is gone. A creeper's `dangers` entry holds it too.

use std::sync::Arc;

use data::{BlockKind, EntityKind, ItemKind};
use plan::make::{Goals, Table};
use plan::path::Goal;
use plan::retreat_loop::Gate;
use plan::{Aim, Plan, Task, home};
use protocol::S2c;
use protocol::chunk::{Column, Paletted, Section};
use world::{Event, World};

fn table() -> Arc<Table> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let goals: Goals = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    Arc::new(Table::new(&goals).unwrap())
}

fn section(k: BlockKind) -> Section {
    Section {
        block_count: if k == BlockKind::Air { 0 } else { 4096 },
        fluid_count: 0,
        blocks: Paletted::Single(k.info().map(|i| i.default_state).unwrap_or(0)),
        biomes: Paletted::Single(0),
    }
}

/// Stone from y 0 to 63, air over it, 7 by 7 chunk columns, the feet at (8.5, 64, 8.5).
fn flat() -> World {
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
    w.player.health = Some(6.3);
    w.player.food = Some(20);
    w
}

const FURNACE: (i32, i32, i32) = (12, 64, 8);
const ZOMBIE: i32 = 713;

/// The zombie 3 east of the furnace (7 from the bot).
fn with_zombie() -> World {
    let mut w = flat();
    w.step(&Event::Packet(S2c::AddEntity {
        id: ZOMBIE,
        uuid: [0; 16],
        kind: EntityKind::Zombie.id(),
        x: 15.5,
        y: 64.0,
        z: 8.5,
        velocity: [0.0; 3],
    }));
    w
}

fn noted(p: &Plan, what: &str) -> usize {
    p.events.iter().filter(|e| e.what.contains(what)).count()
}

fn planner() -> Plan {
    let mut p = Plan::with_table(Aim::Race, table());
    p.batch = Some((FURNACE, ItemKind::IronIngot, 3));
    p
}

#[test]
fn the_rule_is_one_return_in_the_real_table() {
    assert_eq!(table().survival.retreat_returns, 1);
}

/// One return goes ahead. The second is held, the batch kept, and the bot, 7 from the zombie,
/// walks out past `flee_clear` (20) from it by a route (`Goal::AwayOpen`: ground that runs on past it), not left idle by it.
/// Out past it the furnace stays held, work by it refused, and nothing more walks. With the
/// zombie gone the hold lifts and the collect goes ahead.
#[test]
fn a_second_return_to_the_zombies_furnace_is_held_and_walks_out() {
    let mut p = planner();
    let w = with_zombie();
    assert_eq!(p.collect_gate(&w, FURNACE, 100), Gate::Collect);
    assert_eq!(
        noted(&p, "retreat loop: return 1 of 1"),
        1,
        "{:?}",
        p.events
    );

    let out = p.collect_gate(&w, FURNACE, 200);
    let Gate::Out(t) = out else {
        panic!("the bot by the zombie walks out: {out:?}");
    };
    let Task::Explore(walk) = *t else {
        panic!("an explore walk out: {t:?}");
    };
    assert_eq!(
        walk.goal,
        Goal::AwayOpen {
            pos: (15, 64, 8),
            range: 20.0,
            run: 3
        }
    );
    assert_eq!(noted(&p, "retreat loop: (12, 64, 8) refused"), 1);
    assert_eq!(noted(&p, "retreat loop: out past 20"), 1);
    assert!(
        p.dangers
            .iter()
            .any(|(c, _, r)| *c == FURNACE && *r == 20.0)
    );
    assert_eq!(
        p.batch,
        Some((FURNACE, ItemKind::IronIngot, 3)),
        "the batch kept"
    );
    // Out past 20 from the zombie: held, no walk, no new note but the hold's.
    let mut far = w.clone();
    far.body = far.body.map(|b| physics::Body {
        pos: [-14.5, 64.0, 8.5],
        ..b
    });
    assert_eq!(p.collect_gate(&far, FURNACE, 300), Gate::Held);
    assert_eq!(noted(&p, "retreat loop: out past 20"), 1);
    // The base's collect path holds it too, the batch kept.
    assert_ne!(
        p.base_task(&far, 320).map(|t| t.name()),
        Some("smelt"),
        "{:?}",
        p.events
    );
    assert_eq!(p.batch, Some((FURNACE, ItemKind::IronIngot, 3)));
    // The zombie gone: the hold lifts and the collect goes ahead.
    far.entities.remove(&ZOMBIE);
    assert_eq!(p.collect_gate(&far, FURNACE, 400), Gate::Collect);
    assert_eq!(noted(&p, "retreat loop: (12, 64, 8) free again"), 1);
    assert!(!p.dangers.iter().any(|(c, _, _)| *c == FURNACE));
}

/// A creeper's `dangers` entry (wall 29: fled from, work within `flee_clear` waits) now holds
/// the furnace's collect as well; the bot by it walks out; once the entry runs out the hold
/// lifts.
#[test]
fn a_creepers_danger_holds_the_collect() {
    let mut p = planner();
    let w = flat();
    p.dangers.push(((14, 64, 8), 700, 20.0));
    let out = p.collect_gate(&w, FURNACE, 100);
    assert!(matches!(out, Gate::Out(_)), "{out:?}");
    assert_eq!(noted(&p, "collect held: (12, 64, 8) refused"), 1);
    assert_eq!(noted(&p, "retreat loop: out past 20"), 1);
    assert_eq!(p.batch, Some((FURNACE, ItemKind::IronIngot, 3)));
    assert_eq!(p.collect_gate(&w, FURNACE, 800), Gate::Collect);
    assert_eq!(noted(&p, "retreat loop: (12, 64, 8) free again"), 1);
}

/// G3 (61c9ec8a pale-garden rs-l01-b02): a skeleton by the furnace at danger health (6.3, under
/// 8) gets no return: the first collect is held at once, the batch kept, the bot walked out.
#[test]
fn a_shooter_by_the_furnace_at_danger_health_gets_no_return() {
    let mut p = planner();
    let mut w = flat();
    w.step(&Event::Packet(S2c::AddEntity {
        id: 714,
        uuid: [0; 16],
        kind: EntityKind::Skeleton.id(),
        x: 15.5,
        y: 64.0,
        z: 8.5,
        velocity: [0.0; 3],
    }));
    let out = p.collect_gate(&w, FURNACE, 100);
    assert!(matches!(out, Gate::Out(_)), "{out:?} {:?}", p.events);
    assert_eq!(
        noted(
            &p,
            "retreat loop: no return to (12, 64, 8) at danger health"
        ),
        1
    );
    assert_eq!(noted(&p, "retreat loop: return 1 of 1"), 0);
    assert_eq!(p.batch, Some((FURNACE, ItemKind::IronIngot, 3)));
    // Healed over the line, the one return is had again.
    let mut p = planner();
    w.player.health = Some(20.0);
    assert_eq!(p.collect_gate(&w, FURNACE, 100), Gate::Collect);
    assert_eq!(noted(&p, "retreat loop: return 1 of 1"), 1);
}

/// No hostile by the furnace: every collect goes ahead and nothing is counted.
#[test]
fn a_collect_with_no_foe_by_it_is_not_counted() {
    let mut p = planner();
    let w = flat();
    for tick in [100, 200, 300] {
        assert_eq!(p.collect_gate(&w, FURNACE, tick), Gate::Collect);
    }
    assert_eq!(noted(&p, "retreat loop"), 0);
}
