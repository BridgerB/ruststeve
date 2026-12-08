//! Issue 71 (docs/problems/swim.md), on hand-built overworld worlds: a route starts in shallow
//! water and swims across deep water, and a bot in a two-deep pit with its air running out gets
//! its head out, the planner and the physics stepped together.

use std::sync::Arc;

use data::{BlockKind, ItemKind};
use plan::path::{self, Cells, Goal, MoveKind, Status};
use plan::{Aim, Plan, make};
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

/// An overworld of stone to y 63 (its top), air over it, chunk columns -1 to 2 each way; the feet
/// at `pos`.
fn world(pos: [f64; 3]) -> World {
    let mut sections = vec![section(BlockKind::Stone); 4];
    sections.extend(std::iter::repeat_n(section(BlockKind::Air), 12));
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
    for x in -1..=2 {
        for z in -1..=2 {
            w.step(&Event::Packet(S2c::LevelChunkWithLight {
                x,
                z,
                column: Arc::clone(&col),
            }));
        }
    }
    w.body = Some(physics::Body {
        pos,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(pos);
    w.player.health = Some(20.0);
    w.player.food = Some(20);
    w.inventory.slots.insert(36, (ItemKind::StonePickaxe, 1));
    w.held = 0;
    w
}

fn set(w: &mut World, c: (i32, i32, i32), k: BlockKind) {
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos: c,
        state: state(k),
    }));
}

fn table() -> Arc<make::Table> {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../config/goals.toml"
    ))
    .unwrap_or_default();
    let goals: make::Goals = toml::from_str(&text).unwrap_or_else(|e| panic!("goals.toml: {e}"));
    Arc::new(make::Table::new(&goals).unwrap_or_else(|e| panic!("table: {e}")))
}

fn noted(p: &Plan, what: &str) -> bool {
    p.events.iter().any(|e| e.what.starts_with(what))
}

fn notes(p: &Plan) -> Vec<String> {
    p.events.iter().map(|e| e.what.clone()).collect()
}

/// One tick of the body under `c` (the physics the bot runs).
fn move_body(w: &mut World, c: &physics::Controls) {
    let Some(body) = w.body else { return };
    let next = {
        let solid = |x, y, z| w.solid(x, y, z);
        let fluid = |x, y, z| w.fluid(x, y, z);
        let surface = |x, y, z| w.surface(x, y, z);
        physics::step_fed(&solid, &fluid, &surface, &body, c, w.player.food)
    };
    w.body = Some(next);
    w.player.pos = Some(next.pos);
}

/// A pond `r` round (x and z within `r` of `(cx, cz)`) dug from y 63 down `deep` blocks and
/// filled with source water.
fn pond(w: &mut World, (cx, cz): (i32, i32), r: i32, deep: i32) {
    for x in cx - r..=cx + r {
        for z in cz - r..=cz + r {
            for y in 64 - deep..=63 {
                set(w, (x, y, z), BlockKind::Water);
            }
        }
    }
}

#[test]
fn a_route_starts_in_shallow_water() {
    // Race 45954274931 lanes 2 and 3: a layer of water over the ground, every walk NoPath ("the
    // feet cell is water"). A pond 1 deep, 5 x 5, the feet in its middle on its floor.
    let mut w = world([8.5, 63.0, 8.5]);
    pond(&mut w, (8, 8), 2, 1);
    let goal = Goal::Block { pos: (16, 64, 8) };
    // The plain search keeps clojurecraft's rule: liquids are walls, so no start.
    let dry = path::plan(&w, (8, 63, 8), &goal, 2000);
    assert_eq!(dry.status, Status::None, "{dry:?}");
    // Wading on (the walker's cells): a start in the water, waded to the bank and onto it.
    let wet = path::plan_over(Cells::new(&w).wading(), (8, 63, 8), &goal, 2000, 1.0);
    assert_eq!(wet.status, Status::Found, "{wet:?}");
    assert_eq!(wet.from, Some((8, 63, 8)), "{wet:?}");
    assert_eq!(wet.waypoints.first(), Some(&(9, 63, 8)), "{wet:?}");
    assert!(wet.kinds.contains(&MoveKind::JumpUp), "{wet:?}");
    let mut cells = Cells::new(&w).wading();
    assert!(cells.wadeable((8, 63, 8)));
    assert!(!cells.swimmable((8, 63, 8)));
    // A waded cell costs the water's pace: 1 / 0.454.
    let pace = cells.pace((9, 63, 8));
    assert!(
        (pace - 1.0 / physics::water_pace_factor()).abs() < 1e-9,
        "{pace}"
    );
    assert!((physics::water_pace_factor() - 0.454).abs() < 0.001);
}

