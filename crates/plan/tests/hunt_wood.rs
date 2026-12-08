//! fx-ready (#167, docs/problems/ready-wood.md): the lava hunt goes down with the makings of its
//! pickaxes. Race 47668462141 lane 2's bots began the hunt's own stairs with one worn stone
//! pickaxe, sticks and no table (or a table and one stick), broke it on the way down and dug
//! deepslate by hand to the cap.
//!
//! On a hand-built world: stone to y 63, air from y 64, chunks -4 to 4; an oak log stands on the
//! stone at L (6, 64, 0), seen from the feet at (0.5, 64, 0.5). No lava anywhere, so no site.

use std::sync::Arc;

use data::{BlockKind, ItemKind};
use protocol::S2c;
use protocol::chunk::{Column, Paletted, Section};
use world::{Event, World};

const L: (i32, i32, i32) = (6, 64, 0);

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

fn world(log: bool) -> World {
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
    for x in -4..=4 {
        for z in -4..=4 {
            w.step(&Event::Packet(S2c::LevelChunkWithLight {
                x,
                z,
                column: Arc::clone(&col),
            }));
        }
    }
    if log {
        w.step(&Event::Packet(S2c::BlockUpdate {
            pos: L,
            state: state(BlockKind::OakLog),
        }));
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
    w.look_round();
    // The portal kit, a stone pickaxe with 40 uses left, nine sticks, a plank, stone: b00 of race
    // 47668462141 lane 2 as its hunt began (no table).
    w.inventory.slots.insert(36, (ItemKind::StonePickaxe, 1));
    w.inventory.wear.insert(
        36,
        protocol::slot::Wear {
            damage: Some(91),
            max_damage: Some(131),
        },
    );
    w.inventory.slots.insert(37, (ItemKind::WaterBucket, 1));
    w.inventory.slots.insert(38, (ItemKind::Bucket, 1));
    w.inventory.slots.insert(39, (ItemKind::FlintAndSteel, 1));
    w.inventory.slots.insert(40, (ItemKind::Cobblestone, 32));
    w.inventory.slots.insert(9, (ItemKind::Stick, 9));
    w.inventory.slots.insert(10, (ItemKind::OakPlanks, 1));
    w.held = 0;
    w
}

fn planner() -> plan::Plan {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let goals: plan::make::Goals = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let table = Arc::new(plan::make::Table::new(&goals).unwrap());
    plan::Plan::with_table(plan::Aim::Portal, table)
}

fn notes(p: &plan::Plan) -> Vec<String> {
    p.events_since(0)
        .iter()
        .map(|e| format!("{}: {} ({})", e.tick, e.what, e.why))
        .collect()
}

/// The budget the hunt counts: the worn pickaxe's 40 uses, and one stone pickaxe's 131 from the
/// nine sticks and a plank once a table's eight sticks' worth is kept back; with a table held,
/// five pickaxes' worth.
#[test]
fn the_budget_keeps_a_table_back() {
    let mut w = world(false);
    assert_eq!(plan::hunt_wood::hunt_dig_budget(&w), 40 + 131);
    w.inventory.slots.insert(11, (ItemKind::CraftingTable, 1));
    assert_eq!(plan::hunt_wood::hunt_dig_budget(&w), 40 + 5 * 131);
}

/// The fix: short of the hunt's digs with a log in sight, the planner walks to it before any
/// stairs down, and says so.
#[test]
fn short_of_digs_the_hunt_walks_to_wood_first() {
    let w = world(true);
    let mut p = planner();
    let _ = p.step(&w);
    let _ = p.step(&w);
    let all = notes(&p);
    assert!(
        all.iter()
            .any(|n| n.contains(&format!("lava hunt: wood walk to {L:?}"))),
        "{all:#?}"
    );
    assert!(
        !all.iter().any(|n| n.contains("own stairs down")),
        "{all:#?}"
    );
}

/// With the digs held (an iron pickaxe, a table and sticks), the hunt goes down as before, the
/// log left standing.
#[test]
fn with_the_digs_held_the_hunt_goes_down() {
    let mut w = world(true);
    w.inventory.slots.insert(41, (ItemKind::IronPickaxe, 1));
    w.inventory.slots.insert(11, (ItemKind::CraftingTable, 1));
    let mut p = planner();
    let _ = p.step(&w);
    let _ = p.step(&w);
    let all = notes(&p);
    assert!(
        !all.iter().any(|n| n.contains("lava hunt: wood")),
        "{all:#?}"
    );
}

/// With no log in sight, nothing changes: the hunt goes down and no wood note is written.
#[test]
fn with_no_wood_in_sight_the_hunt_goes_down() {
    let w = world(false);
    let mut p = planner();
    let _ = p.step(&w);
    let _ = p.step(&w);
    let all = notes(&p);
    assert!(
        !all.iter().any(|n| n.contains("lava hunt: wood")),
        "{all:#?}"
    );
}

/// A table left placed (the bow kit's, race 47726293155's rs-l01-b02) is taken back before any
/// log: with none held, the planner walks to the remembered table at T first.
#[test]
fn a_table_left_placed_is_taken_back_first() {
    const T: (i32, i32, i32) = (-5, 64, 0);
    let mut w = world(true);
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos: T,
        state: state(BlockKind::CraftingTable),
    }));
    w.look_round();
    let mut p = planner();
    let _ = p.step(&w);
    let _ = p.step(&w);
    let all = notes(&p);
    assert!(
        all.iter()
            .any(|n| n.contains(&format!("lava hunt: table walk to {T:?}"))),
        "{all:#?}"
    );
    assert!(
        !all.iter().any(|n| n.contains("lava hunt: wood walk")),
        "{all:#?}"
    );
}

