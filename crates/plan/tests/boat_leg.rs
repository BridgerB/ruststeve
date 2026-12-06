//! Issue 73c: the boat gate (`plan::boat_leg`) on a hand-built world. A walk across a lake too
//! wide to go round swims a long run; with a boat held the gate turns the task into a boat trip
//! over that run, with none and a pickaxe and wood held it makes one, with no wood or the switch
//! off it leaves the walk as it was.

use std::sync::Arc;

use data::{BlockKind, ItemKind};
use plan::path::{Cell, Goal};
use plan::walk::{Arrive, Walk};
use plan::{Aim, Plan, Task};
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

fn table(enabled: bool) -> Arc<plan::make::Table> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let mut goals: plan::make::Goals =
        toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    goals.boats.enabled = enabled;
    Arc::new(plan::make::Table::new(&goals).unwrap())
}

/// Stone to y 79, air over it, chunks -3..=3 loaded (x and z -48..=63); a lake two deep (y 78
/// and 79) from x 4 to x 40 across every loaded z, so no way goes round it; the bot on the west
/// shore at (0, 80, 0).
fn lake() -> World {
    let mut sections = vec![section(BlockKind::Stone); 5];
    sections.extend(std::iter::repeat_n(section(BlockKind::Air), 11));
    let col = Arc::new(Column { min_y: 0, sections });
    let mut w = World::new();
    w.step(&Event::Packet(S2c::Login {
        entity_id: 1,
        view_distance: 8,
        simulation_distance: 3,
        dimension_type: 0,
        dimension: plan::home::OVERWORLD.to_owned(),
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
    for x in 4..=40 {
        for z in -48..=63 {
            for y in [78, 79] {
                w.step(&Event::Packet(S2c::BlockUpdate {
                    pos: (x, y, z),
                    state: state(BlockKind::Water),
                }));
            }
        }
    }
    w.player.health = Some(20.0);
    w.player.food = Some(20);
    let pos = [0.5, 80.0, 0.5];
    w.body = Some(physics::Body {
        pos,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(pos);
    w
}

/// An explore leg to the far side, routed.
fn across(w: &World) -> Walk {
    let target: Cell = (46, 80, 0);
    let mut walk = Walk::new(
        target,
        Goal::Near {
            pos: target,
            range: 1.0,
        },
        Arrive::Goal,
        0,
    );
    assert!(walk.route_now(w, 0), "a route across the lake");
    walk
}

#[test]
fn the_route_swims_the_lake_in_one_run() {
    let w = lake();
    let (shore, water, far, swum) = across(&w).swim_run(&w).expect("a swim run");
    assert!(swum >= 30, "swum {swum}");
    assert!(
        shore.0 <= 4 && water.0 >= 3 && water.0 <= 5,
        "{shore:?} {water:?}"
    );
    assert!(far.0 >= 39, "far {far:?}");
}

#[test]
fn a_boat_held_takes_the_route_by_boat() {
    let mut w = lake();
    w.inventory.slots.insert(36, (ItemKind::OakBoat, 1));
    let mut p = Plan::with_table(Aim::Race, table(true));
    let t = p.boat_gate(&w, Task::Explore(across(&w)), 0);
    let Task::Boat(trip) = t else {
        panic!("a boat trip, got {}", t.name());
    };
    assert!(trip.far.0 >= 39);
    assert_eq!(p.boats.legs, 1);
    assert!(p.events.iter().any(|e| e.what.starts_with("boat leg 1:")));
}

#[test]
fn no_boat_and_wood_and_a_pickaxe_makes_one() {
    let mut w = lake();
    w.inventory.slots.insert(36, (ItemKind::StonePickaxe, 1));
    w.inventory.slots.insert(37, (ItemKind::OakLog, 4));
    let mut p = Plan::with_table(Aim::Race, table(true));
    let t = p.boat_gate(&w, Task::Explore(across(&w)), 0);
    assert!(matches!(t, Task::Craft(_)), "a craft, got {}", t.name());
    assert_eq!(p.boats.crafts, 1);
    assert!(p.events.iter().any(|e| e.what.starts_with("boat craft 1:")));
}

#[test]
fn no_boat_and_no_wood_or_the_switch_off_keeps_the_walk() {
    let mut w = lake();
    let mut p = Plan::with_table(Aim::Race, table(true));
    let t = p.boat_gate(&w, Task::Explore(across(&w)), 0);
    assert!(matches!(t, Task::Explore(_)), "got {}", t.name());
    w.inventory.slots.insert(36, (ItemKind::OakBoat, 1));
    let mut off = Plan::with_table(Aim::Race, table(false));
    let t = off.boat_gate(&w, Task::Explore(across(&w)), 0);
    assert!(matches!(t, Task::Explore(_)), "got {}", t.name());
    assert_eq!(off.boats.legs, 0);
}

#[test]
fn before_a_pickaxe_only_spare_wood_makes_a_boat() {
    // Approach 2: most long swims come between the first log and the first pickaxe. Wood for the
    // first tools only (3 logs, 12 planks, no table: 9 for the tools leaves 3): the walk is kept.
    let mut w = lake();
    w.inventory.slots.insert(37, (ItemKind::OakLog, 3));
    let mut p = Plan::with_table(Aim::Race, table(true));
    let t = p.boat_gate(&w, Task::Explore(across(&w)), 0);
    assert!(matches!(t, Task::Explore(_)), "got {}", t.name());
    assert_eq!(p.boats.crafts, 0);
    // A table held and 3 logs: 5 for the tools leaves 7, a boat's 5: made.
    w.inventory.slots.insert(38, (ItemKind::CraftingTable, 1));
    let t = p.boat_gate(&w, Task::Explore(across(&w)), 0);
    assert!(matches!(t, Task::Craft(_)), "a craft, got {}", t.name());
    assert!(
        p.events
            .iter()
            .any(|e| e.what.starts_with("boat craft 1:") && e.why.contains("no pickaxe")),
        "{:?}",
        p.events.iter().map(|e| &e.why).collect::<Vec<_>>()
    );
}

#[test]
fn a_table_out_of_reach_is_not_crafted_at() {
    // Race 47540819804 (jungle): the boat's craft went to a remembered table 33 blocks off and
    // failed "Unopened". Planks for the boat and a table held, a table 30 blocks back: the held
    // one is placed.
    let mut w = lake();
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos: (-30, 80, 0),
        state: state(BlockKind::CraftingTable),
    }));
    w.inventory.slots.insert(37, (ItemKind::OakPlanks, 20));
    w.inventory.slots.insert(38, (ItemKind::CraftingTable, 1));
    let mut p = Plan::with_table(Aim::Race, table(true));
    let t = p.boat_gate(&w, Task::Explore(across(&w)), 0);
    assert!(matches!(t, Task::Place(_)), "a place, got {}", t.name());
    assert!(
        p.events
            .iter()
            .any(|e| e.what.starts_with("boat craft 1: a table placed")),
        "{:?}",
        p.events.iter().map(|e| &e.what).collect::<Vec<_>>()
    );
}

#[test]
fn a_boat_craft_chain_begun_is_finished_ahead_of_the_next_task() {
    // Race 47553752517 (near-wreck): the table placed for the boat was dug again ("take the
    // table along") before the next choice crafted at it. Once begun, the chain's next step comes
    // ahead of whatever is chosen, walk or none.
    let mut w = lake();
    w.inventory.slots.insert(37, (ItemKind::OakPlanks, 20));
    w.inventory.slots.insert(38, (ItemKind::CraftingTable, 1));
    let mut p = Plan::with_table(Aim::Race, table(true));
    let t = p.boat_gate(&w, Task::Explore(across(&w)), 0);
    assert!(matches!(t, Task::Place(_)), "got {}", t.name());
    assert!(p.boats.pending);
    // Placed: the table stands beside the bot, none held.
    w.inventory.slots.remove(&38);
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos: (1, 80, 1),
        state: state(BlockKind::CraftingTable),
    }));
    let t = p.boat_gate(&w, Task::Idle, 20);
    assert!(
        matches!(t, Task::Craft(_)),
        "the boat at the table, got {}",
        t.name()
    );
    // The boat held: the chain is over and the chosen task goes on.
    w.inventory.slots.insert(39, (ItemKind::OakBoat, 1));
    let t = p.boat_gate(&w, Task::Idle, 40);
    assert!(matches!(t, Task::Idle), "got {}", t.name());
    assert!(!p.boats.pending);
}
