//! Issue 85c (docs/problems/potions.md wall 4): magma cream for fire resistance, hunted from a
//! magma cube in sight that is big enough to drop it, on a hand-built Nether floor.

use std::sync::Arc;

use data::{BlockKind, EntityKind, ItemKind};
use protocol::S2c;
use protocol::chunk::{Column, Paletted, Section};
use protocol::metadata::MetaValue;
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

/// Netherrack up to y 64, air over it, chunks -4 to 4 of the Nether; the bot at (0.5, 64, 0.5)
/// at full health, holding one water bottle (slot 36).
fn nether() -> World {
    nether_of(BlockKind::Netherrack)
}

fn nether_of(floor: BlockKind) -> World {
    let mut sections: Vec<Section> = (0..4).map(|_| section(floor)).collect();
    sections.extend(std::iter::repeat_n(section(BlockKind::Air), 12));
    let col = Arc::new(Column { min_y: 0, sections });
    let mut w = World::new();
    w.step(&Event::Packet(S2c::Login {
        entity_id: 1,
        view_distance: 8,
        simulation_distance: 3,
        dimension_type: 0,
        dimension: "minecraft:the_nether".to_owned(),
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
    let pos = [0.5, 64.0, 0.5];
    w.body = Some(physics::Body {
        pos,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(pos);
    w.player.health = Some(20.0);
    w.player.food = Some(20);
    w.player.saturation = Some(5.0);
    let water = data::generated::registries::POTION
        .iter()
        .position(|n| *n == "water")
        .and_then(|i| u32::try_from(i).ok())
        .unwrap();
    w.inventory.slots.insert(36, (ItemKind::Potion, 1));
    w.inventory.potions.insert(36, water);
    w
}

fn cube(w: &mut World, id: i32, at: [f64; 3], size: i32) {
    w.step(&Event::Packet(S2c::AddEntity {
        id,
        uuid: [id as u8; 16],
        kind: EntityKind::MagmaCube.id(),
        x: at[0],
        y: at[1],
        z: at[2],
        velocity: [0.0; 3],
    }));
    w.step(&Event::Packet(S2c::SetEntityData {
        id,
        entries: vec![(16, MetaValue::Int(size))],
    }));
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

fn run(w: &mut World, p: &mut plan::Plan, steps: u64) {
    for t in 0..steps {
        w.ticks = t;
        w.session.server_ticks = t;
        p.step(w);
    }
}

/// A small cube (no cream) is passed, a medium one in sight is the one picked; one past
/// `cream_reach` is not.
#[test]
fn only_a_cube_that_drops_cream_is_picked() {
    let mut w = nether();
    cube(&mut w, 70, [3.5, 64.0, 0.5], 1);
    cube(&mut w, 71, [8.5, 64.0, 0.5], 2);
    cube(&mut w, 72, [40.5, 64.0, 0.5], 4);
    for _ in 0..64 {
        w.look_round();
    }
    let reach = plan::brew::Rules::load().cream_reach;
    assert!(reach > 8.0 && reach < 40.0, "{reach}");
    let ids: Vec<i32> = plan::brew::cream_cubes(&w, reach, &[])
        .into_iter()
        .map(|(_, id, _)| id)
        .collect();
    assert_eq!(ids, vec![71]);
    assert!(plan::brew::cream_cubes(&w, reach, &[71]).is_empty());
}

/// In the Nether with a water bottle and no cream, a medium cube in sight is hunted, noted, and
/// counted; with cream held, none is.
#[test]
fn a_cube_in_sight_is_hunted_for_cream() {
    let mut w = nether();
    cube(&mut w, 71, [8.5, 64.0, 0.5], 2);
    for _ in 0..64 {
        w.look_round();
    }
    let mut p = race_plan();
    // Waited for already (`cream_lure`) and it did not come.
    p.potions.lured_cubes = vec![71];
    run(&mut w, &mut p, 3);
    let all = notes(&p);
    assert!(
        all.iter()
            .any(|n| n.contains("hunt magma cube 71 for cream (size 2,")),
        "{all:#?}"
    );
    assert_eq!(p.potions.cream_hunts, 1);

    let mut w = nether();
    cube(&mut w, 71, [8.5, 64.0, 0.5], 2);
    w.inventory.slots.insert(37, (ItemKind::MagmaCream, 1));
    for _ in 0..64 {
        w.look_round();
    }
    let mut p = race_plan();
    run(&mut w, &mut p, 3);
    assert_eq!(p.potions.cream_hunts, 0, "{:#?}", notes(&p));
}

/// Issue 85h: a cube hunted `CUBE_HUNTS` times without a kill is given up, noted, and the next
/// cube in sight is hunted instead (race 47393935091: six hunts of one cube in b06 and b07).
#[test]
fn a_cube_hunted_twice_is_given_up() {
    let mut w = nether();
    cube(&mut w, 71, [8.5, 64.0, 0.5], 2);
    cube(&mut w, 73, [0.5, 64.0, 9.5], 2);
    for _ in 0..64 {
        w.look_round();
    }
    let mut p = race_plan();
    p.potions.hunted_cubes = vec![71, 71];
    p.potions.lured_cubes = vec![71, 73];
    run(&mut w, &mut p, 3);
    let all = notes(&p);
    assert!(
        all.iter()
            .any(|n| n.contains("cream hunt: cube 71 given up")),
        "{all:#?}"
    );
    assert!(
        all.iter()
            .any(|n| n.contains("hunt magma cube 73 for cream (size 2,")),
        "{all:#?}"
    );
    assert!(p.potions.refused_cubes.contains(&71), "{all:#?}");
}

/// Issue 85h: a cube in sight within the lure range is waited for, holding still (no hunt),
/// noted; after `CUBE_LURE_TICKS` it is noted as not come and hunted (races 47430254946 and
/// 47430260438: all three cream came from cubes that closed in).
#[test]
fn a_near_cube_is_waited_for_then_hunted() {
    let mut w = nether();
    cube(&mut w, 71, [8.5, 64.0, 0.5], 2);
    for _ in 0..64 {
        w.look_round();
    }
    let mut p = race_plan();
    run(&mut w, &mut p, 3);
    let all = notes(&p);
    assert!(
        all.iter()
            .any(|n| n.contains("cream: wait for magma cube 71 to come")),
        "{all:#?}"
    );
    assert_eq!(p.potions.cream_hunts, 0, "{all:#?}");
    assert_eq!(p.potions.lure.map(|l| l.0), Some(71), "{all:#?}");
    for t in 400..403 {
        w.ticks = t;
        w.session.server_ticks = t;
        p.step(&w);
    }
    let all = notes(&p);
    assert!(
        all.iter()
            .any(|n| n.contains("cream: magma cube 71 did not come")),
        "{all:#?}"
    );
    assert!(p.potions.lured_cubes.contains(&71), "{all:#?}");
    assert_eq!(p.potions.cream_hunts, 1, "{all:#?}");
}

/// Issue 85i (potions.md wall 21): a cube 10 blocks over the feet is neither hunted nor waited
/// for; stairs are cut up toward it, noted and counted. A cube at the feet's level is still
/// waited for.
#[test]
fn a_cube_over_the_bot_is_climbed_to_not_hunted() {
    let mut w = nether();
    cube(&mut w, 71, [8.5, 74.0, 0.5], 2);
    for _ in 0..64 {
        w.look_round();
    }
    let mut p = race_plan();
    run(&mut w, &mut p, 3);
    let all = notes(&p);
    assert!(
        all.iter()
            .any(|n| n.contains("cream: stairs up toward magma cube 71")),
        "{all:#?}"
    );
    assert_eq!(p.potions.cream_hunts, 0, "{all:#?}");
    assert_eq!(p.potions.lure, None, "{all:#?}");
    assert_eq!(p.potions.cream_climbs, 1, "{all:#?}");
    assert!(matches!(p.task, plan::Task::Stairs(_)), "{all:#?}");
}

/// Issue 85i (wall 22): lava under the floor beside the feet, a cube in sight: the bot walks to
/// a cell off the lava edge, noted and counted, rather than holding the hunt.
#[test]
fn at_a_lava_edge_the_cream_walk_steps_off_it() {
    let mut w = nether();
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos: (1, 63, 0),
        state: state(BlockKind::Lava),
    }));
    cube(&mut w, 71, [8.5, 64.0, 0.5], 2);
    for _ in 0..64 {
        w.look_round();
    }
    assert!(plan::home::near_lava_edge(&w));
    let mut p = race_plan();
    run(&mut w, &mut p, 3);
    let all = notes(&p);
    assert!(
        all.iter()
            .any(|n| n.contains("cream: off the lava edge to")),
        "{all:#?}"
    );
    assert_eq!(p.potions.cream_edge_walks, 1, "{all:#?}");
    assert_eq!(p.potions.cream_hunts, 0, "{all:#?}");
}

/// Issue 85i (wall 22): a cube within `CUBE_ENGAGE` (and past the defend row's 4) is hunted at
/// once, never waited for.
#[test]
fn a_cube_beside_the_bot_is_fought_not_waited_for() {
    let mut w = nether();
    cube(&mut w, 71, [5.5, 64.0, 0.5], 2);
    for _ in 0..64 {
        w.look_round();
    }
    let mut p = race_plan();
    run(&mut w, &mut p, 3);
    let all = notes(&p);
    assert!(
        !all.iter().any(|n| n.contains("cream: wait for magma cube")),
        "{all:#?}"
    );
    assert_eq!(p.potions.cream_hunts, 1, "{all:#?}");
}

/// Issue 85i (wall 23): wart in sight and a water bottle held: walked to at full health, held
/// (noted) under `engage_health`, the heal first.
#[test]
fn no_gather_walk_under_engage_health() {
    let seen_wart = |health: f32| {
        let mut w = nether();
        w.step(&Event::Packet(S2c::BlockUpdate {
            pos: (6, 64, 0),
            state: state(BlockKind::NetherWart),
        }));
        w.player.health = Some(health);
        for _ in 0..64 {
            w.look_round();
        }
        let mut p = race_plan();
        run(&mut w, &mut p, 3);
        notes(&p)
    };
    let full = seen_wart(20.0);
    assert!(
        full.iter()
            .any(|n| n.contains("nether wart for brewing at")),
        "{full:#?}"
    );
    let low = seen_wart(8.0);
    assert!(
        !low.iter().any(|n| n.contains("nether wart for brewing at")),
        "{low:#?}"
    );
    assert!(
        low.iter()
            .any(|n| n.contains("brewing gather held: health")),
        "{low:#?}"
    );
}

/// In a fortress (a brick floor) with a water bottle, no wart seen and no cube near, the
/// fortress is walked for a garden room, noted and counted; before the fortress stage, not.
#[test]
fn no_wart_seen_in_the_fortress_walks_it() {
    let mut w = nether_of(BlockKind::NetherBricks);
    for _ in 0..64 {
        w.look_round();
    }
    let mut p = race_plan();
    run(&mut w, &mut p, 3);
    assert_eq!(p.potions.wart_walks, 0, "{:#?}", notes(&p));

    let mut w = nether_of(BlockKind::NetherBricks);
    w.stage_reached = Some(world::stage::Stage::Fortress);
    for _ in 0..64 {
        w.look_round();
    }
    let mut p = race_plan();
    run(&mut w, &mut p, 3);
    let all = notes(&p);
    assert!(
        all.iter()
            .any(|n| n.contains("wart search: walk the fortress to")),
        "{all:#?}"
    );
    assert_eq!(p.potions.wart_walks, 1);
}

/// Awkward potions held and the brewing waiting for cream: a cube in sight is hunted; with
/// cream held, the brewing resumes, noted.
#[test]
fn awkward_held_waits_for_cream_then_resumes() {
    let awkward = data::generated::registries::POTION
        .iter()
        .position(|n| *n == "awkward")
        .and_then(|i| u32::try_from(i).ok())
        .unwrap();
    let mut w = nether();
    w.inventory.potions.insert(36, awkward);
    cube(&mut w, 71, [8.5, 64.0, 0.5], 2);
    for _ in 0..64 {
        w.look_round();
    }
    let mut p = race_plan();
    p.potions.awaiting_cream = true;
    p.potions.stand_taken = true;
    // The lure spent: this test is the hunt's.
    p.potions.lure_spent = 10_000;
    run(&mut w, &mut p, 3);
    assert_eq!(p.potions.cream_hunts, 1, "{:#?}", notes(&p));

    let mut w = nether();
    w.inventory.potions.insert(36, awkward);
    w.inventory.slots.insert(37, (ItemKind::MagmaCream, 1));
    let mut p = race_plan();
    p.potions.awaiting_cream = true;
    p.potions.stand_taken = true;
    run(&mut w, &mut p, 3);
    let all = notes(&p);
    assert!(
        all.iter()
            .any(|n| n.contains("brewing resumes: cream held")),
        "{all:#?}"
    );
    assert!(!p.potions.awaiting_cream);
}

/// Past the endermen leg, with water bottles and no wart, a spawner within its quiet range makes
/// the ground unsafe: the brewing still walks the fortress for wart (off that ground), noted,
/// instead of waiting through its leg (race 47287749488: 20 waits by the spawner, no walk).
#[test]
fn unsafe_ground_still_walks_for_wart() {
    let mut w = nether_of(BlockKind::NetherBricks);
    w.stage_reached = Some(world::stage::Stage::Fortress);
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos: (6, 64, 0),
        state: state(BlockKind::Spawner),
    }));
    for _ in 0..64 {
        w.look_round();
    }
    assert!(plan::cover::unsafe_to_work(&w).is_some());
    let mut p = race_plan();
    p.ender.left = true;
    run(&mut w, &mut p, 3);
    let all = notes(&p);
    assert!(
        all.iter()
            .any(|n| n.contains("brewing walks off unsafe ground for wart")),
        "{all:#?}"
    );
    assert_eq!(p.potions.wart_walks, 1, "{all:#?}");
}

