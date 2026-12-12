//! The Nether entry, wall 1 (docs/problems/nether-entry.md): a lava pool seen while caving is
//! gone back to at any distance, and with one on record the kit's surface trip is skipped.
//!
//! On a hand-built world: stone to y 63, air from y 64, chunks x -4 to 22, z -2 to 2. A pool of
//! lava sources lies in the stone's top layer from (296, 63, 0), nearly 300 blocks from the
//! origin and far outside `FAR_RADIUS` (160). The bot looks round beside it once, as a bot caving
//! past it would, and is then stood at the origin.

use std::sync::Arc;

use data::BlockKind;
use plan::cast::{FAR_RADIUS, HuntEnd, far_pool, hunt_look, known_pool, lava_within};
use protocol::S2c;
use protocol::chunk::{Column, Paletted, Section};
use world::{Event, World};

/// The pool's nearest cell to the origin.
const POOL: (i32, i32, i32) = (296, 63, 0);
const BESIDE: [f64; 3] = [290.5, 64.0, 0.5];
const ORIGIN: [f64; 3] = [0.5, 64.0, 0.5];
/// A cell cut in the stone under the origin: the feet under rock.
const CAVE: [f64; 3] = [0.5, 30.0, 0.5];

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

fn stand(w: &mut World, pos: [f64; 3]) {
    w.body = Some(physics::Body {
        pos,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(pos);
}

/// The world with a pool of `sources` cells (two rows of five at most), seen from beside it, the
/// bot then at the origin on the surface.
fn world(sources: usize) -> World {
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
    for x in -4..=22 {
        for z in -2..=2 {
            w.step(&Event::Packet(S2c::LevelChunkWithLight {
                x,
                z,
                column: Arc::clone(&col),
            }));
        }
    }
    let cells = (0..2).flat_map(|z| (0..5).map(move |x| (POOL.0 + x, POOL.1, POOL.2 + z)));
    for c in cells.take(sources) {
        w.step(&Event::Packet(S2c::BlockUpdate {
            pos: c,
            state: state(BlockKind::Lava),
        }));
    }
    // The cave under the origin: two cells of air in the stone.
    for y in [30, 31] {
        w.step(&Event::Packet(S2c::BlockUpdate {
            pos: (0, y, 0),
            state: state(BlockKind::Air),
        }));
    }
    w.player.health = Some(20.0);
    w.player.food = Some(20);
    stand(&mut w, BESIDE);
    w.look_round();
    stand(&mut w, ORIGIN);
    w
}

/// The cause: the pool is on record, yet nothing within the far radius shows it.
#[test]
fn a_pool_seen_300_blocks_off_is_outside_the_far_radius() {
    let w = world(10);
    assert!(lava_within(&w, FAR_RADIUS).is_empty());
    assert_eq!(plan::cast::lava_all(&w).len(), 10);
}

/// The fix: the far pool is the remembered one at any distance, and the hunt holds it from afar
/// (it is not "gone" for lying outside the far radius).
#[test]
fn a_remembered_pool_is_the_hunts_target_at_any_distance() {
    let w = world(10);
    assert_eq!(far_pool(&w, &[]), Some(POOL));
    let look = hunt_look(&w, &[], None);
    assert_eq!((look.target, look.fresh), (Some(POOL), true));
    let held = hunt_look(&w, &[], Some(POOL));
    assert_eq!(held.target, Some(POOL));
    assert!(held.ended.is_none() && !held.fresh, "{held:?}");
}

/// A pool of fewer sources than a frame has cells is no pool (the site choice would refuse it as
/// spent on arrival), a given-up site beside the pool refuses it, and a source forgotten ends the
/// hold as gone.
#[test]
fn a_pool_of_nine_a_given_up_pool_and_a_forgotten_source_are_not_headed_for() {
    let w = world(9);
    assert_eq!(far_pool(&w, &[]), None);

    let mut w = world(10);
    assert_eq!(far_pool(&w, &[(300, 64, 0)]), None);
    w.memory.forget_source("minecraft:overworld", POOL);
    let look = hunt_look(&w, &[], Some(POOL));
    assert_eq!(look.ended, Some((POOL, HuntEnd::Gone)));
}

/// The surface trip is skipped only under rock with a pool on record: under the open sky the
/// stocking goes on, and with no pool the climb is as before.
#[test]
fn the_surface_trip_is_skipped_under_rock_with_a_pool_on_record() {
    let mut w = world(10);
    assert_eq!(plan::surface_skip(&w, &[]), None, "under the open sky");
    stand(&mut w, CAVE);
    assert_eq!(plan::surface_skip(&w, &[]), Some(POOL));
    assert_eq!(known_pool(&w, &[], -1.0), Some(POOL));
    assert_eq!(plan::surface_skip(&w, &[(300, 64, 0)]), None, "given up");

    let mut none = world(9);
    stand(&mut none, CAVE);
    assert_eq!(plan::surface_skip(&none, &[]), None, "no pool of a frame");
}

/// Wall 2: with no pool on record the kit made under a cave's rock still skips the climb; a thin
/// roof over a bot at the surface (a hut, a ledge) is no cave, and neither is the open sky.
#[test]
fn a_caves_rock_is_deep_and_a_thin_roof_is_not() {
    let mut w = world(9);
    assert!(!plan::deep_under_rock(&w), "under the open sky");
    // Two blocks of roof over the head at the surface: under rock, not deep.
    for y in [66, 67] {
        w.step(&Event::Packet(S2c::BlockUpdate {
            pos: (0, y, 0),
            state: state(BlockKind::Stone),
        }));
    }
    assert!(plan::under_rock(&w));
    assert!(!plan::deep_under_rock(&w), "a thin roof");
    // The cave at y 30: 32 cells of stone over the head.
    stand(&mut w, CAVE);
    assert!(plan::deep_under_rock(&w));
}
