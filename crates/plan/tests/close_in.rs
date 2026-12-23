//! Close in (#168; docs/problems/under-fire.md wall 6): wide race 47819125662 lost 9 bots to
//! skeleton arrows in retreat-to-cover loops with the archer 2 to 10.4 off. Under fire from one
//! archer within `CLOSE_IN_RANGE` with health over the shooter retreat line, the plan fights it,
//! held to the danger line, noted; two archers, low health or a far one keep the retreat to
//! cover. An archer up a step the straight close-in cannot take is walked to by a route.

use std::sync::Arc;

use data::{BlockKind, EntityKind};
use plan::close_in;
use plan::defend::Stance;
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

/// Stone to y 63; a two-high tunnel along x from 0 to 14 at z 0, feet at y 20, with a side
/// pocket at x 1, z 1 out of the tunnel's line; the feet at (0.5, 20, 0.5), health `health`.
fn tunnel(health: f32) -> World {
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
    for x in 0..=14 {
        carve(&mut w, (x, 20, 0));
        carve(&mut w, (x, 21, 0));
    }
    carve(&mut w, (0, 20, 1));
    carve(&mut w, (0, 21, 1));
    let pos = [0.5, 20.0, 0.5];
    w.body = Some(physics::Body {
        pos,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(pos);
    w.player.health = Some(health);
    w.player.food = Some(20);
    w.session.server_ticks = 1_000;
    w
}

fn skeleton(w: &mut World, id: i32, pos: [f64; 3]) {
    w.step(&Event::Packet(S2c::AddEntity {
        id,
        uuid: [0; 16],
        kind: EntityKind::Skeleton.id(),
        x: pos[0],
        y: pos[1],
        z: pos[2],
        velocity: [0.0; 3],
    }));
}

fn arrow(w: &mut World, at_tick: u64) {
    w.hits.push(Hit {
        at_tick,
        damage_type: "arrow".to_owned(),
        cause: Some(EntityKind::Skeleton),
        direct: None,
    });
}

fn plan_on(w: &World) -> Plan {
    let mut p = Plan::with_table(Aim::IronKit, goal_table());
    let _ = p.step(w);
    p
}

#[test]
fn one_archer_near_with_health_is_closed_in_on() {
    let mut w = tunnel(16.0);
    skeleton(&mut w, 40, [8.5, 20.0, 0.5]);
    arrow(&mut w, 990);
    let p = plan_on(&w);
    let Task::Defend(d) = &p.task else {
        panic!("no defend: {:?}", p.task.name());
    };
    assert_eq!((d.foe, d.stance, d.closing), (40, Stance::Fight, true));
    assert_eq!((p.close_ins, p.under_fire), (1, 0));
    assert!(
        p.events
            .iter()
            .any(|e| e.what == "defend Skeleton 40 (close in)")
    );
    let table = goal_table();
    assert!(close_in::closing_line(&table.survival) < table.survival.shooter_retreat_health);
}

#[test]
fn low_health_two_archers_or_a_far_one_keep_the_cover() {
    // At the retreat line: to cover, as before.
    let mut w = tunnel(12.0);
    skeleton(&mut w, 40, [8.5, 20.0, 0.5]);
    arrow(&mut w, 990);
    let p = plan_on(&w);
    let Task::Defend(d) = &p.task else {
        panic!("no defend: {:?}", p.task.name());
    };
    assert_eq!(
        (d.stance, d.closing, p.close_ins, p.under_fire),
        (Stance::Retreat, false, 0, 1)
    );
    // Two archers in line: never closed in on; left as a group (wall 9), not walled against.
    let mut w = tunnel(16.0);
    skeleton(&mut w, 40, [8.5, 20.0, 0.5]);
    skeleton(&mut w, 41, [6.5, 20.0, 0.5]);
    arrow(&mut w, 990);
    let p = plan_on(&w);
    assert_eq!((p.close_ins, p.under_fire, p.group_leaves), (0, 0, 1));
    // One past the range.
    let mut w = tunnel(16.0);
    skeleton(&mut w, 40, [12.5, 20.0, 0.5]);
    arrow(&mut w, 990);
    const { assert!(close_in::CLOSE_IN_RANGE < 12.0) };
    let p = plan_on(&w);
    assert_eq!((p.close_ins, p.under_fire), (0, 1));
}

/// Under-fire wall 9 (race 51370327079 rs-l00-b13): one archer within `AT_HAND` at 12 health,
/// under the retreat line and over the danger line, is fought where it stands; at the danger
/// line, or with the archer a few blocks further, the cover stays.
#[test]
fn a_lone_archer_at_hand_is_struck_under_the_retreat_line() {
    let mut w = tunnel(12.0);
    skeleton(&mut w, 40, [3.5, 20.0, 0.5]);
    arrow(&mut w, 990);
    assert!(close_in::at_hand(&w, &goal_table().survival).is_some());
    let p = plan_on(&w);
    let Task::Defend(d) = &p.task else {
        panic!("no defend: {:?}", p.task.name());
    };
    assert_eq!((d.foe, d.stance, d.closing), (40, Stance::Fight, true));
    assert_eq!((p.at_hands, p.close_ins, p.under_fire), (1, 0, 0));
    assert!(
        p.events
            .iter()
            .any(|e| e.what == "defend Skeleton 40 (at hand)")
    );
    // At the danger line: never a fight.
    let table = goal_table();
    let mut w = tunnel(table.survival.danger_health);
    skeleton(&mut w, 40, [3.5, 20.0, 0.5]);
    arrow(&mut w, 990);
    assert!(close_in::at_hand(&w, &table.survival).is_none());
    assert_eq!(plan_on(&w).at_hands, 0);
    // Past the hand's reach at 12: to cover, as before.
    let mut w = tunnel(12.0);
    skeleton(&mut w, 40, [8.5, 20.0, 0.5]);
    arrow(&mut w, 990);
    let p = plan_on(&w);
    assert_eq!((p.at_hands, p.under_fire), (0, 1));
}

/// Under-fire wall 9 (race 51370327079 rs-l01-b00, rs-l01-b08): two archers with a line and no
/// arrow yet are left at once: a retreat with no wall, noted, their ground a danger; one
/// archer with a line and no arrow is no group, and nothing is begun.
#[test]
fn a_group_of_archers_with_a_line_is_left_before_the_first_arrow() {
    let table = goal_table();
    let mut w = tunnel(20.0);
    skeleton(&mut w, 40, [12.5, 20.0, 0.5]);
    assert_eq!(close_in::group(&w, &table.survival), None, "one archer");
    let p = plan_on(&w);
    assert_eq!(p.group_leaves, 0);
    skeleton(&mut w, 41, [10.5, 20.0, 0.5]);
    let g = close_in::group(&w, &table.survival).unwrap();
    assert_eq!((g.0, g.1, g.3), (41, EntityKind::Skeleton, 2));
    let p = plan_on(&w);
    let Task::Defend(d) = &p.task else {
        panic!("no defend: {:?}", p.task.name());
    };
    assert_eq!(
        (d.foe, d.stance, d.closing, d.fired_on),
        (41, Stance::Retreat, false, false)
    );
    assert_eq!((p.group_leaves, p.under_fire, p.close_ins), (1, 0, 0));
    assert!(
        p.events
            .iter()
            .any(|e| e.what == "defend Skeleton 41 (a group of archers)")
    );
    assert!(
        p.dangers
            .iter()
            .any(|(c, _, r)| *c == (10, 20, 0) && *r == close_in::GROUP_RANGE),
        "the group's ground waits: {:?}",
        p.dangers
    );
}

/// rs-l04-b09: the fight gave its archer up after a second, "no way" to it 1.5 over the eye.
/// An archer on a ledge a step up the tunnel is reached by a route.
#[test]
fn an_archer_up_a_step_has_a_route_in() {
    let mut w = tunnel(20.0);
    carve(&mut w, (4, 22, 0));
    for x in 5..=14 {
        carve(&mut w, (x, 22, 0));
        w.step(&Event::Packet(S2c::BlockUpdate {
            pos: (x, 20, 0),
            state: state(BlockKind::Stone),
        }));
    }
    assert!(close_in::routes(EntityKind::Skeleton, 8.0));
    assert!(
        !close_in::routes(EntityKind::Blaze, 8.0),
        "blazes keep their own fight"
    );
    assert!(!close_in::routes(EntityKind::Skeleton, 12.0));
    let Some(walk) = close_in::route(&w, (9, 21, 0), 1_000) else {
        let mut walk = plan::walk::Walk::new(
            (9, 21, 0),
            plan::path::Goal::Near {
                pos: (9, 21, 0),
                range: close_in::ROUTE_NEAR,
            },
            plan::walk::Arrive::Goal,
            1_000,
        );
        let routed = walk.route_now(&w, 1_000);
        panic!("no route up the step: {routed} {:?}", walk.route);
    };
    assert_eq!(walk.target, (9, 21, 0));
}