#[test]
fn a_route_swims_across_deep_water_and_climbs_out() {
    // A channel 3 deep and 10 wide (x 4 to 13) across the whole loaded world (z -16 to 47).
    let mut w = world([2.5, 64.0, 8.5]);
    for x in 4..=13 {
        for z in -16..=47 {
            for y in 61..=63 {
                set(&mut w, (x, y, z), BlockKind::Water);
            }
        }
    }
    let goal = Goal::Block { pos: (16, 64, 8) };
    // A plain walk has no way over: liquids are walls and there is no way round.
    let dry = path::plan(&w, (2, 64, 8), &goal, 4000);
    assert_ne!(dry.status, Status::Found, "{dry:?}");
    let wet = path::plan_over(Cells::new(&w).wading(), (2, 64, 8), &goal, 4000, 1.0);
    assert_eq!(wet.status, Status::Found, "{wet:?}");
    // Down into the water at its first cell, swum across, up onto the far bank.
    assert!(wet.waypoints.contains(&(4, 63, 8)), "{wet:?}");
    assert!(
        wet.kinds.iter().filter(|k| **k == MoveKind::Swim).count() >= 8,
        "{wet:?}"
    );
    assert_eq!(wet.waypoints.last(), Some(&(16, 64, 8)), "{wet:?}");
    // Every swum cell has water under it and air over it.
    let mut cells = Cells::new(&w).wading();
    assert!(cells.swimmable((8, 63, 8)));
    assert!(!cells.wadeable((8, 63, 8)));
}

#[test]
fn in_a_two_deep_pit_with_air_running_out_the_bot_surfaces() {
    // Race 46045482138 lane 5 drowned idle in a pit in the End; the one air rule now holds in
    // every dimension. A pit two deep at (8, 62 to 63, 8), full of water, the feet at its bottom.
    let mut w = world([8.5, 62.0, 8.5]);
    for y in 62..=63 {
        set(&mut w, (8, y, 8), BlockKind::Water);
    }
    w.player.air = Some(80);
    let mut p = Plan::with_table(Aim::Race, table());
    let mut out = None;
    for tick in 0..200 {
        let c = p.step(&w);
        move_body(&mut w, &c);
        let body = w.body.unwrap_or_default();
        if !body.eye_in_water && body.pos[1] >= 63.0 {
            out = Some(tick);
            break;
        }
    }
    assert!(
        noted(&p, "air: head out of the water at (8, 63, 8)"),
        "{:?}",
        notes(&p)
    );
    let body = w.body.unwrap_or_default();
    assert!(
        out.is_some(),
        "still under at {:?}: {:?}",
        body.pos,
        notes(&p)
    );
}

#[test]
fn afloat_swimming_on_with_the_eyes_out_is_no_trap() {
    // A route may swim now: the afloat trap (60 ticks off the ground over water) waits while the
    // body swims on with its eyes out; still, it springs as before.
    let mut w = world([2.5, 63.4, 8.5]);
    pond(&mut w, (8, 8), 7, 3);
    let swim = physics::Body {
        pos: [8.5, 63.4, 8.5],
        vel: [0.078, 0.0, 0.0],
        in_water: true,
        ..physics::Body::default()
    };
    let mut t = plan::escape::Traps::default();
    for _ in 0..100 {
        assert_eq!(t.tick(&w, &swim, false), None);
    }
    assert_eq!(t.swimming, 100);
    let still = physics::Body {
        vel: [0.0; 3],
        ..swim
    };
    let mut t = plan::escape::Traps::default();
    let mut kind = None;
    for _ in 0..plan::escape::AFLOAT_AFTER_TICKS {
        kind = t.tick(&w, &still, false);
    }
    assert_eq!(kind, Some(plan::escape::TrapKind::Water));
}

