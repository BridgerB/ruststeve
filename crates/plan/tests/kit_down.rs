//! fix-kit-down (docs/problems/end-kit-down.md) on hand-built worlds, the pure planner: the End
//! kit's own way down, once spent at its last point, is never begun again (race 46932593422
//! walked back to point 0 and a block on 1,660 times), and a way down that comes no block nearer
//! the portal room in `down_stall_ticks` is spent and handed to the stronghold's approach.

use data::{BlockKind, ItemKind};
use plan::end_portal::KitPhase;
use plan::{Aim, Plan};
use protocol::S2c;
use protocol::slot::{Slot, Wear};
use sim::nether::{Stage, nether_type};
use world::{Event, World};

fn table() -> std::sync::Arc<plan::make::Table> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("goals.toml: {e}"));
    let mut goals: plan::make::Goals =
        toml::from_str(&text).unwrap_or_else(|e| panic!("goals.toml: {e}"));
    // These tests walk typecraft's way (`[end_kit] way`): the off arm's path (fx-late).
    goals.end_kit.own_way = false;
    std::sync::Arc::new(plan::make::Table::new(&goals).unwrap_or_else(|e| panic!("table: {e}")))
}

fn state(k: BlockKind) -> u32 {
    k.info().map(|i| i.default_state).unwrap_or(0)
}

fn set(w: &mut World, c: (i32, i32, i32), k: BlockKind) {
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos: c,
        state: state(k),
    }));
}

/// A sighting on record, as if seen with an exposed face.
fn remember(w: &mut World, c: (i32, i32, i32), k: BlockKind) {
    let seen = memory::Seen::check(
        plan::stronghold::OVERWORLD,
        c,
        state(k),
        [Some(0); 6],
        Some(memory::sight::Source::Walked),
    )
    .unwrap_or_else(|| panic!("seen"));
    w.memory.record(seen, 1);
}

/// The portal room's twelve frames round (1636, 17, -36), on record.
const CENTRE: (i32, i32) = (1636, -36);

fn teleport(w: &mut World, at: [f64; 3]) {
    w.step(&Event::Packet(S2c::PlayerPosition {
        teleport_id: 1,
        x: at[0],
        y: at[1],
        z: at[2],
        yaw: 0.0,
        pitch: 0.0,
        flags: 0,
    }));
}

/// Rock to y 63 round `[end_kit]`'s way (its point 0 is (1620, 17, -36)), a corridor cut at
/// y 18 and 19 from x 1616 to 1626 on z -36, the room's frames on record, the feet at `at`.
fn world(at: [f64; 3]) -> World {
    world_with(at, true)
}

/// `world`, the frames on record or not (a pre-fix snapshot's seeded frames, unseen since).
fn world_with(at: [f64; 3], on_record: bool) -> World {
    let model = Stage::over((1580, 1660), (-60, -4), 63, 100)
        .build()
        .unwrap_or_else(|e| panic!("stage: {e:?}"));
    let mut w = World::new();
    w.step(&Event::Packet(S2c::Login {
        entity_id: 1,
        view_distance: 8,
        simulation_distance: 3,
        dimension_type: nether_type(),
        dimension: plan::stronghold::OVERWORLD.to_owned(),
        game_type: 0,
    }));
    for ((x, z), c) in &model.columns {
        w.step(&Event::Packet(S2c::LevelChunkWithLight {
            x: *x,
            z: *z,
            column: c.column.clone(),
        }));
    }
    for x in 1616..=1626 {
        for y in 18..=19 {
            set(&mut w, (x, y, -36), BlockKind::Air);
        }
    }
    let (cx, cz) = CENTRE;
    for d in -1..=1 {
        for c in [
            (cx + d, 17, cz - 2),
            (cx + d, 17, cz + 2),
            (cx - 2, 17, cz + d),
            (cx + 2, 17, cz + d),
        ] {
            set(&mut w, c, BlockKind::EndPortalFrame);
            if on_record {
                remember(&mut w, c, BlockKind::EndPortalFrame);
            }
        }
    }
    teleport(&mut w, at);
    w
}

fn down() -> Plan {
    let mut p = Plan::with_table(Aim::Race, table());
    p.end_portal.begun = true;
    p.end_portal.phase = KitPhase::Down;
    p
}

fn notes(p: &Plan) -> Vec<String> {
    p.events
        .iter()
        .map(|e| format!("{} {} ({})", e.tick, e.what, e.why))
        .collect()
}

fn count(p: &Plan, what: &str) -> usize {
    p.events.iter().filter(|e| e.what.starts_with(what)).count()
}

