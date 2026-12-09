//! The retreat's path, noted when it changes (issue 70, docs/problems/sprint.md wall L3's
//! coverage): race 46157448809's ledgers named only the first away step, so whether a routed
//! flee or a straight one moved a bot could not be read.

use std::sync::Arc;

use data::{BlockKind, EntityKind};
use plan::defend::{Defend, Stance};
use plan::home;
use plan::make::{Goals, Table};
use protocol::S2c;
use protocol::chunk::{Column, Paletted, Section};
use world::{Event, World};

fn rules() -> plan::make::SurvivalRules {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let goals: Goals = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    Table::new(&goals).unwrap().survival
}

fn section(k: BlockKind) -> Section {
    Section {
        block_count: if k == BlockKind::Air { 0 } else { 4096 },
        fluid_count: 0,
        blocks: Paletted::Single(k.info().map(|i| i.default_state).unwrap_or(0)),
        biomes: Paletted::Single(0),
    }
}

/// Stone to y 63, air over it, the feet at (8.5, 64, 8.5), a creeper `at` east.
fn flat_with_creeper(at: f64) -> World {
    let mut sections = vec![section(BlockKind::Stone); 4];
    sections.extend(std::iter::repeat_n(section(BlockKind::Air), 12));
    let col = Arc::new(Column { min_y: 0, sections });
    let mut w = World::new();
    w.step(&Event::Packet(S2c::Login {
        entity_id: 1,
        view_distance: 8,
        simulation_distance: 3,
        dimension_type: 0,
        dimension: home::OVERWORLD.to_owned(),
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
    w.player.food = Some(20);
    w.step(&Event::Packet(S2c::AddEntity {
        id: 145,
        uuid: [0; 16],
        kind: EntityKind::Creeper.id(),
        x: 8.5 + at,
        y: 64.0,
        z: 8.5,
        velocity: [0.0; 3],
    }));
    w
}

fn paths(d: &Defend) -> Vec<&str> {
    d.notes
        .iter()
        .filter(|n| n.starts_with("retreat path:"))
        .map(String::as_str)
        .collect()
}

/// A creeper 7 off: a route is taken up, noted once (its replans are not); then at 4, inside
/// `route_held_within`, the away steps take over, noted as the change.
#[test]
fn a_creeper_retreat_notes_its_route_then_its_away_steps() {
    let r = rules();
    let far = flat_with_creeper(7.0);
    let mut d = Defend::new(&far, 145, EntityKind::Creeper, &r, 0);
    assert_eq!(d.stance, Stance::Retreat);
    d.step(&far, &r, 1);
    let first = paths(&d);
    assert_eq!(first.len(), 1, "{:?}", d.notes);
    assert!(
        first[0].starts_with("retreat path: routed (route ")
            && first[0].ends_with("steps, open run 3), Creeper 145 at 7.0"),
        "{first:?}"
    );
    d.notes.clear();
    d.step(&far, &r, 2);
    assert!(paths(&d).is_empty(), "a route in use is not noted again");
    let near = flat_with_creeper(4.0);
    d.step(&near, &r, 3);
    assert_eq!(
        paths(&d),
        vec!["retreat path: away steps, Creeper 145 at 4.0"],
        "{:?}",
        d.notes
    );
}

/// Race 46157448809 rs-l00-b13 at 5600 (wall L3's flip): the creeper came and went at 5.9 to
/// 8.0, and one line at 6 swapped the route for away steps and back 8 times in 82 ticks. Now a
/// route in use is held inside `NEVER_CLOSE` down to `route_held_within`, and the hold is
/// noted once, with its ticks, when the away steps take over.
#[test]
fn a_creeper_about_six_off_never_flips_the_route() {
    let r = rules();
    assert!(r.route_held_within < plan::defend::NEVER_CLOSE);
    let far = flat_with_creeper(7.0);
    let mut d = Defend::new(&far, 145, EntityKind::Creeper, &r, 0);
    d.step(&far, &r, 1);
    assert!(d.flee.is_some(), "routed: {:?}", d.notes);
    d.notes.clear();
    for (tick, at) in [(2, 5.9), (3, 6.1), (4, 5.9), (5, 6.0), (6, 5.9)] {
        d.step(&flat_with_creeper(at), &r, tick);
        assert!(d.flee.is_some(), "the route is held at {at}: {:?}", d.notes);
    }
    assert!(paths(&d).is_empty(), "no swap, no note: {:?}", d.notes);
    assert_eq!(d.away_steps, 0);
    d.step(&flat_with_creeper(4.0), &r, 7);
    assert_eq!(
        paths(&d),
        vec![
            "retreat path: route held 4 ticks inside 6.0, then away steps, Creeper 145 at 4.0",
            "retreat path: away steps, Creeper 145 at 4.0",
        ],
        "{:?}",
        d.notes
    );
    assert_eq!(d.route_held, 0);
}

/// Stone from (-2, 63, -2) to (30, 67, 42), carved two high at the feet's height (64): a
/// tunnel east from (8, 64, 0) that ends at x 24, and, when `north`, one north from (10, 64, 0)
/// to z 40. The feet at (8.5, 64, 0.5), a creeper at the origin, 8 off: past `NEVER_CLOSE`, so
/// the retreat routes. Its range is 21 (`flee_clear` 20 less `CLEAR_MARGIN` 4, plus 4 and 1).
fn tunnels(north: bool) -> World {
    let mut w = World::new();
    w.step(&Event::Packet(S2c::Login {
        entity_id: 1,
        view_distance: 8,
        simulation_distance: 3,
        dimension_type: 0,
        dimension: home::OVERWORLD.to_owned(),
        game_type: 0,
    }));
    let mut put = |x: i32, y: i32, z: i32, k: BlockKind| {
        let pos = world::BlockPos::new(x, y, z);
        let state = k.info().map_or(0, |i| i.default_state);
        w.overlay.entry(pos.chunk()).or_default().insert(pos, state);
    };
    for x in -2..=30 {
        for y in 63..=67 {
            for z in -2..=42 {
                put(x, y, z, BlockKind::Stone);
            }
        }
    }
    let mut air = |x: i32, z: i32| {
        put(x, 64, z, BlockKind::Air);
        put(x, 65, z, BlockKind::Air);
    };
    for x in 8..=24 {
        air(x, 0);
    }
    if north {
        for z in 0..=40 {
            air(10, z);
        }
    }
    let pos = [8.5, 64.0, 0.5];
    w.body = Some(physics::Body {
        pos,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(pos);
    w.player.health = Some(20.0);
    w.player.food = Some(20);
    w.step(&Event::Packet(S2c::AddEntity {
        id: 3147,
        uuid: [0; 16],
        kind: EntityKind::Creeper.id(),
        x: 0.5,
        y: 64.0,
        z: 0.5,
        velocity: [0.0; 3],
    }));
    w
}

/// Race 46157448809 rs-l00-b12 (wall L3): a smelt cut by a creeper never reaches the retreat
/// loop's walk-out, so the defend's own flee asks for ground that runs on past its range
/// (`Goal::AwayOpen`). The plain way away ends at the east tunnel's dead end; the open one goes
/// north, and the note says which.
#[test]
fn the_defends_flee_takes_the_open_tunnel_not_the_pocket() {
    let r = rules();
    let w = tunnels(true);
    let mut d = Defend::new(&w, 3147, EntityKind::Creeper, &r, 0);
    assert_eq!(d.stance, Stance::Retreat);
    d.step(&w, &r, 1);
    let noted = paths(&d);
    assert_eq!(noted.len(), 1, "{:?}", d.notes);
    assert!(
        noted[0].starts_with("retreat path: routed (route ")
            && noted[0].ends_with("steps, open run 3), Creeper 3147 at 8.0"),
        "{noted:?}"
    );
    let end = d
        .flee
        .as_ref()
        .and_then(|(walk, _)| walk.waypoints.as_ref()?.last().copied());
    // The goal's range is `path::flat_distance`: octile on the plane (`DIAGONAL_COST` 1.414 a
    // diagonal) plus the height, not the straight line. Up the north tunnel from the creeper's
    // cell (0, 64, 0), (10, 64, 16) is 14.14 + 6 = 20.14, inside the range of 21, and (10, 64, 17)
    // is 21.14, past it, with its run of 3 on to z 20: the first cell the goal takes there.
    let foe = (0, 64, 0);
    let range = 21.0;
    assert!(plan::path::flat_distance((10, 64, 16), foe) <= range);
    assert!(plan::path::flat_distance((10, 64, 17), foe) > range);
    assert_eq!(
        end,
        Some((10, 64, 17)),
        "up the north tunnel, not the east pocket"
    );
}

/// With only the dead end, no route runs on past the range: the plain way away is taken as
/// before, and noted as the fallback.
#[test]
fn with_no_open_run_the_flee_falls_back_to_the_plain_way_away() {
    let r = rules();
    let w = tunnels(false);
    let mut d = Defend::new(&w, 3147, EntityKind::Creeper, &r, 0);
    d.step(&w, &r, 1);
    let noted = paths(&d);
    assert_eq!(noted.len(), 1, "{:?}", d.notes);
    assert!(
        noted[0].starts_with("retreat path: routed (route ")
            && noted[0].ends_with("steps, no open run: plain away), Creeper 3147 at 8.0"),
        "{noted:?}"
    );
    assert!(d.flee.is_some(), "the plain route is walked");
}

/// The corridor's west end.
#[derive(Clone, Copy, PartialEq)]
enum End {
    /// A dead end: stone from x 1 west.
    Stone,
    /// Dirt at the feet's height at x 1, air over it, and the corridor on west to x -20.
    Dirt,
}

/// The corridor world's parts.
#[derive(Clone, Copy)]
struct Corridor {
    /// The creeper's x, on the corridor's line.
    creeper: f64,
    /// The tunnel north from the junction at x 10, toward the creeper.
    north: bool,
    /// A side branch north at x 3, on the away side.
    branch: bool,
    end: End,
    /// b12's kit: a stone pickaxe and 64 cobblestone in the hotbar.
    kit: bool,
}

/// Stone from (-22, 63, -2) to (30, 67, 42), carved two high at the feet's height (64): a
/// corridor east along z 0 from x 2 to x 22, and, as `c` asks, a tunnel north from (10, 64, 0)
/// and a branch north from (3, 64, 0), each to z 40, and the west end. The feet at (4.5, 64,
/// 0.5), a creeper east down the corridor.
fn corridor(c: Corridor) -> World {
    let mut w = World::new();
    w.step(&Event::Packet(S2c::Login {
        entity_id: 1,
        view_distance: 8,
        simulation_distance: 3,
        dimension_type: 0,
        dimension: home::OVERWORLD.to_owned(),
        game_type: 0,
    }));
    let mut put = |x: i32, y: i32, z: i32, k: BlockKind| {
        let pos = world::BlockPos::new(x, y, z);
        let state = k.info().map_or(0, |i| i.default_state);
        w.overlay.entry(pos.chunk()).or_default().insert(pos, state);
    };
    for x in -22..=30 {
        for y in 63..=67 {
            for z in -2..=42 {
                put(x, y, z, BlockKind::Stone);
            }
        }
    }
    let air = |put: &mut dyn FnMut(i32, i32, i32, BlockKind), x: i32, z: i32| {
        put(x, 64, z, BlockKind::Air);
        put(x, 65, z, BlockKind::Air);
    };
    for x in 2..=22 {
        air(&mut put, x, 0);
    }
    for z in 0..=40 {
        if c.north {
            air(&mut put, 10, z);
        }
        if c.branch {
            air(&mut put, 3, z);
        }
    }
    if c.end == End::Dirt {
        put(1, 64, 0, BlockKind::Dirt);
        put(1, 65, 0, BlockKind::Air);
        for x in -20..=0 {
            air(&mut put, x, 0);
        }
    }
    if c.kit {
        w.inventory
            .slots
            .insert(36, (data::ItemKind::StonePickaxe, 1));
        w.inventory
            .slots
            .insert(37, (data::ItemKind::Cobblestone, 64));
    }
    let x = c.creeper;
    let pos = [4.5, 64.0, 0.5];
    w.body = Some(physics::Body {
        pos,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(pos);
    w.player.health = Some(20.0);
    w.player.food = Some(20);
    w.step(&Event::Packet(S2c::AddEntity {
        id: 145,
        uuid: [0; 16],
        kind: EntityKind::Creeper.id(),
        x,
        y: 64.0,
        z: 0.5,
        velocity: [0.0; 3],
    }));
    w
}

/// b13's geometry at 5600 (the route held from 8.0 walked at the creeper to 4.4): the corridor's
/// dead end west, the tunnel north at the junction, nothing carried. The only way away runs east
/// toward the creeper, to the junction, before it turns north.
fn junction(x: f64) -> World {
    corridor(Corridor {
        creeper: x,
        north: true,
        branch: false,
        end: End::Stone,
        kit: false,
    })
}

/// What a corridor run saw, tick by tick.
#[derive(Default)]
struct Seen {
    notes: Vec<String>,
    /// Ticks inside `NEVER_CLOSE` whose controls walked at the creeper.
    walked_at: Vec<u64>,
    /// The least bot-to-creeper distance after any tick, and its tick.
    closest: Option<(f64, u64)>,
    /// Ticks stood idle: no key, no act, on the ground and still (`retreat_out.rs`'s rule).
    idle: Vec<u64>,
    /// Cells a click placed cobblestone in, with the creeper's x and the bot's x then.
    walls: Vec<((i32, i32, i32), f64, f64)>,
    done_at: Option<u64>,
}

/// The cell a click on `pos`'s `face` places into (faces: 0 down, 1 up, 2 north, 3 south, 4
/// west, 5 east).
fn beside((x, y, z): (i32, i32, i32), face: i8) -> Option<(i32, i32, i32)> {
    match face {
        0 => Some((x, y - 1, z)),
        1 => Some((x, y + 1, z)),
        2 => Some((x, y, z - 1)),
        3 => Some((x, y, z + 1)),
        4 => Some((x - 1, y, z)),
        5 => Some((x + 1, y, z)),
        _ => None,
    }
}

fn set(w: &mut World, (x, y, z): (i32, i32, i32), k: BlockKind) {
    let pos = world::BlockPos::new(x, y, z);
    let state = k.info().map_or(0, |i| i.default_state);
    w.overlay.entry(pos.chunk()).or_default().insert(pos, state);
}

/// Drive a creeper retreat in a corridor for `ticks`, playing its acts back on `w` (a hold
/// selects the slot, a finished dig breaks the block, a click places cobblestone where it
/// points) and the body by physics. With `walks`, the creeper walks at the bot at
/// `creeper_pace` each tick, never into a solid cell (its own feet and head), and stops 1 off.
fn drive(w: &mut World, r: &plan::make::SurvivalRules, ticks: u64, walks: bool) -> Seen {
    let mut d = Defend::new(w, 145, EntityKind::Creeper, r, 0);
    let mut seen = Seen::default();
    for tick in 1..=ticks {
        let Some(body) = w.body else { break };
        let foe = w.entities[&145].pos;
        let (c, act, status) = d.step(w, r, tick);
        seen.notes.append(&mut d.notes);
        if status == plan::defend::DefendStatus::Done {
            seen.done_at = Some(tick);
            break;
        }
        if flat(body.pos, foe) <= plan::defend::NEVER_CLOSE && walks_at(&c, body.pos, foe) {
            seen.walked_at.push(tick);
        }
        let keys = c.forward || c.back || c.left || c.right || c.jump;
        if !keys && act.is_none() && body.on_ground && body.vel[0].hypot(body.vel[2]) < 0.01 {
            seen.idle.push(tick);
        }
        match act {
            Some(world::Act::Hold { slot }) => w.held = slot,
            Some(world::Act::Dig {
                step: world::DigStep::Finish,
                pos,
                ..
            }) => set(w, (pos.x, pos.y, pos.z), BlockKind::Air),
            Some(world::Act::UseOn { pos, face }) => {
                if let Some(cell) = beside((pos.x, pos.y, pos.z), face) {
                    set(w, cell, BlockKind::Cobblestone);
                    seen.walls.push((cell, foe[0], body.pos[0]));
                }
            }
            _ => {}
        }
        move_body(w, &c);
        let to = w.body.unwrap().pos;
        if walks {
            let gap = flat(to, foe);
            if gap > 1.0 {
                let step = r.creeper_pace.min(gap - 1.0);
                let next = [
                    foe[0] + (to[0] - foe[0]) / gap * step,
                    foe[1],
                    foe[2] + (to[2] - foe[2]) / gap * step,
                ];
                let cell = plan::path::feet_cell(next);
                let free = w.solid(cell.0, cell.1, cell.2).is_none()
                    && w.solid(cell.0, cell.1 + 1, cell.2).is_none();
                if free {
                    w.entities.get_mut(&145).unwrap().pos = next;
                }
            }
        }
        let gap = distance(to, w.entities[&145].pos);
        if seen.closest.is_none_or(|(g, _)| gap < g) {
            seen.closest = Some((gap, tick));
        }
    }
    seen
}

fn flat(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - b[0]).hypot(a[2] - b[2])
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

/// Whether `c` walks toward `foe` from `body`: a key forward along a yaw whose heading on the
/// plane has the foe ahead of it (Notchian yaw: south 0, west +90).
fn walks_at(c: &physics::Controls, body: [f64; 3], foe: [f64; 3]) -> bool {
    let rad = c.yaw.to_radians();
    let (hx, hz) = (-rad.sin(), rad.cos());
    c.forward && hx * (foe[0] - body[0]) + hz * (foe[2] - body[2]) > 0.0
}

/// Replan probe 46207973042 (b13 at 5600 on c3eca0f2): the route taken at 8.0 ran at the creeper
/// and the hold kept it to 4.4. Here the route is taken with the creeper 15.5 off, east toward
/// the junction (its nearest waypoint 9.5 off, outside `NEVER_CLOSE`, so 9b666a2c's whole-route
/// rule takes it); the creeper is then 5.5 off, inside `NEVER_CLOSE`, and the route's next
/// waypoint is nearer it: the route is dropped for the away steps, noted, and no tick ends nearer
/// than it began. (Taken 7 off, as before probe 46220986520, the route ran past the creeper and is
/// now refused before it is held.)
#[test]
fn a_held_route_that_closes_on_the_creeper_is_dropped_for_away_steps() {
    let r = rules();
    let mut w = junction(20.0);
    let mut d = Defend::new(&w, 145, EntityKind::Creeper, &r, 0);
    d.step(&w, &r, 1);
    assert!(d.flee.is_some(), "routed 15.5 off: {:?}", d.notes);
    d.notes.clear();
    w.entities.get_mut(&145).unwrap().pos = [10.0, 64.0, 0.5];
    let foe = [10.0, 64.0, 0.5];
    for tick in 2..=30 {
        let before = w.body.unwrap().pos;
        let (c, _, _) = d.step(&w, &r, tick);
        assert!(
            !walks_at(&c, before, foe),
            "tick {tick}: walks at the creeper: {:?}",
            d.notes
        );
        move_body(&mut w, &c);
        let after = w.body.unwrap().pos;
        assert!(
            distance(after, foe) > r.fuse_range,
            "tick {tick}: inside the fuse range, {:.3}: {:?}",
            distance(after, foe),
            d.notes
        );
        assert!(
            flat(after, foe) + 1e-9 >= flat(before, foe),
            "tick {tick}: {:.3} -> {:.3}: {:?}",
            flat(before, foe),
            flat(after, foe),
            d.notes
        );
    }
    let dropped: Vec<&String> = d
        .notes
        .iter()
        .filter(|n| n.starts_with("retreat path: route closes on Creeper 145 (5.5 -> "))
        .collect();
    assert!(!dropped.is_empty(), "{:?}", d.notes);
    assert!(dropped[0].ends_with("), away steps"), "{dropped:?}");
}

/// The dead-end corridor with b12's kit and the creeper walking at the bot at `creeper_pace`
/// (0.215859 a tick, the stated upper bound). By the code before this commit the bot died here:
/// the closing route was dropped, the away steps ran into the dead end, and the way out was never
/// asked, for the search found a route each time. Now a closing route with no step away is the
/// only route, and the way out goes at once: a wall in the way in, between the bot and the
/// creeper. No tick inside `NEVER_CLOSE` walks at it, and none ends inside its fuse start
/// (`fuse_range`, goals.toml: vanilla SwellGoal, its target within 3).
#[test]
fn a_creeper_walking_in_is_never_walked_at_inside_never_close() {
    let r = rules();
    let mut w = corridor(Corridor {
        creeper: 11.5,
        north: true,
        branch: false,
        end: End::Stone,
        kit: true,
    });
    let seen = drive(&mut w, &r, 60, true);
    assert!(
        seen.walked_at.is_empty(),
        "walked at it at {:?}: {:?}",
        seen.walked_at,
        seen.notes
    );
    let (closest, at) = seen.closest.unwrap();
    assert!(
        closest > r.fuse_range,
        "inside the fuse range at tick {at}, {closest:.3}: {:?}",
        seen.notes
    );
    // The route east runs past the creeper, so since 9b666a2c it is refused before it is held
    // (probe 46220986520): "the only route closes", not a held route's drop.
    assert!(
        seen.notes
            .iter()
            .any(|n| n.starts_with("retreat way out: the only route closes on Creeper 145 at ")),
        "{:?}",
        seen.notes
    );
    assert!(
        seen.walls.iter().any(|(c, foe, bot)| c.1 == 64
            && c.2 == 0
            && f64::from(c.0) + 0.5 > *bot
            && f64::from(c.0) + 0.5 < *foe),
        "a wall in the way in, between the bot and the creeper: {:?}: {:?}",
        seen.walls,
        seen.notes
    );
}

/// The corridor's west end dirt at the feet's height, the corridor on beyond, nothing carried,
/// the creeper walking in from 16 off: the dirt is dug by hand (`dig::break_ticks` with no tool,
/// beating the creeper's coming), the bot leaves through it, and no tick ends inside the fuse
/// start.
#[test]
fn a_soft_dead_end_is_dug_by_hand_and_left() {
    let r = rules();
    let mut w = corridor(Corridor {
        creeper: 20.5,
        north: false,
        branch: false,
        end: End::Dirt,
        kit: false,
    });
    let seen = drive(&mut w, &r, 120, true);
    assert!(
        seen.notes
            .iter()
            .any(|n| n.starts_with("retreat way out: dig (1, 64, 0) by hand, Creeper 145 at ")),
        "{:?}",
        seen.notes
    );
    assert!(
        seen.walked_at.is_empty(),
        "walked at it at {:?}: {:?}",
        seen.walked_at,
        seen.notes
    );
    let (closest, at) = seen.closest.unwrap();
    assert!(
        closest > r.fuse_range,
        "inside the fuse range at tick {at}, {closest:.3}: {:?}",
        seen.notes
    );
    let end = w.body.unwrap().pos;
    assert!(end[0] < 1.0, "through the dirt: {end:?}: {:?}", seen.notes);
}

/// Away steps never walk into a dead end the bot cannot leave while ground that runs on lies
/// elsewhere (`away_step_open`): the dead-end corridor with an open branch north at x 3, nothing
/// carried, the creeper walking in. The bot takes the branch, and no tick ends inside the fuse
/// start.
#[test]
fn the_open_branch_is_taken_not_the_dead_end() {
    let r = rules();
    let mut w = corridor(Corridor {
        creeper: 11.5,
        north: true,
        branch: true,
        end: End::Stone,
        kit: false,
    });
    let seen = drive(&mut w, &r, 80, true);
    assert!(
        seen.walked_at.is_empty(),
        "walked at it at {:?}: {:?}",
        seen.walked_at,
        seen.notes
    );
    let (closest, at) = seen.closest.unwrap();
    assert!(
        closest > r.fuse_range,
        "inside the fuse range at tick {at}, {closest:.3}: {:?}",
        seen.notes
    );
    let end = w.body.unwrap().pos;
    assert!(end[2] > 3.0, "up the branch: {end:?}: {:?}", seen.notes);
}

/// The dead end in stone, nothing carried, the creeper walking in: no dig (stone by hand is past
/// `way_out_ticks`), no block to wall or pillar with, no step away and no route that does not
/// run at it. The plan says so, once, as a wall to read ("retreat way out: no way out: …",
/// docs/problems/strafe.md), and never stands idle. Nothing here is claimed about the distance.
#[test]
fn with_no_way_out_the_plan_says_so_once_and_never_stands() {
    let r = rules();
    let mut w = junction(11.5);
    let seen = drive(&mut w, &r, 60, true);
    let said: Vec<&String> = seen
        .notes
        .iter()
        .filter(|n| n.starts_with("retreat way out: no way out: "))
        .collect();
    assert_eq!(said.len(), 1, "{:?}", seen.notes);
    assert!(said[0].contains("no full block carried"), "{said:?}");
    assert!(
        seen.idle.is_empty(),
        "idle at {:?}: {:?}",
        seen.idle,
        seen.notes
    );
}

fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// Stone from (-2, 63, -2) to (30, 67, 42), carved two high at y 64: a tunnel from the feet at
/// (16.5, 64, 0.5) west to x 12, then north from (12, 64, 0) to z 40. A creeper at the origin,
/// 16 off. The only way away first runs west, nearer the creeper (12 at the turn), then north.
fn detour() -> World {
    let mut w = tunnels(false);
    let mut put = |x: i32, y: i32, z: i32, k: BlockKind| {
        let pos = world::BlockPos::new(x, y, z);
        let state = k.info().map_or(0, |i| i.default_state);
        w.overlay.entry(pos.chunk()).or_default().insert(pos, state);
    };
    for x in 8..=24 {
        put(x, 64, 0, BlockKind::Stone);
        put(x, 65, 0, BlockKind::Stone);
    }
    for (x, z) in (12..=16).map(|x| (x, 0)).chain((0..=40).map(|z| (12, z))) {
        put(x, 64, z, BlockKind::Air);
        put(x, 65, z, BlockKind::Air);
    }
    let pos = [16.5, 64.0, 0.5];
    w.body = Some(physics::Body {
        pos,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(pos);
    w
}

/// The director's check on 9b666a2c (8:36 PM): the whole-route rule refuses a route that passes
/// inside `NEVER_CLOSE`, or nearer than the bot stands only while the bot is inside it, never a
/// route that passes nearer at range. With the creeper 16 off, the route that turns at 12 is
/// taken, not refused for a way out the bot does not need.
#[test]
fn a_far_creeper_s_route_that_passes_nearer_but_outside_never_close_is_taken() {
    let r = rules();
    let w = detour();
    let mut d = Defend::new(&w, 3147, EntityKind::Creeper, &r, 0);
    assert_eq!(d.stance, Stance::Retreat);
    d.step(&w, &r, 1);
    assert!(d.flee.is_some(), "routed at 16: {:?}", d.notes);
    let route = d
        .flee
        .as_ref()
        .and_then(|(walk, _)| walk.waypoints.clone())
        .unwrap_or_default();
    let foe = [0.5, 64.0, 0.5];
    let near = route
        .iter()
        .map(|c| flat([f64::from(c.0) + 0.5, 64.0, f64::from(c.2) + 0.5], foe))
        .fold(f64::INFINITY, f64::min);
    assert!(
        near < 16.0 && near > plan::defend::NEVER_CLOSE,
        "the route passes nearer than 16 but outside 6: {near} {route:?}"
    );
    assert!(
        !d.notes.iter().any(|n| n.contains("only route closes")),
        "no way out asked: {:?}",
        d.notes
    );
}

/// `flat_with_creeper(at)` and a zombie 2 west of the feet, inside `defend_radius`: it presses.
fn creeper_and_zombie(at: f64) -> World {
    let mut w = flat_with_creeper(at);
    w.step(&Event::Packet(S2c::AddEntity {
        id: 1648,
        uuid: [0; 16],
        kind: EntityKind::Zombie.id(),
        x: 6.5,
        y: 64.0,
        z: 8.5,
        velocity: [0.0; 3],
    }));
    w
}

/// Wall L4 (race 46214395151 rs-l02-b03): a creeper retreat at 7.5 switched to a pressing zombie
/// with creepers at 7 and 8, fought it, and was blown up. With a never-fought foe within
/// `flee_radius` the retreat is held: no switch, noted once for that zombie.
#[test]
fn a_pressing_zombie_never_ends_a_creeper_retreat_with_the_creeper_near() {
    let r = rules();
    let w = creeper_and_zombie(7.0);
    let mut d = Defend::new(&w, 145, EntityKind::Creeper, &r, 0);
    assert_eq!(d.stance, Stance::Retreat);
    for tick in 1..=10 {
        d.step(&w, &r, tick);
        assert_eq!(d.foe, 145, "tick {tick}: {:?}", d.notes);
        assert_eq!(d.stance, Stance::Retreat, "tick {tick}");
    }
    let held: Vec<&String> = d
        .notes
        .iter()
        .filter(|n| n.starts_with("defend held on Creeper 145 at 7.0: Zombie 1648 presses"))
        .collect();
    assert_eq!(held.len(), 1, "{:?}", d.notes);
    assert!(
        !d.notes.iter().any(|n| n.starts_with("defend switched to")),
        "{:?}",
        d.notes
    );
}

/// Off the guard the switch is as before (#76's): the creeper past `flee_radius`, the pressing
/// zombie is turned to.
#[test]
fn a_pressing_zombie_is_turned_to_when_no_creeper_is_within_flee_radius() {
    let r = rules();
    assert!(12.0 > r.flee_radius);
    let w = creeper_and_zombie(12.0);
    let mut d = Defend::new(&w, 145, EntityKind::Creeper, &r, 0);
    d.step(&w, &r, 1);
    assert_eq!(d.foe, 1648, "{:?}", d.notes);
    assert!(
        d.notes
            .iter()
            .any(|n| n.starts_with("defend switched to Zombie 1648 from Creeper 145 at 12.0")),
        "{:?}",
        d.notes
    );
    assert!(!d.notes.iter().any(|n| n.starts_with("defend held on")));
}

/// Wall L4, widened (race 46223696211 rs-l00-b13): a bot fighting a zombie when a creeper walks
/// in to 6 turns to the creeper in Retreat, noted once, and sends no swing; the zombie pressing
/// at 2 is then held off by the L4 guard.
#[test]
fn a_fight_turns_to_a_creeper_that_walks_into_flee_radius() {
    let r = rules();
    let w = creeper_and_zombie(6.0);
    let mut d = Defend::new(&w, 1648, EntityKind::Zombie, &r, 0);
    assert_eq!(d.stance, Stance::Fight, "{:?}", d.notes);
    for tick in 1..=10 {
        let (_, act, _) = d.step(&w, &r, tick);
        assert!(
            !matches!(act, Some(world::Act::Attack { .. })),
            "tick {tick}: a swing: {:?}",
            d.notes
        );
        assert_eq!(d.foe, 145, "tick {tick}: {:?}", d.notes);
        assert_eq!(d.stance, Stance::Retreat, "tick {tick}");
    }
    let turned = d
        .notes
        .iter()
        .filter(|n| n.starts_with("defend turned to Creeper 145 at 6.0 from Zombie 1648"))
        .count();
    assert_eq!(turned, 1, "{:?}", d.notes);
    assert!(
        !d.notes.iter().any(|n| n.starts_with("defend switched to")),
        "{:?}",
        d.notes
    );
}

/// Two zombies on the flat: 1648 at `own` east of the feet, 1649 at `other` west, and a zombie's
/// blow on the bot this tick.
fn two_zombies(own: f64, other: f64) -> World {
    let mut w = flat_with_creeper(40.0);
    for (id, x) in [(1648, 8.5 + own), (1649, 8.5 - other)] {
        w.step(&Event::Packet(S2c::AddEntity {
            id,
            uuid: [0; 16],
            kind: EntityKind::Zombie.id(),
            x,
            y: 64.0,
            z: 8.5,
            velocity: [0.0; 3],
        }));
    }
    w.hits.push(world::Hit {
        at_tick: w.session.server_ticks,
        damage_type: "mob_attack".to_owned(),
        cause: Some(EntityKind::Zombie),
        direct: Some(EntityKind::Zombie),
    });
    w
}

/// #171 (race 48044024988 rs-l04-b04): two zombies past `defend_radius`, both of the kind that
/// just hit, were switched between 35 times in 30 s and each switch threw the retreat away. A
/// pressing foe no nearer than the defend's own is not turned to: kept, noted once.
#[test]
fn a_pressing_foe_no_nearer_than_its_own_is_not_turned_to() {
    let r = rules();
    let w = two_zombies(4.5, 5.0);
    assert!(4.5 > r.defend_radius);
    let mut d = Defend::new(&w, 1648, EntityKind::Zombie, &r, 0);
    for tick in 1..=10 {
        d.step(&w, &r, tick);
        assert_eq!(d.foe, 1648, "tick {tick}: {:?}", d.notes);
    }
    let kept = d
        .notes
        .iter()
        .filter(|n| n.starts_with("defend kept on Zombie 1648 at 4.5: 1649 presses at 5.0"))
        .count();
    assert_eq!(kept, 1, "{:?}", d.notes);
    assert!(
        !d.notes.iter().any(|n| n.starts_with("defend switched to")),
        "{:?}",
        d.notes
    );
}

/// The nearer pressing foe is still turned to, as before.
#[test]
fn a_nearer_pressing_foe_is_still_turned_to() {
    let r = rules();
    let w = two_zombies(4.5, 3.0);
    let mut d = Defend::new(&w, 1648, EntityKind::Zombie, &r, 0);
    d.step(&w, &r, 1);
    assert_eq!(d.foe, 1649, "{:?}", d.notes);
    assert!(
        d.notes
            .iter()
            .any(|n| n.starts_with("defend switched to Zombie 1649 from Zombie 1648 at 4.5")),
        "{:?}",
        d.notes
    );
}