/// The kit with no pickaxe and the makings of none: one stick, stone, no plank or log (race
/// 47819125662's rs-l02-b09 at the lava sea, its last stone pickaxe broken in the hunt's tunnel).
fn dry(w: &mut World) {
    w.inventory.slots.remove(&36);
    w.inventory.wear.remove(&36);
    w.inventory.slots.insert(9, (ItemKind::Stick, 1));
    w.inventory.slots.remove(&10);
}

/// The fix (docs/problems/ready-wood.md wall 2): dry under the sky with a log in sight, the hunt
/// says so and goes for the wood, never down its own stairs by hand.
#[test]
fn a_dry_hunt_goes_for_wood_not_down() {
    let mut w = world(true);
    dry(&mut w);
    let mut p = planner();
    let _ = p.step(&w);
    let _ = p.step(&w);
    let all = notes(&p);
    assert!(
        all.iter().any(|n| n.contains("lava hunt: dry (")),
        "{all:#?}"
    );
    assert!(
        !all.iter()
            .any(|n| n.contains("own stairs down") || n.contains("tunnel")),
        "{all:#?}"
    );
    assert_eq!(p.reserve.hunt_dry_count, 1);
}

/// Dry under rock at the end of a corridor the hunt cut (feet (0, 40, 0), air to (0, 40, 12)),
/// with its own stairs begun at the corridor's far end: a walk back there, noted, no dig.
#[test]
fn a_dry_hunt_under_rock_walks_back_up_its_own_stairs() {
    const TOP: (i32, i32, i32) = (0, 40, 12);
    let mut w = world(false);
    dry(&mut w);
    for z in 0..=12 {
        for y in 40..=41 {
            w.step(&Event::Packet(S2c::BlockUpdate {
                pos: (0, y, z),
                state: state(BlockKind::Air),
            }));
        }
    }
    let pos = [0.5, 40.0, 0.5];
    w.body = Some(physics::Body {
        pos,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(pos);
    w.look_round();
    let mut p = planner();
    p.reserve.own_top = Some(TOP);
    let _ = p.step(&w);
    let _ = p.step(&w);
    let all = notes(&p);
    assert!(
        all.iter().any(|n| n.contains(&format!(
            "lava hunt: dry: back up the own stairs to {TOP:?}"
        ))),
        "{all:#?}"
    );
    assert!(
        !all.iter()
            .any(|n| n.contains("own stairs down") || n.contains("tunnel")),
        "{all:#?}"
    );
}

/// With a pickaxe held the hunt is never dry.
#[test]
fn with_a_pickaxe_the_hunt_is_not_dry() {
    let w = world(false);
    let mut p = planner();
    let _ = p.step(&w);
    let _ = p.step(&w);
    let all = notes(&p);
    assert!(
        !all.iter().any(|n| n.contains("lava hunt: dry")),
        "{all:#?}"
    );
}

/// The world with the feet in a pocket under rock at (0, 40, 0), no sticks or planks: the worn
/// stone pickaxe's 40 uses are all the digs held.
fn pocket() -> World {
    let mut w = world(false);
    w.inventory.slots.remove(&9);
    w.inventory.slots.remove(&10);
    for y in 40..=41 {
        w.step(&Event::Packet(S2c::BlockUpdate {
            pos: (0, y, 0),
            state: state(BlockKind::Air),
        }));
    }
    let pos = [0.5, 40.0, 0.5];
    w.body = Some(physics::Body {
        pos,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(pos);
    w.look_round();
    w
}

/// The climb reserve (ready-wood.md wall 3): 40 uses at y 40 are fewer than the 72 a climb to
/// y 64 costs, and no pickaxe is makeable: the hunt's dig is held and the wood choice taken,
/// noted, while the pickaxe still cuts the way up.
#[test]
fn short_of_the_climb_the_bot_climbs_out_for_wood() {
    let w = pocket();
    let mut p = planner();
    let _ = p.step(&w);
    let _ = p.step(&w);
    let all = notes(&p);
    assert!(
        all.iter()
            .any(|n| n.contains("tool reserve: climb out for wood (40 pickaxe uses left")),
        "{all:#?}"
    );
    // The hunt notes its own stairs as it chooses them; the gate then takes the climb instead.
    let held = all
        .iter()
        .position(|n| n.contains("tool reserve: climb out for wood"));
    let up = all
        .iter()
        .position(|n| n.contains("stairs up toward the surface"));
    assert!(held.zip(up).is_some_and(|(h, u)| u > h), "{all:#?}");
    assert_eq!(p.reserve.climbs, 1);
}

/// Out under the sky mid-climb, still short with no makings (race 47932816346's rs-l01-b02 at
/// y 64 with 71 uses): the hunt's stairs down stay held, the hold noted once, the climb kept.
#[test]
fn out_under_the_sky_short_the_climb_is_held_on() {
    let mut w = world(false);
    w.inventory.slots.remove(&9);
    w.inventory.slots.remove(&10);
    let mut p = planner();
    p.reserve.climbing = true;
    p.reserve.climbs = 1;
    p.reserve.climb_low = 40;
    let _ = p.step(&w);
    let _ = p.step(&w);
    let all = notes(&p);
    assert!(
        all.iter()
            .any(|n| n.contains("tool reserve: climb out held under the sky")),
        "{all:#?}"
    );
    assert!(
        !all.iter().any(|n| n.contains("climb out ended")),
        "{all:#?}"
    );
    assert!(p.reserve.climbing);
    assert_eq!(p.reserve.climb_sky_holds, 1);
}

/// A pickaxe come to hand (an iron one picked up) ends the climb, noted.
#[test]
fn a_pickaxe_come_to_hand_ends_the_climb() {
    let mut w = world(false);
    w.inventory.slots.remove(&9);
    w.inventory.slots.remove(&10);
    w.inventory.slots.insert(41, (ItemKind::IronPickaxe, 1));
    let mut p = planner();
    p.reserve.climbing = true;
    p.reserve.climbs = 1;
    p.reserve.climb_low = 40;
    let _ = p.step(&w);
    let all = notes(&p);
    assert!(
        all.iter()
            .any(|n| n.contains("climb out ended (at (0, 64, 0): a pickaxe come to hand")),
        "{all:#?}"
    );
    assert!(!p.reserve.climbing);
}

/// With the uses for the climb (an iron pickaxe's 250 more) the reserve holds nothing back.
#[test]
fn with_the_uses_for_the_climb_nothing_is_held() {
    let mut w = pocket();
    w.inventory.slots.insert(41, (ItemKind::IronPickaxe, 1));
    let mut p = planner();
    let _ = p.step(&w);
    let _ = p.step(&w);
    let all = notes(&p);
    assert!(
        !all.iter().any(|n| n.contains("tool reserve: climb")),
        "{all:#?}"
    );
}