/// Issue 85d: shut in by rock (a box of netherrack round the feet) in a fortress, the brick
/// floors outside seen and none with a walk, the wart search tunnels to the farthest, noted and
/// counted, and keeps tunnelling on the next look (race 47292262325: the far-fortress wings at
/// z -418 cut by 14 blocks of netherrack, probe 47307785758).
#[test]
fn no_walk_to_any_floor_tunnels_to_one() {
    let mut w = nether_of(BlockKind::NetherBricks);
    w.stage_reached = Some(world::stage::Stage::Fortress);
    // The floors are seen first; then rock closes round the feet.
    for _ in 0..64 {
        w.look_round();
    }
    for x in -2i32..=2 {
        for z in -2i32..=2 {
            for y in 64..=66 {
                let inside = x.abs() < 2 && z.abs() < 2 && y < 66;
                if !inside {
                    w.step(&Event::Packet(S2c::BlockUpdate {
                        pos: (x, y, z),
                        state: state(BlockKind::Netherrack),
                    }));
                }
            }
        }
    }
    let mut p = race_plan();
    run(&mut w, &mut p, 3);
    let all = notes(&p);
    assert!(
        all.iter().any(|n| n.contains("wart search: tunnel to")),
        "{all:#?}"
    );
    assert_eq!(p.potions.wart_tunnels, 1, "{all:#?}");
    assert!(p.potions.wart_tunnel.is_some(), "{all:#?}");
    assert!(!all.iter().any(|n| n.contains("given up")), "{all:#?}");
}

