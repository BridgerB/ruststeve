//! Under fire (#168, #175; docs/problems/under-fire.md): wide race 47626280828 lost 16 bots to
//! skeleton arrows while they smelted, crafted, cut stairs or ate, because a shooter past
//! `defend_radius` under `engage_health` had no answer at all. A bot an arrow hit within
//! `UNDER_FIRE_TICKS`, with a bow shooter in range that has a line to it, defends: a retreat to
//! cover, noted. Not without the arrow, not once the arrow is old, not from a shooter sealed in
//! rock.

use std::sync::Arc;

use data::{BlockKind, EntityKind};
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
    // Healed: over, noted, and work goes on (the step alone: at full health the skeleton is a
    // foe the plain fight may take first).
    w.player.health = Some(20.0);
    assert!(!p.fire_hold_step(&w, 1_320));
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
}

/// #168: shot under the danger line with no melee foe, the retreat digs in (a shaft sealed over
/// the head stops arrows) instead of stepping between cover cells two archers keep finding. Race
/// 48334006171 (`414d5da8`, rs-l02-b02's prewall case): rs-l01-b00 and rs-l04-b00 died at 4 to
/// 9 health, each "retreat to cover" 1 block off with "2 shooters see the bot".
#[test]
fn shot_under_the_danger_line_the_retreat_digs_in() {
    let table = goal_table();
    let mut w = tunnel(4.0);
    w.inventory
        .slots
        .insert(36, (data::ItemKind::StonePickaxe, 1));
    w.inventory
        .slots
        .insert(37, (data::ItemKind::Cobblestone, 32));
    skeleton(&mut w, 40, [8.5, 20.0, 0.5]);
    arrow(&mut w, 990);
    let mut p = Plan::with_table(Aim::IronKit, Arc::clone(&table));
    let mut seen = Vec::new();
    for t in 0..4 {
        w.ticks = t;
        let _ = p.step(&w);
        if let Task::Defend(d) = &p.task {
            seen.extend(d.notes.iter().cloned());
        }
    }
    seen.extend(p.events.iter().map(|e| e.what.clone()));
    assert!(
        seen.iter()
            .any(|n| n.starts_with("dig in from archers: 1 shooters see the bot")),
        "{seen:#?}"
    );

    // Over the danger line the retreat is to cover, as before: no dig-in.
    let mut w = tunnel(12.0);
    w.inventory
        .slots
        .insert(36, (data::ItemKind::StonePickaxe, 1));
    w.inventory
        .slots
        .insert(37, (data::ItemKind::Cobblestone, 32));
    skeleton(&mut w, 40, [8.5, 20.0, 0.5]);
    arrow(&mut w, 990);
    let mut p = Plan::with_table(Aim::IronKit, Arc::clone(&table));
    let mut seen = Vec::new();
    for t in 0..4 {
        w.ticks = t;
        let _ = p.step(&w);
        if let Task::Defend(d) = &p.task {
            seen.extend(d.notes.iter().cloned());
        }
    }
    seen.extend(p.events.iter().map(|e| e.what.clone()));
    assert!(!seen.iter().any(|n| n.contains("dig in")), "{seen:#?}");
}

/// #168: two shooters with a line on the body dig in at any health (race 48361204358
/// rs-l00-b00: 4 archers took it from 16 to 1 between cover cells a block apart).
#[test]
fn two_archers_in_line_dig_in_at_any_health() {
    let table = goal_table();
    let mut w = tunnel(16.0);
    w.inventory
        .slots
        .insert(36, (data::ItemKind::StonePickaxe, 1));
    w.inventory
        .slots
        .insert(37, (data::ItemKind::Cobblestone, 32));
    skeleton(&mut w, 40, [8.5, 20.0, 0.5]);
    skeleton(&mut w, 41, [10.5, 20.0, 0.5]);
    arrow(&mut w, 990);
    let mut p = Plan::with_table(Aim::IronKit, Arc::clone(&table));
    let mut seen = Vec::new();
    for t in 0..4 {
        w.ticks = t;
        let _ = p.step(&w);
        if let Task::Defend(d) = &p.task {
            seen.extend(d.notes.iter().cloned());
        }
    }
    seen.extend(p.events.iter().map(|e| e.what.clone()));
    assert!(
        seen.iter()
            .any(|n| n.starts_with("dig in from archers: 2 shooters see the bot")),
        "{seen:#?}"
    );
}
