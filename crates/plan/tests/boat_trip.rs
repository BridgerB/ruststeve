//! Issue 73b: `Task::Boat`'s pieces (`plan::boat_trip`) on hand-built worlds: a crossing is found
//! only with land seen on both sides, the boat is placed a tick after the look, boarded once
//! placed, paddled toward the far shore and left when the hull is aground there; with no boat
//! held the trip never starts.

use std::sync::Arc;

use data::{BlockKind, EntityKind, ItemKind};
use plan::boat_trip::{
    Crossing, End, Phase, Trip, boat_held, crossing, crossing_wide, open_crossing, open_far,
    place_cell, place_cell_wide,
};
use plan::path::Cell;
use protocol::S2c;
use protocol::chunk::{Column, Paletted, Section};
use world::{Act, Event, World};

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

fn set(w: &mut World, c: Cell, k: BlockKind) {
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos: c,
        state: state(k),
    }));
}

/// Stone to y 79, air over it, chunks -3..=3 loaded; a lake one block deep at y 79 from x 4 to
/// x 20 across z -3..=3; the bot on the west shore at (0, 80, 0).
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
    for x in 4..=20 {
        for z in -3..=3 {
            set(&mut w, (x, 79, z), BlockKind::Water);
        }
    }
    w.player.health = Some(20.0);
    w.player.food = Some(20);
    stand_at(&mut w, [0.5, 80.0, 0.5]);
    w
}

