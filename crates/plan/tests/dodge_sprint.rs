//! Issue 70's wall L5 (docs/problems/strafe.md): a dragon knock or charge dodge sprints. The look
//! stays on the dragon only where a sprinting move can watch it (within `moves::SPRINT_WATCH` of
//! the way); with the dragon behind the way the dodge faces its way, forward alone, the sprint
//! asked. Fireball dodges keep the look (tests/strafe.rs).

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
/// `EnderDragonPhase` ids: takeoff 4, charging the player 8.
const TAKEOFF: i32 = 4;
const CHARGING: i32 = 8;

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

/// The End with a flat floor round the fountain, the bot's feet at `feet`, fed and whole.
fn end_at(feet: [f64; 3]) -> World {
    let mut sections = vec![section(BlockKind::EndStone); 4];
    sections.extend(std::iter::repeat_n(section(BlockKind::Air), 12));
    let col = Arc::new(Column { min_y: 0, sections });
    let mut w = World::new();
    w.step(&Event::Packet(S2c::Login {
        entity_id: 1,
        view_distance: 8,
        simulation_distance: 8,
        dimension_type: 2,
        dimension: "minecraft:the_end".to_owned(),
        game_type: 0,
    }));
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

/// The dragon at `at` in `phase`, facing `yaw`.
fn with_dragon(w: &mut World, at: [f64; 3], phase: i32, yaw: f32) {
    w.step(&Event::Packet(S2c::AddEntity {
        id: DRAGON,
        uuid: [0; 16],
        kind: EntityKind::EnderDragon.id(),
        x: at[0],
        y: at[1],
        z: at[2],
        velocity: [0.0; 3],
    }));
    w.step(&Event::Packet(S2c::SetEntityData {
        id: DRAGON,
        entries: vec![(9, MetaValue::Float(200.0)), (16, MetaValue::Int(phase))],
    }));
    w.step(&Event::Packet(S2c::MoveEntityRot { id: DRAGON, yaw }));
}

fn off(a: f64, b: f64) -> f64 {
    moves::wrap(a - b).abs()
}

const F: Keys = Keys {
    forward: true,
    back: false,
    left: false,
    right: false,
};

/// The first tick of `p`'s dodge in `w` that moves the body.
fn first_move(p: &mut Plan, w: &World) -> physics::Controls {
    for t in 0..5 {
        let c = p.charge_step(w, t).expect("dodging");
        if moves::heading(&c).is_some() {
            return c;
        }
    }
    panic!("no move within five ticks: {:?}", p.events_since(0));
}

fn strafe_notes(p: &Plan) -> Vec<(String, String)> {
    p.events_since(0)
        .iter()
        .filter(|e| e.what.starts_with("strafe: "))
        .map(|e| (e.what.clone(), e.why.clone()))
        .collect()
}

#[test]
fn a_charge_dodge_square_to_the_dragon_is_watched_and_sprints() {
    // The charge from the west along z 0.5, the dodge south to (12, 64, 12): the dragon 90 off
    // the way, inside SPRINT_WATCH, so the look stays 45 toward it, forward and left, sprinting.
    let feet = [12.5, 64.0, 0.5];
    let dragon = [-17.5, 64.0, 0.5];
    let mut w = end_at(feet);
    with_dragon(&mut w, dragon, CHARGING, 90.0);
    let mut p = Plan::new(Aim::Race);
    p.bunker = Some([60, 60, 60]);
    let c = first_move(&mut p, &w);
    assert_eq!(p.dragon.dodge_to, Some([12, 64, 12]));
    assert!(off(moves::heading(&c).unwrap(), 0.0) < 1e-6, "{c:?}");
    assert!(off(c.yaw, yaw_to(feet, dragon)) <= 45.0 + 1e-6, "{c:?}");
    assert!(c.forward && c.left && !c.back && c.sprint, "{c:?}");
    let notes = strafe_notes(&p);
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert_eq!(
        notes[0].0,
        "strafe: charge dodge to [12, 64, 12], look held on the dragon (keys F+L, sprint asked)"
    );
    assert!(
        notes[0]
            .1
            .ends_with("; knock and charge dodges: 1 ticks, 0 faced, 0 sprinted"),
        "{notes:?}"
    );
    // The pace gate is told this tick is a knock or charge dodge's.
    assert_eq!(p.dragon.sprint_first_tick, p.dragon.dodge_tick);
    assert_eq!(p.dragon.dodge_faced_ticks, 0);
}

#[test]
fn a_takeoff_knock_dodge_away_from_the_dragon_faces_its_way_and_sprints() {
    // The bot 6 east of the dragon taking off from the fountain, facing south: the knock dodge
    // goes along x, away from it. #70 backed off facing the dragon (keys B, no sprint: races
    // 46871105397 and 46878662213: 50 of 87 blows after a dodge came after one keyed B, B+L or
    // B+R); now it faces its way.
    let feet = [6.5, 64.0, 0.5];
    let dragon = [0.5, 67.0, 0.5];
    let mut w = end_at(feet);
    with_dragon(&mut w, dragon, TAKEOFF, 0.0);
    assert!(plan::dragon::knock_risk(&w, feet).is_some());
    let mut p = Plan::new(Aim::Race);
    p.bunker = Some([60, 60, 60]);
    let c = first_move(&mut p, &w);
    let way = moves::heading(&c).expect("a move");
    let threat = yaw_to(feet, dragon);
    assert!(
        off(way, threat) > moves::SPRINT_WATCH,
        "the dragon behind the way: way {way}, threat {threat}, to {:?}",
        p.dragon.dodge_to
    );
    assert_eq!(moves::keys_of(&c), F, "{c:?}");
    assert!(c.sprint, "{c:?}");
    assert!(off(c.yaw, way) < 1e-6, "{c:?}");
    let notes = strafe_notes(&p);
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(
        notes[0].0.starts_with("strafe: knock dodge to "),
        "{notes:?}"
    );
    assert!(
        notes[0]
            .0
            .ends_with(", faced its way to sprint, the dragon behind (keys F, sprint asked)"),
        "{notes:?}"
    );
    assert!(
        notes[0]
            .1
            .ends_with("; knock and charge dodges: 1 ticks, 1 faced, 0 sprinted"),
        "{notes:?}"
    );
    assert_eq!(p.dragon.dodge_faced_ticks, 1);
    assert_eq!(p.dragon.sprint_first_tick, p.dragon.dodge_tick);
}

#[test]
fn a_walk_whose_look_yields_faces_its_way_with_the_threat_behind() {
    // A threat due south (+z), a walk away north (-z). `look_at` backs off facing it (keys B,
    // tests/strafe.rs); `look_at_sprinting` faces north, forward alone, the sprint asked.
    let feet = [12.5, 64.0, 0.5];
    let threat = [12.5, 64.0, 6.5];
    let w = end_at(feet);
    let cell = (12, 64, -6);
    let mut wk = Walk::new(cell, Goal::Block { pos: cell }, Arrive::Goal, 0);
    wk.look_at_sprinting(Some(threat));
    let mut moved = None;
    for t in 0..5 {
        let (c, status) = wk.step(&w, t);
        assert_eq!(status, TaskStatus::Running);
        if moves::heading(&c).is_some() {
            moved = Some(c);
            break;
        }
    }
    let c = moved.expect("a move within five ticks");
    assert!(off(moves::heading(&c).unwrap(), 180.0) < 1e-6, "{c:?}");
    assert_eq!(moves::keys_of(&c), F, "{c:?}");
    assert!(off(c.yaw, 180.0) < 1e-6 && c.sprint, "{c:?}");
    let held = wk.more.held.expect("the hold made");
    assert!(held.faced, "{held:?}");
    assert_eq!(held.words(), "keys F, sprint asked");
}
