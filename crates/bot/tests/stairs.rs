//! Issue 11b: a stair is refused before anything is dug when a cell it opens holds water or lava,
//! lava is beside one, its column is not loaded, or no full block is under the new feet
//! (brain/ruststeve/design/stairs-down.md). Checked on a flat model world the bot has joined.

use data::BlockKind;
use plan::stairs::refusal;
use sim::{Config, Sim, flat_world};

const CONFIG: Config = Config {
    view_distance: 2,
    simulation_distance: 2,
    peaceful: true,
};

fn state(k: BlockKind) -> u32 {
    k.info().unwrap().default_state
}

/// The bot stands on the grass at (0.5, 64, 0.5); a stair east opens (1, 65, 0), (1, 64, 0) and
/// (1, 63, 0), with its floor at (1, 62, 0).
fn world_with(set: &[((i32, i32, i32), BlockKind)]) -> world::World {
    let mut m = flat_world(2, 63).unwrap();
    for ((x, y, z), k) in set {
        m.set_block(*x, *y, *z, state(*k)).unwrap();
    }
    let run = bot::lockstep::run(Sim::new(CONFIG, m), "rs-st", 1, 30, 20, |_, _| {
        physics::Controls::default()
    });
    run.world
}

fn stair(w: &world::World) -> Option<String> {
    refusal(w, &[(1, 65, 0), (1, 64, 0), (1, 63, 0)], (1, 62, 0))
}

#[test]
fn a_clear_stair_is_taken() {
    assert_eq!(stair(&world_with(&[])), None);
}

#[test]
fn water_lava_and_drops_refuse_a_stair() {
    let water = stair(&world_with(&[((1, 63, 0), BlockKind::Water)])).unwrap();
    assert!(water.starts_with("water"), "{water}");
    let lava_beside = stair(&world_with(&[((2, 63, 0), BlockKind::Lava)])).unwrap();
    assert!(lava_beside.starts_with("lava beside"), "{lava_beside}");
    // A drop deeper than three blocks under the stair is refused ...
    let deep: Vec<_> = (58..=62).map(|y| ((1, y, 0), BlockKind::Air)).collect();
    let drop = stair(&world_with(&deep)).unwrap();
    assert!(drop.starts_with("no floor"), "{drop}");
    // ... a short one (a landing a block down) is taken (issue 13b).
    assert_eq!(stair(&world_with(&[((1, 62, 0), BlockKind::Air)])), None);
}

/// Blaze wall 23: magma under the new feet, or as the landing of a short drop, refuses the stair:
/// the walk never stands on it.
#[test]
fn a_magma_floor_refuses_a_stair() {
    let magma = stair(&world_with(&[((1, 62, 0), BlockKind::MagmaBlock)])).unwrap();
    assert!(magma.starts_with("magma under"), "{magma}");
    let landing = stair(&world_with(&[
        ((1, 62, 0), BlockKind::Air),
        ((1, 61, 0), BlockKind::MagmaBlock),
    ]))
    .unwrap();
    assert!(landing.starts_with("no floor"), "{landing}");
}

#[test]
fn an_unloaded_column_refuses_a_stair() {
    let w = world_with(&[]);
    let far = refusal(
        &w,
        &[(400, 65, 0), (400, 64, 0), (400, 63, 0)],
        (400, 62, 0),
    )
    .unwrap();
    assert!(far.starts_with("unloaded"), "{far}");
}

/// Overworld-leg wall 7 (race 45343519424 lane 2): the lava hunt's own stairs cut beside water at
/// y 55, the water ran in, and the bot was held in it to the cap. A dry staircase turns from a
/// stair with water beside a cell it opens; any other staircase still takes it.
#[test]
fn a_dry_staircase_turns_from_water_beside() {
    use plan::stairs::Stairs;
    let w = world_with(&[((2, 63, 0), BlockKind::Water)]);
    let mut wet = Stairs::new((1, 0), 0);
    wet.step(&w, 1);
    assert_eq!(wet.dir, (1, 0), "{:?}", wet.refusals);
    let mut dry = Stairs::new((1, 0), 0);
    dry.dry = true;
    dry.step(&w, 1);
    assert_ne!(dry.dir, (1, 0), "{:?}", dry.refusals);
    assert_eq!(dry.water_refusals(), 1, "{:?}", dry.refusals);
}