/// Issue 85g: shut in by rock as above, but a spawner awake beside the bot (unsafe ground): no
/// tunnel is begun, the hold is noted, and the brewing waits instead of ending (race 47365956794
/// b03 tunnelled with 8 blazes in range and burned to death in the tunnel).
#[test]
fn no_wart_tunnel_on_unsafe_ground() {
    let mut w = nether_of(BlockKind::NetherBricks);
    w.stage_reached = Some(world::stage::Stage::Fortress);
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos: (6, 64, 0),
        state: state(BlockKind::Spawner),
    }));
    for _ in 0..64 {
        w.look_round();
    }
    for x in -2i32..=2 {
        for z in -2i32..=2 {
            for y in 64..=66 {
                let inside = x.abs() < 2 && z.abs() < 2 && y < 66;
                if !inside {
                    w.step(&Event::Packet(S2c::BlockUpdate {
                        pos: (x, y, z),
                        state: state(BlockKind::Netherrack),
                    }));
                }
            }
        }
    }
    assert!(plan::cover::unsafe_to_work(&w).is_some());
    let mut p = race_plan();
    p.ender.left = true;
    run(&mut w, &mut p, 3);
    let all = notes(&p);
    assert!(
        all.iter().any(|n| n.contains("wart tunnel held: not safe")),
        "{all:#?}"
    );
    assert_eq!(p.potions.wart_tunnels, 0, "{all:#?}");
    assert!(p.potions.wart_tunnel.is_none(), "{all:#?}");
    // Every cell within the cover radius is in the spawner's quiet range: no cover to walk to.
    assert_eq!(p.potions.wart_cover_walks, 0, "{all:#?}");
    assert!(!all.iter().any(|n| n.contains("brewing over")), "{all:#?}");
}

