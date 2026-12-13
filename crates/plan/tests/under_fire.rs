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

fn piglin(w: &mut World, id: i32, pos: [f64; 3]) {
    w.step(&Event::Packet(S2c::AddEntity {
        id,
        uuid: [0; 16],
        kind: EntityKind::Piglin.id(),
        x: pos[0],
        y: pos[1],
        z: pos[2],
        velocity: [0.0; 3],
    }));
}

fn piglin_hit(w: &mut World, at_tick: u64, damage_type: &str) {
    w.hits.push(Hit {
        at_tick,
        damage_type: damage_type.to_owned(),
        cause: Some(EntityKind::Piglin),
        direct: None,
    });
}

/// Fortress-search wall 29 (#302): a piglin's crossbow bolt is under fire as a skeleton's arrow
/// is; its sword is not (the melee rows answer that).
#[test]
fn a_piglin_bolt_with_the_piglin_in_line_is_under_fire() {
    let table = goal_table();
    let r = &table.survival;
    let mut w = tunnel(16.3);
    piglin(&mut w, 50, [7.5, 20.0, 0.5]);
    assert_eq!(defend::under_fire(&w, r), None, "no bolt: not under fire");
    piglin_hit(&mut w, 990, "mob_attack");
    assert_eq!(defend::under_fire(&w, r), None, "a sword is no bolt");
    piglin_hit(&mut w, 995, "arrow");
    let (id, kind, d) = defend::under_fire(&w, r).expect("a bolt, in line");
    assert_eq!((id, kind), (50, EntityKind::Piglin));
    assert!((d - 7.0).abs() < 1e-6, "{d}");
    // Sealed in rock beside the tunnel: no line, no fire.
    let mut w = tunnel(16.3);
    piglin(&mut w, 51, [5.5, 20.0, 3.5]);
    piglin_hit(&mut w, 995, "arrow");
    assert_eq!(defend::under_fire(&w, r), None, "sealed: no line");
}

