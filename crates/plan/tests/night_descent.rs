//! fx-ready (#167, docs/problems/ready-night.md wall 2): the night the second stocking waits out,
//! short of food, is spent on the lava hunt's own stairs; at dawn a walk back up them; the cast's
//! hunt walks back down them. Hand-built worlds (the helpers are tests/night.rs's).

use std::sync::Arc;

use data::{BlockKind, ItemKind};
use protocol::S2c;
use protocol::chunk::{Column, Paletted, Section};
use world::{Event, World};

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

/// Sections from y 0 up: `ground` (16 blocks each) then air; chunks -4 to 4; an oak tree's log
/// 20 blocks off; the bot at (0.5, top, 0.5), the clock at `day_time`.
fn world(ground: &[BlockKind], day_time: i64) -> World {
    let mut sections: Vec<Section> = ground.iter().map(|k| section(*k)).collect();
    sections.extend(std::iter::repeat_n(
        section(BlockKind::Air),
        16 - ground.len(),
    ));
    let col = Arc::new(Column { min_y: 0, sections });
    let mut w = World::new();
    w.step(&Event::Packet(S2c::Login {
        entity_id: 1,
        view_distance: 8,
        simulation_distance: 3,
        dimension_type: 0,
        dimension: "minecraft:overworld".to_owned(),
        game_type: 0,
    }));
    for x in -4..=4 {
        for z in -4..=4 {
            w.step(&Event::Packet(S2c::LevelChunkWithLight {
                x,
                z,
                column: Arc::clone(&col),
            }));
        }
    }
    let top = 16.0 * ground.len() as f64;
    for y in 0..4 {
        w.step(&Event::Packet(S2c::BlockUpdate {
            pos: (20, top as i32 + y, 0),
            state: state(BlockKind::OakLog),
        }));
    }
    w.step(&Event::Packet(S2c::SetTime {
        game_time: day_time,
        clocks: vec![protocol::ClockUpdate {
            clock: protocol::OVERWORLD_CLOCK,
            total_ticks: day_time,
            partial_tick: 0.0,
            rate: 1.0,
        }],
    }));
    stand(&mut w, [0.5, top, 0.5]);
    // The sight rule's looks, as the world runs them on the bot's moves: the log is seen by a
    // ray (no X-ray), so the wood gather has it.
    for _ in 0..64 {
        w.look_round();
    }
    w.player.health = Some(20.0);
    w.player.food = Some(20);
    w.player.saturation = Some(5.0);
    w
}