#[test]
fn in_water_too_long_is_a_trap_however_it_swims() {
    // A bot wading a sealed pocket on explores that go nowhere (bot::escape's pocket test): 600
    // ticks in water without dry land springs the trap, swimming or not.
    let mut w = world([2.5, 63.4, 8.5]);
    pond(&mut w, (8, 8), 7, 3);
    let swim = physics::Body {
        pos: [8.5, 63.4, 8.5],
        vel: [0.078, 0.0, 0.0],
        in_water: true,
        ..physics::Body::default()
    };
    let mut t = plan::escape::Traps::default();
    let mut kinds = Vec::new();
    for _ in 0..plan::escape::SOAK_AFTER_TICKS {
        kinds.push(t.tick(&w, &swim, false));
    }
    assert!(kinds[..kinds.len() - 1].iter().all(Option::is_none));
    assert_eq!(kinds.last(), Some(&Some(plan::escape::TrapKind::Water)));
}

#[test]
fn far_out_in_open_water_the_escape_swims_to_the_far_bank() {
    // Issue 73 (races 47493236587 and 47493239148, near-wreck): an explore leg swam 32 blocks
    // out, the soak trap cut it, and with no bank within 16 and no wall to notch the escape trod
    // water in place for the rest of the run. A lake 3 deep from x 4 to the world's edge, the
    // feet 36 blocks out: the escape takes the far bank and swims to it.
    let mut w = world([40.5, 63.4, 8.5]);
    for x in 4..=47 {
        for z in -16..=47 {
            for y in 61..=63 {
                set(&mut w, (x, y, z), BlockKind::Water);
            }
        }
    }
    let mut body = w.body.unwrap_or_default();
    body.on_ground = false;
    body.in_water = true;
    w.body = Some(body);
    let mut e = plan::escape::Escape::new(plan::escape::TrapKind::Water, &w, 0);
    let mut out = None;
    for tick in 0..3000 {
        let (c, _) = e.step(&w, tick);
        move_body(&mut w, &c);
        let b = w.body.unwrap_or_default();
        if plan::escape::dry_land(&w, &b) {
            out = Some(tick);
            break;
        }
    }
    let b = w.body.unwrap_or_default();
    assert!(out.is_some(), "still afloat at {:?}: {}", b.pos, e.report());
    assert!(b.pos[0] < 5.0, "{:?}", b.pos);
    assert!(e.far >= 1, "{}", e.report());
}

#[test]
fn seated_in_a_boat_over_water_is_no_trap() {
    // Issue 73: a rider's feet are over water, off the ground; a ride is no trap, however long
    // (the soak trap at 600 ticks would cut a crossing).
    let mut w = world([8.5, 63.95, 8.5]);
    pond(&mut w, (8, 8), 7, 3);
    w.riding = Some(world::Riding {
        vehicle: 50,
        boat: physics::boat::Boat::at([8.5, 63.4, 8.5], 0.0),
    });
    let seated = physics::Body {
        pos: [8.5, 63.95, 8.5],
        vel: [0.0; 3],
        on_ground: false,
        ..physics::Body::default()
    };
    let mut t = plan::escape::Traps::default();
    for _ in 0..plan::escape::SOAK_AFTER_TICKS + 100 {
        assert_eq!(t.tick(&w, &seated, false), None);
    }
    // Out of the boat, the same body afloat: the trap as before.
    w.riding = None;
    let mut kind = None;
    for _ in 0..plan::escape::AFLOAT_AFTER_TICKS {
        kind = t.tick(&w, &seated, false);
    }
    assert_eq!(kind, Some(plan::escape::TrapKind::Water));
}

