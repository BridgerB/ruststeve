//! Issue 172 (docs/problems/water-escape.md): the water escape stepped with the physics on a
//! hand-built world, the shapes read from race 47626280828's stuck snapshots.

use std::sync::Arc;

use data::BlockKind;
use plan::escape::{Escape, TrapKind, dry_land};
use protocol::S2c;
use protocol::chunk::{Column, Paletted, Section};
use world::{Event, World};

fn state(k: BlockKind) -> u32 {
    k.info().map(|i| i.default_state).unwrap_or(0)
}

/// Water at `level` (0 a source, 1-7 flowing): the block's states run with its level.
fn water(level: u32) -> u32 {
    BlockKind::Water.info().map(|i| i.first_state).unwrap_or(0) + level
}

fn section(k: BlockKind) -> Section {
    Section {
        block_count: if k == BlockKind::Air { 0 } else { 4096 },
        fluid_count: 0,
        blocks: Paletted::Single(state(k)),
        biomes: Paletted::Single(0),
    }
}

/// Stone to y 63, air over it, chunk columns -1 to 2 each way; the feet at `pos`.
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
    w
}

fn set(w: &mut World, pos: (i32, i32, i32), state: u32) {
    w.step(&Event::Packet(S2c::BlockUpdate { pos, state }));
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

/// Race 47626280828 lane 5 bot 2 (jungle, its stuck snapshot): flowing water at level 3 a cell
/// deep at (-9, 11, 106), two cells of air over it, the bank a cell up one west. Issue 71 let jump
/// go pressing into the bank off the ground, so the feet stayed on the floor, 0.4 under the
/// lift's height, for 24,000 ticks. Here x 8 is the channel and x 7 the bank.
#[test]
fn flowing_water_a_cell_deep_is_risen_out_of_onto_the_bank() {
    let mut w = world([8.5, 60.0, 8.5]);
    for z in 6..=10 {
        set(&mut w, (8, 60, z), water(3));
        for y in 61..=62 {
            set(&mut w, (8, y, z), state(BlockKind::Air));
            set(&mut w, (7, y, z), state(BlockKind::Air));
        }
    }
    let mut e = Escape::new(TrapKind::Water, &w, 0);
    let out = (0..1200u64).find(|t| {
        let (c, _) = e.step(&w, *t);
        move_body(&mut w, &c);
        let body = w.body.unwrap_or_default();
        dry_land(&w, &body)
    });
    let body = w.body.unwrap_or_default();
    assert!(
        out.is_some(),
        "still in the water at {:?}: {}",
        body.pos,
        e.report()
    );
    assert!(body.pos[0] < 8.0, "not on the bank at {:?}", body.pos);
    assert!(e.rises > 0, "the rise never fired: {}", e.report());
    assert!(
        e.notes
            .iter()
            .any(|(what, _)| what == "escape: swim up to the lift's height"),
        "{:?}",
        e.notes
    );
}

/// Ready-escape wall 1 (docs/problems/ready-escape.md): race 47778094173's rs-l07-b05 was shut in a
/// pocket under a lake at (-489, 56, 419), and the bank search took the lake's floor of seagrass
/// (no collision, so classed clear) for dry banks 2 to 3 over its water: each refused, the next
/// taken, for 22,500 ticks. Here the pocket is (8, 60, 8) and a kelp column (no collision in
/// either cell, as tall seagrass) stands at (10, 61, 8) on stone, the only "standable" cell in
/// the bank's reach.
#[test]
fn seagrass_under_water_is_no_bank() {
    let mut w = world([8.5, 60.0, 8.5]);
    set(&mut w, (8, 60, 8), water(0));
    set(&mut w, (8, 61, 8), state(BlockKind::Air));
    set(&mut w, (10, 61, 8), state(BlockKind::KelpPlant));
    set(&mut w, (10, 62, 8), state(BlockKind::Kelp));
    let mut e = Escape::new(TrapKind::Water, &w, 0);
    let _ = e.step(&w, 0);
    assert_ne!(e.target, Some((10, 61, 8)), "{}", e.report());
    assert_eq!(e.plant_banks, 1, "{}", e.report());
    assert!(
        e.notes
            .iter()
            .any(|(what, _)| what == "escape: seagrass is no bank"),
        "{:?}",
        e.notes
    );
}

/// Issue 172 (race 48188180475, 8 of 8 lanes from rs-l00-b00's prewall snapshot): the bot cut up
/// through a river's sand bed, fallen sand filled its feet cell at (191, 52, 36), its own seal of
/// cobblestone shut the cell over its head, and cobblestone stood beside its feet under the
/// river's water column. No bank, notch or swim to air: it trod in place 3,000 ticks to the cap.
/// Here the feet are (8, 52, 8) in sand, the lid (8, 54, 8) with water over it, the door
/// (9, 52, 8) (dirt here: the test holds no pickaxe) under water up to y 63, air over that.
#[test]
fn boxed_under_a_river_digs_a_door_into_its_column_and_swims_up() {
    let mut w = world([8.5, 52.0, 8.5]);
    set(&mut w, (8, 52, 8), state(BlockKind::Sand));
    set(&mut w, (8, 53, 8), water(0));
    set(&mut w, (8, 54, 8), state(BlockKind::Cobblestone));
    set(&mut w, (9, 52, 8), state(BlockKind::Dirt));
    for y in 53..=63 {
        set(&mut w, (9, y, 8), water(0));
    }
    for y in 55..=63 {
        set(&mut w, (8, y, 8), water(0));
    }
    let mut e = Escape::new(TrapKind::Water, &w, 0);
    let out = (0..2400u64).find(|t| {
        let (c, act) = e.step(&w, *t);
        if let Some(world::Act::Dig {
            step: world::DigStep::Finish,
            pos,
            ..
        }) = act
        {
            set(&mut w, (pos.x, pos.y, pos.z), water(0));
        }
        move_body(&mut w, &c);
        w.body.is_some_and(|b| b.pos[1] > 62.5)
    });
    let body = w.body.unwrap_or_default();
    assert!(
        out.is_some(),
        "still boxed at {:?}: {}",
        body.pos,
        e.report()
    );
    assert_eq!(e.water_doors, 1, "{}", e.report());
    assert!(
        e.notes
            .iter()
            .any(|(what, _)| what == "escape: water door dug at (9, 52, 8)"),
        "{:?}",
        e.notes
    );
}

/// Issue 186 (race 48815558272 lane 4 bot 9, `why` at 30000): afloat in a flooded shaft of its
/// own stairs under a sea, a lid two over the feet, rock all round, no bank, notch or water
/// door: it trod in place 21,000 ticks. Here the shaft is (8, 50 to 51, 8) with the water coming
/// in from the north, the sea a layer at y 53 (no notch under it), dirt east of the feet (the
/// test holds no pickaxe). The escape burrows east two cells, walks in and shuts the door with
/// two of its blocks; the water left in the far cell drains and the body is on dry land.
#[test]
fn a_flooded_shaft_with_nowhere_to_swim_is_burrowed_out_of_and_shut() {
    let mut w = world([8.5, 50.2, 8.5]);
    for y in 50..=51 {
        set(&mut w, (8, y, 8), water(0));
        set(&mut w, (8, y, 7), water(0));
        set(&mut w, (9, y, 8), state(BlockKind::Dirt));
        set(&mut w, (10, y, 8), state(BlockKind::Dirt));
    }
    for x in 4..=12 {
        for z in 4..=12 {
            set(&mut w, (x, 53, z), water(0));
        }
    }
    w.inventory
        .slots
        .insert(36, (data::ItemKind::Cobblestone, 10));
    let shut = |e: &Escape| {
        e.notes
            .iter()
            .any(|(what, _)| what == "escape: burrow shut at (9, 50, 8)")
    };
    let mut e = Escape::new(TrapKind::Water, &w, 0);
    let done = (0..6000u64).find(|t| {
        let (c, act) = e.step(&w, *t);
        match act {
            Some(world::Act::Dig {
                step: world::DigStep::Finish,
                pos,
                ..
            }) => {
                // The shaft's water runs into what is dug.
                let level = if pos.x == 9 { 1 } else { 2 };
                set(&mut w, (pos.x, pos.y, pos.z), water(level));
            }
            Some(world::Act::UseOn { pos, face: 1 }) => {
                set(
                    &mut w,
                    (pos.x, pos.y + 1, pos.z),
                    state(BlockKind::Cobblestone),
                );
            }
            Some(world::Act::Hold { slot }) => w.held = slot,
            Some(_) | None => {}
        }
        move_body(&mut w, &c);
        shut(&e)
    });
    let body = w.body.unwrap_or_default();
    assert!(
        done.is_some(),
        "not shut in at {:?}: {} {:?}",
        body.pos,
        e.report(),
        e.notes
    );
    assert_eq!(e.burrows, 1, "{}", e.report());
    assert!(
        e.notes
            .iter()
            .any(|(what, _)| what == "escape: burrow begun from (8, 50, 8) toward (1, 0)"),
        "{:?}",
        e.notes
    );
    assert_eq!(
        body.pos[0].floor(),
        10.0,
        "not in the far cell: {:?}",
        body.pos
    );
    // Cut off from the shaft, the flowing water left in the far cell drains.
    for y in 50..=51 {
        set(&mut w, (10, y, 8), state(BlockKind::Air));
    }
    let start = done.unwrap_or(0) + 1;
    let dry = (start..start + 200).find(|t| {
        let (c, _) = e.step(&w, *t);
        move_body(&mut w, &c);
        w.body.is_some_and(|b| dry_land(&w, &b))
    });
    assert!(
        dry.is_some(),
        "not on dry land at {:?}: {}",
        w.body.unwrap_or_default().pos,
        e.report()
    );
}

/// pocket-lid: race 50723906230 b09 at (36, 57, -51): feet in water, head in air, a cobblestone
/// lid, the river over it.
#[test]
fn a_pocket_lid_needs_an_air_pocket_and_water_open_to_the_air_over_the_lid() {
    use plan::escape::pocket_lid;
    let feet = (36, 57, -51);
    let lid = (36, 59, -51);
    let water = |c: (i32, i32, i32)| c == feet || (c.0 == 36 && c.2 == -51 && c.1 >= 60);
    assert_eq!(pocket_lid(feet, |c| c == lid, water, |_| true), Some(lid));
    // The water over the lid shut in under rock: never dug.
    assert_eq!(pocket_lid(feet, |c| c == lid, water, |_| false), None);
    // No water over the lid (a dry roof): not this case.
    assert_eq!(
        pocket_lid(feet, |c| c == lid, |c| c == feet, |_| true),
        None
    );
    // The head under water: the other rules' case (a lid with the eyes under).
    let sunk = |c: (i32, i32, i32)| c.0 == 36 && c.2 == -51 && c != lid;
    assert_eq!(pocket_lid(feet, |c| c == lid, sunk, |_| true), None);
    // The feet dry: no water escape's pocket.
    assert_eq!(
        pocket_lid(feet, |c| c == lid, |c| c.1 >= 60, |_| true),
        None
    );
    // Ships off.
    assert!(!plan::make::Survival::default().escape_pocket_lid);
}

/// wall-clears: a wall trap is let go with the eyes out only when asked; water and lava wait for
/// dry land either way, fire never holds.
#[test]
fn a_wall_trap_ends_with_the_eyes_out_only_when_asked() {
    use plan::escape::{DRY_TICKS_TO_CLEAR, trap_held};
    assert!(trap_held(TrapKind::Wall, 0, false));
    assert!(!trap_held(TrapKind::Wall, 0, true));
    assert!(!trap_held(TrapKind::Wall, DRY_TICKS_TO_CLEAR, false));
    for on in [false, true] {
        assert!(trap_held(TrapKind::Water, 0, on));
        assert!(trap_held(TrapKind::Lava, DRY_TICKS_TO_CLEAR - 1, on));
        assert!(!trap_held(TrapKind::Water, DRY_TICKS_TO_CLEAR, on));
        assert!(!trap_held(TrapKind::Fire, 0, on));
    }
    // Ships off.
    assert!(!plan::make::Survival::default().escape_wall_clears);
}

/// Race 50753790137 b10: water from y 59 to 61 over the lid, ice at y 62, air over it.
#[test]
fn a_frozen_rivers_ice_is_no_roof_over_the_pockets_column() {
    use plan::escape::ice_cap_up;
    let river = |ice: BlockKind, over: BlockKind| {
        move |c: (i32, i32, i32)| match c.1 {
            59..=61 => Some(BlockKind::Water),
            62 => Some(ice),
            63 => Some(over),
            _ => None,
        }
    };
    assert!(ice_cap_up(
        (60, 59, -21),
        river(BlockKind::Ice, BlockKind::Air)
    ));
    // Rock over the water: shut.
    assert!(!ice_cap_up(
        (60, 59, -21),
        river(BlockKind::Stone, BlockKind::Air)
    ));
    // Ice with a block on it: no way up.
    assert!(!ice_cap_up(
        (60, 59, -21),
        river(BlockKind::Ice, BlockKind::Stone)
    ));
    // Open water to the air: the other test's case, not this one.
    assert!(!ice_cap_up(
        (60, 59, -21),
        river(BlockKind::Air, BlockKind::Air)
    ));
    // Water deeper than the look: not known.
    assert!(!ice_cap_up((60, 59, -21), |_| Some(BlockKind::Water)));
}

#[test]
fn a_water_door_needs_water_open_to_the_air_over_it() {
    use plan::escape::water_door;
    let full = |c: (i32, i32, i32)| c.1 == 52 && c != (8, 52, 8);
    let wet = |c: (i32, i32, i32)| c == (9, 53, 8) || c == (7, 53, 8);
    // East's column is shut, west's open: west.
    let open = |c: (i32, i32, i32)| c == (7, 53, 8);
    assert_eq!(water_door((8, 52, 8), full, wet, open), Some((7, 52, 8)));
    // No water over any side: none.
    assert_eq!(water_door((8, 52, 8), full, |_| false, |_| true), None);
}

/// Race 50630698473 lane 1 (probe 50638996941): a seagrass cell on a river's floor, water on
/// every side, read as dry ground and a leg's walk ended in it. With `wet_plants` it is water.
#[test]
fn seagrass_is_water_to_a_walk_that_asks() {
    use plan::path::{Cells, Class};
    let mut w = world([8.5, 64.0, 8.5]);
    set(&mut w, (10, 64, 8), state(BlockKind::Seagrass));
    set(&mut w, (11, 64, 8), state(BlockKind::Kelp));
    // Off (as before): no collision, so clear and a cell to stand in.
    let mut off = Cells::new(&w);
    assert_eq!(off.at((10, 64, 8)), Class::Clear);
    assert!(off.standable((10, 64, 8)));
    let mut same = Cells::new(&w).wet_plants(false);
    assert!(same.standable((10, 64, 8)));
    // On: water, never a dry cell to end a walk in.
    let mut on = Cells::new(&w).wet_plants(true);
    assert_eq!(on.at((10, 64, 8)), Class::Water);
    assert_eq!(on.at((11, 64, 8)), Class::Water);
    assert!(!on.standable((10, 64, 8)));
    // Plain ground beside it is unchanged.
    assert!(on.standable((8, 64, 8)));
}
