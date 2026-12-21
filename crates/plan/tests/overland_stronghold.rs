//! Issue 19e/f (docs/problems/eyes-stronghold.md) on hand-built worlds, the pure planner with no
//! ticks: the portal room found from its frames, a standing cell clear of the lava, the descent
//! out of the room's footprint, infested blocks never opened; overland legs over a river on a
//! bridge, an ocean gone round, a hut at dusk, and the progress invariant's turn.
//!
//! The worlds are `sim::nether::Stage`s loaded through the packets a server sends, under the
//! overworld's name (the planner reads the dimension's name; the columns keep the Nether's shape).

use data::{BlockKind, ItemKind};
use plan::path::Cell;
use plan::stronghold::{self, Room};
use plan::{Aim, Plan, Task};
use protocol::S2c;
use protocol::slot::{Slot, Wear};
use sim::nether::{Stage, nether_type};
use world::{BlockPos, Event, World};

fn table() -> std::sync::Arc<plan::make::Table> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let goals: plan::make::Goals = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    std::sync::Arc::new(plan::make::Table::new(&goals).unwrap())
}

fn load(stage: &Stage, at: [f64; 3]) -> World {
    let model = stage.build().unwrap();
    let mut w = World::new();
    w.step(&Event::Packet(S2c::Login {
        entity_id: 1,
        view_distance: 8,
        simulation_distance: 3,
        dimension_type: nether_type(),
        dimension: stronghold::OVERWORLD.to_owned(),
        game_type: 0,
    }));
    for ((x, z), c) in &model.columns {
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
    w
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

fn noon(w: &mut World, t: i64) {
    w.day_clock = Some(world::DayClock {
        total_ticks: t,
        game_time: 0,
        rate: 1.0,
    });
}

fn notes(p: &Plan) -> Vec<String> {
    p.events
        .iter()
        .map(|e| format!("{} ({})", e.what, e.why))
        .collect()
}

/// The portal room (StrongholdPieces$PortalRoom, Q5's probe 45685968956) with its local origin at
/// `o`: a stone-brick shell 11 x 8 x 16, frames at y 3, the pool under the ring and the side pools
/// at y 1, the stairs at z 4 to 6 and the spawner at their top.
fn portal_room(s: &mut Stage, o: Cell) {
    let at = |x: i32, y: i32, z: i32| (o.0 + x, o.1 + y, o.2 + z);
    s.fill(
        (o.0, o.0 + 10),
        (o.1, o.1 + 7),
        (o.2, o.2 + 15),
        BlockKind::StoneBricks,
    );
    s.air((o.0 + 1, o.0 + 9), (o.1 + 1, o.1 + 6), (o.2 + 1, o.2 + 14));
    s.fill(
        (o.0 + 3, o.0 + 7),
        (o.1 + 1, o.1 + 1),
        (o.2 + 8, o.2 + 12),
        BlockKind::StoneBricks,
    );
    s.fill(
        (o.0 + 4, o.0 + 6),
        (o.1 + 1, o.1 + 1),
        (o.2 + 9, o.2 + 11),
        BlockKind::Lava,
    );
    s.fill(
        (o.0 + 1, o.0 + 2),
        (o.1 + 1, o.1 + 1),
        (o.2 + 1, o.2 + 4),
        BlockKind::StoneBricks,
    );
    s.fill(
        (o.0 + 8, o.0 + 9),
        (o.1 + 1, o.1 + 1),
        (o.2 + 1, o.2 + 4),
        BlockKind::StoneBricks,
    );
    s.fill(
        (o.0 + 1, o.0 + 1),
        (o.1 + 1, o.1 + 1),
        (o.2 + 1, o.2 + 3),
        BlockKind::Lava,
    );
    s.fill(
        (o.0 + 9, o.0 + 9),
        (o.1 + 1, o.1 + 1),
        (o.2 + 1, o.2 + 3),
        BlockKind::Lava,
    );
    for k in 4..=6 {
        s.set(at(k, 1, 4), BlockKind::StoneBricks);
        s.fill(
            (o.0 + k, o.0 + k),
            (o.1 + 1, o.1 + 2),
            (o.2 + 5, o.2 + 5),
            BlockKind::StoneBricks,
        );
        s.fill(
            (o.0 + k, o.0 + k),
            (o.1 + 1, o.1 + 2),
            (o.2 + 6, o.2 + 6),
            BlockKind::StoneBricks,
        );
        s.set(at(k, 3, 8), BlockKind::EndPortalFrame);
        s.set(at(k, 3, 12), BlockKind::EndPortalFrame);
    }
    for k in 9..=11 {
        s.set(at(3, 3, k), BlockKind::EndPortalFrame);
        s.set(at(7, 3, k), BlockKind::EndPortalFrame);
    }
    s.set(at(5, 3, 6), BlockKind::Spawner);
}

/// Ground of netherrack to y 63, open air over it, the room's origin at (0, 20, 0).
fn room_world(x: (i32, i32), z: (i32, i32)) -> Stage {
    let mut s = Stage::over(x, z, 63, 127);
    portal_room(&mut s, (0, 20, 0));
    s
}

fn frames_of(w: &World, lo: Cell, hi: Cell) -> Vec<[i32; 3]> {
    let mut v = Vec::new();
    for x in lo.0..=hi.0 {
        for y in lo.1..=hi.1 {
            for z in lo.2..=hi.2 {
                if w.block_at(BlockPos::new(x, y, z)) == Some(BlockKind::EndPortalFrame) {
                    v.push([x, y, z]);
                }
            }
        }
    }
    v
}

fn the_room(w: &World) -> Room {
    let frames = frames_of(w, (0, 20, 0), (10, 27, 15));
    assert_eq!(frames.len(), 12);
    stronghold::room_of(&frames, 2).unwrap()
}

/// The ring's centre and the floor from the frames: centre (5, 23, 10) at the frames' height, the
/// feet on the floor at y 21 (frame y - 2).
#[test]
fn the_room_is_found_from_its_frames() {
    let w = load(&room_world((-40, 60), (-30, 40)), [40.5, 64.0, 10.5]);
    let r = the_room(&w);
    assert_eq!(r.centre, [5, 23, 10]);
    assert_eq!(r.floor_y, 21);
}

/// The standing cell: on the floor, inside the room, out of the ring, two or more from any lava
/// (the pool under the ring and the side pools near the door).
#[test]
fn the_standing_cell_is_clear_of_the_lava() {
    let w = load(&room_world((-40, 60), (-30, 40)), [40.5, 64.0, 10.5]);
    let r = the_room(&w);
    let t = stronghold::stand_target(&w, &r, (40, 64, 10), 7).expect("a standing cell");
    assert_eq!(t.1, 21, "{t:?}");
    for dx in -2..=2 {
        for dz in -2..=2 {
            for dy in -1..=0 {
                let k = w.block_at(BlockPos::new(t.0 + dx, t.1 + dy, t.2 + dz));
                assert_ne!(k, Some(BlockKind::Lava), "{t:?} near lava");
            }
        }
    }
    let off = f64::from(t.0 - 5).hypot(f64::from(t.2 - 10));
    assert!(off <= 7.0 && off > 3.0, "{t:?} {off}");
    assert!(stronghold::inside(&r, t, 7));
}

/// The descent: dry stairs, toward the room from far out, away from its centre when over it.
#[test]
fn the_descent_is_dry_and_keeps_out_of_the_footprint() {
    for (x, want) in [(60, (-1, 0)), (12, (1, 0))] {
        let w = load(
            &room_world((-40, 100), (-30, 40)),
            [f64::from(x) + 0.5, 64.0, 10.5],
        );
        let mut p = Plan::with_table(Aim::Race, table());
        p.stronghold.room = Some(the_room(&w));
        p.stronghold.looked = Some(0);
        let t = p.stronghold_task(&w, 1);
        let Some(Task::Stairs(st)) = t else {
            panic!("at x {x}: {t:?} {:#?}", notes(&p));
        };
        assert!(st.dry, "a dry staircase");
        assert_eq!(st.dir, want, "at x {x}: {:#?}", notes(&p));
        assert!(
            notes(&p)
                .iter()
                .any(|n| n.contains("stronghold stairs down")),
            "{:#?}",
            notes(&p)
        );
    }
}

/// An infested block is refused by the staircase and is a wall to the tunnel's route: the room's
/// east wall all infested, the route from the east at the floor's height goes round it.
#[test]
fn infested_blocks_are_never_opened() {
    let mut s = room_world((-40, 60), (-30, 40));
    s.fill((10, 10), (20, 27), (0, 15), BlockKind::InfestedStoneBricks);
    let w = load(&s, [30.5, 64.0, 10.5]);
    let cell = (10, 21, 10);
    let why = plan::stairs::refusal(&w, &[cell], (11, 20, 10));
    assert!(
        why.as_deref().is_some_and(|y| y.starts_with("infested at")),
        "{why:?}"
    );
    let r = plan::tunnel::route(
        &w,
        (25, 21, 10),
        &[(7, 21, 3)],
        &std::collections::BTreeSet::new(),
        false,
        plan::tunnel::MAX_NODES,
    );
    if let Some(r) = r {
        for p in r.cells.windows(2) {
            let (cells, _) = plan::tunnel::opened(p[0], p[1]).unwrap();
            for c in cells {
                assert!(!stronghold::never_dug(&w, c), "the route opens {c:?}");
            }
        }
    }
}

/// Flat ground at y 63 over x -16 to 200, z -32 to 32, the bot at (0, 64, 0); `water` laid at
/// y 61 to 63 over the x span given.
fn flat(water: Option<(i32, i32)>) -> (World, Plan) {
    let mut s = Stage::over((-16, 200), (-32, 32), 63, 127);
    if let Some(xs) = water {
        s.fill(xs, (61, 63), (-32, 32), BlockKind::Water);
    }
    let mut w = load(&s, [0.5, 64.0, 0.5]);
    give(&mut w, 0, ItemKind::Cobblestone, 64);
    give(&mut w, 1, ItemKind::Cobblestone, 64);
    noon(&mut w, 6000);
    let mut p = Plan::with_table(Aim::Race, table());
    p.overland.fix = Some(([600.5, 0.5], 20.0));
    (w, p)
}

/// A river ten wide across the way: the leg's far walk bridges it with held blocks.
#[test]
fn a_river_is_crossed_on_a_bridge() {
    let (w, mut p) = flat(Some((20, 29)));
    let t = p.overland_task(&w, 0);
    let Some(Task::Explore(walk)) = t else {
        panic!("{t:?} {:#?}", notes(&p));
    };
    let b = walk.bridges_ahead();
    assert!((1..=40).contains(&b), "{b} bridges: {:#?}", notes(&p));
    assert!(walk.more.water);
    let n = notes(&p);
    assert!(
        n.iter().any(|n| n.starts_with("overland leg 1: ")),
        "{n:#?}"
    );
    assert!(n.iter().any(|n| n.contains("eyes 0")), "{n:#?}");
}

/// Water from x 20 to the world's end: an ocean, noted and gone round.
#[test]
fn an_ocean_is_gone_round() {
    let (w, mut p) = flat(Some((20, 200)));
    let _ = p.overland_task(&w, 0);
    let n = notes(&p);
    assert!(
        n.iter().any(|n| n.starts_with("overland ocean ahead")),
        "{n:#?}"
    );
}

/// Under `DUSK_MARGIN` to dusk the overland builds a hut and walks no leg; by day it walks.
#[test]
fn a_hut_at_dusk() {
    let (mut w, mut p) = flat(None);
    noon(&mut w, 11_800);
    let t = p.overland_task(&w, 0);
    assert!(matches!(t, Some(Task::Idle)), "{t:?}");
    let n = notes(&p);
    assert!(
        n.iter().any(|n| n.starts_with("overland hut 1 (night)")),
        "{n:#?}"
    );
    assert!(!n.iter().any(|n| n.starts_with("overland leg")), "{n:#?}");
    // A few looks: blocks go up (or the hand takes the block first).
    for tick in 1..40 {
        let _ = p.overland_task(&w, tick * 10);
        let _ = p.take_acts();
    }
    assert!(
        notes(&p)
            .iter()
            .any(|n| n.starts_with("overland hut block 1")),
        "{:#?}",
        notes(&p)
    );
}

/// The fix not 32 nearer in 1,200 walking ticks: a note and a turn of 30 degrees.
#[test]
fn no_progress_turns_the_bearing() {
    let (w, mut p) = flat(None);
    p.overland.mark = Some((610.0, 0));
    let _ = p.overland_task(&w, 1300);
    let n = notes(&p);
    assert!(
        n.iter()
            .any(|n| n.starts_with("overland turned 30") || n.starts_with("overland turned -30")),
        "{n:#?}"
    );
}

/// Arrival with no frame seen: the search's centre is set and the overland is over.
#[test]
fn arrival_hands_over_to_the_search() {
    let (w, mut p) = flat(None);
    p.overland.fix = Some(([10.5, 0.5], 5.0));
    assert!(p.overland_task(&w, 0).is_none());
    assert_eq!(p.stronghold.at_fix, Some([10, 0]));
    let t = p.stronghold_task(&w, 1);
    assert!(matches!(t, Some(Task::Stairs(_))), "{t:?}");
}

/// At the fix under the sky with a worn pickaxe and a log seen beside it, the search makes its
/// pickaxes before the stairs down (race 47762261621 lane 2: begun with 17 uses, the rest of the
/// way by hand); with the uses `search_uses` wants held, the stairs at once.
#[test]
fn the_search_makes_its_pickaxes_before_the_stairs() {
    let mut s = Stage::over((-16, 200), (-32, 32), 63, 127);
    s.set((14, 64, 0), BlockKind::OakLog);
    let mut w = load(&s, [10.5, 64.0, 0.5]);
    noon(&mut w, 6000);
    let seen = memory::Seen::check(
        stronghold::OVERWORLD,
        (14, 64, 0),
        BlockKind::OakLog.info().map_or(0, |i| i.default_state),
        [Some(0); 6],
        Some(memory::sight::Source::Walked),
    )
    .unwrap_or_else(|| panic!("seen"));
    w.memory.record(seen, 1);
    w.inventory.slots.insert(36, (ItemKind::WoodenPickaxe, 1));
    w.held = 0;
    let mut p = Plan::with_table(Aim::Race, table());
    p.stronghold.at_fix = Some([10, 0]);
    let want = stronghold::search_uses(64, 30);
    assert_eq!(want, 34 * stronghold::SEARCH_USES_A_BLOCK + 60);
    assert_eq!(
        stronghold::search_uses_at(64, 30, 2),
        want,
        "as before at 2"
    );
    assert_eq!(stronghold::search_uses_at(88, -40, 3), 128 * 3 + 60);
    assert_eq!(
        stronghold::StrongholdRules::default().tools_uses_a_block,
        stronghold::SEARCH_USES_A_BLOCK
    );
    let t = p.stronghold_task(&w, 1);
    assert!(
        !matches!(t, Some(Task::Stairs(_))),
        "{t:?} {:#?}",
        notes(&p)
    );
    assert!(
        notes(&p)
            .iter()
            .any(|n| n.starts_with("stronghold search: pickaxes first")),
        "{:#?}",
        notes(&p)
    );
    assert_eq!(p.stronghold.legs, 0);
    // With a stack of pickaxes the stairs go at once.
    let mut p = Plan::with_table(Aim::Race, table());
    p.stronghold.at_fix = Some([10, 0]);
    for s in 9..=12 {
        w.inventory.slots.insert(s, (ItemKind::StonePickaxe, 1));
    }
    let t = p.stronghold_task(&w, 1);
    assert!(matches!(t, Some(Task::Stairs(_))), "{t:?} {:#?}", notes(&p));
}

/// Ground to y 63 with a pocket of air for the feet at `feet` (two cells tall), the search's
/// centre at (0, 0).
fn deep(feet: Cell, extra: &[(Cell, BlockKind)]) -> (World, Plan) {
    let mut s = Stage::over((-48, 48), (-48, 48), 63, 127);
    s.fill(
        (feet.0, feet.0),
        (feet.1, feet.1 + 1),
        (feet.2, feet.2),
        BlockKind::Air,
    );
    for (c, k) in extra {
        s.set(*c, *k);
    }
    let w = load(
        &s,
        [
            f64::from(feet.0) + 0.5,
            f64::from(feet.1),
            f64::from(feet.2) + 0.5,
        ],
    );
    let mut p = Plan::with_table(Aim::Race, table());
    p.stronghold.at_fix = Some([0, 0]);
    (w, p)
}

/// At the search's depth once, never stairs down again: race 45689919380 lane 0 went down at
/// leg 7 from y 35 after a spiral leg's tunnel climbed.
#[test]
fn the_search_descends_once() {
    let (w, mut p) = deep((0, 30, 0), &[]);
    let _ = p.stronghold_task(&w, 1);
    assert!(p.stronghold.descended, "{:#?}", notes(&p));
    assert!(
        notes(&p)
            .iter()
            .any(|n| n.starts_with("stronghold search at depth")),
        "{:#?}",
        notes(&p)
    );
    let (w, mut p) = deep((0, 36, 0), &[]);
    p.stronghold.descended = true;
    let t = p.stronghold_task(&w, 1);
    assert!(
        !notes(&p)
            .iter()
            .any(|n| n.starts_with("stronghold search stairs down")),
        "{t:?} {:#?}",
        notes(&p)
    );
}

/// Stone bricks within the tunnel's reach but out of a dig's: a step dug toward them, never the
/// spiral's turn away (race 45689919380 lane 0 at (1646, 29, -8)).
#[test]
fn a_brick_short_of_reach_is_stepped_to() {
    let (w, mut p) = deep(
        (0, 30, 0),
        &[
            ((4, 29, 1), BlockKind::StoneBricks),
            ((5, 29, 1), BlockKind::Air),
            // gen-xray: the face is seen only when its air joins the eye's. A gap one high at
            // head height and down beside the brick: open to sight, no way to walk.
            ((1, 31, 0), BlockKind::Air),
            ((2, 31, 0), BlockKind::Air),
            ((3, 31, 0), BlockKind::Air),
            ((4, 31, 0), BlockKind::Air),
            ((5, 31, 0), BlockKind::Air),
            ((5, 31, 1), BlockKind::Air),
            ((5, 30, 1), BlockKind::Air),
        ],
    );
    p.stronghold.descended = true;
    let t = p.stronghold_task(&w, 1);
    let n = notes(&p);
    assert!(
        matches!(
            t,
            Some(Task::Dig(_)) | Some(Task::Stairs(_)) | Some(Task::Explore(_))
        ),
        "{t:?} {n:#?}"
    );
    assert!(
        !n.iter().any(|n| n.starts_with("stronghold search leg")),
        "{n:#?}"
    );
}

/// No fresh stone pickaxe, cobblestone, sticks and a table in the pack: the table goes down
/// beside the feet for the crafts.
#[test]
fn pickaxes_are_made_from_the_pack() {
    let (mut w, mut p) = flat(None);
    give(&mut w, 2, ItemKind::Stick, 8);
    give(&mut w, 3, ItemKind::CraftingTable, 1);
    let t = p.stronghold_pickaxes(&w, 0);
    let n = notes(&p);
    assert!(matches!(t, Some(Task::Place(_))), "{t:?} {n:#?}");
    assert!(
        n.iter().any(|n| n.starts_with("stronghold pickaxes (")),
        "{n:#?}"
    );
}

/// Stone bricks five under the feet (race 45689919380 lane 1 at (1660, 27, -18) over bricks at
/// y 22): a way down toward them, never the spiral's turn away.
#[test]
fn a_brick_under_the_feet_is_dug_down_to() {
    let (w, mut p) = deep(
        (0, 30, 0),
        &[
            ((0, 25, 0), BlockKind::StoneBricks),
            ((1, 25, 0), BlockKind::Air),
            // gen-xray: joined to the eye's air by a gap at head height and a narrow shaft
            // beside it (a drop of six, no walk down).
            ((1, 31, 0), BlockKind::Air),
            ((1, 31, 1), BlockKind::Air),
            ((1, 30, 1), BlockKind::Air),
            ((1, 29, 1), BlockKind::Air),
            ((1, 28, 1), BlockKind::Air),
            ((1, 27, 1), BlockKind::Air),
            ((1, 26, 1), BlockKind::Air),
            ((1, 25, 1), BlockKind::Air),
        ],
    );
    p.stronghold.descended = true;
    let t = p.stronghold_task(&w, 1);
    let n = notes(&p);
    assert!(
        matches!(
            t,
            Some(Task::Dig(_)) | Some(Task::Stairs(_)) | Some(Task::Explore(_))
        ),
        "{t:?} {n:#?}"
    );
    assert!(
        !n.iter().any(|n| n.starts_with("stronghold search leg")),
        "{n:#?}"
    );
}

/// Every `[stronghold] junk` name is an item the game knows.
#[test]
fn the_stronghold_junk_names_are_items() {
    let t = table();
    assert!(!t.stronghold.junk.is_empty());
    assert_eq!(
        t.stronghold.junk_kinds().len(),
        t.stronghold.junk.len(),
        "{:?}",
        t.stronghold.junk
    );
}

/// The standing cell passes the `portal_room` stage's own test with the feet on it, from either
/// side of the room.
#[test]
fn the_standing_cell_is_in_the_stage_box() {
    let s = room_world((-40, 60), (-30, 40));
    for from in [(40, 64, 10), (-30, 64, 10), (5, 64, 35)] {
        let w = load(&s, [40.5, 64.0, 10.5]);
        let r = the_room(&w);
        let t = stronghold::stand_target(&w, &r, from, 7).expect("a standing cell");
        let mut at = load(
            &s,
            [f64::from(t.0) + 0.5, f64::from(t.1), f64::from(t.2) + 0.5],
        );
        // >>> seen (gen): standing there, the bot looks round (exposed means seen): the room's
        // frames go on memory's record from its own eye.
        at.look_round();
        // <<< seen (gen)
        assert!(
            world::stage::in_portal_room(&at),
            "from {from:?}: {t:?} is outside the stage's box"
        );
    }
}

/// The stronghold's junk never names what the way on needs: eyes, pearls, rods, powder, food,
/// tools, armour, a table, a furnace, sticks or planks.
#[test]
fn the_stronghold_junk_keeps_what_the_way_needs() {
    let t = table();
    let names: Vec<&str> = t.stronghold.junk.iter().map(|(n, _)| n.as_str()).collect();
    for kept in [
        "ender_eye",
        "ender_pearl",
        "blaze_rod",
        "blaze_powder",
        "cooked_beef",
        "bread",
        "crafting_table",
        "furnace",
        "stick",
    ] {
        assert!(!names.contains(&kept), "{kept} is in the junk");
    }
    for n in &names {
        assert!(
            !n.ends_with("_pickaxe")
                && !n.ends_with("_sword")
                && !n.ends_with("_axe")
                && !n.ends_with("_shovel")
                && !n.ends_with("_helmet")
                && !n.ends_with("_chestplate")
                && !n.ends_with("_leggings")
                && !n.ends_with("_boots")
                && !n.ends_with("_planks")
                && !n.ends_with("shield"),
            "{n} is in the junk"
        );
    }
    let food = ItemKind::CookedBeef;
    assert!(
        !t.stronghold.junk_kinds().iter().any(|(k, _)| *k == food),
        "food in the junk"
    );
}

/// The room far out on the surface: a far walk toward it before any stairs (race 45698008920
/// began its stairs 112 to 118 off and reached the floor's height 78 to 92 off).
#[test]
fn a_far_room_is_walked_to_on_the_surface() {
    let w = load(&room_world((-40, 140), (-30, 40)), [100.5, 64.0, 10.5]);
    let mut p = Plan::with_table(Aim::Race, table());
    p.stronghold.room = Some(the_room(&w));
    p.stronghold.looked = Some(0);
    let t = p.stronghold_task(&w, 1);
    let n = notes(&p);
    assert!(matches!(t, Some(Task::Explore(_))), "{t:?} {n:#?}");
    assert!(
        n.iter().any(|n| n.starts_with("stronghold surface walk 1")),
        "{n:#?}"
    );
}

/// Six over the floor, a stairs leg's cut: the floor's height is latched and no stairs begin
/// (race 45698008920 lane 1 went down to 13 and up to 19 round a floor at 17 for 3,000 ticks).
#[test]
fn within_a_leg_of_the_floor_the_tunnel_takes_over() {
    let mut s = room_world((-40, 60), (-30, 40));
    s.fill((22, 22), (27, 28), (10, 10), BlockKind::Air);
    let w = load(&s, [22.5, 27.0, 10.5]);
    let mut p = Plan::with_table(Aim::Race, table());
    p.stronghold.room = Some(the_room(&w));
    p.stronghold.looked = Some(0);
    let t = p.stronghold_task(&w, 1);
    let n = notes(&p);
    assert!(p.stronghold.at_floor, "{t:?} {n:#?}");
    assert!(
        !n.iter().any(|n| n.starts_with("stronghold stairs")),
        "{t:?} {n:#?}"
    );
}

/// The tunnel's end 4 across and 3 over the standing cell, inside its reach: the last blocks are
/// dug or walked, never "no way" (race 45703184922 lane 0 waited 6,500 ticks at (1620, 20, -30)).
#[test]
fn the_last_steps_from_the_tunnel_end() {
    let s0 = room_world((-40, 60), (-30, 40));
    let w0 = load(&s0, [-20.5, 64.0, 10.5]);
    let r = the_room(&w0);
    let t = stronghold::stand_target(&w0, &r, (-20, 24, 10), 7).expect("a standing cell");
    let feet = (t.0 - 4, t.1 + 3, t.2);
    let mut s = room_world((-40, 60), (-30, 40));
    s.fill(
        (feet.0, feet.0),
        (feet.1, feet.1 + 1),
        (feet.2, feet.2),
        BlockKind::Air,
    );
    let w = load(
        &s,
        [
            f64::from(feet.0) + 0.5,
            f64::from(feet.1),
            f64::from(feet.2) + 0.5,
        ],
    );
    let mut p = Plan::with_table(Aim::Race, table());
    p.stronghold.room = Some(r);
    p.stronghold.looked = Some(0);
    let task = p.stronghold_task(&w, 1);
    let n = notes(&p);
    assert!(
        matches!(
            task,
            Some(Task::Dig(_)) | Some(Task::Explore(_)) | Some(Task::Stairs(_))
        ),
        "{t:?} from {feet:?}: {task:?} {n:#?}"
    );
    assert!(
        !n.iter()
            .any(|n| n.starts_with("stronghold tunnel has no way")),
        "{n:#?}"
    );
}

/// A junk kind that came back is not dropped again while a main slot is free: leather only while
/// a walk is the task (the bot walks off before the pick-up), cobblestone not at all (race
/// 45703184922 lane 0: 167 leather drops to a bot standing still).
#[test]
fn junk_that_came_back_is_held_back() {
    let mut slots = std::collections::BTreeMap::new();
    for s in 9i16..=40 {
        slots.insert(s, (ItemKind::Stick, 1));
    }
    slots.insert(41, (ItemKind::Leather, 4));
    slots.insert(42, (ItemKind::Cobblestone, 64));
    slots.insert(43, (ItemKind::Cobblestone, 64));
    let junk = [(ItemKind::Leather, 0), (ItemKind::Cobblestone, 64)];
    assert!(
        plan::junk_slot(&slots, &junk).is_some(),
        "one slot free: a drop is due"
    );
    let held = [(ItemKind::Leather, 3000), (ItemKind::Cobblestone, 3000)];
    let still = stronghold::junk_now(&junk, &held, 100, false);
    assert_eq!(plan::junk_slot(&slots, &still), None, "{still:?}");
    let walking = stronghold::junk_now(&junk, &held, 100, true);
    assert_eq!(
        plan::junk_slot(&slots, &walking),
        Some((41, ItemKind::Leather)),
        "{walking:?}"
    );
    let later = stronghold::junk_now(&junk, &held, 3000, false);
    assert!(plan::junk_slot(&slots, &later).is_some(), "{later:?}");
    assert!(stronghold::block_of(ItemKind::Cobblestone).is_some());
    assert!(stronghold::block_of(ItemKind::Leather).is_none());
}

/// A route to the room under a river, capped at the floor + 6 (`Limits::max_y`), never rises above
/// it: uncapped, `SAFE_Y`'s cost took two routes to y 40 under a river and into its water (races
/// 45703184922, 45706776687).
#[test]
fn a_capped_route_to_the_room_stays_low() {
    let mut s = room_world((-40, 90), (-30, 40));
    // A river over the way, y 55 to 63, x 20 to 60.
    s.fill((20, 60), (55, 63), (-30, 40), BlockKind::Water);
    s.fill((70, 70), (24, 25), (10, 10), BlockKind::Air);
    let w = load(&s, [70.5, 24.0, 10.5]);
    let r = the_room(&w);
    let t = stronghold::stand_target(&w, &r, (70, 24, 10), 7).expect("a standing cell");
    let cap = r.floor_y + stronghold::STAIR_LEG;
    let route = plan::tunnel::route_keeping(
        &w,
        (70, 24, 10),
        &[t],
        &std::collections::BTreeSet::new(),
        false,
        plan::tunnel::MAX_NODES,
        plan::tunnel::Limits {
            max_y: Some(cap),
            ..plan::tunnel::Limits::default()
        },
    )
    .expect("a capped route");
    let top = route.cells.iter().map(|c| c.1).max().unwrap_or(0);
    assert!(top <= cap, "the route rises to y {top}, over {cap}");
}

/// Inside is the stage's own box: a cell one into the west wall, 5 off the ring's centre on x, is
/// not (race 45714294764 lane 0 sealed and waited there, out of the stage).
#[test]
fn inside_is_the_stage_box() {
    let w = load(&room_world((-40, 60), (-30, 40)), [40.5, 64.0, 10.5]);
    let r = the_room(&w);
    let [cx, _, cz] = r.centre;
    assert!(stronghold::inside(&r, (cx - 4, r.floor_y, cz + 4), 7));
    assert!(!stronghold::inside(&r, (cx - 5, r.floor_y + 1, cz + 4), 7));
    assert!(!stronghold::inside(&r, (cx, r.floor_y, cz + 5), 7));
}

/// Boxed in where it stands (a hut built wider than its exit): the far walk dies at once and a
/// wall is dug toward the leg, never a turn (race 45725479883: both lanes boxed from dawn).
#[test]
fn a_boxed_bot_digs_out() {
    let mut s = Stage::over((-16, 200), (-32, 32), 63, 127);
    s.fill((-3, 3), (64, 67), (-3, 3), BlockKind::Netherrack);
    s.fill((0, 0), (64, 65), (0, 0), BlockKind::Air);
    let mut w = load(&s, [0.5, 64.0, 0.5]);
    give(&mut w, 0, ItemKind::Cobblestone, 64);
    noon(&mut w, 6000);
    let mut p = Plan::with_table(Aim::Race, table());
    p.overland.fix = Some(([600.5, 0.5], 20.0));
    let t = p.overland_task(&w, 0);
    let n = notes(&p);
    assert!(matches!(t, Some(Task::Dig(_))), "{t:?} {n:#?}");
    assert!(
        n.iter().any(|n| n.starts_with("overland dig out")),
        "{n:#?}"
    );
}

/// A throw's walk point 20 off is walked to, not reached where the bot stands (`arrive`, 24, is
/// the fix's): race 45729721263 lane 0's spot moved four times and the bot never left it.
#[test]
fn a_walk_point_is_reached_at_a_legs_reach() {
    let (w, mut p) = flat(None);
    p.overland.retarget(([20.5, 0.5], 0.0), true);
    let t = p.overland_task(&w, 0);
    let n = notes(&p);
    assert!(matches!(t, Some(Task::Explore(_))), "{t:?} {n:#?}");
    assert!(
        !n.iter()
            .any(|n| n.starts_with("overland at the throw's spot")),
        "{n:#?}"
    );
    assert_eq!(p.stronghold.at_fix, None);
}

#[test]
fn the_search_level_comes_from_the_bricks_the_stairs_expose() {
    use plan::stronghold::{
        LevelWhy, SIGHT_UNDER, StrongholdRules, brick_under, descent_ends, level_up, search_floor,
    };
    let off = StrongholdRules::default();
    assert_eq!(search_floor(&off), off.search_y);
    // Off: the descent ends at search_y, bricks or none, as before.
    assert_eq!(descent_ends(40, 30, 30, true), None);
    assert_eq!(descent_ends(31, 30, 30, false), Some(LevelWhy::Fixed));
    let on = StrongholdRules {
        search_floor: -40,
        ..StrongholdRules::default()
    };
    let floor = search_floor(&on);
    assert_eq!(floor, -40);
    // On: with none seen the stairs go on to the bound, whatever search_y says.
    assert_eq!(descent_ends(31, 30, floor, false), None);
    assert_eq!(descent_ends(-10, 30, floor, false), None);
    assert_eq!(descent_ends(-39, 30, floor, false), Some(LevelWhy::Bottom));
    // A stronghold brick seen ends them where they are: a deep world and a shallow one.
    assert_eq!(descent_ends(-10, 30, floor, true), Some(LevelWhy::Bricks));
    assert_eq!(descent_ends(38, 30, floor, true), Some(LevelWhy::Bricks));
    // A brick near the surface (a ruined portal) is not the stronghold's; one under it is.
    let from = 70;
    let bricks = [(4, 68, 2), (5, 70 - SIGHT_UNDER, 9), (0, 20, 0)];
    assert_eq!(brick_under(&bricks[..1], from), None);
    assert_eq!(brick_under(&bricks, from), Some((5, 62, 9)));
    // Nothing at the bottom: a level up each round, twice the sight, never back to the surface.
    assert_eq!(level_up(-39, 70), Some(-15));
    assert_eq!(level_up(-15, 70), Some(9));
    assert_eq!(level_up(33, 70), Some(57));
    assert_eq!(level_up(57, 70), None);
    // A bound over search_y is search_y.
    let high = StrongholdRules {
        search_floor: 50,
        ..StrongholdRules::default()
    };
    assert_eq!(search_floor(&high), 30);
}

#[test]
fn the_search_reaches_further_for_wood_only_while_it_wants_pickaxes() {
    use plan::stronghold::{StrongholdRules, wood_reach};
    assert_eq!(
        StrongholdRules::default().tools_wood_reach,
        24,
        "ships as before"
    );
    assert_eq!(wood_reach(0, 24, 64), 24, "the trip home is not changed");
    assert_eq!(wood_reach(270, 24, 64), 64);
    assert_eq!(wood_reach(270, 24, 24), 24);
    assert_eq!(wood_reach(270, 24, 8), 24, "never under the trip's reach");
}

/// doors (race 50809419864, probe 50827029418): the nearest door seen within reach is the one
/// dug; one far off or on another level is not.
#[test]
fn the_nearest_door_seen_is_the_one_dug() {
    use plan::stronghold::{DOOR_REACH, StrongholdRules, door_first};
    assert!(!StrongholdRules::default().doors, "ships off");
    let feet = (96, -40, -1616);
    let oak = (99, -40, -1612);
    let iron = (102, -40, -1615);
    let far = (99 + DOOR_REACH + 1, -40, -1612);
    let above = (99, -20, -1612);
    assert_eq!(door_first(&[far, iron, oak, above], feet), Some(oak));
    assert_eq!(door_first(&[oak, iron], (103, -40, -1616)), Some(iron));
    assert_eq!(door_first(&[far, above], feet), None);
    assert_eq!(door_first(&[], feet), None);
}

#[test]
fn the_search_makes_pickaxes_again_on_the_surface_with_none_left() {
    use plan::stronghold::{StrongholdRules, tools_again, tools_step};
    // As before: only before the first leg, only under the open sky.
    assert!(tools_step(0, 17, true, false));
    // tools-tries: asked again only with nothing got, tries left and the uses short.
    assert_eq!(StrongholdRules::default().tools_tries, 1, "ships as before");
    assert!(!tools_again(false, 1, 1, 281, 316), "one ask, as before");
    assert!(tools_again(false, 1, 8, 281, 316));
    assert!(!tools_again(true, 1, 8, 281, 316), "a task got");
    assert!(!tools_again(false, 8, 8, 281, 316), "tries spent");
    assert!(!tools_again(false, 1, 8, 316, 316), "the uses held");
    assert!(!tools_step(0, 17, false, false));
    assert!(
        !tools_step(12, 0, true, false),
        "off: never after the stairs began"
    );
    // On: after the stairs began too, once no use is left.
    assert!(tools_step(12, 0, true, true));
    assert!(!tools_step(12, 5, true, true));
    assert!(!tools_step(12, 0, false, true), "never under ground");
}

/// search-digs (race 50708597840 lane 1: 180 uses at y 10 against 198 to climb to y 64, every
/// stairs leg of the search held back): the search digs on only when asked, in hand, and with
/// its uses held.
#[test]
fn the_search_digs_past_the_climb_reserve_only_when_asked() {
    use plan::reserve::{ReserveRules, climb_goes_on, search_digs_on};
    assert_eq!(ReserveRules::default().search_digs, 0, "ships off");
    assert!(!search_digs_on(true, 180, 0), "off");
    assert!(search_digs_on(true, 180, 131));
    assert!(search_digs_on(true, 131, 131));
    assert!(
        !search_digs_on(true, 130, 131),
        "under the search's uses: the climb"
    );
    assert!(!search_digs_on(false, 180, 131), "no search in hand");
    // climb-not-wait: a held staircase up goes on only when asked and only in place of a wait.
    assert!(!ReserveRules::default().climb_not_wait, "ships off");
    assert!(!climb_goes_on(false, true, true), "off");
    assert!(climb_goes_on(true, true, true));
    assert!(
        !climb_goes_on(true, false, true),
        "a tunnel or stairs down stays held"
    );
    assert!(
        !climb_goes_on(true, true, false),
        "the wood choice has a task: it is taken"
    );
}

/// Races 50764449059 lane 1 and 50772920874 lane 0: feet at y -46, the floor brick at y -47.
#[test]
fn a_floor_brick_is_no_wall_only_when_asked() {
    use plan::stronghold::{StrongholdRules, wall_brick};
    assert!(wall_brick(-46, -47, true), "as before: any brick");
    assert!(!wall_brick(-46, -47, false), "the floor is passed over");
    assert!(wall_brick(-46, -46, false), "a wall at the feet");
    assert!(wall_brick(-46, -44, false), "and over the head");
    assert!(StrongholdRules::default().wall_floors, "ships as before");
}

#[test]
fn a_brick_is_left_once_the_wall_breaks_are_spent() {
    use plan::stronghold::wall_left;
    // Off (the corridor walk off): the search as before.
    assert!(!wall_left(4, 4, false));
    // On: only with every break spent.
    assert!(!wall_left(3, 4, true));
    assert!(wall_left(4, 4, true));
    assert!(wall_left(5, 4, true));
}

#[test]
fn a_wall_break_leaves_its_drop_only_when_asked() {
    use plan::stronghold::{StrongholdRules, wall_drop_left};
    // Ships as before: the drop is waited for.
    assert!(StrongholdRules::default().wall_collect);
    assert!(!wall_drop_left(true));
    assert!(wall_drop_left(false));
}

#[test]
fn the_corridor_walk_aims_at_the_nearest_masonry_not_walked_yet() {
    use plan::stronghold::{StrongholdRules, corridor_floor, corridor_targets};
    // Ships off.
    assert_eq!(StrongholdRules::default().corridor_walks, 0);
    assert!(corridor_floor(Some(BlockKind::CrackedStoneBricks)));
    assert!(corridor_floor(Some(BlockKind::StoneBrickStairs)));
    assert!(!corridor_floor(Some(BlockKind::Stone)));
    assert!(!corridor_floor(None));
    // A corridor east from the feet, a cell every block.
    let feet = (0, -40, 0);
    let cells: Vec<(i32, i32, i32)> = (0..=14).map(|x| (x, -40, 0)).collect();
    // Nothing walked: the nearest cell far enough from the feet.
    assert_eq!(
        corridor_targets(&cells, feet, &[]).first(),
        Some(&(5, -40, 0))
    );
    // The feet and that target marked: the next is past the mark, never back at it.
    let marks = [(0, -40, 0), (5, -40, 0)];
    assert_eq!(
        corridor_targets(&cells, feet, &marks).first(),
        Some(&(10, -40, 0))
    );
    // All of it marked: nothing left to walk.
    let all = [(0, -40, 0), (5, -40, 0), (10, -40, 0), (14, -40, 0)];
    assert!(corridor_targets(&cells, feet, &all).is_empty());
}

#[test]
fn the_corridor_tunnel_begins_only_when_asked_and_holds_its_goal_to_a_bound() {
    use plan::stronghold::{
        CORRIDOR_TUNNEL_TICKS, StrongholdRules, corridor_goal_kept, corridor_tunnel_on,
    };
    // Ships off.
    assert_eq!(StrongholdRules::default().corridor_tunnels, 0);
    assert!(!corridor_tunnel_on(0, 0));
    assert!(corridor_tunnel_on(8, 0));
    assert!(corridor_tunnel_on(8, 7));
    assert!(!corridor_tunnel_on(8, 8));
    // Race 50719279084 lane 1: the feet in the shaft, a room's cell three up and four west.
    let feet = (101, -33, -1631);
    let goal = (97, -30, -1633);
    assert!(corridor_goal_kept(feet, goal, 59_000, 59_400));
    // Its time spent: given up.
    assert!(!corridor_goal_kept(
        feet,
        goal,
        59_000,
        59_000 + CORRIDOR_TUNNEL_TICKS
    ));
    // The feet beside it: reached, the walk takes over.
    assert!(!corridor_goal_kept((98, -30, -1632), goal, 59_000, 59_400));
}

#[test]
fn the_search_stairs_head_back_to_the_fix_when_they_drift() {
    use plan::stronghold::{STAIRS_HOLD, stairs_dir};
    let fix = (96, 30, -1632);
    // Near the fix: the spiral's quarter turns, with the hold or without.
    let near = (90, 60, -1630);
    assert_eq!(stairs_dir(near, fix, 4, true, 1), (1, 0));
    assert_ne!(stairs_dir(near, fix, 1, true, 1), (1, 0));
    assert_eq!(
        stairs_dir(near, fix, 1, true, 1),
        stairs_dir(near, fix, 1, false, 1)
    );
    // Drifted (race 50583617050 lane 0 at (67, -39, -1600)): straight back, whatever the leg.
    let far = (67, -39, -1600);
    assert!((far.0 - fix.0).abs() > STAIRS_HOLD);
    for legs in 0..4 {
        assert_eq!(stairs_dir(far, fix, legs, true, 1), (0, -1));
    }
    // Without the hold the spiral turns on, as before.
    assert_ne!(stairs_dir(far, fix, 1, false, 1), (0, -1));
    // Asked again from the same cell, the held leg turns a quarter each time and comes round.
    assert_ne!(stairs_dir(far, fix, 1, true, 2), (0, -1));
    assert_ne!(
        stairs_dir(far, fix, 1, true, 3),
        stairs_dir(far, fix, 1, true, 2)
    );
    assert_eq!(stairs_dir(far, fix, 1, true, 5), (0, -1));
}

#[test]
fn a_spiral_leg_is_reached_at_its_level_not_over_it() {
    use plan::stronghold::{SPIRAL_OVER, leg_reached};
    let leg = (-481, -39, -2385);
    // Race 50584521107 lane 3: on the surface over the leg's point.
    let over = (-481, 68, -2386);
    assert!(leg_reached(over, leg, false), "as before, the plane alone");
    assert!(!leg_reached(over, leg, true));
    // At the level, within 4 on the plane.
    assert!(leg_reached((-483, -39 + SPIRAL_OVER, -2385), leg, true));
    assert!(!leg_reached((-490, -39, -2385), leg, true));
}

#[test]
fn a_spiral_leg_asked_for_from_one_cell_is_left_for_the_next() {
    use plan::stronghold::{LEG_ASKS, leg_left};
    // Off (the corridor walk off): the leg is asked for as before.
    assert!(!leg_left(LEG_ASKS + 1, false));
    assert!(!leg_left(400, false));
    // On: only past the asks.
    assert!(!leg_left(1, true));
    assert!(!leg_left(LEG_ASKS, true));
    assert!(leg_left(LEG_ASKS + 1, true));
}

#[test]
fn a_brick_left_is_kept_once_and_the_oldest_forgotten() {
    use plan::stronghold::{LEFT_KEPT, keep_left};
    let mut left = Vec::new();
    keep_left(&mut left, (1, -16, 2));
    keep_left(&mut left, (1, -16, 2));
    assert_eq!(left, vec![(1, -16, 2)]);
    assert_eq!(LEFT_KEPT, 64);
    for i in 0..64_i32 {
        keep_left(&mut left, (100 + i, -16, 2));
    }
    assert_eq!(left.len(), LEFT_KEPT);
    assert!(!left.contains(&(1, -16, 2)));
    assert!(left.contains(&(100, -16, 2)));
}

#[test]
fn the_search_stairs_stalled_at_one_cell_hand_over_to_the_tunnel() {
    use plan::stronghold::{StrongholdRules, stairs_stalled};
    let stalls = StrongholdRules::default().descent_stalls;
    // Off (the corridor walk off): the stairs are asked for as before.
    assert!(!stairs_stalled(stalls + 1, stalls, false));
    assert!(!stairs_stalled(700, stalls, false));
    // On: only past a full round of headings from the one cell.
    assert!(!stairs_stalled(1, stalls, true));
    assert!(!stairs_stalled(stalls, stalls, true));
    assert!(stairs_stalled(stalls + 1, stalls, true));
}

#[test]
fn the_search_stairs_sidestep_a_cavern_only_when_asked() {
    use plan::stronghold::{SIDESTEPS, StrongholdRules, sidestep_dir, sidestep_due};
    let r = StrongholdRules::default();
    assert_eq!(r.search_sidestep, 0, "ships off");
    let stalls = r.descent_stalls;
    assert!(!sidestep_due(25, stalls, 0, 0), "off: never");
    assert!(
        !sidestep_due(stalls * 2, stalls, 12, 0),
        "the tunnel's looks first"
    );
    assert!(sidestep_due(stalls * 2 + 1, stalls, 12, 0));
    assert!(!sidestep_due(25, stalls, 12, SIDESTEPS), "four a run");
    // Away from the centre on the longer axis, then a quarter turn each time.
    let (feet, centre) = ((-511, 14, -2404), (-496, -40, -2401));
    assert_eq!(sidestep_dir(feet, centre, 0), (-1, 0));
    assert_eq!(sidestep_dir(feet, centre, 1), (0, -1));
    assert_eq!(sidestep_dir(feet, centre, 2), (1, 0));
    assert_eq!(sidestep_dir(feet, centre, 3), (0, 1));
    assert_eq!(sidestep_dir((0, 0, 9), (0, 0, 0), 0), (0, 1));
}

#[test]
fn the_search_steps_down_after_the_first_ring_at_a_brick_level() {
    use plan::stronghold::{RING_LEGS, StrongholdRules, level_down};
    // Ships off.
    assert_eq!(StrongholdRules::default().search_down, 0);
    assert_eq!(level_down(-25, -40, 0, RING_LEGS), None);
    // On: only when the ring is just done, a step lower, never under the bound.
    assert_eq!(level_down(-25, -40, 8, RING_LEGS - 1), None);
    assert_eq!(level_down(-25, -40, 8, RING_LEGS + 1), None);
    assert_eq!(level_down(-25, -40, 8, RING_LEGS), Some(-33));
    assert_eq!(level_down(-33, -40, 8, RING_LEGS), Some(-40));
    assert_eq!(level_down(-40, -40, 8, RING_LEGS), None);
    // Another world's depths: the same rule, no number of jungle's.
    assert_eq!(level_down(-16, -40, 8, RING_LEGS), Some(-24));
    assert_eq!(level_down(22, -40, 8, RING_LEGS), Some(14));
}
