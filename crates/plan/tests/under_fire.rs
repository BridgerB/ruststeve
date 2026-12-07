//! Under fire (#168, #175; docs/problems/under-fire.md): wide race 47626280828 lost 16 bots to
//! skeleton arrows while they smelted, crafted, cut stairs or ate, because a shooter past
//! `defend_radius` under `engage_health` had no answer at all. A bot an arrow hit within
//! `UNDER_FIRE_TICKS`, with a bow shooter in range that has a line to it, defends: a retreat to
//! cover, noted. Not without the arrow, not once the arrow is old, not from a shooter sealed in
//! rock.

use std::sync::Arc;

use data::{BlockKind, EntityKind, ItemKind};
use plan::defend::{self, Stance, UNDER_FIRE_TICKS};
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

/// Stone to y 63; a two-high tunnel along x from 0 to 10 at z 0, feet at y 20, with a side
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
    for x in 0..=10 {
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

#[test]
fn an_arrow_with_a_shooter_in_line_is_under_fire() {
    let table = goal_table();
    let r = &table.survival;
    let mut w = tunnel(12.0);
    skeleton(&mut w, 40, [8.5, 20.0, 0.5]);
    assert_eq!(defend::under_fire(&w, r), None, "no arrow: not under fire");
    arrow(&mut w, 990);
    let (id, kind, d) = defend::under_fire(&w, r).expect("shot, in line");
    assert_eq!((id, kind), (40, EntityKind::Skeleton));
    assert!((d - 8.0).abs() < 1e-6, "{d}");
    // The arrow old: over.
    w.session.server_ticks = 990 + UNDER_FIRE_TICKS + 1;
    assert_eq!(defend::under_fire(&w, r), None, "the arrow is old");
    // A shooter with no line to the body (sealed in rock beside the tunnel) is no fire.
    let mut w = tunnel(12.0);
    skeleton(&mut w, 41, [5.5, 20.0, 3.5]);
    arrow(&mut w, 990);
    assert_eq!(defend::under_fire(&w, r), None, "sealed: no line");
}

#[test]
fn shot_under_the_engage_line_the_plan_retreats_to_cover_and_notes_it() {
    let table = goal_table();
    let mut w = tunnel(12.0);
    skeleton(&mut w, 40, [8.5, 20.0, 0.5]);
    arrow(&mut w, 990);
    let mut p = Plan::with_table(Aim::IronKit, Arc::clone(&table));
    let _ = p.step(&w);
    let Task::Defend(d) = &p.task else {
        panic!("no defend under fire: {:?}", p.task.name());
    };
    assert_eq!(d.stance, Stance::Retreat);
    assert_eq!(d.foe, 40);
    // The fight's own note: still on the fight, or already in the ledger if it stepped.
    assert!(
        d.notes
            .iter()
            .chain(p.events.iter().map(|e| &e.what))
            .any(|n| n.starts_with("under fire: Skeleton 40")),
        "{:?} {:?}",
        d.notes,
        p.events
    );
    assert_eq!(p.under_fire, 1);
    assert!(
        p.events
            .iter()
            .any(|e| e.what == "defend Skeleton 40 (under fire)")
    );
    // Not shot: no defend at this range and health (the engage line), as before.
    let mut w = tunnel(12.0);
    skeleton(&mut w, 40, [8.5, 20.0, 0.5]);
    let mut p = Plan::with_table(Aim::IronKit, table);
    let _ = p.step(&w);
    assert!(!matches!(p.task, Task::Defend(_)));
    assert_eq!(p.under_fire, 0);
}

/// Race 47649430534: the retreat reached cover 21 times in two bots and each time the next task
/// walked back out into the skeleton's line. After an under-fire defend the planner holds where
/// it is, no task chosen, until healed (or clear, or a minute), and notes the hold's begin and
/// end.
#[test]
fn after_fire_the_plan_holds_until_healed() {
    use plan::fire_hold::{self, CLEAR_TICKS, MAX_TICKS, Over};
    let table = goal_table();
    let mut w = tunnel(12.0);
    skeleton(&mut w, 40, [8.5, 20.0, 0.5]);
    arrow(&mut w, 990);
    let mut p = Plan::with_table(Aim::IronKit, Arc::clone(&table));
    let _ = p.step(&w);
    assert!(matches!(p.task, Task::Defend(_)));
    assert_eq!(p.fire_holds, 1);
    assert!(p.events.iter().any(|e| e.what == "fire hold: begun"));
    // In cover now (the defend over), the arrow old: no task chosen while it holds.
    p.task = Task::Idle;
    w.session.server_ticks = 1_300;
    let _ = p.step(&w);
    assert!(matches!(p.task, Task::Idle), "{:?}", p.task.name());
    assert!(p.fire_held_ticks >= 1);
    // Healed with the skeleton still near (the reopened #168, race 47722087854: healed ended
    // 168 of 179 holds, 100 within 20 ticks, and the next task walked back into the line): held,
    // and the keep noted once.
    // The plan's clock is the client's tick count (`World::ticks`), not the server's.
    let t = w.ticks;
    w.player.health = Some(20.0);
    assert!(p.fire_hold_step(&w, t + 20));
    assert!(p.fire_hold_step(&w, t + 40));
    let kept = |p: &Plan| {
        p.events
            .iter()
            .filter(|e| e.what == "fire hold: healed, kept (a shooter near)")
            .count()
    };
    assert_eq!(kept(&p), 1);
    assert!(p.events.iter().all(|e| e.what != "fire hold: over, healed"));
    // The skeleton gone: healed ends it, noted, and work goes on (the step alone: at full health
    // the skeleton is a foe the plain fight may take first).
    w.entities.retain(|_, e| e.kind != EntityKind::Skeleton);
    assert!(!p.fire_hold_step(&w, t + 60));
    assert!(p.fire_hold.is_none());
    assert!(p.events.iter().any(|e| e.what == "fire hold: over, healed"));
    // The ends, each alone.
    let r = &table.survival;
    let mut w = tunnel(10.0);
    assert_eq!(fire_hold::over(&w, r, 0, 0, CLEAR_TICKS), Some(Over::Clear));
    assert_eq!(fire_hold::over(&w, r, 0, 100, 150), None);
    assert_eq!(
        fire_hold::over(&w, r, 0, MAX_TICKS, MAX_TICKS),
        Some(Over::Long)
    );
    w.player.health = Some(r.engage_health);
    assert_eq!(fire_hold::over(&w, r, 0, 100, 150), Some(Over::Healed));
    // Healed, but a shooter near this very tick: held.
    assert_eq!(fire_hold::over(&w, r, 0, 150, 150), None);
}

/// Race 47756993593 rs-l01-b01: unseen at the edge of a skeleton's sight, the retreat ended short
/// of the cell it chose, the next tick showed the body again, and the planner began another
/// defend: five of 0 ticks in 40, nine arrows in 900 ticks. A cover walk in hand goes on to its
/// cell, noted once; and the feet's own cell is never the cover chosen (65 of 451 retreats in two
/// races walked to the cell they stood in).
#[test]
fn a_cover_walk_goes_on_past_the_edge_of_sight() {
    let table = goal_table();
    let r = &table.survival;
    let mut w = tunnel(12.0);
    skeleton(&mut w, 40, [8.5, 20.0, 0.5]);
    arrow(&mut w, 990);
    let fire = defend::under_fire(&w, r).expect("shot, in line");
    let tick = w.ticks;
    let mut d = plan::defend::Defend::under_fire(&w, fire, r, tick);
    let (_, _, status) = d.step(&w, r, tick);
    assert_eq!(status, plan::defend::DefendStatus::Running);
    let target = d
        .cover
        .as_ref()
        .map(|walk| walk.target)
        .expect("a cover walk");
    assert_ne!(target, (0, 20, 0), "not the feet's own cell");
    // The line shut before the body is there (the body unmoved, short of its cell).
    for y in [20, 21] {
        w.step(&Event::Packet(S2c::BlockUpdate {
            pos: (4, y, 0),
            state: state(BlockKind::Stone),
        }));
    }
    let (_, _, status) = d.step(&w, r, tick + 1);
    assert_eq!(status, plan::defend::DefendStatus::Running, "{:?}", d.notes);
    assert!(
        d.notes.iter().all(|n| !n.starts_with("in cover at")),
        "{:?}",
        d.notes
    );
    let kept = |d: &plan::defend::Defend| {
        d.notes
            .iter()
            .filter(|n| n.starts_with("cover walk kept past the edge"))
            .count()
    };
    assert_eq!(kept(&d), 1);
    let _ = d.step(&w, r, tick + 2);
    assert!(kept(&d) <= 1, "noted once a walk: {:?}", d.notes);
}

/// #168's fifth wall (race 47767104105 rs-l01-b00): each cover cell reached was seen again once
/// the skeleton walked, five cells in 400 ticks, to death. Under fire again in a hold that already
/// went to cover, a held block goes into the cell the line comes in through, noted.
#[test]
fn under_fire_again_in_a_hold_the_line_is_sealed() {
    let table = goal_table();
    let mut w = tunnel(12.0);
    w.inventory.slots.insert(36, (ItemKind::Cobblestone, 32));
    skeleton(&mut w, 40, [8.5, 20.0, 0.5]);
    arrow(&mut w, 990);
    let mut p = Plan::with_table(Aim::IronKit, Arc::clone(&table));
    // The first: to cover.
    let _ = p.step(&w);
    assert!(matches!(p.task, Task::Defend(_)), "{:?}", p.task.name());
    assert_eq!(p.fire_hold_defends, 1);
    assert!(p.events.iter().all(|e| !e.what.starts_with("fire seal")));
    // Seen again with the arrow fresh (the defend over, the body where it was): sealed.
    let sealed = (0..6).any(|_| {
        p.task = Task::Idle;
        let _ = p.step(&w);
        p.events
            .iter()
            .any(|e| e.what.starts_with("fire seal 1 at"))
    });
    assert!(
        sealed,
        "{:?}",
        p.events.iter().map(|e| &e.what).collect::<Vec<_>>()
    );
    assert!(p.fire_hold_defends >= 2);
    assert_eq!(p.fire_seals, 1);
    assert!(matches!(p.task, Task::Idle), "{:?}", p.task.name());
}