const SPENT: &str = "end kit: own way down spent";

#[test]
fn a_way_spent_at_its_last_point_is_not_begun_again() {
    // At point 0: the way is spent there and the stronghold's approach takes over.
    let mut w = world([1621.5, 18.0, -35.5]);
    let mut p = down();
    let _ = p.end_portal_task(&w, 100);
    assert_eq!(count(&p, "end kit: down at point 0"), 1, "{:#?}", notes(&p));
    assert_eq!(count(&p, SPENT), 1, "{:#?}", notes(&p));
    assert!(p.end_portal.way_spent);
    // The approach takes the feet a block on, 3 from point 0: the way is not begun again.
    teleport(&mut w, [1622.5, 18.0, -35.5]);
    let _ = p.end_portal_task(&w, 120);
    let _ = p.end_portal_task(&w, 140);
    assert_eq!(
        count(&p, "end kit: down its own way from point"),
        1,
        "{:#?}",
        notes(&p)
    );
    assert_eq!(count(&p, SPENT), 1, "{:#?}", notes(&p));
}

#[test]
fn a_way_down_no_nearer_the_room_in_its_clock_is_spent() {
    // Far up the corridor's west end, 20 off the room, at no way point: the clock starts.
    let w = world([1616.5, 18.0, -35.5]);
    let mut p = down();
    let stall = p
        .table
        .as_ref()
        .map_or(2400, |t| t.end_kit.down_stall_ticks);
    let _ = p.end_portal_task(&w, 1000);
    assert_eq!(count(&p, SPENT), 0, "{:#?}", notes(&p));
    // The feet no nearer, the clock not yet out.
    let _ = p.end_portal_task(&w, 1000 + stall);
    assert_eq!(count(&p, SPENT), 0, "{:#?}", notes(&p));
    // Out: spent, noted once with why.
    let _ = p.end_portal_task(&w, 1001 + stall);
    let _ = p.end_portal_task(&w, 1100 + stall);
    assert_eq!(count(&p, SPENT), 1, "{:#?}", notes(&p));
    assert!(
        p.events
            .iter()
            .any(|e| e.what.starts_with(SPENT) && e.why.starts_with("no block nearer the room")),
        "{:#?}",
        notes(&p)
    );
}

/// `pumpkin` and its neighbours sat under `[iron]` from 2026-11-28 (the iron search's block was
/// put above them), where serde dropped them: race 46932976930's `pumpkin = false` control carved
/// and wore one. Every key of both tables is one its rules hold.
#[test]
fn the_kits_keys_are_under_end_kit() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("goals.toml: {e}"));
    let file: toml::Table = toml::from_str(&text).unwrap_or_else(|e| panic!("goals.toml: {e}"));
    let held = |rules: toml::Table, name: &str| {
        let table = file[name].as_table().cloned().unwrap_or_default();
        let stray: Vec<_> = table.keys().filter(|k| !rules.contains_key(*k)).collect();
        assert!(
            stray.is_empty(),
            "[{name}] keys its rules do not hold: {stray:?}"
        );
    };
    held(
        toml::Table::try_from(plan::end_portal::EndKitRules::default()).unwrap(),
        "end_kit",
    );
    held(
        toml::Table::try_from(plan::iron::IronRules::default()).unwrap(),
        "iron",
    );
    let off = text.replacen("\npumpkin = true\n", "\npumpkin = false\n", 1);
    let goals: plan::make::Goals =
        toml::from_str(&off).unwrap_or_else(|e| panic!("goals.toml: {e}"));
    assert!(!goals.end_kit.pumpkin);
}

/// Wall 3: the way's target (the room's floor) straight overhead, the feet in a pocket in the rock
/// under it. No pacing: the note once a call and the stairs up take the height (race 46943280938
/// walked a block off and back 6,000 times).
#[test]
fn a_target_straight_overhead_is_left_to_the_stairs() {
    let mut w = world([1632.5, 13.0, -29.5]);
    for x in 1630..=1633 {
        for y in 13..=14 {
            set(&mut w, (x, y, -30), BlockKind::Air);
        }
    }
    for y in 17..=18 {
        set(&mut w, (1632, y, -30), BlockKind::Air);
    }
    let mut p = Plan::with_table(Aim::Race, table());
    let brick = (1632, 17, -30);
    for (n, x) in [1632.5, 1633.5, 1632.5, 1633.5].into_iter().enumerate() {
        teleport(&mut w, [x, 13.0, -29.5]);
        let _ = p.wall_step(
            &w,
            plan::path::feet_cell([x, 13.0, -29.5]),
            brick,
            100 + n as u64,
        );
    }
    assert!(
        count(&p, "stronghold wall step: brick overhead") == 2,
        "{:#?}",
        notes(&p)
    );
    // The one step off is walked back at most: the invariant ends it.
    for n in 0..20 {
        teleport(&mut w, [1633.5, 13.0, -29.5]);
        let _ = p.wall_step(&w, (1633, 13, -30), brick, 200 + n);
    }
    assert_eq!(
        count(&p, "stronghold wall step stalled"),
        1,
        "{:#?}",
        notes(&p)
    );
    assert!(p.wall_step(&w, (1633, 13, -30), brick, 300).is_none());
}

