//! fx-ready (#167, docs/problems/lean-gate.md wall 2): cast first (config/route.toml
//! `cast_first`). With the cast's kit whole on the lean route the race goes straight to the descent
//! and the cast: no climb to the open sky, no second stocking, no waited night. Hand-built worlds
//! (the helpers are tests/night.rs's).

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

/// The race's kit held (tests/night.rs): the lean gear, a water bucket, a bucket, flint and steel.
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

fn run(w: &World, p: &mut plan::Plan) -> Vec<String> {
    for t in 0..20 {
        let mut w = w.clone();
        w.ticks = t;
        let _ = p.step(&w);
    }
    notes(p)
}

fn has(all: &[String], part: &str) -> usize {
    all.iter().filter(|n| n.contains(part)).count()
}

#[test]
fn the_switch_is_the_files_and_the_plans_default() {
    let t: toml::Value = toml::from_str(world::stage::ROUTE_TOML).unwrap();
    let on = t["switch"]["cast_first"].as_bool().unwrap();
    assert_eq!(on, world::stage::ROUTE_CAST_FIRST);
    assert_eq!(race_plan().cast_first, on);
}

/// The logs `world::stage::READY_LOGS` the stocking keeps (wall 3), held.
fn with_logs(mut w: World) -> World {
    w.inventory
        .slots
        .insert(14, (ItemKind::OakLog, world::stage::READY_LOGS as i32));
    w
}

/// Wall 3: the kit whole with no logs held: the stock row's wood first (noted once), not readied,
/// no look for animals.
#[test]
fn with_no_logs_the_wood_comes_first() {
    let w = kit_world(1_000);
    let mut p = race_plan();
    p.cast_first = true;
    let all = run(&w, &mut p);
    assert_eq!(
        has(&all, ": cast first: logs before the descent ("),
        1,
        "{all:#?}"
    );
    assert_eq!(
        has(&all, ": cast first: no second stocking ("),
        0,
        "{all:#?}"
    );
    assert!(!p.readied);
    assert_eq!(has(&all, "look for animals"), 0, "{all:#?}");
}

/// The kit whole, by day, under the open sky, the logs held and no meat: the second stocking is
/// not begun (no look for animals, no cook, no stock row); the note is written once and the hunt
/// begins where the bot stands.
#[test]
fn with_the_kit_whole_the_descent_begins_at_once() {
    let w = with_logs(kit_world(1_000));
    let mut p = race_plan();
    p.cast_first = true;
    let all = run(&w, &mut p);
    assert_eq!(
        has(&all, ": cast first: no second stocking ("),
        1,
        "{all:#?}"
    );
    assert!(p.readied);
    // The hunt is on: its wood step first (a log is 20 blocks off in this world), else its own
    // stairs.
    assert!(
        has(&all, ": lava hunt: wood walk to ") + has(&all, ": own stairs down, leg 1 ") >= 1,
        "{all:#?}"
    );
    assert_eq!(has(&all, "look for animals"), 0, "{all:#?}");
    assert_eq!(has(&all, ": stocking: the night waited"), 0, "{all:#?}");
}

/// Under rock (a roof over the head) the kit's climb to the open sky is not cut.
#[test]
fn under_rock_there_is_no_climb_to_the_sky() {
    let mut w = with_logs(kit_world(1_000));
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos: (0, 66, 0),
        state: state(BlockKind::Stone),
    }));
    let mut on = race_plan();
    on.cast_first = true;
    let all = run(&w, &mut on);
    assert_eq!(
        has(&all, ": cast first: no second stocking ("),
        1,
        "{all:#?}"
    );
    assert_eq!(
        has(
            &all,
            "the kit is made: up under the open sky before the cast"
        ),
        0,
        "{all:#?}"
    );
    // The switch off: the climb as before, and no note.
    let mut off = race_plan();
    off.cast_first = false;
    let all = run(&w, &mut off);
    assert_eq!(
        has(&all, ": cast first: no second stocking ("),
        0,
        "{all:#?}"
    );
    assert!(
        has(
            &all,
            "the kit is made: up under the open sky before the cast"
        ) >= 1,
        "{all:#?}"
    );
}

/// At night too: no waited night, the stairs begin.
#[test]
fn at_night_nothing_is_waited() {
    let w = with_logs(kit_world(13_000));
    let mut p = race_plan();
    p.cast_first = true;
    let all = run(&w, &mut p);
    assert_eq!(
        has(&all, ": cast first: no second stocking ("),
        1,
        "{all:#?}"
    );
    assert_eq!(has(&all, ": stocking: the night waited"), 0, "{all:#?}");
}