/// Overworld-leg wall 11: the cook's hut on open ground is ten blocks, the eight beside the body
/// (the feet's ring on the ground, the head's ring on it), a block over a wall and the roof; a
/// closed hut has nothing more to place.
#[test]
fn a_hut_walls_in_the_body_then_roofs_it() {
    use plan::cover::hut_block;
    let pos = [0.5, 64.0, 0.5];
    let first = hut_block(&world_with(&[]), pos).unwrap();
    assert_eq!(first, ((1, 64, 0), (1, 63, 0), 1));
    let ring: Vec<_> = [(1, 0), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .flat_map(|(dx, dz)| {
            [
                ((dx, 64, dz), BlockKind::Cobblestone),
                ((dx, 65, dz), BlockKind::Cobblestone),
            ]
        })
        .collect();
    let walled = hut_block(&world_with(&ring), pos).unwrap();
    // The roof hangs from a block over a wall, then fills the cell over the head.
    assert_eq!(walled, ((1, 66, 0), (1, 65, 0), 1));
    let mut all = ring.clone();
    all.push(((1, 66, 0), BlockKind::Cobblestone));
    assert_eq!(hut_block(&world_with(&all), pos).unwrap().0, (0, 66, 0));
    all.push(((0, 66, 0), BlockKind::Cobblestone));
    assert_eq!(hut_block(&world_with(&all), pos), None);
}

/// Wall 11 (race 45354710755): a hut block was clicked onto the top of the cook's furnace, which
/// opens it and places nothing. The cell over a furnace is filled from a wall beside it.
#[test]
fn a_hut_never_clicks_a_furnace() {
    use plan::cover::hut_block;
    let pos = [0.5, 64.0, 0.5];
    let mut set: Vec<_> = [(1, 0), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .map(|(dx, dz)| ((dx, 64, dz), BlockKind::Cobblestone))
        .collect();
    set[0].1 = BlockKind::Furnace;
    set.push(((0, 65, 1), BlockKind::Cobblestone));
    let w = world_with(&set);
    let mut cells = Vec::new();
    let (cell, click, _) = hut_block(&w, pos).unwrap();
    cells.push(cell);
    assert_ne!(click, (1, 64, 0), "clicked the furnace");
}

/// fx-gear: six stairs cut down through the model's stone with a stone pickaxe. FINISH goes at
/// the break time (12 ticks a stone, `dig::FINISH_MARGIN`), and a stage that ends with nothing
/// sent hands its tick to the next (`Stairs::step`): a stair is its three digs and a step, with
/// no tick lost between them. Before (1.15 and 2 ticks, a tick a hand-over) the same six took
/// some 75 ticks a stair in the races.
#[test]
fn six_stone_stairs_chain_their_digs() {
    use data::ItemKind;
    use plan::stairs::{Stairs, StairsStatus};
    let mut m = flat_world(2, 63).unwrap();
    m.spawn = [0.5, 64.0, 0.5];
    let mut sim = Sim::new(CONFIG, m);
    sim.survival.give((ItemKind::StonePickaxe, 1));
    let mut task: Option<Stairs> = None;
    let mut ended: Option<(StairsStatus, u64, u32, u32)> = None;
    let mut first = 0;
    let run = bot::lockstep::run_acting(sim, "rs-st6", 1, 1200, 20, |w, t| {
        if ended.is_some() {
            return (physics::Controls::default(), Vec::new());
        }
        let s = task.get_or_insert_with(|| {
            first = t;
            Stairs::new((1, 0), t)
        });
        let (c, act, status) = s.step(w, t);
        if status != StairsStatus::Running {
            ended = Some((status, t - first, s.stairs, s.chained));
        }
        (c, act.into_iter().collect())
    });
    let (status, ticks, stairs, chained) = ended.expect("the staircase ended");
    println!("six stairs: {status:?} in {ticks} ticks, {stairs} stairs, {chained} chained");
    assert_eq!(status, StairsStatus::Done);
    assert_eq!(stairs, 6);
    // Every stair hands over at least its three digs' ends and its step's.
    assert!(chained >= 6 * 3, "{chained} chained");
    // 17 stone and a grass block at 13 ticks, six steps: under 60 ticks a stair.
    assert!(ticks < 6 * 60, "{ticks} ticks for six stairs");
    assert!(run.sim.violations.is_empty(), "{:?}", run.sim.violations);
}

/// fx-ready (#167, race 47736825643 rs-l01-b00): a level tunnel that ends its six steps having cut
/// nothing walked its own open cells, and fails so the heading turns; a staircase down that went
/// as far over open cells is still done.
#[test]
fn a_level_tunnel_that_cut_nothing_fails() {
    use plan::stairs::{STAIR_DEPTH, Stairs, StairsFailure, StairsStatus};
    let w = world_with(&[]);
    let mut level = Stairs::level((1, 0), 0);
    level.stairs = STAIR_DEPTH;
    level.from = Some((-6, 64, 0));
    let (_, _, status) = level.step(&w, 1);
    assert_eq!(
        status,
        StairsStatus::Failed(StairsFailure::Boxed),
        "{:?}",
        level.refusals
    );
    assert!(
        level
            .refusals
            .last()
            .is_some_and(|r| r.starts_with("nothing cut: a level tunnel")),
        "{:?}",
        level.refusals
    );
    let mut down = Stairs::new((1, 0), 0);
    down.stairs = STAIR_DEPTH;
    down.from = Some((-6, 70, 0));
    let (_, _, status) = down.step(&w, 1);
    assert_eq!(status, StairsStatus::Done, "{:?}", down.refusals);
}

/// fx-gear (docs/problems/nether-entry.md, phase C wall 1; race 49007488560 lane 0 at
/// (103, -14, 511)): the first stair's floor is open two cells down onto a floor seen below, a
/// fall of three from where the bot stands. The stair is planned (a short drop is taken), the
/// walk has no route onto a cell with air under it, and the feet are steered off the edge: the
/// bot lands, the drop counts as the stair, and the staircase goes on down in the rock.
#[test]
fn a_stair_over_a_short_drop_is_stepped_off_onto_the_floor_below() {
    use data::ItemKind;
    use plan::stairs::{Stairs, StairsStatus};
    let mut m = flat_world(2, 63).unwrap();
    m.spawn = [0.5, 64.0, 0.5];
    for y in [62, 61] {
        m.set_block(1, y, 0, state(BlockKind::Air)).unwrap();
    }
    let mut sim = Sim::new(CONFIG, m);
    sim.survival.give((ItemKind::StonePickaxe, 1));
    let mut task: Option<Stairs> = None;
    let mut ended: Option<(StairsStatus, u32, u32, Vec<String>)> = None;
    let run = bot::lockstep::run_acting(sim, "rs-drop", 1, 1200, 20, |w, t| {
        if ended.is_some() {
            return (physics::Controls::default(), Vec::new());
        }
        let s = task.get_or_insert_with(|| Stairs::new((1, 0), t));
        let (c, act, status) = s.step(w, t);
        if status != StairsStatus::Running {
            ended = Some((status, s.stairs, s.dropped, s.refusals.clone()));
        }
        (c, act.into_iter().collect())
    });
    let (status, stairs, dropped, refusals) = ended.expect("the staircase ended");
    println!("drop stairs: {status:?}, {stairs} stairs, {dropped} dropped, {refusals:?}");
    assert_eq!(status, StairsStatus::Done, "{refusals:?}");
    assert_eq!(dropped, 1, "{refusals:?}");
    assert_eq!(stairs, 6);
    assert_eq!(
        run.world.player.health,
        Some(20.0),
        "a fall of three does no damage"
    );
    assert!(run.sim.violations.is_empty(), "{:?}", run.sim.violations);
}
