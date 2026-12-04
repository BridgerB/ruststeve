//! Issue 84 (brain/ruststeve/design/structures.md): structures read from seen markers, the loot
//! detour, and the trap. Hand-built worlds, no bot and no server.

use data::BlockKind;
use memory::Seen;
use memory::structures::OVERWORLD;
use plan::path::{Cells, Goal, Status, plan};
use plan::{Aim, Plan, Task};
use protocol::S2c;
use sim::nether::nether_type;
use world::{Event, World};

/// Seen by a ray from the eye (the shared seen path's source, gen-xray).
const RAY: Option<memory::sight::Source> = Some(memory::sight::Source::Ray);

fn state(k: BlockKind) -> u32 {
    k.info().unwrap().default_state
}

fn table() -> std::sync::Arc<plan::make::Table> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let goals: plan::make::Goals = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    std::sync::Arc::new(plan::make::Table::new(&goals).unwrap())
}

/// A flat overworld (grass at y 63, feet at 64) with `blocks` set, the player at `at`.
fn world(radius: i32, blocks: &[((i32, i32, i32), BlockKind)], at: [f64; 3]) -> World {
    let mut m = sim::flat_world(radius, 63).unwrap();
    for ((x, y, z), k) in blocks {
        m.set_block(*x, *y, *z, state(*k)).unwrap();
    }
    let mut w = World::new();
    w.step(&Event::Packet(S2c::Login {
        entity_id: 1,
        view_distance: 8,
        simulation_distance: 3,
        dimension_type: nether_type(),
        dimension: OVERWORLD.to_owned(),
        game_type: 0,
    }));
    for ((x, z), c) in &m.columns {
        w.step(&Event::Packet(S2c::LevelChunkWithLight {
            x: *x,
            z: *z,
            column: c.column.clone(),
        }));
    }
    w.step(&Event::Packet(S2c::PlayerPosition {
        teleport_id: 1,
        x: at[0],
        y: at[1],
        z: at[2],
        yaw: 0.0,
        pitch: 0.0,
        flags: 0,
    }));
    w.player.health = Some(20.0);
    w
}

/// The issue's done line: a desert temple's plate is never stepped on. A route across a floor
/// with the plate on the straight line goes round it; a goal on the plate has no route; the
/// plate's cell is never a place to stand, so no drop lands on it.
#[test]
fn a_desert_temple_plate_is_never_stepped_on() {
    let plate = (3, 64, 0);
    let w = world(
        1,
        &[(plate, BlockKind::StonePressurePlate)],
        [0.5, 64.0, 0.5],
    );
    let route = plan(&w, (0, 64, 0), &Goal::Block { pos: (6, 64, 0) }, 4000);
    assert_eq!(route.status, Status::Found, "{route:?}");
    assert!(
        !route.waypoints.contains(&plate),
        "the route steps on the plate: {:?}",
        route.waypoints
    );
    let onto = plan(&w, (0, 64, 0), &Goal::Block { pos: plate }, 4000);
    assert_ne!(
        onto.status,
        Status::Found,
        "a route onto the plate: {onto:?}"
    );
    let mut cells = Cells::new(&w);
    assert!(
        !cells.standable(plate),
        "the plate's cell is no place to stand"
    );
    assert!(cells.standable((3, 64, 1)), "the floor beside it is");
}

/// The same plate at the bottom of a pit: the drop into the pit's only cell is never taken.
#[test]
fn no_drop_lands_on_a_plate() {
    let plate = (3, 61, 0);
    let mut blocks = vec![(plate, BlockKind::StonePressurePlate)];
    // A 1 by 1 pit three deep at (3, 61..63, 0): grass and the two cells under it dug.
    blocks.extend([(3, 63, 0), (3, 62, 0)].map(|c| (c, BlockKind::Air)));
    let w = world(1, &blocks, [0.5, 64.0, 0.5]);
    let into = plan(&w, (0, 64, 0), &Goal::Xz { pos: (3, 0, 0) }, 4000);
    assert!(
        into.status != Status::Found || !into.waypoints.contains(&plate),
        "the route drops onto the plate: {into:?}"
    );
}

fn see(w: &mut World, pos: (i32, i32, i32), kind: BlockKind, tick: u64) {
    let air = Some(state(BlockKind::Air));
    let n = [Some(state(BlockKind::Stone)), air, air, air, air, air];
    let seen = Seen::check(OVERWORLD, pos, state(kind), n, RAY).unwrap();
    assert!(w.memory.record_marker(&seen, n, tick));
}