/// Before the kit is whole (no flint and steel) the switch does nothing.
#[test]
fn without_the_whole_kit_nothing_changes() {
    let mut w = kit_world(1_000);
    w.inventory.slots.remove(&40);
    let mut p = race_plan();
    p.cast_first = true;
    let all = run(&w, &mut p);
    assert_eq!(
        has(&all, ": cast first: no second stocking ("),
        0,
        "{all:#?}"
    );
    assert!(!p.readied);
}

// fx-gear (#312, docs/problems/nether-entry-descent.md wall 5): a cast cut at the scoop of its own
// water. The world is the kit's with the water bucket poured (an empty bucket held) and a site kept
// whose ops up to its first scoop hold, each op's `done` written into the blocks in plan order.

fn put(w: &mut World, c: (i32, i32, i32), k: BlockKind) {
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos: c,
        state: state(k),
    }));
}

fn make_hold(w: &mut World, d: &plan::build::Done) {
    use plan::build::Done;
    match d {
        Done::Solid(c) | Done::Firm(c) => put(w, *c, BlockKind::Stone),
        Done::NotSolid(c) | Done::NoWaterSource(c) => put(w, *c, BlockKind::Air),
        Done::Block(c, k) => put(w, *c, *k),
        Done::LavaSource(c) => put(w, *c, BlockKind::Lava),
        Done::Or(ds) => {
            if let Some(first) = ds.first() {
                make_hold(w, first);
            }
        }
        Done::And(ds) => {
            for d in ds {
                make_hold(w, d);
            }
        }
        Done::Dimension(_) | Done::NotHeld(_) => {}
    }
}

/// The kit world, its water poured (bucket held, no water bucket), and a site at (3, 64, 4)
/// facing north whose ops hold up to the first scoop, with the scoop's water put in. The tests'
/// `run` steps 20 ticks with `w.ticks` 0 to 19; the server's clock is set to 5,000.
fn own_water_world() -> (World, plan::cast::Site) {
    use plan::build::{Facing, Frame, OpKind, frame_plan, with_held_obsidian};
    let mut w = with_logs(kit_world(1_000));
    w.inventory.slots.remove(&38);
    let frame = Frame {
        origin: (3, 64, 4),
        facing: Facing::North,
    };
    let site = plan::cast::Site {
        frame,
        lava: (6, 63, 4),
        h: 0,
    };
    let ops = with_held_obsidian(frame_plan(frame, false, 0), frame);
    for op in &ops {
        if op.kind == OpKind::Scoop {
            if let Some(c) = op.pos {
                put(&mut w, c, BlockKind::Water);
            }
            break;
        }
        make_hold(&mut w, &op.done);
    }
    for _ in 0..64 {
        w.look_round();
    }
    w.session.server_ticks = 5_000;
    (w, site)
}

#[test]
fn a_cast_cut_at_its_own_water_resumes_where_it_is_quiet() {
    let (w, site) = own_water_world();
    assert!(
        plan::cast::own_water_next(&w, &site).is_some(),
        "the built site's next op is not its own water's scoop"
    );
    let mut p = race_plan();
    p.cast_first = true;
    p.readied = true;
    p.site = Some(site);
    let all = run(&w, &mut p);
    assert!(
        has(&all, ": cast resumed for its own water (") >= 1,
        "{all:#?}"
    );
    assert_eq!(
        has(&all, ": cast resume for its own water held ("),
        0,
        "{all:#?}"
    );
}

#[test]
fn a_cast_cut_at_its_own_water_waits_after_an_arrow() {
    // An arrow 200 ticks ago and its shooter out of sight: defend has no line to answer (its
    // `under_fire` wants a live shooter seen), and the resume still waits out the quiet.
    let (mut w, site) = own_water_world();
    w.hits.push(world::Hit {
        at_tick: 4_800,
        damage_type: "arrow".to_owned(),
        cause: Some(data::EntityKind::Skeleton),
        direct: None,
    });
    let mut p = race_plan();
    p.cast_first = true;
    p.readied = true;
    p.site = Some(site);
    let all = run(&w, &mut p);
    assert_eq!(
        has(&all, ": cast resumed for its own water ("),
        0,
        "{all:#?}"
    );
    assert!(
        has(&all, ": cast resume for its own water held (") >= 1,
        "{all:#?}"
    );
}
