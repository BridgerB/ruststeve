//! Issue 84, docs/problems/structures.md wall 2 (director, 2026-11-28): held obsidian goes into
//! the frame before any pour; a seen ruined portal is completed in place when it costs fewer
//! ticks than a cast beside farther lava; a crying obsidian cell is dug and replaced; a frame
//! hidden in rock plans nothing. Hand-built worlds, no bot and no server.

use data::{BlockKind, ItemKind};
use memory::structures::OVERWORLD;
use plan::build::{
    FRAME_CELLS, Facing, Frame, OpKind, Step, frame_plan, holds, with_held_obsidian,
};
use plan::cast::Site;
use plan::structures::{portal_note, ruin_choice, ruins};
use protocol::S2c;
use sim::nether::nether_type;
use world::{Event, World};

type Cell = (i32, i32, i32);

fn state(k: BlockKind) -> u32 {
    k.info().unwrap().default_state
}

/// A flat overworld (grass at y 63, feet at 64) with `blocks` set, the player at `at`.
fn world(blocks: &[(Cell, BlockKind)], at: [f64; 3]) -> World {
    let mut m = sim::flat_world(3, 63).unwrap();
    for ((x, y, z), k) in blocks {
        m.set_block(*x, *y, *z, state(*k)).unwrap();
    }
    let mut w = World::new();
    w.step(&Event::Packet(S2c::Login {
        entity_id: 1,
        view_distance: 8,
        simulation_distance: 3,
        dimension_type: nether_type(),
        dimension: OVERWORLD.to_owned(),
        game_type: 0,
    }));
    for ((x, z), c) in &m.columns {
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
    w.player.health = Some(20.0);
    // The eye looks round (gen-xray): what memory holds is what its rays and flood saw.
    for i in 0..4 {
        w.ticks = i * memory::sight::LOOK_EVERY;
        w.look_round();
    }
    w
}

fn hold(w: &mut World, item: ItemKind, n: i32) {
    w.inventory.slots.insert(36, (item, n));
}

/// The ruin: a frame along x at z 8 with its bottom corner at (4, 64, 8); six cells obsidian
/// (the bottom pair and the lower four of the sides), the top four missing (air).
const RUIN: Frame = Frame {
    origin: (4, 64, 8),
    facing: Facing::South,
};
const BUILT: [(i32, i32); 6] = [(1, 0), (2, 0), (0, 1), (3, 1), (0, 2), (3, 2)];

fn ruin_blocks(crying: Option<(i32, i32)>) -> Vec<(Cell, BlockKind)> {
    BUILT
        .iter()
        .map(|c| {
            let k = if Some(*c) == crying {
                BlockKind::CryingObsidian
            } else {
                BlockKind::Obsidian
            };
            (RUIN.at((c.0, c.1, 0)), k)
        })
        .collect()
}

fn sorted(mut v: Vec<Cell>) -> Vec<Cell> {
    v.sort_unstable();
    v
}

fn frame_cells(f: Frame) -> Vec<Cell> {
    sorted(
        FRAME_CELLS
            .iter()
            .map(|(dx, dy)| f.at((*dx, *dy, 0)))
            .collect(),
    )
}

/// A lava site 60 blocks off, the cast the ruin is weighed against.
fn far_site() -> Site {
    Site {
        frame: Frame {
            origin: (40, 64, 44),
            facing: Facing::South,
        },
        lava: (42, 62, 47),
        h: 0,
    }
}

#[test]
fn held_obsidian_fills_each_cell_before_any_pour() {
    let f = Frame {
        origin: (0, 64, 10),
        facing: Facing::South,
    };
    let plan = with_held_obsidian(frame_plan(f, false, 0), f);
    let first_pour = plan.iter().position(|o| o.kind == OpKind::Pour).unwrap();
    let first_held = plan.iter().position(|o| o.step == Step::Held).unwrap();
    assert!(first_held < first_pour, "{first_held} < {first_pour}");
    for (dx, dy) in FRAME_CELLS {
        let held = plan
            .iter()
            .position(|o| o.step == Step::Held && o.cell == Some((dx, dy)))
            .unwrap();
        let pour = plan
            .iter()
            .position(|o| o.kind == OpKind::Pour && o.cell == Some((dx, dy)))
            .unwrap();
        assert!(
            held < pour,
            "cell ({dx}, {dy}): place {held} before pour {pour}"
        );
        assert_eq!(plan[held].item, Some(ItemKind::Obsidian));
        assert_eq!(plan[held].pos, Some(f.at((dx, dy, 0))));
    }
    // With none held the place is skipped (done), and the pours cast the cell as before; with
    // obsidian held it is the op to work.
    let mut w = world(&[], [0.5, 64.0, 0.5]);
    let held = plan.iter().find(|o| o.step == Step::Held).unwrap();
    assert!(holds(&w, &held.done), "no obsidian held: skipped");
    hold(&mut w, ItemKind::Obsidian, 3);
    assert!(!holds(&w, &held.done), "obsidian held: placed");
}

#[test]
fn the_ruin_is_completed_rather_than_a_farther_lava_pool_cast() {
    let mut w = world(&ruin_blocks(None), [0.5, 64.0, 0.5]);
    hold(&mut w, ItemKind::Obsidian, 4);
    let found = ruins(&w, 48.0, 4, 64);
    assert_eq!(found.len(), 1, "{found:?}");
    let r = found[0];
    assert_eq!(frame_cells(r.frame), frame_cells(RUIN));
    assert_eq!((r.obsidian, r.crying, r.missing), (6, 0, 4));
    let choice = ruin_choice(&w, &[], Some(far_site())).unwrap();
    assert_eq!(frame_cells(choice.site.frame), frame_cells(RUIN));
    let (what, why) = portal_note(&w, &choice.site, true).unwrap();
    assert!(what.starts_with("portal: complete the ruin at"), "{what}");
    assert!(why.contains("obsidian 6, crying 0"), "{why}");
    assert!(why.contains("4 obsidian held, 0 pours"), "{why}");
    // A ruin given up is not chosen again.
    assert!(ruin_choice(&w, &[choice.site.frame.origin], Some(far_site())).is_none());
}

#[test]
fn with_no_obsidian_held_and_no_lava_near_the_ruin_is_not_chosen() {
    let w = world(&ruin_blocks(None), [0.5, 64.0, 0.5]);
    assert_eq!(ruins(&w, 48.0, 4, 64).len(), 1);
    assert!(ruin_choice(&w, &[], Some(far_site())).is_none());
    let (what, why) = portal_note(&w, &far_site(), true).unwrap();
    assert!(what.starts_with("portal: cast beside lava at"), "{what}");
    assert!(why.contains("no lava seen near it"), "{why}");
}

#[test]
fn a_crying_obsidian_cell_is_dug_and_replaced() {
    let crying = (0, 1);
    let mut w = world(&ruin_blocks(Some(crying)), [0.5, 64.0, 0.5]);
    hold(&mut w, ItemKind::Obsidian, 5);
    // An iron pickaxe digs crying obsidian in about 834 ticks (no drop); by hand it is 5,000.
    w.inventory.slots.insert(37, (ItemKind::IronPickaxe, 1));
    let r = ruins(&w, 48.0, 4, 64)[0];
    assert_eq!((r.obsidian, r.crying, r.missing), (5, 1, 4));
    assert_eq!(r.to_fill(), 5);
    let choice = ruin_choice(&w, &[], Some(far_site())).unwrap();
    let f = choice.site.frame;
    let plan = with_held_obsidian(frame_plan(f, false, 0), f);
    let cell = RUIN.at((crying.0, crying.1, 0));
    let dig = plan
        .iter()
        .find(|o| o.kind == OpKind::Dig && o.step == Step::Hole && o.pos == Some(cell))
        .unwrap();
    assert!(!holds(&w, &dig.done), "the crying cell is dug");
    let place = plan
        .iter()
        .find(|o| o.step == Step::Held && o.pos == Some(cell))
        .unwrap();
    assert!(!holds(&w, &place.done), "and obsidian put in its place");
    // An obsidian cell of the ruin is left as it is.
    let kept = RUIN.at((1, 0, 0));
    let dig = plan
        .iter()
        .find(|o| o.kind == OpKind::Dig && o.step == Step::Hole && o.pos == Some(kept))
        .unwrap();
    assert!(holds(&w, &dig.done));
    let (_, why) = portal_note(&w, &choice.site, true).unwrap();
    assert!(why.contains("crying 1 (dug and replaced)"), "{why}");
}

#[test]
fn a_frame_hidden_in_rock_plans_nothing() {
    // The same ruin, every cell round it stone: no face of it is seen.
    let mut blocks: Vec<(Cell, BlockKind)> = Vec::new();
    for x in 2..=9 {
        for y in 63..=70 {
            for z in 6..=10 {
                blocks.push(((x, y, z), BlockKind::Stone));
            }
        }
    }
    blocks.extend(ruin_blocks(None));
    let mut w = world(&blocks, [0.5, 64.0, 0.5]);
    hold(&mut w, ItemKind::Obsidian, 10);
    assert!(ruins(&w, 48.0, 4, 64).is_empty());
    assert!(ruin_choice(&w, &[], None).is_none());
}