/// Issue 85g: a held tunnel walks to the nearest cover (out of the spawner's quiet range), so it
/// begins from about where it was chosen instead of the bot being walked off by the next leg
/// (race 47378200547's b00, held 16 blocks from the spawner, tunnelled the other way from afar).
#[test]
fn a_held_wart_tunnel_walks_to_cover() {
    let mut w = nether_of(BlockKind::NetherBricks);
    w.stage_reached = Some(world::stage::Stage::Fortress);
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos: (16, 64, 0),
        state: state(BlockKind::Spawner),
    }));
    for _ in 0..64 {
        w.look_round();
    }
    assert!(plan::cover::unsafe_to_work(&w).is_some());
    let mut p = race_plan();
    p.ender.left = true;
    p.potions.wart_pick_wanted = true;
    p.potions.wart_pick_floors = vec![(-30, 64, 0)];
    run(&mut w, &mut p, 3);
    let all = notes(&p);
    assert!(
        all.iter()
            .any(|n| n.contains("wart tunnel held: to cover at")),
        "{all:#?}"
    );
    assert_eq!(p.potions.wart_cover_walks, 1, "{all:#?}");
    assert_eq!(p.potions.wart_tunnels, 0, "{all:#?}");
}

/// Issue 85d: no brick floor in sight, the empty wart searches of a few ticks count once, so the
/// brewing waits and does not end in the tick of its first empty search (race 47309720210).
#[test]
fn empty_wart_searches_count_once_a_span() {
    let mut w = nether();
    w.stage_reached = Some(world::stage::Stage::Fortress);
    for _ in 0..64 {
        w.look_round();
    }
    let mut p = race_plan();
    p.ender.left = true;
    run(&mut w, &mut p, 5);
    let all = notes(&p);
    assert_eq!(p.potions.wart_none, 1, "{all:#?}");
    assert!(!p.potions.over, "{all:#?}");
}