/// The issue's done line, through the planner's gate: a ruined portal seen 60 blocks away,
/// with no obsidian, no flint and steel and no food held, is taken (noted with both numbers,
/// the trip begun); its first sighting is noted once.
#[test]
fn the_gate_takes_a_ruined_portal_60_blocks_away_and_says_why() {
    let mut w = world(5, &[], [0.5, 64.0, 0.5]);
    see(&mut w, (60, 64, 0), BlockKind::CryingObsidian, 10);
    see(&mut w, (62, 64, 1), BlockKind::Netherrack, 11);
    see(&mut w, (59, 64, -1), BlockKind::Obsidian, 12);
    let mut p = Plan::with_table(Aim::Race, table());
    let _ = p.structures_gate(&w, Task::Idle, 100);
    let notes: Vec<String> = p
        .events
        .iter()
        .map(|e| format!("{} ({})", e.what, e.why))
        .collect();
    let seen = notes
        .iter()
        .filter(|n| n.starts_with("structure seen: ruined portal"))
        .count();
    assert_eq!(seen, 1, "{notes:#?}");
    let taken = notes
        .iter()
        .find(|n| n.starts_with("structure detour taken: ruined portal"))
        .unwrap_or_else(|| unreachable!("no detour taken: {notes:#?}"));
    assert!(taken.contains("the walk costs"), "{taken}");
    assert!(
        p.structures.trip.is_some() || notes.iter().any(|n| n.contains("structure detour over"))
    );
    // Weighed once at this stage: the next look says nothing new.
    let before = p.events.len();
    p.structures.trip = None;
    let _ = p.structures_gate(&w, Task::Idle, 200);
    assert_eq!(p.events.len(), before, "{:#?}", &p.events[before..]);
}

/// Wall 8: a village gone to is never gone to again, though its first marker and its centre
/// change as the bot moves and more of it is seen.
#[test]
fn a_village_gone_to_is_never_weighed_again_from_another_marker() {
    let mut w = world(5, &[], [0.5, 64.0, 0.5]);
    // Hungry: a village's bread counts before gear only then (wall 13).
    w.player.food = Some(8);
    for x in [30, 50, 70] {
        see(&mut w, (x, 64, 0), BlockKind::DirtPath, 10);
    }
    let mut p = Plan::with_table(Aim::Race, table());
    let _ = p.structures_gate(&w, Task::Idle, 100);
    let taken = |p: &Plan| {
        p.events
            .iter()
            .filter(|e| e.what.starts_with("structure detour taken: village"))
            .count()
    };
    assert_eq!(taken(&p), 1);
    p.structures.trip = None;
    p.structures
        .visited
        .insert((plan::structures::StructureKind::Village, (50, 64, 0)));
    p.structures.weighed.clear();
    // More of it, with an older marker than any before: another anchor.
    for x in [20, 85] {
        see(&mut w, (x, 64, 0), BlockKind::DirtPath, 5);
    }
    let _ = p.structures_gate(&w, Task::Idle, 200);
    assert_eq!(taken(&p), 1, "{:#?}", p.events);
}

/// A marker buried in rock is never seen, so no structure is read from it.
#[test]
fn a_buried_marker_makes_no_structure() {
    let stone = Some(state(BlockKind::Stone));
    let seen = Seen::check(
        OVERWORLD,
        (0, 30, 0),
        state(BlockKind::Bell),
        [stone; 6],
        RAY,
    );
    assert!(seen.is_none());
    let w = world(1, &[], [0.5, 64.0, 0.5]);
    assert!(w.memory.markers(OVERWORLD).is_empty());
}

/// Wall 5: a desert temple read from its markers refuses a dig of its floor over the hidden room,
/// the room's air and its TNT; a cell three off the centre is dug as any. The gate refuses a dig
/// chosen there, noted.
#[test]
fn a_dig_over_a_desert_temples_room_is_refused() {
    let mut w = world(1, &[], [0.5, 64.0, 0.5]);
    let blue = (8, 64, 8);
    see(&mut w, blue, BlockKind::BlueTerracotta, 1);
    see(&mut w, (9, 64, 8), BlockKind::OrangeTerracotta, 2);
    see(&mut w, (2, 70, 8), BlockKind::CutSandstone, 3);
    assert!(plan::structures::trap_refusal(&w, &[blue]).is_some());
    assert!(plan::structures::trap_refusal(&w, &[(9, 64, 9)]).is_some());
    assert!(
        plan::structures::trap_refusal(&w, &[(8, 53, 8)]).is_some(),
        "the plate"
    );
    assert!(
        plan::structures::trap_refusal(&w, &[(7, 51, 9)]).is_some(),
        "the TNT"
    );
    assert!(plan::structures::trap_refusal(&w, &[(11, 64, 8)]).is_none());
    let mut p = Plan::with_table(Aim::Race, table());
    let dig = plan::dig::Dig::new(&w, blue, 10);
    let out = p.structures_gate(&w, Task::Dig(dig), 10);
    assert!(matches!(out, Task::Idle));
    assert!(
        p.events
            .iter()
            .any(|e| e.what.starts_with("dig refused at") && e.why.contains("desert temple")),
        "{:#?}",
        p.events
    );
}

