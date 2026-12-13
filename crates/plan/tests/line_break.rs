//! The line broken when cover fails (#168; docs/problems/under-fire.md wall 7). The exact case
//! `cases/168-arrow-skeleton`: five retreats to cover in 140 ticks from one skeleton 5.6 to 8.8
//! off, each "in cover" and each seen again within a second, 14 health to dead with no swing.
//! Seen again by the same shooter in the hold after a retreat, the bot puts a held block into
//! the shooter's line where it stands; with no block held the retreat goes on as before.

use std::sync::Arc;

use data::{BlockKind, EntityKind, ItemKind};
use plan::defend::Stance;
use plan::line_break::{self, FAILED_TICKS};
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

/// Stone to y 63; a two-high tunnel along x from 0 to 10 at z 0, feet at y 20; the bot at its
/// west end (0.5, 20, 0.5) at 12 health, a skeleton 6 blocks east in the tunnel's line, an
/// arrow of its just landed.
fn shot_in_a_tunnel() -> World {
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
    for x in 0..=10 {
        carve(&mut w, (x, 20, 0));
        carve(&mut w, (x, 21, 0));
    }
    let pos = [0.5, 20.0, 0.5];
    w.body = Some(physics::Body {
        pos,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(pos);
    w.player.health = Some(12.0);
    w.player.food = Some(20);
    w.session.server_ticks = 1_000;
    w.step(&Event::Packet(S2c::AddEntity {
        id: 40,
        uuid: [0; 16],
        kind: EntityKind::Skeleton.id(),
        x: 6.5,
        y: 20.0,
        z: 0.5,
        velocity: [0.0; 3],
    }));
    w.hits.push(Hit {
        at_tick: 990,
        damage_type: "arrow".to_owned(),
        cause: Some(EntityKind::Skeleton),
        direct: None,
    });
    w
}

fn said(p: &Plan, start: &str) -> usize {
    p.events
        .iter()
        .filter(|e| e.what.starts_with(start))
        .count()
}

#[test]
fn cover_fails_only_for_the_same_shooter_soon_after() {
    assert!(!line_break::failed(None, 40, 100), "no retreat before");
    assert!(line_break::failed(Some((40, 100)), 40, 100 + FAILED_TICKS));
    assert!(
        !line_break::failed(Some((40, 100)), 40, 101 + FAILED_TICKS),
        "long ago"
    );
    assert!(
        !line_break::failed(Some((40, 100)), 41, 120),
        "another shooter"
    );
}

#[test]
fn seen_again_in_the_hold_at_the_danger_line_a_held_block_goes_into_the_line() {
    let table = goal_table();
    let mut w = shot_in_a_tunnel();
    // Cobblestone in the selected hotbar slot.
    w.inventory.slots.insert(36, (ItemKind::Cobblestone, 16));
    let mut p = Plan::with_table(Aim::IronKit, Arc::clone(&table));
    let _ = p.step(&w);
    // The first answer is the retreat to cover, as before: nothing placed.
    assert!(matches!(p.task, Task::Defend(_)), "{:?}", p.task.name());
    assert_eq!(p.under_fire, 1);
    assert_eq!(said(&p, "line broken"), 0);
    assert_eq!(p.fire_last.map(|f| f.0), Some(40));
    // "In cover", the defend over, another arrow taken (the danger line: no fight), and the
    // skeleton still has its line: cover failed.
    p.task = Task::Idle;
    w.player.health = Some(table.survival.danger_health);
    let _ = p.step(&w);
    assert!(matches!(p.task, Task::Idle), "{:?}", p.task.name());
    assert_eq!(p.under_fire, 1, "no second retreat");
    assert_eq!(
        said(&p, "line broken: block 1 at"),
        1,
        "{:?}",
        p.events.iter().map(|e| &e.what).collect::<Vec<_>>()
    );
    assert_eq!((p.line_blocks, p.line_breaks), (1, 1));
    // The block's update is awaited: no second click, no defend, the next tick.
    let _ = p.step(&w);
    assert!(matches!(p.task, Task::Idle));
    assert_eq!(p.line_blocks, 1);
}

#[test]
fn with_no_block_held_it_is_said_once_and_the_retreat_goes_on() {
    let table = goal_table();
    let w = shot_in_a_tunnel();
    let mut p = Plan::with_table(Aim::IronKit, Arc::clone(&table));
    let _ = p.step(&w);
    assert!(matches!(p.task, Task::Defend(_)));
    p.task = Task::Idle;
    let _ = p.step(&w);
    let Task::Defend(d) = &p.task else {
        panic!("no defend: {:?}", p.task.name());
    };
    assert_eq!(d.stance, Stance::Retreat);
    assert_eq!(p.under_fire, 2);
    assert_eq!(said(&p, "line not broken: no block held"), 1);
    assert_eq!(said(&p, "line broken"), 0);
}

/// With a bow shooter still near, the hold does not end at its longest: the case's bot walked
/// out of a broken line into the same skeleton and died 40 ticks on.
#[test]
fn a_hold_with_a_shooter_near_outlasts_its_longest() {
    use plan::fire_hold::{self, MAX_TICKS, NEAR_MAX_TICKS, Over};
    let table = goal_table();
    let r = &table.survival;
    let w = shot_in_a_tunnel();
    // A shooter near this very tick: held on, to the longer bound.
    assert_eq!(fire_hold::over(&w, r, 0, MAX_TICKS, MAX_TICKS), None);
    assert_eq!(
        fire_hold::over(&w, r, 0, NEAR_MAX_TICKS, NEAR_MAX_TICKS),
        Some(Over::Long)
    );
    // None near for a tick: its longest as before.
    assert_eq!(
        fire_hold::over(&w, r, 0, MAX_TICKS - 1, MAX_TICKS),
        Some(Over::Long)
    );
}

/// The pocket is closed in the hold with no line to the bot, and said once; the way out is
/// never the shooter's side.
#[test]
fn the_pocket_is_closed_in_the_hold_and_the_way_out_is_away_from_the_shooter() {
    let table = goal_table();
    let mut w = shot_in_a_tunnel();
    w.inventory.slots.insert(36, (ItemKind::Cobblestone, 16));
    let mut p = Plan::with_table(Aim::IronKit, Arc::clone(&table));
    let _ = p.step(&w);
    p.task = Task::Idle;
    let _ = p.step(&w);
    assert_eq!(p.line_blocks, 1);
    // The tunnel's east side shut at the feet and the head (the blocks landed): rock on the
    // other sides and over the head, so the pocket is closed.
    for y in [20, 21] {
        w.step(&Event::Packet(S2c::BlockUpdate {
            pos: (1, y, 0),
            state: state(BlockKind::Cobblestone),
        }));
    }
    w.ticks += 40;
    let _ = p.step(&w);
    assert!(matches!(p.task, Task::Idle), "{:?}", p.task.name());
    assert_eq!(
        said(&p, "line broken: pocket closed"),
        1,
        "{:?}",
        p.events.iter().map(|e| &e.what).collect::<Vec<_>>()
    );
    assert!(p.line_closed);
    // Sealed in, the skeleton has no line: it is not a foe to defend from.
    assert_eq!(line_break::unseeing(&w, &table.survival), vec![40]);
    w.ticks += 40;
    let _ = p.step(&w);
    assert_eq!(said(&p, "line broken: pocket closed"), 1);
    // Out: the skeleton is east; west, south and north are rock two off: the farthest, west.
    assert_eq!(
        line_break::exit_side(&w, (0, 20, 0), Some([6.5, 20.0, 0.5])),
        (-1, 0)
    );
    // The tunnel away ends 24 off, straight away from the shooter, at the feet's height.
    assert_eq!(
        line_break::away_target((0, 20, 0), [6.5, 20.0, 0.5]),
        (-24, 20, 0)
    );
    // A ground tunnelled away from refuses targets near it on the plane at any height, while
    // it is remembered.
    let grounds = [((150, 74, -49), 1_000)];
    assert!(line_break::ground_refuses(&grounds, (150, 111, -46), 2_000));
    assert!(!line_break::ground_refuses(
        &grounds,
        (150, 111, -20),
        2_000
    ));
    assert!(!line_break::ground_refuses(
        &grounds,
        (150, 111, -46),
        8_000
    ));
    // With an open cell two off to the south, that side.
    carve(&mut w, (0, 20, 2));
    assert_eq!(
        line_break::exit_side(&w, (0, 20, 0), Some([6.5, 20.0, 0.5])),
        (0, 1)
    );
}

/// cases/168-arrow-stairs (main b363550c merged): sealed with no pickaxe, the tunnel away was dug
/// by hand, sat at step 0 for 560 ticks beside the skeleton and opened on its side. With no
/// pickaxe held the pocket is kept: no tunnel, said once.
#[test]
fn sealed_with_no_pickaxe_the_pocket_is_kept_and_no_tunnel_begins() {
    let table = goal_table();
    let mut w = shot_in_a_tunnel();
    w.inventory.slots.insert(36, (ItemKind::Cobblestone, 16));
    assert!(!plan::holds_pickaxe(&w));
    let mut p = Plan::with_table(Aim::IronKit, Arc::clone(&table));
    let _ = p.step(&w);
    p.task = Task::Idle;
    let _ = p.step(&w);
    for y in [20, 21] {
        w.step(&Event::Packet(S2c::BlockUpdate {
            pos: (1, y, 0),
            state: state(BlockKind::Cobblestone),
        }));
    }
    w.ticks += 40;
    let _ = p.step(&w);
    assert!(p.line_closed, "the pocket is closed");
    // Past the wait before a tunnel away, the skeleton still near.
    w.ticks += 240;
    let _ = p.step(&w);
    w.ticks += 20;
    let _ = p.step(&w);
    let names: Vec<_> = p.events.iter().map(|e| &e.what).collect();
    assert_eq!(
        said(&p, "line not broken: no tunnel away, no pickaxe"),
        1,
        "{names:?}"
    );
    assert_eq!(said(&p, "line broken: tunnel away"), 0, "{names:?}");
    assert!(!matches!(p.task, Task::Stairs(_)), "{:?}", p.task.name());
}
