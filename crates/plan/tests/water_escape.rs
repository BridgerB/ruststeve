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