/// A tunnel along y 55 from (0, 55, 8) toward (20, 55, 8), its straight way through the room
/// under a temple whose blue terracotta is at (8, 63, 8). The planner's own loop: a step the
/// staircase refuses is blocked and the route searched again (`Travel::blocked`).
fn tunnel_past(w: &World) -> (Vec<(i32, i32, i32)>, usize) {
    let mut blocked = std::collections::BTreeSet::new();
    for _ in 0..64 {
        let route =
            plan::tunnel::route(w, (0, 55, 8), &[(20, 55, 8)], &blocked, false, 20_000).unwrap();
        let refused = route
            .cells
            .windows(2)
            .find(|s| plan::tunnel::step_refusal(w, s[0], s[1]).is_some());
        match refused {
            Some(s) => {
                blocked.insert(s[1]);
            }
            None => return (route.cells, blocked.len()),
        }
    }
    unreachable!("the route never cleared")
}

fn in_room(c: (i32, i32, i32)) -> bool {
    (7..=9).contains(&c.0) && (7..=9).contains(&c.2) && (51..=63).contains(&c.1)
}

/// Wall 5, the staircase's refusal (director, 2026-11-28): past a temple seen (its blue terracotta
/// a marker on record), a tunnel refuses the room's cells and goes round them; with no marker the
/// same cells are tunnelled through.
#[test]
fn a_tunnel_past_a_seen_temple_goes_round_its_room() {
    let open = [((0, 55, 8), BlockKind::Air), ((0, 56, 8), BlockKind::Air)];
    let mut w = world(1, &open, [0.5, 55.0, 8.5]);
    let (plain, _) = tunnel_past(&w);
    assert!(
        plain
            .iter()
            .any(|c| in_room(*c) || in_room((c.0, c.1 + 1, c.2))),
        "with no marker the straight way runs through: {plain:?}"
    );
    assert!(plan::stairs::refusal(&w, &[(8, 55, 8)], (8, 54, 8)).is_none());
    see(&mut w, (8, 63, 8), BlockKind::BlueTerracotta, 1);
    see(&mut w, (10, 63, 8), BlockKind::OrangeTerracotta, 2);
    let why = plan::stairs::refusal(&w, &[(8, 55, 8)], (8, 54, 8)).unwrap();
    assert!(why.contains("desert temple"), "{why}");
    let (round, blocks) = tunnel_past(&w);
    assert!(blocks > 0, "some step was refused");
    assert!(
        !round
            .iter()
            .any(|c| in_room(*c) || in_room((c.0, c.1 + 1, c.2))),
        "the route enters the room: {round:?}"
    );
}

fn look(w: &mut World) {
    for i in 0..4 {
        w.ticks = i * memory::sight::LOOK_EVERY;
        w.look_round();
    }
}

/// The world's hooks (wall 3): a ruined portal's crying obsidian and netherrack in view on the
/// surface are recorded as the eye looks round, and the gate notes the portal seen.
#[test]
fn markers_in_view_are_recorded_and_the_structure_noted() {
    let blocks = [
        ((6, 64, 2), BlockKind::CryingObsidian),
        ((7, 64, 2), BlockKind::Netherrack),
        ((6, 65, 2), BlockKind::Obsidian),
    ];
    let mut w = world(1, &blocks, [0.5, 64.0, 0.5]);
    look(&mut w);
    let kinds: Vec<BlockKind> = w.memory.markers(OVERWORLD).iter().map(|m| m.kind).collect();
    assert!(kinds.contains(&BlockKind::CryingObsidian), "{kinds:?}");
    assert!(kinds.contains(&BlockKind::Netherrack), "{kinds:?}");
    let mut p = Plan::with_table(Aim::Race, table());
    let _ = p.structures_gate(&w, Task::Idle, 100);
    assert!(
        p.events
            .iter()
            .any(|e| e.what.starts_with("structure seen: ruined portal")),
        "{:#?}",
        p.events
    );
}

/// Strict no X-ray (wall 1): crying obsidian and a bell beside an air pocket sealed in stone
/// under the bot are never markers, however the eye looks round; the same blocks on the surface
/// are.
#[test]
fn a_marker_in_a_sealed_pocket_is_never_recorded() {
    let mut blocks = vec![
        ((4, 50, 4), BlockKind::Air),
        ((5, 50, 4), BlockKind::Air),
        ((3, 50, 4), BlockKind::CryingObsidian),
        ((6, 50, 4), BlockKind::Bell),
    ];
    blocks.push(((4, 49, 4), BlockKind::BlueTerracotta));
    let mut w = world(1, &blocks, [0.5, 64.0, 0.5]);
    look(&mut w);
    assert!(
        w.memory.markers(OVERWORLD).is_empty(),
        "{:?}",
        w.memory.markers(OVERWORLD)
    );
}

