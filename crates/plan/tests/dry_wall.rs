//! dry-wall (docs/problems/overworld-leg.md, race 50715672268 lane 2): a water bucket used on
//! leaves puts its water into the leaves, so a cast whose water pour is aimed at a leaf wall
//! leaves its lava dry. On a hand-built stone field: the wall of a cell's water pour, which blocks
//! take water, and the cast naming the wall only with the switch on.

use std::sync::Arc;

use data::{BlockKind, ItemKind};
use plan::build::{Facing, Frame, Op, OpKind, frame_plan, takes_water, water_wall};
use plan::cast::{Cast, Site};
use protocol::S2c;
use protocol::chunk::{Column, Paletted, Section};
use world::{Event, World};

type Cell = (i32, i32, i32);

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

fn site() -> Site {
    Site {
        frame: Frame {
            origin: (0, 63, 0),
            facing: Facing::South,
        },
        lava: (-2, 63, 4),
        h: 1,
    }
}

/// The first lava pour of the site's plan.
fn lava_pour() -> Op {
    frame_plan(site().frame, false, 1)
        .into_iter()
        .find(|o| o.kind == OpKind::Pour && o.item == Some(ItemKind::LavaBucket))
        .unwrap()
}

/// Stone up to y 63 and air over it; the hole and the cell over it open, the wall of `wall`, the
/// feet on the pour's stand, looked round.
fn world(wall: BlockKind) -> (World, Cell) {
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
    for x in -3..=3 {
        for z in -3..=3 {
            w.step(&Event::Packet(S2c::LevelChunkWithLight {
                x,
                z,
                column: Arc::clone(&col),
            }));
        }
    }
    let op = lava_pour();
    let plan = frame_plan(site().frame, false, 1);
    let at = water_wall(&plan, op.cell.unwrap()).unwrap();
    let hole = op.into.unwrap();
    set(&mut w, hole, BlockKind::Air);
    set(&mut w, (hole.0, hole.1 + 1, hole.2), BlockKind::Air);
    set(&mut w, at, wall);
    let (x, y, z) = op.stand;
    let pos = [f64::from(x) + 0.5, f64::from(y.max(64)), f64::from(z) + 0.5];
    w.body = Some(physics::Body {
        pos,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(pos);
    for _ in 0..64 {
        w.look_round();
    }
    (w, at)
}

/// The wall is the block behind the cell over the hole, beside neither.
#[test]
fn the_water_pours_wall_is_behind_the_cell_over_the_hole() {
    let op = lava_pour();
    let plan = frame_plan(site().frame, false, 1);
    let wall = water_wall(&plan, op.cell.unwrap()).unwrap();
    let hole = op.into.unwrap();
    assert_eq!(wall.1, hole.1 + 1, "{wall:?} {hole:?}");
    assert_eq!(
        (wall.0 - hole.0).abs() + (wall.2 - hole.2).abs(),
        1,
        "{wall:?} {hole:?}"
    );
    assert_eq!(water_wall(&plan, (40, 40)), None);
}

/// Leaves take a bucket's water into themselves; cobblestone and stone do not.
#[test]
fn leaves_take_water_and_stone_does_not() {
    assert!(takes_water(state(BlockKind::SpruceLeaves)));
    assert!(takes_water(state(BlockKind::OakLeaves)));
    assert!(!takes_water(state(BlockKind::Cobblestone)));
    assert!(!takes_water(state(BlockKind::Stone)));
}

/// The cast names the wall at the cell's lava pour only with the switch on, and only a wall that
/// takes water.
#[test]
fn a_leaf_wall_is_named_before_the_lava_only_when_asked() {
    let op = lava_pour();
    let (w, at) = world(BlockKind::SpruceLeaves);
    let off = Cast::new(site(), 0);
    assert_eq!(off.wet_wall(&w, &op), None);
    let on = Cast::new(site(), 0).with_dry_wall(true);
    assert_eq!(on.wet_wall(&w, &op), Some(at));
    let (w, _) = world(BlockKind::Cobblestone);
    assert_eq!(on.wet_wall(&w, &op), None);
    // Not at another op of the cell: the water pour itself comes too late.
    let water = frame_plan(site().frame, false, 1)
        .into_iter()
        .find(|o| o.kind == OpKind::Pour && o.item == Some(ItemKind::WaterBucket))
        .unwrap();
    let (w, _) = world(BlockKind::SpruceLeaves);
    assert_eq!(on.wet_wall(&w, &water), None);
}