/// Wall 6 (issue 80): with no frame on record the kit goes down its own way, noted, and does not
/// hand over to the stronghold search from the stairs' top (race 47505849591 lane 0).
#[test]
fn with_no_frame_on_record_the_kit_goes_down_its_own_way() {
    let w = world_with([1608.5, 64.0, -31.5], false);
    let mut p = down();
    let _ = p.end_portal_task(&w, 100);
    let n = notes(&p);
    assert_eq!(
        count(&p, "end kit: down its own way with no frame on record"),
        1,
        "{n:#?}"
    );
    assert_eq!(
        count(&p, "end kit: down its own way from point"),
        1,
        "{n:#?}"
    );
    assert_eq!(p.end_portal.phase, KitPhase::Down, "{n:#?}");
}

/// Wall 6: the old leg from way point 4 down to point 3 (race 47512926566 lane 1, no route) is
/// a stair a block down each step, ending on the point.
#[test]
fn the_old_leg_down_is_a_stair_to_the_point() {
    let route = plan::end_portal::descend_route((1590, 39, -38), (1596, 33, -38));
    assert_eq!(route.first(), Some(&(1590, 39, -38)));
    assert_eq!(route.last(), Some(&(1596, 33, -38)));
    assert_eq!(route.len(), 7);
    assert!(
        route
            .windows(2)
            .all(|s| s[1].1 == s[0].1 - 1 && s[1].0 == s[0].0 + 1),
        "{route:?}"
    );
}

fn give(w: &mut World, slot: i32, item: ItemKind, n: i32) {
    w.step(&Event::Packet(S2c::SetPlayerInventory {
        slot,
        item: Slot::Item {
            item: item.id(),
            count: n,
            wear: Wear {
                damage: None,
                max_damage: None,
            },
        },
    }));
}

/// Wall 5 (issue 80): the shears' iron held under the surface (2 of it, no shears), the search
/// rises by a shaft before the row's wood (races 47512926566 and 47517991410, lane 0 each: the
/// legs to wood from y 4 and y 10 turned in place to the no-progress end), noted once.
#[test]
fn with_the_shears_iron_held_under_the_surface_the_search_shafts_up() {
    let mut w = world([1618.5, 18.0, -35.5]);
    give(&mut w, 0, ItemKind::StonePickaxe, 1);
    give(&mut w, 1, ItemKind::StonePickaxe, 1);
    give(&mut w, 2, ItemKind::StonePickaxe, 1);
    give(&mut w, 3, ItemKind::IronSword, 1);
    give(&mut w, 4, ItemKind::IronIngot, 1);
    give(&mut w, 5, ItemKind::RawIron, 1);
    give(&mut w, 10, ItemKind::Stick, 18);
    w.inventory.slots.insert(8, (ItemKind::IronBoots, 1));
    let mut p = Plan::with_table(Aim::Race, table());
    p.end_portal.begun = true;
    p.end_portal.phase = KitPhase::Row;
    p.end_portal.shears_mine_from = Some(1);
    let _ = p.end_portal_task(&w, 100);
    let n = notes(&p);
    assert_eq!(count(&p, "end kit: the shears' iron held at"), 1, "{n:#?}");
    assert_eq!(count(&p, "end kit: legs toward"), 0, "{n:#?}");
}

// >>> fx-late (docs/problems/seeds.md wall 5): the run's own way, recorded as it is climbed and
// walked back down; no `typecraft` point read.

/// The config's table as it is: `[end_kit] own_way = true`.
fn table_own() -> std::sync::Arc<plan::make::Table> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("goals.toml: {e}"));
    let goals: plan::make::Goals =
        toml::from_str(&text).unwrap_or_else(|e| panic!("goals.toml: {e}"));
    assert!(goals.end_kit.own_way, "the config reads the run's own way");
    std::sync::Arc::new(plan::make::Table::new(&goals).unwrap_or_else(|e| panic!("table: {e}")))
}