/// Judge race 46226835620 (lane 0 b03): a ruin seen 127 blocks off was given up at once, "no
/// route there, 0 ticks", because the trip walked only a found route. A ruin past the loaded
/// ground (its column not loaded, so no search can find it) is walked toward on the partial
/// route, and the walk is noted.
#[test]
fn a_ruin_past_the_far_search_is_walked_on_a_partial_route() {
    let mut w = world(2, &[], [0.5, 64.0, 0.5]);
    see(&mut w, (90, 64, 0), BlockKind::CryingObsidian, 10);
    see(&mut w, (92, 64, 1), BlockKind::Netherrack, 11);
    see(&mut w, (89, 64, -1), BlockKind::Obsidian, 12);
    let mut p = Plan::with_table(Aim::Race, table());
    let t = p.structures_gate(&w, Task::Idle, 100);
    let notes: Vec<String> = p
        .events
        .iter()
        .map(|e| format!("{} ({})", e.what, e.why))
        .collect();
    assert!(
        notes
            .iter()
            .any(|n| n.starts_with("structure detour taken: ruined portal")),
        "{notes:#?}"
    );
    assert!(matches!(t, Task::Explore(_)), "{t:?} {notes:#?}");
    assert!(
        notes
            .iter()
            .any(|n| n.starts_with("structure walk: to the ruined portal")),
        "{notes:#?}"
    );
    assert!(
        !notes.iter().any(|n| n.contains("structure detour over")),
        "{notes:#?}"
    );
    let trip = p.structures.trip.as_ref().unwrap_or_else(|| unreachable!());
    assert_eq!((trip.walks, trip.strikes), (1, 0));
    // The walk came no nearer (the feet never moved): one strike, and a walk again.
    let _ = p.structures_gate(&w, Task::Idle, 200);
    let trip = p.structures.trip.as_ref().unwrap_or_else(|| unreachable!());
    assert_eq!((trip.walks, trip.strikes), (2, 1));
    // The second walk no nearer either: the trip is over at its second strike, said once.
    let before = p.events.len();
    let _ = p.structures_gate(&w, Task::Idle, 300);
    assert!(p.structures.trip.is_none());
    let over: Vec<_> = p.events[before..]
        .iter()
        .filter(|e| e.what.starts_with("structure detour over"))
        .collect();
    assert_eq!(over.len(), 1, "{:#?}", &p.events[before..]);
}

/// A trip whose search finds no way at all (the feet boxed in) is not given up at once: it
/// waits for its next search while the planner's own choice goes ahead, and ends at its second
/// strike with the search's answer in the note.
#[test]
fn a_trip_with_no_way_waits_and_ends_at_its_second_strike() {
    let mut walls = Vec::new();
    for (dx, dz) in [
        (1, 0),
        (-1, 0),
        (0, 1),
        (0, -1),
        (1, 1),
        (1, -1),
        (-1, 1),
        (-1, -1),
    ] {
        walls.push(((dx, 64, dz), BlockKind::Stone));
        walls.push(((dx, 65, dz), BlockKind::Stone));
    }
    walls.push(((0, 66, 0), BlockKind::Stone));
    let mut w = world(5, &walls, [0.5, 64.0, 0.5]);
    see(&mut w, (60, 64, 0), BlockKind::CryingObsidian, 10);
    see(&mut w, (62, 64, 1), BlockKind::Netherrack, 11);
    see(&mut w, (59, 64, -1), BlockKind::Obsidian, 12);
    let mut p = Plan::with_table(Aim::Race, table());
    let t = p.structures_gate(&w, Task::Idle, 100);
    assert!(matches!(t, Task::Idle), "{t:?}");
    let waits = |p: &Plan| {
        p.events
            .iter()
            .filter(|e| e.what.starts_with("structure walk: no way yet"))
            .count()
    };
    assert_eq!(waits(&p), 1, "{:#?}", p.events);
    assert_eq!(p.structures.trip.as_ref().map(|t| t.strikes), Some(1));
    // Before the retry: no search, nothing said, the trip kept.
    let before = p.events.len();
    let _ = p.structures_gate(&w, Task::Idle, 150);
    assert_eq!(p.events.len(), before, "{:#?}", &p.events[before..]);
    assert!(p.structures.trip.is_some());
    // At the retry, no way again: over, with the search's answer.
    let _ = p.structures_gate(&w, Task::Idle, 100 + plan::walk::FAR_RETRY_TICKS);
    assert!(p.structures.trip.is_none());
    let over = p
        .events
        .iter()
        .find(|e| e.what.starts_with("structure detour over"))
        .unwrap_or_else(|| unreachable!("{:#?}", p.events));
    assert!(over.why.contains("no route there"), "{}", over.why);
}