/// Issue 85d: wart and rods held, no table and no planks: the brewing waits for a table instead
/// of ending; with one held it resumes, noted; with four planks it crafts one (race 47312724005,
/// dev-garden: 4 of 4 bots dug wart, then ended "no crafting table at hand or held").
#[test]
fn no_table_waits_then_resumes() {
    let wart_world = |extra: Option<(ItemKind, i32)>| {
        let mut w = nether_of(BlockKind::NetherBricks);
        w.stage_reached = Some(world::stage::Stage::Fortress);
        w.inventory.slots.insert(37, (ItemKind::NetherWart, 1));
        w.inventory.slots.insert(38, (ItemKind::BlazeRod, 9));
        w.inventory.slots.insert(39, (ItemKind::Blackstone, 33));
        if let Some(e) = extra {
            w.inventory.slots.insert(40, e);
        }
        for _ in 0..64 {
            w.look_round();
        }
        w
    };
    let mut w = wart_world(None);
    let mut p = race_plan();
    p.ender.left = true;
    run(&mut w, &mut p, 3);
    let all = notes(&p);
    assert!(
        all.iter().any(|n| n.contains("brewing waits for a table")),
        "{all:#?}"
    );
    assert!(p.potions.awaiting_table, "{all:#?}");
    assert!(!p.potions.over, "{all:#?}");

    // A plan as the waiting one, its explore over: the table comes on a later look.
    let waiting = p.potions.clone();
    let mut p = race_plan();
    p.ender.left = true;
    p.potions = waiting;
    w.inventory.slots.insert(40, (ItemKind::CraftingTable, 1));
    run(&mut w, &mut p, 3);
    let all = notes(&p);
    assert!(
        all.iter()
            .any(|n| n.contains("brewing resumes: a table held")),
        "{all:#?}"
    );
    assert!(!p.potions.awaiting_table, "{all:#?}");

    let mut w = wart_world(Some((ItemKind::WarpedPlanks, 4)));
    let mut p = race_plan();
    p.ender.left = true;
    run(&mut w, &mut p, 3);
    let all = notes(&p);
    assert!(
        all.iter()
            .any(|n| n.contains("craft a crafting table for a brewing stand")),
        "{all:#?}"
    );
}