fn own(phase: KitPhase) -> Plan {
    let mut p = Plan::with_table(Aim::Race, table_own());
    p.end_portal.begun = true;
    p.end_portal.phase = phase;
    p
}

#[test]
fn own_way_records_the_climb_from_the_room_and_its_top() {
    // In the corridor by the room: the climb's first point is the feet's cell.
    let mut w = world([1621.5, 18.0, -35.5]);
    let mut p = own(KitPhase::Up);
    let _ = p.end_portal_task(&w, 100);
    assert_eq!(count(&p, "end kit: own way point 0"), 1, "{:#?}", notes(&p));
    assert_eq!(p.end_portal.own_way.len(), 1, "{:?}", p.end_portal.own_way);
    // Nothing of typecraft's way read: no way point 1 to 8 walked to.
    assert_eq!(
        count(&p, "end kit: up its own way to point"),
        0,
        "{:#?}",
        notes(&p)
    );
    // Out under the sky on the rock's top (the stage's ceiling opened over the column): the top
    // is where the climb came out (within `OWN_JUMP` of the last point, as a climb is).
    for y in 64..=120 {
        set(&mut w, (1606, y, -21), BlockKind::Air);
    }
    teleport(&mut w, [1606.5, 64.0, -20.5]);
    let _ = p.end_portal_task(&w, 200);
    assert_eq!(
        count(&p, "end kit: own way's top at"),
        1,
        "{:#?}",
        notes(&p)
    );
    assert_eq!(p.end_portal.own_top, Some((1606, 64, -21)));
}

#[test]
fn own_way_down_walks_the_recorded_points_to_the_room() {
    let mut w = world([1621.5, 18.0, -35.5]);
    let mut p = own(KitPhase::Down);
    p.end_portal.own_way = vec![(1621, 18, -36), (1600, 30, -36)];
    p.end_portal.own_top = Some((1600, 64, -21));
    let _ = p.end_portal_task(&w, 100);
    assert_eq!(count(&p, "end kit: down at point 0"), 1, "{:#?}", notes(&p));
    assert_eq!(count(&p, SPENT), 1, "{:#?}", notes(&p));
    let _ = &mut w;
}

#[test]
fn own_way_with_nothing_recorded_is_spent_at_once() {
    // A bot resumed on the way down with no climb of its own on record: the stronghold's way.
    let w = world([1600.5, 40.0, -20.5]);
    let mut p = own(KitPhase::Down);
    let _ = p.end_portal_task(&w, 100);
    assert_eq!(
        count(&p, "end kit: down its own way from point"),
        0,
        "{:#?}",
        notes(&p)
    );
}

#[test]
fn own_way_is_broken_by_a_respawn_and_a_jump() {
    // Race 47774788181 lanes 1 and 2: a death in the room, the respawn at the world's spawn 1,600
    // off taken for the way's next point and its top. A respawn drops the record; so does a jump
    // off the climb with no respawn told.
    let mut p = own(KitPhase::Down);
    p.end_portal.own_way = vec![(1624, 17, -36), (1626, 23, -34)];
    p.end_portal.own_top = Some((1628, 66, -33));
    p.revived(100, "silverfish", 1);
    assert!(p.end_portal.own_broken);
    assert!(p.end_portal.own_way.is_empty() && p.end_portal.own_top.is_none());
    assert_eq!(count(&p, "end kit: own way broken by the respawn"), 1);
    // Down with the record broken: no walk down its own way, as with none on record.
    let w = world([1600.5, 40.0, -20.5]);
    let _ = p.end_portal_task(&w, 200);
    assert_eq!(count(&p, "end kit: down its own way from point"), 0);
    // The jump: within `OWN_JUMP` on the plane is the climb, farther is not.
    let last = (1624, 17, -36);
    assert!(!plan::end_portal::own_way_jump(last, (1630, 23, -30)));
    assert!(plan::end_portal::own_way_jump(last, (6, 93, -7)));
    let mut p = own(KitPhase::Up);
    p.end_portal.own_way = vec![(1624, 17, -36)];
    // 26 off on the plane, in the stage.
    let w = world([1650.5, 64.0, -9.5]);
    let _ = p.end_portal_task(&w, 300);
    assert!(p.end_portal.own_broken, "{:#?}", notes(&p));
    assert_eq!(
        count(&p, "end kit: own way broken at"),
        1,
        "{:#?}",
        notes(&p)
    );
    assert!(p.end_portal.own_top.is_none(), "{:#?}", notes(&p));
}
// <<< fx-late