/// The load's rays go to the ores first (judge race 46226835620's cold lane): a column that
/// arrives when half the tick's rays are spent leaves its markers to the look round, counted,
/// and the look round records them; the gate says the count.
#[test]
fn markers_wait_for_the_look_round_when_the_loads_rays_are_short() {
    let mut w = world(1, &[], [0.5, 64.0, 0.5]);
    let mut m = sim::flat_world(1, 63).unwrap();
    m.set_block(6, 64, 2, state(BlockKind::CryingObsidian))
        .unwrap();
    m.set_block(7, 64, 2, state(BlockKind::Netherrack)).unwrap();
    w.sight_rays_spent = memory::sight::LOAD_RAYS - memory::structures::MARKER_RAYS_LEFT;
    let c = m
        .columns
        .get(&(0, 0))
        .unwrap_or_else(|| unreachable!("no column (0, 0)"));
    w.step(&Event::Packet(S2c::LevelChunkWithLight {
        x: 0,
        z: 0,
        column: c.column.clone(),
    }));
    assert!(
        w.memory.markers_deferred() >= 2,
        "{}",
        w.memory.markers_deferred()
    );
    assert!(w.memory.markers(OVERWORLD).is_empty());
    w.sight_rays_spent = 0;
    look(&mut w);
    let kinds: Vec<BlockKind> = w.memory.markers(OVERWORLD).iter().map(|m| m.kind).collect();
    assert!(kinds.contains(&BlockKind::CryingObsidian), "{kinds:?}");
    let mut p = Plan::with_table(Aim::Race, table());
    let _ = p.structures_gate(&w, Task::Idle, 100);
    assert!(
        p.events.iter().any(|e| e
            .what
            .starts_with("structure markers left to the look round")),
        "{:#?}",
        p.events
    );
}

/// Wall 8's (111, 78, 49): a structure chest up a wall that no walk reaches was sought again and
/// again ("no way within reach") and never opened. After its fetch, a chest still unopened and
/// out of reach gets a dug way (the travel tunnel), said with its leg, and is fetched from once
/// more; the legs stop at `DIG_WAY_TRIES`.
#[test]
fn a_structure_chest_no_walk_reaches_gets_a_dug_way() {
    const CHEST: (i32, i32, i32) = (14, 72, 0);
    let mut blocks: Vec<((i32, i32, i32), BlockKind)> =
        (64..72).map(|y| ((14, y, 0), BlockKind::Stone)).collect();
    blocks.push((CHEST, BlockKind::Chest));
    let mut w = world(3, &blocks, [0.5, 64.0, 0.5]);
    w.inventory
        .slots
        .insert(36, (data::ItemKind::IronPickaxe, 1));
    w.inventory
        .slots
        .insert(37, (data::ItemKind::Cobblestone, 64));
    let air = Some(state(BlockKind::Air));
    let n = [Some(state(BlockKind::Stone)), air, air, air, air, air];
    let seen = Seen::check(OVERWORLD, CHEST, state(BlockKind::Chest), n, RAY).unwrap();
    w.memory.record(seen, 5);
    assert!(w.memory.chest(OVERWORLD, CHEST).is_some());
    see(&mut w, (16, 64, 2), BlockKind::CryingObsidian, 10);
    see(&mut w, (17, 64, 3), BlockKind::Netherrack, 11);
    see(&mut w, (15, 64, 1), BlockKind::Obsidian, 12);
    let mut p = Plan::with_table(Aim::Race, table());
    let notes = |p: &Plan| {
        p.events
            .iter()
            .map(|e| format!("{} ({})", e.what, e.why))
            .collect::<Vec<_>>()
    };
    let t = p.structures_gate(&w, Task::Idle, 100);
    assert!(p.structures.trip.is_some(), "{:#?}", notes(&p));
    assert!(matches!(t, Task::Fetch(_)), "{t:?} {:#?}", notes(&p));
    // The fetch ended with the chest unopened (no walk reached it): a dug way, leg 1.
    let t = p.structures_gate(&w, Task::Idle, 200);
    let n = notes(&p);
    assert!(
        n.iter().any(
            |e| e.starts_with("structure chest: dig a way to (14, 72, 0)")
                && e.contains("leg 1 of")
        ),
        "{t:?} {n:#?}"
    );
    assert!(!matches!(t, Task::Idle | Task::Fetch(_)), "{t:?}");
    assert_eq!(p.structures.dug.get(&CHEST), Some(&1));
    // The leg over and the chest still out of reach: fetched from once more.
    let t = p.structures_gate(&w, Task::Idle, 300);
    assert!(matches!(t, Task::Fetch(_)), "{t:?} {:#?}", notes(&p));
    // Legs stop at the cap.
    for tick in [400, 500, 600, 700, 800, 900] {
        let _ = p.structures_gate(&w, Task::Idle, tick);
    }
    let legs = notes(&p)
        .iter()
        .filter(|e| e.starts_with("structure chest: dig a way to"))
        .count();
    assert_eq!(
        legs as u32,
        plan::structures::DIG_WAY_TRIES,
        "{:#?}",
        notes(&p)
    );
}