#[test]
fn roofed_in_a_flooded_shaft_the_dig_over_the_head_is_done_from_the_floor() {
    // Issue 170, race 47653656184 lane 0 bot 2: a strip broke into an aquifer and flooded; the
    // guard dug up out of the water held afloat by its jump, 25 times the dry time, a stone in
    // ~300 ticks, and drowned on the next. A shaft of water at (8, 60 to 62, 8) under the stone
    // (8, 63, 8), the floor (8, 59, 8); the body afloat, its eye in water under the roof.
    let mut w = world([8.5, 60.6, 8.5]);
    for y in 60..=62 {
        set(&mut w, (8, y, 8), BlockKind::Water);
    }
    if let Some(b) = w.body.as_mut() {
        b.on_ground = false;
    }
    w.player.air = Some(280);
    let mut p = Plan::with_table(Aim::Race, table());
    let mut landed = false;
    for _ in 0..60 {
        let c = p.step(&w);
        move_body(&mut w, &c);
        let _ = p.take_acts();
        let body = w.body.unwrap_or_default();
        if body.on_ground && body.pos[1] < 60.01 {
            landed = true;
        }
    }
    assert!(
        noted(&p, "air: dig from the floor, not afloat, at (8, 63, 8)"),
        "{:?}",
        notes(&p)
    );
    assert!(
        landed,
        "afloat at {:?}: {:?}",
        w.body.map(|b| b.pos),
        notes(&p)
    );
}

#[test]
fn in_a_sealed_pool_the_tunnel_dug_into_it_is_swum_back_to() {
    // Issue 170, race 47653656184 lane 0 bot 2: a strip at y 14 broke into an aquifer roofed at
    // y 20; the guard dug up into the pool and drowned, with its own tunnel (water on the floor,
    // air at head height) a cell down and a cell south. Here: a pool x 6 to 8, y 50 to 53, z 7
    // to 9 under stone; the tunnel (8, 50, 10 to 13) water under (8, 51, 10 to 13) air.
    let mut w = world([8.5, 51.49, 9.5]);
    for x in 6..=8 {
        for y in 50..=53 {
            for z in 7..=9 {
                set(&mut w, (x, y, z), BlockKind::Water);
            }
        }
    }
    for z in 10..=13 {
        set(&mut w, (8, 50, z), BlockKind::Water);
        set(&mut w, (8, 51, z), BlockKind::Air);
    }
    if let Some(b) = w.body.as_mut() {
        b.on_ground = false;
    }
    // At high air the cell over the eye is dug as before, from the floor (an escape's notch is
    // kept); the way back waits for the air to run short.
    w.player.air = Some(290);
    let mut p = Plan::with_table(Aim::Race, table());
    p.step(&w);
    assert!(
        noted(&p, "air: dig from the floor, not afloat, at (8, 54, 9)"),
        "{:?}",
        notes(&p)
    );
    assert!(!noted(&p, "air: swim back"), "{:?}", notes(&p));
    // The air short: swum back to.
    w.player.air = Some(70);
    let mut p = Plan::with_table(Aim::Race, table());
    let mut out = None;
    for tick in 0..300 {
        let c = p.step(&w);
        move_body(&mut w, &c);
        let _ = p.take_acts();
        let body = w.body.unwrap_or_default();
        if !body.eye_in_water && body.pos[2] > 10.0 {
            out = Some(tick);
            break;
        }
    }
    assert!(
        noted(&p, "air: swim back to the air at (8, 50, 10)"),
        "{:?}",
        notes(&p)
    );
    assert!(
        !noted(&p, "air: dig up out of the water"),
        "{:?}",
        notes(&p)
    );
    assert!(
        out.is_some(),
        "still under at {:?}: {:?}",
        w.body.map(|b| b.pos),
        notes(&p)
    );
}

#[test]
fn the_air_search_walks_only_water_and_air_joined_to_the_feet() {
    // A shut cell of air two cells off in the rock is never a target (no X-ray), and a pool
    // with no air in reach gives no route.
    let mut w = world([8.5, 50.0, 8.5]);
    for y in 50..=52 {
        set(&mut w, (8, y, 8), BlockKind::Water);
    }
    set(&mut w, (10, 51, 8), BlockKind::Air);
    assert_eq!(plan::end::nearest_air(&w, (8, 50, 8), 15), None);
    assert!(!plan::end::air_straight_up(&w, (8, 51, 8)));
    // Open water to the sky: up is the way.
    let mut w = world([8.5, 62.0, 8.5]);
    for y in 62..=63 {
        set(&mut w, (8, y, 8), BlockKind::Water);
    }
    assert!(plan::end::air_straight_up(&w, (8, 63, 8)));
}