/// Issue 85j (wall 25): wart, rods, the stand's stones and a table held, and no main slot free
/// (race 47498003106 b03): the largest filler stack is dropped for the stand's craft, noted,
/// never the stand's stones; with the drops spent, none.
#[test]
fn a_full_pack_drops_filler_before_the_stand() {
    let full_world = || {
        let mut w = nether_of(BlockKind::NetherBricks);
        w.stage_reached = Some(world::stage::Stage::Fortress);
        w.inventory.slots.insert(37, (ItemKind::NetherWart, 1));
        w.inventory.slots.insert(38, (ItemKind::BlazeRod, 9));
        w.inventory.slots.insert(39, (ItemKind::Blackstone, 60));
        w.inventory.slots.insert(40, (ItemKind::CraftingTable, 1));
        w.inventory.slots.insert(41, (ItemKind::SoulSand, 62));
        w.inventory.slots.insert(42, (ItemKind::Sand, 36));
        for s in 9..=44 {
            w.inventory.slots.entry(s).or_insert((ItemKind::Quartz, 1));
        }
        for _ in 0..64 {
            w.look_round();
        }
        w
    };
    let mut w = full_world();
    let mut p = race_plan();
    p.ender.left = true;
    run(&mut w, &mut p, 3);
    let all = notes(&p);
    assert!(
        all.iter()
            .any(|n| n.contains("brewing: a slot made, drop 62 SoulSand")),
        "{all:#?}"
    );
    assert!(
        !all.iter()
            .any(|n| n.contains("Blackstone") && n.contains("slot made")),
        "{all:#?}"
    );
    assert_eq!(p.potions.room_drops, 1, "{all:#?}");

    let mut w = full_world();
    let mut p = race_plan();
    p.ender.left = true;
    p.potions.room_drops = plan::brew::BREW_ROOM_DROPS;
    run(&mut w, &mut p, 3);
    let all = notes(&p);
    assert!(
        !all.iter().any(|n| n.contains("brewing: a slot made")),
        "{all:#?}"
    );
}

/// Issue 85j (wall 25): wart in sight and no main slot free (race 47506728655 b05: five wart
/// digs, every drop left at the feet): a filler stack is dropped before the wart walk.
#[test]
fn a_full_pack_drops_filler_before_the_wart() {
    let mut w = nether();
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos: (6, 64, 0),
        state: state(BlockKind::NetherWart),
    }));
    w.inventory.slots.insert(41, (ItemKind::SoulSand, 62));
    for s in 9..=44 {
        w.inventory.slots.entry(s).or_insert((ItemKind::Quartz, 1));
    }
    for _ in 0..64 {
        w.look_round();
    }
    let mut p = race_plan();
    run(&mut w, &mut p, 3);
    let all = notes(&p);
    assert!(
        all.iter()
            .any(|n| n.contains("brewing: a slot made, drop 62 SoulSand")),
        "{all:#?}"
    );
}

/// Issue 85j (wall 25): no sand, gravel or soul sand left and the pack full of bricks (race
/// 47516304883 b06: 320 nether bricks): a brick stack goes, never the stand's stones; with the
/// filler at the bridge reserve (`FILLER_KEEP`), none.
#[test]
fn a_full_pack_of_bricks_drops_one_over_the_reserve() {
    let full_with = |bricks: i32| {
        let mut w = nether();
        w.inventory
            .slots
            .insert(40, (ItemKind::CobbledDeepslate, 64));
        w.inventory
            .slots
            .insert(41, (ItemKind::NetherBricks, bricks));
        for s in 9..=44 {
            w.inventory.slots.entry(s).or_insert((ItemKind::Quartz, 1));
        }
        w
    };
    let w = full_with(64);
    assert_eq!(
        plan::brew::room_slot(&w),
        Some((41, ItemKind::NetherBricks, 64))
    );
    // 20 bricks the only filler: their drop would leave none, under the reserve, so they stay.
    let mut w = full_with(20);
    w.inventory.slots.insert(40, (ItemKind::Quartz, 1));
    assert_eq!(plan::brew::room_slot(&w), None);
}