/// Wall 29 (#302): the defend a piglin's bolt begins treats the piglin as a shooter: past
/// `defend_radius` it is not over at once, and it walks to cover out of the piglin's line.
#[test]
fn a_piglin_bolt_defend_walks_to_cover_and_does_not_end_at_once() {
    let table = goal_table();
    let r = &table.survival;
    let mut w = tunnel(16.3);
    piglin(&mut w, 50, [7.5, 20.0, 0.5]);
    piglin_hit(&mut w, 995, "arrow");
    let fire = defend::under_fire(&w, r).expect("a bolt, in line");
    let mut d = defend::Defend::under_fire(&w, fire, r, 1_000);
    assert!(d.fired_on);
    let (_, _, status) = d.step(&w, r, 1_000);
    assert_eq!(
        status,
        defend::DefendStatus::Running,
        "ended at 7.0 off: {:?}",
        d.notes
    );
    assert!(
        d.notes.iter().any(|n| n.starts_with("retreat to cover at")),
        "{:?}",
        d.notes
    );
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

/// #175: a spider jockey's skeleton is under fire's shooter where its spider walks. The server
/// sends no position for a passenger; race 48301435000 (main 52170ebc) lost rs-l00-b00 and
/// rs-l00-b01 to Skeleton 1960 riding Spider 1959, and the world held the skeleton at its spawn
/// spot. Here both spawn sealed in rock beside the tunnel and the spider walks into its line;
/// the rider comes with it (`world::World::ride_along`), so the arrow has its shooter.
#[test]
fn a_jockey_s_rider_is_the_shooter_where_its_spider_walks() {
    let table = goal_table();
    let r = &table.survival;
    let mut w = tunnel(12.0);
    // Head room for the rider over the spider.
    for x in 0..=10 {
        carve(&mut w, (x, 22, 0));
    }
    w.step(&Event::Packet(S2c::AddEntity {
        id: 50,
        uuid: [0; 16],
        kind: EntityKind::Spider.id(),
        x: 5.5,
        y: 20.0,
        z: 3.5,
        velocity: [0.0; 3],
    }));
    skeleton(&mut w, 51, [5.5, 20.0, 3.5]);
    w.step(&Event::Packet(S2c::SetPassengers {
        vehicle: 50,
        passengers: vec![51],
    }));
    arrow(&mut w, 990);
    assert_eq!(defend::under_fire(&w, r), None, "sealed in rock: no line");
    w.step(&Event::Packet(S2c::MoveEntity {
        id: 50,
        dx: -1.0,
        dy: 0.0,
        dz: -3.0,
        yaw: None,
    }));
    let (id, kind, d) =
        defend::under_fire(&w, r).expect("the rider came into line with its spider");
    assert_eq!((id, kind), (51, EntityKind::Skeleton));
    assert!(d < 4.5, "{d}");
}

/// #168, the shielded bot's wall: arrows land and the check names no shooter. The ledger then
/// says what the check sees of each bow shooter, once in `UNDER_FIRE_TICKS`.
#[test]
fn arrows_that_land_with_no_shooter_named_are_said_with_what_the_check_sees() {
    let table = goal_table();
    let r = &table.survival;
    // No arrow: nothing to say. A shooter in line: answered, nothing to say.
    let mut w = tunnel(12.0);
    skeleton(&mut w, 40, [8.5, 20.0, 0.5]);
    assert_eq!(defend::fire_unanswered(&w, r), None);
    arrow(&mut w, 990);
    assert_eq!(defend::fire_unanswered(&w, r), None);
    // The shooter sealed in rock beside the tunnel: the arrow landed, no shooter is named.
    let mut w = tunnel(12.0);
    skeleton(&mut w, 41, [5.5, 20.0, 3.5]);
    arrow(&mut w, 990);
    let said = defend::fire_unanswered(&w, r).expect("an arrow, no shooter named");
    assert!(said.contains("1 arrow hits"), "{said}");
    assert!(said.contains("Skeleton 41"), "{said}");
    assert!(said.contains("seen by the check: false"), "{said}");
    // The plan notes it once, and not again within the span.
    let mut p = Plan::with_table(Aim::IronKit, Arc::clone(&table));
    let _ = p.step(&w);
    let _ = p.step(&w);
    let n = p
        .events
        .iter()
        .filter(|e| e.what == "arrows land, no shooter named")
        .count();
    assert_eq!(n, 1);
    assert_eq!(p.fire_unanswered, 1);
}

/// #168, the shielded bot's wall (probe 49021461860): a pointed dripstone on the skeleton's
/// line made it "unseen" while 6 arrows landed past it. With an arrow landed, only a full
/// block stops the line.
#[test]
fn a_shooter_past_a_pointed_dripstone_whose_arrow_landed_is_under_fire() {
    let table = goal_table();
    let r = &table.survival;
    let put = |w: &mut World, c: (i32, i32, i32), k: BlockKind| {
        w.step(&Event::Packet(S2c::BlockUpdate {
            pos: c,
            state: state(k),
        }));
    };
    let mut w = tunnel(12.0);
    skeleton(&mut w, 40, [8.5, 20.0, 0.5]);
    for y in [20, 21] {
        put(&mut w, (4, y, 0), BlockKind::PointedDripstone);
    }
    arrow(&mut w, 990);
    let (id, kind, _) = defend::under_fire(&w, r).expect("the arrow landed past the dripstone");
    assert_eq!((id, kind), (40, EntityKind::Skeleton));
    assert!(defend::past_a_thin_block(&w, 40));
    assert_eq!(defend::fire_unanswered(&w, r), None, "answered");
    // The plan begins the defend and says which kind of sight it was.
    let mut p = Plan::with_table(Aim::IronKit, Arc::clone(&table));
    let _ = p.step(&w);
    assert!(matches!(p.task, Task::Defend(_)), "{:?}", p.task.name());
    assert_eq!(p.fire_thin, 1);
    assert_eq!(
        p.events
            .iter()
            .filter(|e| e.what.starts_with("under fire past a thin block"))
            .count(),
        1
    );
    // A full block there: no line, not under fire.
    for y in [20, 21] {
        put(&mut w, (4, y, 0), BlockKind::Stone);
    }
    assert_eq!(
        defend::under_fire(&w, r),
        None,
        "a full block stops the line"
    );
}

fn creeper(w: &mut World, id: i32, pos: [f64; 3]) {
    w.step(&Event::Packet(S2c::AddEntity {
        id,
        uuid: [0; 16],
        kind: EntityKind::Creeper.id(),
        x: pos[0],
        y: pos[1],
        z: pos[2],
        velocity: [0.0; 3],
    }));
}

/// #168, the creeper retreat under arrows (bamboo pair, races 49109208525 and 49112907924: two
/// bots backed away from a creeper 7.9 off while skeletons shot them dead, the under-fire
/// retreat never begun). Backing away from a creeper past `NEVER_CLOSE` with an arrow landed and
/// a skeleton in line, the retreat walks to the side pocket the skeleton cannot see and that is
/// no nearer the creeper; with no arrow it flees as before.
#[test]
fn a_creeper_retreat_under_arrows_walks_to_the_shooters_cover() {
    let table = goal_table();
    let r = &table.survival;
    let mut w = tunnel(16.0);
    creeper(&mut w, 60, [7.5, 20.0, 0.5]);
    skeleton(&mut w, 61, [10.5, 20.0, 0.5]);
    arrow(&mut w, 990);
    assert!(defend::under_fire(&w, r).is_some(), "shot, in line");
    let mut d = defend::Defend::new(&w, 60, EntityKind::Creeper, r, 1_000);
    assert_eq!(d.stance, Stance::Retreat, "a creeper is backed away from");
    let (_, _, status) = d.step(&w, r, 1_000);
    assert_eq!(status, defend::DefendStatus::Running, "{:?}", d.notes);
    assert!(
        d.notes
            .iter()
            .any(|n| n.starts_with("creeper retreat under fire: to cover at (0, 20, 1)")),
        "{:?}",
        d.notes
    );
    assert_eq!(d.never_covers, 1);

    // No arrow: the creeper's flee as before, no cover walk.
    let mut w = tunnel(16.0);
    creeper(&mut w, 60, [7.5, 20.0, 0.5]);
    skeleton(&mut w, 61, [10.5, 20.0, 0.5]);
    let mut d = defend::Defend::new(&w, 60, EntityKind::Creeper, r, 1_000);
    let _ = d.step(&w, r, 1_000);
    assert_eq!(d.never_covers, 0, "{:?}", d.notes);
}