#[test]
fn the_dig_over_the_head_is_let_go_once_its_cell_is_open() {
    // Issue 170, race 47690306120 lane 0 bot 1: the guard's dig broke its cell and went on to
    // walk its drop in, on the floor with the jump let go, until the bot drowned. The shaft of
    // the floor-dig test; the stone over it broken to water once the dig is begun.
    let mut w = world([8.5, 60.6, 8.5]);
    for y in 60..=62 {
        set(&mut w, (8, y, 8), BlockKind::Water);
    }
    if let Some(b) = w.body.as_mut() {
        b.on_ground = false;
    }
    w.player.air = Some(280);
    let mut p = Plan::with_table(Aim::Race, table());
    p.step(&w);
    let _ = p.take_acts();
    assert!(
        noted(&p, "air: dig from the floor, not afloat, at (8, 63, 8)"),
        "{:?}",
        notes(&p)
    );
    set(&mut w, (8, 63, 8), BlockKind::Water);
    p.step(&w);
    assert!(
        noted(&p, "air: dig over the head let go at (8, 63, 8)"),
        "{:?}",
        notes(&p)
    );
}

#[test]
fn a_swim_back_down_a_step_centres_the_body_over_it() {
    // Race 47695087587 lane 0 bot 6: a swim back two cells off at 99 air never got there. A body
    // stepping down off a ledge stops just over its edge, the box (0.6 wide) still on the ledge's
    // floor, and only sinks once pressed over the middle of the cell below. A ledge of water at
    // (7, 51 to 53, 9) on stone (7, 50, 9); the well (8, 50 to 53, 9) beside it; the tunnel
    // (8, 50, 10) water under (8, 51, 10) air. Stone over all at y 54. The body where bot 6 stood
    // (read with `why` at tick 24320: x -141.80 in column -142, the box on the stone of column
    // -143 at feet 10.00): in the well's column, 0.45 off its middle, on the ledge's floor.
    let mut w = world([8.05, 51.0, 9.5]);
    for y in 51..=53 {
        set(&mut w, (7, y, 9), BlockKind::Water);
    }
    for y in 50..=53 {
        set(&mut w, (8, y, 9), BlockKind::Water);
    }
    set(&mut w, (8, 50, 10), BlockKind::Water);
    set(&mut w, (8, 51, 10), BlockKind::Air);
    w.player.air = Some(70);
    let mut p = Plan::with_table(Aim::Race, table());
    let mut out = None;
    for tick in 0..400 {
        let c = p.step(&w);
        move_body(&mut w, &c);
        let _ = p.take_acts();
        let body = w.body.unwrap_or_default();
        if !body.eye_in_water && body.pos[2] > 10.0 {
            out = Some(tick);
            break;
        }
    }
    assert!(
        noted(&p, "air: swim back to the air at (8, 50, 10)"),
        "{:?}",
        notes(&p)
    );
    assert!(
        out.is_some(),
        "still under at {:?}: {:?}",
        w.body.map(|b| b.pos),
        notes(&p)
    );
}

/// Issue 176's deep sealed pool: water x 6 to 8, y 40 to 52, z 7 to 9 under the stone (y 53
/// up), and a cave at its floor, (8, 40, 10 to 13) water under (8, 41, 10 to 13) air (race
/// 47701700122 lane 0 bot 7: an aquifer y 31 to 45 roofed at 46, its cave's air at y 32 to 33).
fn deep_sealed_pool(pos: [f64; 3]) -> World {
    let mut w = world(pos);
    for x in 6..=8 {
        for y in 40..=52 {
            for z in 7..=9 {
                set(&mut w, (x, y, z), BlockKind::Water);
            }
        }
    }
    for z in 10..=13 {
        set(&mut w, (8, 40, z), BlockKind::Water);
        set(&mut w, (8, 41, z), BlockKind::Air);
    }
    if let Some(b) = w.body.as_mut() {
        b.on_ground = false;
    }
    w
}

/// The body in water to over the eyes (what the physics says once it steps).
fn wet(w: &mut World) {
    if let Some(b) = w.body.as_mut() {
        b.in_water = true;
        b.eye_in_water = true;
        b.on_ground = false;
    }
}