/// Issue 85d: waiting for a table with a stem held, the brewing makes planks of it (the home
/// leg's warped stems are the Nether's wood), noted.
#[test]
fn a_stem_held_while_waiting_is_made_planks() {
    let mut w = nether_of(BlockKind::NetherBricks);
    w.stage_reached = Some(world::stage::Stage::Fortress);
    w.inventory.slots.insert(37, (ItemKind::NetherWart, 1));
    w.inventory.slots.insert(38, (ItemKind::BlazeRod, 9));
    w.inventory.slots.insert(39, (ItemKind::WarpedStem, 1));
    for _ in 0..64 {
        w.look_round();
    }
    let mut p = race_plan();
    p.ender.left = true;
    p.potions.awaiting_table = true;
    run(&mut w, &mut p, 3);
    let all = notes(&p);
    assert!(
        all.iter()
            .any(|n| n.contains("brewing: planks for a table")),
        "{all:#?}"
    );
}

/// The far-fortress shut-in of `no_walk_to_any_floor_tunnels_to_one`: brick floors seen, then
/// netherrack closed round the feet.
fn boxed_fortress() -> World {
    let mut w = nether_of(BlockKind::NetherBricks);
    w.stage_reached = Some(world::stage::Stage::Fortress);
    for _ in 0..64 {
        w.look_round();
    }
    for x in -2i32..=2 {
        for z in -2i32..=2 {
            for y in 64..=66 {
                let inside = x.abs() < 2 && z.abs() < 2 && y < 66;
                if !inside {
                    w.step(&Event::Packet(S2c::BlockUpdate {
                        pos: (x, y, z),
                        state: state(BlockKind::Netherrack),
                    }));
                }
            }
        }
    }
    w
}

/// Issue 85e: shut in with no pickaxe, blackstone and two logs held, the wart search makes a
/// stone pickaxe before it tunnels: planks first, noted, the floors kept for the tunnel after
/// (the far-fortress lineage holds 33 blackstone and digs by hand: potions.md wall 9).
#[test]
fn a_pickaxe_is_made_before_the_tunnel() {
    let mut w = boxed_fortress();
    w.inventory.slots.insert(37, (ItemKind::Blackstone, 33));
    w.inventory.slots.insert(38, (ItemKind::CrimsonStem, 2));
    let mut p = race_plan();
    run(&mut w, &mut p, 3);
    let all = notes(&p);
    assert!(
        all.iter()
            .any(|n| n.contains("wart search: a pickaxe before the tunnel")),
        "{all:#?}"
    );
    assert!(
        all.iter().any(|n| n.contains("wart pickaxe: planks")),
        "{all:#?}"
    );
    assert!(p.potions.wart_pick_wanted, "{all:#?}");
    assert!(!p.potions.wart_pick_floors.is_empty(), "{all:#?}");
    assert_eq!(p.potions.wart_tunnels, 0, "{all:#?}");
}

/// Issue 85e: blackstone held and no wood held or seen, the pickaxe is noted as wanting wood and
/// the tunnel goes on by hand.
#[test]
fn no_wood_for_the_pickaxe_tunnels_by_hand() {
    let mut w = boxed_fortress();
    w.inventory.slots.insert(37, (ItemKind::Blackstone, 33));
    let mut p = race_plan();
    run(&mut w, &mut p, 3);
    let all = notes(&p);
    assert!(
        all.iter().any(|n| n.contains("wart pickaxe: no wood")),
        "{all:#?}"
    );
    assert!(
        all.iter().any(|n| n.contains("wart search: tunnel to")),
        "{all:#?}"
    );
    assert_eq!(p.potions.wart_tunnels, 1, "{all:#?}");
}

