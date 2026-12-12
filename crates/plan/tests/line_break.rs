//! The line broken when cover fails (#168; docs/problems/under-fire.md wall 7). The exact case
//! `cases/168-arrow-skeleton`: five retreats to cover in 140 ticks from one skeleton 5.6 to 8.8
//! off, each "in cover" and each seen again within a second, 14 health to dead with no swing.
//! Seen again by the same shooter in the hold after a retreat, the bot puts a held block into
//! the shooter's line where it stands; with no block, one shooter alone and near is closed on.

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
    assert_eq!(p.closed_on, 0);
    // The block's update is awaited: no second click, no defend, the next tick.
    let _ = p.step(&w);
    assert!(matches!(p.task, Task::Idle));
    assert_eq!(p.line_blocks, 1);
}

#[test]
fn a_lone_shooter_near_is_closed_on_over_the_danger_line() {
    let table = goal_table();
    let mut w = shot_in_a_tunnel();
    // Blocks held or not: over the danger line the lone skeleton is fought.
    w.inventory.slots.insert(36, (ItemKind::Cobblestone, 16));
    let mut p = Plan::with_table(Aim::IronKit, Arc::clone(&table));
    let _ = p.step(&w);
    assert!(matches!(p.task, Task::Defend(_)));
    p.task = Task::Idle;
    let _ = p.step(&w);
    let Task::Defend(d) = &p.task else {
        panic!("no defend: {:?}", p.task.name());
    };
    assert_eq!(d.foe, 40);
    assert_eq!(d.stance, Stance::Fight);
    assert!(d.closing);
    assert_eq!(p.closed_on, 1);
    assert_eq!(said(&p, "closed on shooter: Skeleton 40"), 1);
    assert_eq!(said(&p, "line broken"), 0);
    // At the danger line with no block held: never closed on, said once, the retreat as before.
    let mut w = shot_in_a_tunnel();
    let mut p = Plan::with_table(Aim::IronKit, Arc::clone(&table));
    let _ = p.step(&w);
    p.task = Task::Idle;
    w.player.health = Some(table.survival.danger_health);
    let _ = p.step(&w);
    assert_eq!(p.closed_on, 0);
    assert_eq!(said(&p, "closed on shooter"), 0);
    assert_eq!(said(&p, "line not broken: no block held"), 1);
    assert_eq!(p.under_fire, 2);
}

/// Hurt at the danger line with a bow shooter still near, the hold does not end at its longest:
/// the case's bot walked out of a broken line at 4 health and died 40 ticks on.
#[test]
fn a_hurt_hold_with_a_shooter_near_outlasts_its_longest() {
    use plan::fire_hold::{self, HURT_MAX_TICKS, MAX_TICKS, Over};
    let table = goal_table();
    let r = &table.survival;
    let mut w = shot_in_a_tunnel();
    w.player.health = Some(4.0);
    // A shooter near this very tick: held on.
    assert_eq!(fire_hold::over(&w, r, 0, MAX_TICKS, MAX_TICKS), None);
    assert_eq!(
        fire_hold::over(&w, r, 0, HURT_MAX_TICKS, HURT_MAX_TICKS),
        Some(Over::Long)
    );
    // Over the danger line: its longest as before.
    w.player.health = Some(r.danger_health + 1.0);
    assert_eq!(
        fire_hold::over(&w, r, 0, MAX_TICKS, MAX_TICKS),
        Some(Over::Long)
    );
}
