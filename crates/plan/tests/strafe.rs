//! Issue 70 (docs/problems/strafe.md): moving while looking elsewhere, at the planner's level on
//! hand-built End worlds. A dodge moves sideways with its eyes held on the threat, the sprint
//! still asked; a retreat backs off facing the threat; a walk with no look is the walk it was.

use std::sync::Arc;

use data::{BlockKind, EntityKind};
use plan::moves::{self, Keys};
use plan::path::Goal;
use plan::walk::{Arrive, TaskStatus, Walk, yaw_to};
use plan::{Aim, Plan};
use protocol::S2c;
use protocol::chunk::{Column, Paletted, Section};
use protocol::metadata::MetaValue;
use world::{Event, World};

const DRAGON: i32 = 41;
const FIREBALL: i32 = 51;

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

/// End stone to y 63, air over it.
fn column() -> Column {
    let mut sections = vec![section(BlockKind::EndStone); 4];
    sections.extend(std::iter::repeat_n(section(BlockKind::Air), 12));
    Column { min_y: 0, sections }
}

/// The End with a flat floor round the fountain, the bot's feet at `feet`, fed and whole.
fn end_at(feet: [f64; 3]) -> World {
    let mut w = World::new();
    w.step(&Event::Packet(S2c::Login {
        entity_id: 1,
        view_distance: 8,
        simulation_distance: 8,
        dimension_type: 2,
        dimension: "minecraft:the_end".to_owned(),
        game_type: 0,
    }));
    let col = Arc::new(column());
    for x in -2..=1 {
        for z in -2..=1 {
            w.step(&Event::Packet(S2c::LevelChunkWithLight {
                x,
                z,
                column: Arc::clone(&col),
            }));
        }
    }
    w.body = Some(physics::Body {
        pos: feet,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(feet);
    w.player.health = Some(20.0);
    w.player.food = Some(20);
    w
}

fn add(w: &mut World, id: i32, kind: EntityKind, at: [f64; 3]) {
    w.step(&Event::Packet(S2c::AddEntity {
        id,
        uuid: [0; 16],
        kind: kind.id(),
        x: at[0],
        y: at[1],
        z: at[2],
        velocity: [0.0; 3],
    }));
}

/// The strafing dragon at `dragon_at` and its fireball at `at` flying along `v`.
fn fireball_world(feet: [f64; 3], dragon_at: [f64; 3], at: [f64; 3], v: [f64; 3]) -> World {
    let mut w = end_at(feet);
    add(&mut w, DRAGON, EntityKind::EnderDragon, dragon_at);
    w.step(&Event::Packet(S2c::SetEntityData {
        id: DRAGON,
        entries: vec![(9, MetaValue::Float(200.0)), (16, MetaValue::Int(1))],
    }));
    w.step(&Event::Packet(S2c::MoveEntityRot {
        id: DRAGON,
        yaw: 90.0,
    }));
    add(&mut w, FIREBALL, EntityKind::DragonFireball, at);
    if let Some(e) = w.entities.get_mut(&FIREBALL) {
        e.velocity = Some(v);
    }
    w
}

fn off(a: f64, b: f64) -> f64 {
    moves::wrap(a - b).abs()
}

#[test]
fn a_dodge_moves_sideways_with_the_look_held_on_the_fireball() {
    // The fireball comes from the west (-x) flying east along z 0.5; the dodge goes south to
    // (12, 64, 6), square to its flight: the look 45 toward the fireball, forward and left held,
    // the sprint asked.
    let feet = [12.5, 64.0, 0.5];
    let fireball = [-10.5, 74.0, 0.5];
    let w = fireball_world(feet, [-30.5, 80.0, 0.5], fireball, [1.0, -0.3, 0.0]);
    let mut p = Plan::new(Aim::Race);
    p.bunker = Some([60, 60, 60]);
    // The first tick plans the walk; the move comes on the next.
    let mut moved = None;
    for t in 0..5 {
        let c = p.charge_step(&w, t).expect("dodging");
        if moves::heading(&c).is_some() {
            moved = Some(c);
            break;
        }
    }
    let c = moved.expect("a move within five ticks");
    assert_eq!(p.dragon.dodge_to, Some([12, 64, 6]));
    // Sideways: the body goes south (yaw 0), square to the flight east.
    let way = moves::heading(&c).expect("a move");
    assert!(off(way, 0.0) < 1e-6, "way {way}: {c:?}");
    // The eyes within 45 of the fireball, and the keys forward and a side with the sprint wish.
    let threat = yaw_to(feet, fireball);
    assert!(off(c.yaw, threat) <= 45.0 + 1e-6, "{c:?}");
    assert_eq!(
        moves::keys_of(&c),
        Keys {
            forward: true,
            back: false,
            left: true,
            right: false,
        }
    );
    assert!(c.sprint, "{c:?}");
    let note = p
        .events_since(0)
        .iter()
        .find(|e| e.what.starts_with("strafe: "))
        .map(|e| e.what.clone());
    assert_eq!(
        note.as_deref(),
        Some(
            "strafe: fireball dodge to [12, 64, 6], look held on the fireball (keys F+L, sprint asked)"
        )
    );
    assert_eq!(p.dragon.strafe_ticks, 1);
    assert_eq!(p.dragon.strafe_sprint_ticks, 1);
    // One note a dodge: the next tick moves the same way and writes none.
    let c = p.charge_step(&w, 9).expect("dodging");
    assert!(moves::heading(&c).is_some());
    assert_eq!(
        p.events_since(0)
            .iter()
            .filter(|e| e.what.starts_with("strafe: "))
            .count(),
        1
    );
}

#[test]
fn a_retreat_backs_off_facing_the_threat() {
    // A foe due south (+z) and a walk away north (-z): back held, the eyes on the foe, no
    // sprint (no forward impulse). The retreat's own wiring comes with the retreat walls.
    let feet = [12.5, 64.0, 0.5];
    let foe = [12.5, 64.0, 6.5];
    let w = end_at(feet);
    let cell = (12, 64, -6);
    let mut wk = Walk::new(cell, Goal::Block { pos: cell }, Arrive::Goal, 0);
    wk.look_at(Some(foe));
    let mut moved = None;
    for t in 0..5 {
        let (c, status) = wk.step(&w, t);
        assert_eq!(status, TaskStatus::Running);
        if moves::heading(&c).is_some() {
            moved = Some(c);
            break;
        }
        // Still while it plans, its eyes already on the foe.
        assert!(off(c.yaw, 0.0) < 1e-6, "{c:?}");
    }
    let c = moved.expect("a move within five ticks");
    let way = moves::heading(&c).expect("a move");
    assert!(off(way, 180.0) < 1e-6, "backs off north: {way} {c:?}");
    assert!(off(c.yaw, yaw_to(feet, foe)) < 1e-6, "faces the foe: {c:?}");
    assert_eq!(
        moves::keys_of(&c),
        Keys {
            forward: false,
            back: true,
            left: false,
            right: false,
        }
    );
    assert!(!c.sprint, "no sprint backward: {c:?}");
    let held = wk.more.held.expect("the hold made");
    assert_eq!(held.words(), "keys B, no sprint");
}

#[test]
fn a_walk_with_no_look_is_the_walk_it_was() {
    let feet = [12.5, 64.0, 0.5];
    let w = end_at(feet);
    let cell = (18, 64, 3);
    let mut plain = Walk::new(cell, Goal::Block { pos: cell }, Arrive::Goal, 0);
    let mut none = plain.clone();
    none.look_at(None);
    for t in 0..6 {
        let a = plain.step(&w, t);
        let b = none.step(&w, t);
        assert_eq!(a, b, "tick {t}");
        assert!(!a.0.back && !a.0.left && !a.0.right, "forward only: {a:?}");
        assert!(none.more.held.is_none());
    }
}

// The retreat's look (`Plan::retreat_facing`): a creeper retreat the pace gate left walking backs
// off facing the creeper.

const CREEPER: i32 = 801;

fn goal_table() -> Arc<plan::make::Table> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let goals: plan::make::Goals = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    Arc::new(plan::make::Table::new(&goals).unwrap())
}

/// The overworld: stone to y 63, air over it, the feet at (8.5, 64, 8.5), a `kind` 6 south.
fn field_with(kind: EntityKind) -> World {
    let mut sections = vec![section(BlockKind::Stone); 4];
    sections.extend(std::iter::repeat_n(section(BlockKind::Air), 12));
    let col = Arc::new(Column { min_y: 0, sections });
    let mut w = World::new();
    w.step(&Event::Packet(S2c::Login {
        entity_id: 1,
        view_distance: 8,
        simulation_distance: 3,
        dimension_type: 0,
        dimension: plan::home::OVERWORLD.to_owned(),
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
    w.player.food = Some(6);
    add(&mut w, CREEPER, kind, [8.5, 64.0, 14.5]);
    w
}

/// A planner holding a retreat from the mob `kind` in `w`.
fn retreating(w: &World, kind: EntityKind) -> Plan {
    let table = goal_table();
    let mut d = plan::defend::Defend::new(w, CREEPER, kind, &table.survival, 0);
    d.stance = plan::defend::Stance::Retreat;
    let mut p = Plan::with_table(Aim::Race, table);
    p.task = plan::Task::Defend(Box::new(d));
    p
}

/// The retreat's own move: straight away north (yaw 180), forward, the sprint as the gate left it.
fn away(sprint: bool) -> physics::Controls {
    physics::Controls {
        forward: true,
        yaw: 180.0,
        sprint,
        ..physics::Controls::default()
    }
}

#[test]
fn a_creeper_retreat_with_no_sprint_backs_off_facing_it() {
    let w = field_with(EntityKind::Creeper);
    let mut p = retreating(&w, EntityKind::Creeper);
    let c = p.retreat_facing(&w, away(false));
    assert_eq!(
        moves::keys_of(&c),
        Keys {
            forward: false,
            back: true,
            left: false,
            right: false,
        }
    );
    assert!(off(c.yaw, 0.0) < 1e-6, "faces the creeper, south: {c:?}");
    assert!(
        off(moves::heading(&c).unwrap(), 180.0) < 1e-6,
        "still north: {c:?}"
    );
    assert!(!c.sprint);
    assert_eq!(
        p.events
            .iter()
            .filter(|e| e.what == "strafe: retreat backs off facing the creeper (keys B, no sprint)")
            .count(),
        1,
        "{:?}",
        p.events
    );
    // The sprint had: faced the way, untouched.
    assert_eq!(p.retreat_facing(&w, away(true)), away(true));
    // Refused again: a flip, noted.
    let _ = p.retreat_facing(&w, away(false));
    assert_eq!(p.facing.ticks, 2);
    assert_eq!(p.facing.flips, 1);
    assert_eq!(
        p.events
            .iter()
            .filter(|e| e.what.starts_with("strafe: retreat backs off"))
            .count(),
        2
    );
    // A zombie retreat (not never_fight): untouched.
    let z = field_with(EntityKind::Zombie);
    let mut q = retreating(&z, EntityKind::Zombie);
    assert_eq!(q.retreat_facing(&z, away(false)), away(false));
    assert!(!q.events.iter().any(|e| e.what.starts_with("strafe: ")));
}

#[test]
fn a_creeper_retreat_backing_into_a_step_gets_over_it() {
    // A step a block high across the way north, a block and a bit behind the feet, deep enough
    // that the back-off stays on it to the end.
    let mut w = field_with(EntityKind::Creeper);
    for x in 4..=12 {
        for z in -20..=6 {
            w.step(&Event::Packet(S2c::BlockUpdate {
                pos: (x, 64, z),
                state: state(BlockKind::Stone),
            }));
        }
    }
    let mut p = retreating(&w, EntityKind::Creeper);
    let mut backed = 0;
    for t in 1..80u64 {
        w.ticks = t;
        let Some(body) = w.body else { break };
        // The retreat's move: away north, jumping when blocked (`walk::toward`'s rule).
        let mine = physics::Controls {
            jump: body.horizontal_collision,
            ..away(false)
        };
        let c = p.retreat_facing(&w, mine);
        backed += u32::from(c.back);
        let next = {
            let solid = |x, y, z| w.solid(x, y, z);
            let fluid = |x, y, z| w.fluid(x, y, z);
            let surface = |x, y, z| w.surface(x, y, z);
            physics::step_fed(&solid, &fluid, &surface, &body, &c, w.player.food)
        };
        w.body = Some(next);
    }
    let end = w.body.map(|b| b.pos).unwrap_or_default();
    assert!(backed > 0, "backed off with the back key");
    assert!(end[1] >= 65.0 - 1e-9, "up on the step: {end:?}");
    assert!(end[2] < 6.0, "past its edge: {end:?}");
}