/// Issue 85e: waiting for a table with no log or stem in sight, the brewing takes an explore leg
/// to look for a Nether forest, noted and counted (race 47338434465: the first real bot to hold
/// wart waited 19,000 ticks with no wood seen; potions.md wall 10).
#[test]
fn no_wood_in_sight_looks_for_a_nether_forest() {
    let mut w = nether_of(BlockKind::NetherBricks);
    w.stage_reached = Some(world::stage::Stage::Fortress);
    w.inventory.slots.insert(37, (ItemKind::NetherWart, 1));
    w.inventory.slots.insert(38, (ItemKind::BlazeRod, 9));
    for _ in 0..64 {
        w.look_round();
    }
    let mut p = race_plan();
    p.ender.left = true;
    p.potions.awaiting_table = true;
    run(&mut w, &mut p, 3);
    let all = notes(&p);
    assert!(
        all.iter()
            .any(|n| n.contains("brewing: a leg to look for Nether wood")),
        "{all:#?}"
    );
    assert_eq!(p.potions.table_forest_legs, 1, "{all:#?}");
    assert!(p.potions.forest_leg_at > 0, "{all:#?}");
}

/// Issue 85h: no wood leg before `forest_leg_at` (legs spaced a walk's patience apart; race
/// 47420246258's b02 took twelve in 360 ticks, each NoPath at once; potions.md wall 15).
#[test]
fn wood_legs_are_spaced() {
    let mut w = nether_of(BlockKind::NetherBricks);
    w.stage_reached = Some(world::stage::Stage::Fortress);
    w.inventory.slots.insert(37, (ItemKind::NetherWart, 1));
    w.inventory.slots.insert(38, (ItemKind::BlazeRod, 9));
    for _ in 0..64 {
        w.look_round();
    }
    let mut p = race_plan();
    p.ender.left = true;
    p.potions.awaiting_table = true;
    p.potions.forest_leg_at = 1_000;
    run(&mut w, &mut p, 3);
    assert_eq!(p.potions.table_forest_legs, 0, "{:#?}", notes(&p));
}

/// Issue 85h: the same wait by an awake spawner takes no wood leg; the hold is noted (race
/// 47397782430's b06 began a leg with a piglin shooting and died to piglin arrows; potions.md
/// wall 12).
#[test]
fn no_wood_leg_on_unsafe_ground() {
    let mut w = nether_of(BlockKind::NetherBricks);
    w.stage_reached = Some(world::stage::Stage::Fortress);
    w.inventory.slots.insert(37, (ItemKind::NetherWart, 1));
    w.inventory.slots.insert(38, (ItemKind::BlazeRod, 9));
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos: (6, 64, 0),
        state: state(BlockKind::Spawner),
    }));
    for _ in 0..64 {
        w.look_round();
    }
    assert!(plan::cover::unsafe_to_work(&w).is_some());
    let mut p = race_plan();
    p.ender.left = true;
    p.potions.awaiting_table = true;
    run(&mut w, &mut p, 3);
    let all = notes(&p);
    assert!(
        all.iter()
            .any(|n| n.contains("brewing: wood leg held: not safe")),
        "{all:#?}"
    );
    assert_eq!(p.potions.table_forest_legs, 0, "{all:#?}");
}

/// Issue 85g: a wart tunnel's floor reached starts the leg again (its cap was held off while it
/// tunnelled) and the search waits a look round before it walks anywhere (race 47389170492's
/// b07 came out 24 blocks from the garden, walked back east 76 blocks in that tick, and its
/// leg's cap ended the brewing 720 ticks later).
#[test]
fn a_tunnel_reached_starts_the_leg_again() {
    let mut w = nether_of(BlockKind::NetherBricks);
    w.stage_reached = Some(world::stage::Stage::Fortress);
    for _ in 0..64 {
        w.look_round();
    }
    let mut p = race_plan();
    p.ender.left = true;
    p.potions.started = Some(0);
    p.potions.wart_tunnel = Some((1, 63, 0));
    for t in 20_000..20_003 {
        w.ticks = t;
        w.session.server_ticks = t;
        p.step(&w);
    }
    let all = notes(&p);
    assert!(
        all.iter()
            .any(|n| n.contains("wart search: tunnelled to") && n.contains("the leg starts again")),
        "{all:#?}"
    );
    assert!(p.potions.started.is_some_and(|s| s >= 20_000), "{all:#?}");
    assert_eq!(p.potions.wart_walks, 0, "{all:#?}");
    assert!(!all.iter().any(|n| n.contains("brewing over")), "{all:#?}");
}