fn stand_at(w: &mut World, pos: [f64; 3]) {
    w.body = Some(physics::Body {
        pos,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(pos);
}

#[test]
fn a_crossing_needs_land_seen_on_both_sides() {
    let w = lake();
    assert_eq!(
        crossing(&w, (0, 80, 0), 0.0, 64),
        Some(Crossing {
            shore: (3, 80, 0),
            water: (4, 79, 0),
            far: (21, 80, 0),
        })
    );
    // The far shore beyond the look: no crossing.
    assert_eq!(crossing(&w, (0, 80, 0), 0.0, 18), None);
    // Standing in the water: no shore to put a boat in from.
    assert_eq!(crossing(&w, (6, 80, 0), 0.0, 64), None);
}

#[test]
fn no_boat_held_is_no_trip() {
    let mut w = lake();
    assert_eq!(boat_held(&w), None);
    let mut t = Trip::new((0, 80, 0), (4, 79, 0), (21, 80, 0), 0);
    t.phase = Phase::Place {
        tries: 0,
        used: None,
        aimed: None,
    };
    stand_at(&mut w, [3.5, 80.0, 0.5]);
    let (_, status) = t.step(&w, 1);
    assert_ne!(status, plan::walk::TaskStatus::Running);
    assert_eq!(t.end, Some(End::NoStart));
    let (_, said) = t.take_out();
    assert!(
        said.iter().any(|(s, _)| s.contains("trip ended")),
        "{said:?}"
    );
}

#[test]
fn placed_a_tick_after_the_look_then_boarded_then_paddled_east() {
    let mut w = lake();
    w.inventory.slots.insert(36, (ItemKind::OakBoat, 1));
    w.held = 0;
    assert_eq!(boat_held(&w), Some(ItemKind::OakBoat));
    stand_at(&mut w, [3.5, 80.0, 0.5]);
    let mut t = Trip::new((3, 80, 0), (4, 79, 0), (21, 80, 0), 0);
    t.phase = Phase::Place {
        tries: 0,
        used: None,
        aimed: None,
    };
    // The look first, no use.
    let (c, _) = t.step(&w, 10);
    assert!(c.pitch.is_some_and(|p| p > 10.0), "{c:?}");
    assert!(t.take_out().0.is_empty());
    // The use on the next tick.
    let _ = t.step(&w, 11);
    let (acts, said) = t.take_out();
    assert_eq!(acts, vec![Act::UseItem]);
    assert!(
        said.iter().any(|(s, _)| s.starts_with("boat: use 1")),
        "{said:?}"
    );
    // The server's boat appears on the water: boarded by an interact.
    w.step(&Event::Packet(S2c::AddEntity {
        id: 50,
        uuid: [0; 16],
        kind: EntityKind::OakBoat.id(),
        x: 4.5,
        y: 79.9,
        z: 0.5,
        velocity: [0.0; 3],
    }));
    let _ = t.step(&w, 12);
    assert!(
        matches!(t.phase, Phase::Board { boat: 50, .. }),
        "{:?}",
        t.phase
    );
    let _ = t.step(&w, 13);
    assert_eq!(t.take_out().0, vec![Act::Interact { entity: 50 }]);
    // Seated in a hull facing east as placed (the boat takes the placer's yaw): paddled east
    // (yaw -90), forward held, no turn.
    w.player.yaw = -90.0;
    w.step(&Event::Packet(S2c::SetPassengers {
        vehicle: 50,
        passengers: vec![1],
    }));
    assert!(w.riding.is_some(), "the world rides the boat");
    let _ = t.step(&w, 14);
    assert_eq!(t.phase, Phase::Paddle { aground: 0 });
    let (c, _) = t.step(&w, 15);
    assert!(c.forward && !c.left && !c.right, "{c:?}");
    assert!((c.yaw + 90.0).abs() < 5.0, "{c:?}");
}

#[test]
fn a_boat_is_made_from_wood_and_refused_with_none() {
    let mut w = lake();
    // No boat and no wood: nothing to make one from.
    assert!(plan::boat_trip::boat_recipe(&w).is_none());
    // A log: planks first, in the 2x2 grid.
    w.inventory.slots.insert(36, (ItemKind::OakLog, 2));
    let (r, table) = plan::boat_trip::boat_recipe(&w).expect("planks from the log");
    assert_eq!((r.result, table), (ItemKind::OakPlanks, false));
    // Five planks of one wood: the boat, at a table.
    w.inventory.slots.insert(37, (ItemKind::OakPlanks, 5));
    let (r, table) = plan::boat_trip::boat_recipe(&w).expect("the boat from the planks");
    assert_eq!((r.result, table), (ItemKind::OakBoat, true));
}

#[test]
fn the_boat_goes_where_its_hull_is_clear_of_the_bank() {
    // Issue 73: the lake's water is level with the stone bank at y 79, so a hull on the first
    // water cell (4, 79, 0) would stand 0.19 into the bank's block, and `BoatItem.use` refuses
    // it. The next cell east is clear; within reach of the eye at the shore, it is taken.
    let mut w = lake();
    stand_at(&mut w, [3.5, 80.0, 0.5]);
    assert!(!plan::boat_trip::hull_clear(&w, (4, 79, 0)));
    assert!(plan::boat_trip::hull_clear(&w, (5, 79, 0)));
    let eye = [3.5, 80.0 + physics::EYE_HEIGHT, 0.5];
    assert_eq!(
        plan::boat_trip::place_cell(&w, (4, 79, 0), (21, 80, 0), eye),
        (5, 79, 0)
    );
    // Out of reach of every clear cell (the eye far back): the first water cell, as before.
    let back = [-3.5, 80.0 + physics::EYE_HEIGHT, 0.5];
    assert_eq!(
        plan::boat_trip::place_cell(&w, (4, 79, 0), (21, 80, 0), back),
        (4, 79, 0)
    );
}

#[test]
fn open_water_is_a_start_with_no_far_shore_and_goes_on_to_land() {
    // The lake has a far shore: the plain crossing's case, no open start.
    let lake = lake();
    assert_eq!(open_crossing(&lake, (0, 80, 0), 0.0, 128, 8), None);
    assert_eq!(
        open_far(&lake, (10, 79, 0), 0.0, 128),
        Some(((21, 80, 0), true))
    );
    // A sea: water to the edge of what is loaded (x 63).
    let mut sea = lake;
    for x in 21..=63 {
        for z in -3..=3 {
            set(&mut sea, (x, 79, z), BlockKind::Water);
        }
    }
    assert_eq!(
        open_crossing(&sea, (0, 80, 0), 0.0, 128, 8),
        Some(Crossing {
            shore: (3, 80, 0),
            water: (4, 79, 0),
            far: (63, 79, 0),
        })
    );
    // Too narrow a run seen is no ocean.
    assert_eq!(open_crossing(&sea, (0, 80, 0), 0.0, 128, 100), None);
    // Afloat: the last water seen, then land once it is in sight.
    assert_eq!(
        open_far(&sea, (10, 79, 0), 0.0, 128),
        Some(((63, 79, 0), false))
    );
    set(&mut sea, (50, 79, 0), BlockKind::Stone);
    assert_eq!(
        open_far(&sea, (10, 79, 0), 0.0, 128),
        Some(((50, 80, 0), true))
    );
    // An open trip carries its aim.
    let t = Trip::new_open(
        (3, 80, 0),
        (4, 79, 0),
        (63, 79, 0),
        [500.5, 0.5],
        0.0,
        2000.0,
        0,
    );
    assert_eq!(t.open.map(|o| o.left), Some(2000.0));
    assert_eq!(Trip::new((3, 80, 0), (4, 79, 0), (21, 80, 0), 0).open, None);
}

#[test]
fn a_bank_along_the_bearing_still_finds_a_clear_hull() {
    // The far point lies along the bank: every cell on the line touches it.
    let w = lake();
    let eye = [3.5, 81.62, 0.5];
    assert_eq!(place_cell(&w, (4, 79, 0), (4, 79, 3), eye), (4, 79, 0));
    assert_eq!(place_cell_wide(&w, (4, 79, 0), (4, 79, 3), eye), (5, 79, 0));
    // Across the lake the line itself has one: the same answer either way.
    assert_eq!(
        place_cell_wide(&w, (4, 79, 0), (21, 80, 0), eye),
        place_cell(&w, (4, 79, 0), (21, 80, 0), eye)
    );
}

/// Water narrower than the least width is no crossing: the look goes on past it (config/goals.toml
/// [boats] cross_min; race 50423846116: 30 trips and more over one cell of water with the ocean
/// beyond). 0 takes any width; the switch ships at 0.
#[test]
fn narrow_water_is_no_crossing() {
    let mut w = lake();
    // An inlet one block wide at x 2, land again at x 3, then the lake from x 4 to x 20.
    for z in -3..=3 {
        set(&mut w, (2, 79, z), BlockKind::Water);
    }
    let first = Some(Crossing {
        shore: (1, 80, 0),
        water: (2, 79, 0),
        far: (3, 80, 0),
    });
    assert_eq!(crossing(&w, (0, 80, 0), 0.0, 64), first);
    assert_eq!(crossing_wide(&w, (0, 80, 0), 0.0, 64, 0), first);
    // At 8 the inlet is passed and the lake (17 wide) is the crossing.
    assert_eq!(
        crossing_wide(&w, (0, 80, 0), 0.0, 64, 8),
        Some(Crossing {
            shore: (3, 80, 0),
            water: (4, 79, 0),
            far: (21, 80, 0),
        })
    );
    // Wider than any water seen: none.
    assert_eq!(crossing_wide(&w, (0, 80, 0), 0.0, 64, 32), None);
    assert_eq!(plan::boat_leg::BoatRules::default().cross_min, 0);
}