#[test]
fn under_the_roof_of_a_deep_sealed_pool_the_swim_back_is_held_to_the_cave() {
    // Bot 7 began a swim back of 13 cells at 219 air; the budget the air gives fell faster than
    // it sank, the guard let go and the escape swam it back up, to drown digging the roof. Here
    // the air falls a point a tick under water and comes back 4 a tick out of it, as on the
    // server; the body must reach the cave's air without a drown hit.
    let mut w = deep_sealed_pool([8.5, 51.0, 8.5]);
    w.player.air = Some(219);
    let mut p = Plan::with_table(Aim::Race, table());
    let mut out = None;
    for tick in 0..600 {
        let c = p.step(&w);
        move_body(&mut w, &c);
        let _ = p.take_acts();
        let body = w.body.unwrap_or_default();
        let air = w.player.air.unwrap_or(300);
        w.player.air = Some(if body.eye_in_water {
            air - 1
        } else {
            (air + 4).min(300)
        });
        if !body.eye_in_water && body.pos[2] > 10.0 && body.pos[1] < 42.0 {
            out = Some(tick);
            break;
        }
        assert!(
            air > -20,
            "drowned at {:?} on tick {tick}: {:?}",
            body.pos,
            notes(&p)
        );
    }
    assert!(
        noted(&p, "air: swim back to the air at (8, 40, 10)"),
        "{:?}",
        notes(&p)
    );
    assert!(
        !noted(&p, "air: dig up out of the water"),
        "{:?}",
        notes(&p)
    );
    // Let sink, a body drifts down 0.025 a tick (water's gravity, 0.005, over its drag): read
    // with `why` on bot 7, 43.53 to 41.55 from 16680 to 16760. Eleven cells that way are 440
    // ticks, more than the air; the sneak's pull makes it a few dozen.
    eprintln!("out at {out:?}, air {:?}", w.player.air);
    assert!(
        out.is_some_and(|t| t < 200),
        "still under at {:?} with air {:?} (out at {out:?}): {:?}",
        w.body.map(|b| b.pos),
        w.player.air,
        notes(&p)
    );
}

#[test]
fn on_the_floor_of_a_deep_sealed_pool_the_escape_swims_to_the_cave_not_up() {
    // Bot 7's escape began on its cave's flooded floor at full air and rose 12 cells to the
    // roof. Here the escape alone, on the pool's floor beside the cave: no jump, the press is
    // toward the cave, and the refusal is noted.
    let mut w = deep_sealed_pool([8.5, 40.0, 8.5]);
    wet(&mut w);
    let mut e = plan::escape::Escape::new(plan::escape::TrapKind::Water, &w, 0);
    let (c, _) = e.step(&w, 0);
    assert!(!c.jump, "{c:?}");
    assert!(c.forward, "{c:?}");
    assert!(
        e.notes
            .iter()
            .any(|(what, _)| what == "escape: water shut overhead, no rise"),
        "{:?}",
        e.notes
    );
    // Open water over the head: the rise is the escape's as before.
    let mut w = world([8.5, 60.0, 8.5]);
    for y in 60..=63 {
        set(&mut w, (8, y, 8), BlockKind::Water);
    }
    wet(&mut w);
    let mut e = plan::escape::Escape::new(plan::escape::TrapKind::Water, &w, 0);
    let _ = e.step(&w, 0);
    assert!(e.notes.is_empty(), "{:?}", e.notes);
}

#[test]
fn a_shut_cell_holding_a_pool_back_is_not_dug_up_into() {
    // Race 47701700122 lane 0 bot 2: its escape sealed (-64, 34, 150) under an aquifer; 100
    // ticks later the guard, roofed at 278 air, dug that seal out and the pool came in over the
    // head. Here: the shaft (8, 50 to 51, 8) of water, the stone (8, 52, 8) over it, a pool
    // (8, 53 to 55, 8) over that; the tunnel (8, 50, 9) water under (8, 51, 9) air.
    let mut w = world([8.5, 50.0, 8.5]);
    for y in [50, 51, 53, 54, 55] {
        set(&mut w, (8, y, 8), BlockKind::Water);
    }
    set(&mut w, (8, 50, 9), BlockKind::Water);
    set(&mut w, (8, 51, 9), BlockKind::Air);
    // At 278 air the guard does not fire early: the cell it would fire to dig is never dug, and
    // fired, it only fought the escape (race 47718759350 lane 0 bot 0, 2,260 firings).
    w.player.air = Some(278);
    let mut p = Plan::with_table(Aim::Race, table());
    p.step(&w);
    assert!(!noted(&p, "air: head out of the water"), "{:?}", notes(&p));
    // The air short: the seal stays, the tunnel is swum back to.
    w.player.air = Some(90);
    let mut p = Plan::with_table(Aim::Race, table());
    p.step(&w);
    assert!(
        noted(&p, "air: no dig up, water over (8, 52, 8)"),
        "{:?}",
        notes(&p)
    );
    assert!(
        noted(&p, "air: swim back to the air at (8, 50, 9)"),
        "{:?}",
        notes(&p)
    );
    assert!(
        !noted(&p, "air: dig up out of the water"),
        "{:?}",
        notes(&p)
    );
}