fn stand(w: &mut World, pos: [f64; 3]) {
    w.body = Some(physics::Body {
        pos,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(pos);
}

fn race_plan() -> plan::Plan {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let goals: plan::make::Goals = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let mut p = plan::Plan::with_table(
        plan::Aim::Race,
        Arc::new(plan::make::Table::new(&goals).unwrap()),
    );
    p.stocked = true;
    p
}

fn notes(p: &plan::Plan) -> Vec<String> {
    p.events_since(0)
        .iter()
        .map(|e| format!("{}: {} ({})", e.tick, e.what, e.why))
        .collect()
}

fn kit_world(day_time: i64) -> World {
    let mut w = world(&[BlockKind::Stone; 4], day_time);
    for (slot, item) in [
        (36, ItemKind::StonePickaxe),
        (37, ItemKind::IronSword),
        (38, ItemKind::WaterBucket),
        (39, ItemKind::Bucket),
        (40, ItemKind::FlintAndSteel),
        (9, ItemKind::IronHelmet),
        (10, ItemKind::IronChestplate),
        (11, ItemKind::IronLeggings),
        // The lean route's gear (config/route.toml): the kit is made with the iron pickaxe held;
        // without it the planner works the gear-lean row and the kit's stocking never begins.
        (41, ItemKind::IronPickaxe),
    ] {
        w.inventory.slots.insert(slot, (item, 1));
    }
    w.held = 0;
    w
}

fn count(p: &plan::Plan, part: &str) -> usize {
    notes(p).iter().filter(|n| n.contains(part)).count()
}

#[test]
fn hops_no_nearer_are_counted() {
    assert_eq!(plan::night_descent::night_hops(None, 40.0), (40.0, 0));
    assert_eq!(
        plan::night_descent::night_hops(Some((40.0, 0)), 39.5),
        (40.0, 1)
    );
    assert_eq!(
        plan::night_descent::night_hops(Some((40.0, 2)), 30.0),
        (30.0, 0)
    );
}

/// At night with the kit and a pickaxe held the wait gives a leg of the own stairs, the shaft
/// begun where the bot stands, noted once.
#[test]
fn the_waited_night_cuts_a_leg_of_the_own_stairs() {
    let w = kit_world(13_000);
    let mut p = race_plan();
    let t = p.night_leg(&w, 100);
    assert!(matches!(t, Some(plan::Task::Stairs(_))), "{:#?}", notes(&p));
    assert!(p.night_shaft.live);
    assert_eq!(p.night_shaft.top, Some((0, 64, 0)));
    assert_eq!(p.night_shaft.legs, 1);
    assert_eq!(
        count(
            &p,
            ": night descent: the waited night spent on the stairs ("
        ),
        1
    );
    assert_eq!(count(&p, ": own stairs down, leg 1 "), 1);
    assert!(p.night_descent_on(&w));
    // By day the shaft is closed and holds nobody under rock.
    let day = kit_world(1_000);
    assert!(!p.night_descent_on(&day));
    assert!(!p.night_shaft.live);
    assert_eq!(p.night_shaft.top, Some((0, 64, 0)));
}

/// Legs that leave the feet where they were stop the stairs for the night, noted once; the wait
/// is a wait again.
#[test]
fn legs_that_make_no_way_stop_for_the_night() {
    let w = kit_world(13_000);
    let mut p = race_plan();
    for t in 0..3 {
        assert!(p.night_leg(&w, 100 + t).is_some());
    }
    assert!(p.night_leg(&w, 200).is_none());
    assert!(p.night_leg(&w, 220).is_none());
    assert_eq!(count(&p, ": night descent: the stairs wait for dawn ("), 1);
    assert_eq!(p.night_shaft.legs, 3);
}

/// No pickaxe held: no leg, no shaft, nothing written (the wait as before).
#[test]
fn no_pickaxe_no_leg() {
    let mut w = kit_world(13_000);
    w.inventory.slots.remove(&36);
    w.inventory.slots.remove(&41);
    let mut p = race_plan();
    assert!(p.night_leg(&w, 100).is_none());
    assert!(!p.night_shaft.live);
    assert!(notes(&p).is_empty(), "{:#?}", notes(&p));
}

/// At dawn the walk back up goes to where the stairs began; there, the top is let go.
#[test]
fn at_dawn_the_walk_goes_back_to_the_top() {
    let w = kit_world(1_000);
    let mut p = race_plan();
    p.night_shaft.top = Some((3, 64, 0));
    let t = p.night_climb(&w, 100);
    assert!(
        matches!(t, Some(plan::Task::Explore(_))),
        "{:#?}",
        notes(&p)
    );
    assert_eq!(
        count(
            &p,
            ": night descent: dawn, back up the night's stairs to (3, 64, 0) ("
        ),
        1
    );
    let mut at = kit_world(1_000);
    stand(&mut at, [3.5, 64.0, 0.5]);
    assert!(p.night_climb(&at, 120).is_none());
    assert_eq!(p.night_shaft.top, None);
}

/// The cast's hunt near the foot of the night's stairs goes on from there, noted; a foot above
/// the feet is let go silently; a live shaft is left alone.
#[test]
fn the_hunt_goes_on_from_the_foot() {
    let w = kit_world(1_000);
    let mut p = race_plan();
    p.night_shaft.foot = Some((0, 60, 0));
    p.night_shaft.live = true;
    assert!(p.night_resume(&w, 100).is_none());
    assert_eq!(p.night_shaft.foot, Some((0, 60, 0)));
    p.night_shaft.live = false;
    assert!(p.night_resume(&w, 120).is_none());
    assert_eq!(p.night_shaft.foot, None);
    assert_eq!(
        count(
            &p,
            ": night descent: the hunt goes on from the night's stairs at (0, 64, 0) ("
        ),
        1
    );
    p.night_shaft.foot = Some((0, 70, 0));
    assert!(p.night_resume(&w, 140).is_none());
    assert_eq!(p.night_shaft.foot, None);
    assert_eq!(count(&p, ": night descent:"), 1);
}

/// Through the planner: the kit held, no meat, night fallen: the stocking's wait is noted and the
/// stairs begin instead of an idle.
#[test]
fn the_planner_spends_the_waited_night_on_the_stairs() {
    let w = kit_world(13_000);
    let mut p = race_plan();
    for t in 0..20 {
        let mut w = w.clone();
        w.ticks = t;
        let _ = p.step(&w);
    }
    let all = notes(&p);
    assert_eq!(
        count(&p, ": stocking: the night waited, short of food ("),
        1,
        "{all:#?}"
    );
    assert_eq!(
        count(
            &p,
            ": night descent: the waited night spent on the stairs ("
        ),
        1,
        "{all:#?}"
    );
    assert!(count(&p, ": own stairs down, leg 1 ") >= 1, "{all:#?}");
    assert!(
        !all.iter()
            .any(|n| n.contains("the kit is made: up under the open sky before the cast")),
        "{all:#?}"
    );
}