/// Wall 9: a trip that arrived at a village's centre ended "arrived, 0 chests" (judge
/// 46987365837, 11 of 21 village trips): its chests stand inside houses out of sight. Once
/// arrived, the trip surveys: walks to the village's own markers, the rarest kind first, none
/// within 8 blocks of the feet or of a stop made, each noted, and ends once none is left.
#[test]
fn an_arrived_village_trip_surveys_its_markers_rarest_first() {
    let mut w = world(3, &[], [0.5, 64.0, 0.5]);
    // Hungry: a village's bread counts before gear only then (wall 13).
    w.player.food = Some(8);
    see(&mut w, (0, 64, 2), BlockKind::Bell, 10);
    see(&mut w, (-3, 64, 0), BlockKind::DirtPath, 11);
    see(&mut w, (3, 64, 0), BlockKind::DirtPath, 12);
    see(&mut w, (0, 64, 22), BlockKind::DirtPath, 13);
    see(&mut w, (-24, 64, 0), BlockKind::RedBed, 14);
    see(&mut w, (24, 64, 0), BlockKind::RedBed, 15);
    see(&mut w, (0, 64, -24), BlockKind::Lectern, 16);
    let mut p = Plan::with_table(Aim::Race, table());
    let stops = |p: &Plan| {
        p.events
            .iter()
            .filter(|e| e.what.starts_with("structure survey: the village"))
            .map(|e| e.what.clone())
            .collect::<Vec<_>>()
    };
    let t = p.structures_gate(&w, Task::Idle, 100);
    assert!(matches!(t, Task::Explore(_)), "{t:?} {:#?}", p.events);
    let s = stops(&p);
    assert_eq!(s.len(), 1, "{s:#?}");
    assert!(
        s[0].ends_with("stop 1 of 8 at the lectern (0, 64, -24)"),
        "{s:#?}"
    );
    for tick in [200, 300, 400] {
        let t = p.structures_gate(&w, Task::Idle, tick);
        assert!(matches!(t, Task::Explore(_)), "{t:?} {:#?}", stops(&p));
    }
    let s = stops(&p);
    assert!(s[1].ends_with("at the #beds (-24, 64, 0)"), "{s:#?}");
    assert!(s[2].ends_with("at the #beds (24, 64, 0)"), "{s:#?}");
    assert!(s[3].ends_with("at the dirt_path (0, 64, 22)"), "{s:#?}");
    // None left (the bell and the near paths are within 8 of the feet): over, with the count.
    let _ = p.structures_gate(&w, Task::Idle, 500);
    assert!(p.structures.trip.is_none());
    let over = p
        .events
        .iter()
        .find(|e| e.what.starts_with("structure detour over: the village"))
        .unwrap_or_else(|| unreachable!("{:#?}", p.events));
    assert!(
        over.why.starts_with("arrived, 4 survey stops"),
        "{}",
        over.why
    );
}

/// Wall 11: a village's iron is in its smiths' chests, so the survey goes to their job blocks
/// first (`survey_first`: smithing table, grindstone, blast furnace), before the rarest kind.
#[test]
fn a_village_survey_goes_to_the_smiths_job_blocks_first() {
    let mut w = world(3, &[], [0.5, 64.0, 0.5]);
    see(&mut w, (0, 64, 2), BlockKind::Bell, 10);
    see(&mut w, (-3, 64, 0), BlockKind::DirtPath, 11);
    see(&mut w, (3, 64, 0), BlockKind::DirtPath, 12);
    see(&mut w, (0, 64, -24), BlockKind::Lectern, 16);
    see(&mut w, (24, 64, 0), BlockKind::Grindstone, 17);
    see(&mut w, (-24, 64, 0), BlockKind::SmithingTable, 18);
    let mut p = Plan::with_table(Aim::Race, table());
    let stops = |p: &Plan| {
        p.events
            .iter()
            .filter(|e| e.what.starts_with("structure survey: the village"))
            .map(|e| e.what.clone())
            .collect::<Vec<_>>()
    };
    for tick in [100, 200, 300] {
        let t = p.structures_gate(&w, Task::Idle, tick);
        assert!(matches!(t, Task::Explore(_)), "{t:?} {:#?}", p.events);
    }
    let s = stops(&p);
    assert!(
        s[0].ends_with("at the smithing_table (-24, 64, 0)"),
        "{s:#?}"
    );
    assert!(s[1].ends_with("at the grindstone (24, 64, 0)"), "{s:#?}");
    assert!(s[2].ends_with("at the lectern (0, 64, -24)"), "{s:#?}");
}