/// Issue 176 (race 47744845996 lane 1 bot 6, beached-wreck; `why --at 39250`, probe
/// 47938627409): a frozen sea, ice at y 62 over the water, the body risen to the ice, feet at
/// 60.2, the eye (61.82) under a source's fill line (61.89) for good. The guard fired at 99 air
/// and did nothing it noted until the body drowned. Here: water (6 to 10, 55 to 61, 6 to 10)
/// under ice at y 62, air over it; the guard must dig the ice over the head.
#[test]
fn under_sea_ice_the_guard_digs_the_ice_over_the_head() {
    let mut w = world([8.5, 60.2, 8.5]);
    for x in 6..=10 {
        for z in 6..=10 {
            for y in 55..=61 {
                set(&mut w, (x, y, z), BlockKind::Water);
            }
            set(&mut w, (x, 62, z), BlockKind::Ice);
            set(&mut w, (x, 63, z), BlockKind::Air);
        }
    }
    wet(&mut w);
    w.player.air = Some(99);
    let mut p = Plan::with_table(Aim::Race, table());
    for _ in 0..40 {
        let c = p.step(&w);
        let _ = c;
        let _ = p.take_acts();
    }
    assert!(
        noted(&p, "air: dig up out of the water at (8, 62, 8)"),
        "{:?}",
        notes(&p)
    );
}

/// Race 47946011097 lane 1 bot 3: stairs cut under a sealed aquifer, water (-143, 28 to 32,
/// -234) under stone at y 33; the escape passed over its seal as if the column were a pool's
/// and the bot drowned at the roof. A source over the head seals unless the column's top is
/// known air: here a shaft of water (8, 60 to 64, 8) under stone at y 65 is sealed, and the same
/// shaft open to air at y 65 is not (noted).
#[test]
fn a_source_over_the_head_is_sealed_unless_its_column_ends_in_air() {
    let shaft = |top: BlockKind| {
        let mut w = world([8.5, 60.0, 8.5]);
        for y in 60..=64 {
            set(&mut w, (8, y, 8), BlockKind::Water);
        }
        set(&mut w, (8, 65, 8), top);
        wet(&mut w);
        // In the held slot: no server here to take a slot change.
        w.inventory.slots.insert(36, (ItemKind::Cobblestone, 16));
        w.held = 0;
        let mut e = plan::escape::Escape::new(plan::escape::TrapKind::Water, &w, 0);
        let mut acts = Vec::new();
        for tick in 0..30 {
            let (_, act) = e.step(&w, tick);
            acts.extend(act);
        }
        (e, acts)
    };
    let (e, _) = shaft(BlockKind::Stone);
    assert!(e.seals >= 1, "sealed shaft not sealed: {:?}", e.notes);
    // The race's own column (`why --at 14420`, probe 47957342244): glow lichen at its top under
    // the stone, no solid block, so `end::air_straight_up` took it for open.
    let (e, _) = shaft(BlockKind::GlowLichen);
    assert!(
        e.seals >= 1,
        "lichen-topped shaft not sealed: {:?}",
        e.notes
    );
    let (e, _) = shaft(BlockKind::Air);
    assert_eq!(e.seals, 0, "{:?}", e.notes);
    assert!(
        e.notes
            .iter()
            .any(|(what, _)| what.starts_with("escape: no seal under a pool's source")),
        "{:?}",
        e.notes
    );
}