/// Wall 12: a wreck's chest under its sunk deck (smoke 47121787808, wreck-treasure: 28 fetches
/// "no way within reach"). The trip walks to the deck over a water cell within reach of the
/// chest, then digs it open (no pickaxe: the deck is wood), each said, and fetches once more.
#[test]
fn a_chest_under_a_sunk_deck_gets_a_hole_in_the_deck() {
    const CHEST: (i32, i32, i32) = (8, 60, 0);
    let mut blocks: Vec<((i32, i32, i32), BlockKind)> = Vec::new();
    for x in 7..=9 {
        for z in -1..=1 {
            for y in 60..=62 {
                blocks.push(((x, y, z), BlockKind::Water));
            }
            blocks.push(((x, 63, z), BlockKind::SpruceSlab));
        }
    }
    blocks.push((CHEST, BlockKind::Chest));
    let near = |at: [f64; 3]| {
        let mut w = world(3, &blocks, at);
        let air = Some(state(BlockKind::Air));
        let n = [Some(state(BlockKind::Stone)), air, air, air, air, air];
        let seen = Seen::check(OVERWORLD, CHEST, state(BlockKind::Chest), n, RAY).unwrap();
        w.memory.record(seen, 5);
        see(&mut w, (12, 64, 2), BlockKind::CryingObsidian, 10);
        see(&mut w, (13, 64, 3), BlockKind::Netherrack, 11);
        see(&mut w, (11, 64, 1), BlockKind::Obsidian, 12);
        w
    };
    let notes = |p: &Plan| {
        p.events
            .iter()
            .map(|e| format!("{} ({})", e.what, e.why))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        plan::structures::deck_over(&near([0.5, 64.0, 0.5]), CHEST),
        Some(((8, 62, 0), (8, 63, 0)))
    );
    // Far from the deck: the fetch fails, then a walk to the deck.
    let w = near([0.5, 64.0, 0.5]);
    let mut p = Plan::with_table(Aim::Race, table());
    let t = p.structures_gate(&w, Task::Idle, 100);
    assert!(matches!(t, Task::Fetch(_)), "{t:?} {:#?}", notes(&p));
    let t = p.structures_gate(&w, Task::Idle, 200);
    let n = notes(&p);
    assert!(
        n.iter()
            .any(|e| e.starts_with("structure chest: to the deck at (8, 63, 0) over (8, 60, 0)")),
        "{t:?} {n:#?}"
    );
    assert!(matches!(t, Task::Explore(_)), "{t:?}");
    // On the deck, within reach of it: the fetch once more, then the deck dug.
    let w = near([8.5, 64.0, 2.5]);
    let t = p.structures_gate(&w, Task::Idle, 300);
    assert!(matches!(t, Task::Fetch(_)), "{t:?} {:#?}", notes(&p));
    let t = p.structures_gate(&w, Task::Idle, 400);
    let n = notes(&p);
    assert!(
        n.iter()
            .any(|e| e.starts_with("structure chest: open the deck at (8, 63, 0) for (8, 60, 0)")),
        "{t:?} {n:#?}"
    );
    assert!(matches!(t, Task::Dig(_)), "{t:?}");
    assert_eq!(p.structures.holed.get(&CHEST), Some(&2));
    // The dig stands in water on purpose: a water trap waits for it.
    assert!(p.structures.in_deck_work(&t), "{t:?}");
}

/// Wall 12, the question the judge's lane 1 asked (race 47162920124: two deck blocks dug over
/// the chest and the fetch still "no way within reach"): with the deck open over the water, does
/// a walk from the deck reach the chest, and from which cells does a route start?
#[test]
fn a_hole_in_the_deck_and_the_walk_to_the_chest() {
    const CHEST: (i32, i32, i32) = (8, 60, 0);
    let mut blocks: Vec<((i32, i32, i32), BlockKind)> = Vec::new();
    for x in 7..=9 {
        for z in -1..=1 {
            for y in 60..=62 {
                blocks.push(((x, y, z), BlockKind::Water));
            }
            blocks.push(((x, 63, z), BlockKind::SpruceSlab));
        }
    }
    blocks.push((CHEST, BlockKind::Chest));
    blocks.push(((8, 63, 0), BlockKind::Air));
    let mut found = Vec::new();
    for at in [[8.5, 63.5, 1.5], [8.5, 64.0, 2.5], [8.5, 62.2, 0.5]] {
        let w = world(3, &blocks, at);
        let mut walk = plan::walk::Walk::to_block(CHEST, 0);
        let reach = walk.route_now(&w, 0);
        let water = (8, 62, 0);
        let goals = [
            Goal::Block { pos: water },
            Goal::Xz { pos: water },
            Goal::Near {
                pos: water,
                range: 1.0,
            },
        ];
        let others: Vec<bool> = goals
            .into_iter()
            .map(|g| plan::walk::Walk::new(water, g, plan::walk::Arrive::Goal, 0).route_now(&w, 0))
            .collect();
        let feet = plan::path::stand_cell(&w, at);
        eprintln!("from {at:?} (stand {feet:?}): to_block {reach}, block/xz/near water {others:?}");
        found.push((at, reach));
    }
    // Printed for the probe: from the slab and the water a route; from the full block beside
    // the deck none (probe 47170433739), so the fetch steps into the water straight.
    eprintln!("deck hole routes: {found:?}");
    assert!(found[2].1, "{found:?}");
    let mut w = world(3, &blocks, [8.5, 64.0, 2.5]);
    let air = Some(state(BlockKind::Air));
    let n = [Some(state(BlockKind::Stone)), air, air, air, air, air];
    let seen = Seen::check(OVERWORLD, CHEST, state(BlockKind::Chest), n, RAY).unwrap();
    w.memory.record(seen, 5);
    let mut f = plan::stash::Fetch::new(&w, CHEST, &[(data::ItemKind::IronIngot, 64)], 0)
        .unwrap_or_else(|| unreachable!("a fetch"));
    let (c, _, status) = f.step(&w, 1);
    assert!(
        f.0.notes
            .iter()
            .any(|n| n.contains("no route; a step straight into the water at (8, 62, 0)")),
        "{:?} {status:?}",
        f.0.notes
    );
    assert!(!c.forward, "the step is set up still: {c:?}");
    let (c, _, status) = f.step(&w, 2);
    assert!(c.forward, "{c:?} {status:?}");
}

/// Wall 12a: a wreck's supply chest deep under its deck (wreck-treasure, (-297, 58, -146): water
/// from 56 to 62 over it, a spruce-slab deck at 63), out of a floating body's reach. The deck
/// over a column a dive reaches it from counts; with the deck open the fetch dives down that
/// column with the air it has, says so, refuses a dive its air will not carry, and comes up when
/// the air runs short under water.
#[test]
fn a_deep_chest_under_a_deck_gets_a_dive_with_an_air_budget() {
    const CHEST: (i32, i32, i32) = (8, 57, 0);
    let mut blocks: Vec<((i32, i32, i32), BlockKind)> = Vec::new();
    for x in 7..=9 {
        for z in -1..=1 {
            for y in 55..=62 {
                blocks.push(((x, y, z), BlockKind::Water));
            }
            blocks.push(((x, 63, z), BlockKind::SpruceSlab));
        }
    }
    blocks.push((CHEST, BlockKind::Chest));
    let seen = |blocks: &[((i32, i32, i32), BlockKind)], at: [f64; 3]| {
        let mut w = world(3, blocks, at);
        let air = Some(state(BlockKind::Air));
        let n = [Some(state(BlockKind::Stone)), air, air, air, air, air];
        let s = Seen::check(OVERWORLD, CHEST, state(BlockKind::Chest), n, RAY).unwrap();
        w.memory.record(s, 5);
        w
    };
    // The deck: no floating cell under it reaches the chest, a dive down a column beside it does.
    let deck = plan::structures::deck_over(&seen(&blocks, [0.5, 64.0, 0.5]), CHEST);
    let Some((wc, d)) = deck else {
        unreachable!("a deck over a dive: {deck:?}")
    };
    assert_eq!((wc.1, d.1), (62, 63), "{deck:?}");
    // The deck dug open: from beside it, the fetch dives.
    blocks.push((d, BlockKind::Air));
    let at = [f64::from(d.0) + 0.5, 64.0, 2.5];
    let w = seen(&blocks, at);
    let mut f = plan::stash::Fetch::new(&w, CHEST, &[(data::ItemKind::IronIngot, 64)], 0)
        .unwrap_or_else(|| unreachable!("a fetch"));
    let (_, _, status) = f.step(&w, 1);
    assert!(
        f.0.notes.iter().any(|n| n.contains("no route; a dive to")),
        "{:?} {status:?}",
        f.0.notes
    );
    let dv = f.0.dive.unwrap_or_else(|| unreachable!("a dive"));
    assert_eq!(dv.surface, wc, "{dv:?}");
    // It is in the water on purpose: a water trap waits for it.
    let p = Plan::with_table(Aim::Race, table());
    assert!(p.structures.in_deck_work(&Task::Fetch(Box::new(f.clone()))));
    // On the surface: to the column, sinking.
    let (c, _, status) = f.step(&w, 2);
    assert!(c.forward && c.sneak, "{c:?} {status:?}");
    // At depth with the air short: up, and the fetch ends.
    let mut deep = seen(
        &blocks,
        [
            f64::from(dv.to.0) + 0.5,
            f64::from(dv.to.1) + 0.5,
            f64::from(dv.to.2) + 0.5,
        ],
    );
    deep.player.air = Some(110);
    let mut g = f.clone();
    let (c, _, status) = g.step(&deep, 3);
    assert!(c.jump, "{c:?} {status:?} {:?}", g.0.notes);
    assert!(
        g.0.notes
            .iter()
            .any(|n| n.contains("the dive's air is short")),
        "{:?}",
        g.0.notes
    );
    // With too little air from the start: no dive, its cost said.
    let mut short = seen(&blocks, at);
    short.player.air = Some(150);
    let mut h = plan::stash::Fetch::new(&short, CHEST, &[(data::ItemKind::IronIngot, 64)], 0)
        .unwrap_or_else(|| unreachable!("a fetch"));
    let _ = h.step(&short, 1);
    assert!(h.0.dive.is_none(), "{:?}", h.0.notes);
    assert!(
        h.0.notes
            .iter()
            .any(|n| n.contains("ticks of air,") && n.contains("spare")),
        "{:?}",
        h.0.notes
    );
}
