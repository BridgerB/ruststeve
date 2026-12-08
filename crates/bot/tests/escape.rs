//! Issue 12b: the always-rows cut whatever runs and get the bot out of water, lava and fire, in
//! a flat model world the bot has joined (brain/ruststeve/design/escapes.md).

use data::BlockKind;
use plan::escape::TrapKind;
use plan::{Aim, Plan};
use sim::{Config, Sim, flat_world};

const CONFIG: Config = Config {
    view_distance: 2,
    simulation_distance: 2,
    peaceful: true,
};

fn state(k: BlockKind) -> u32 {
    k.info().unwrap().default_state
}

struct Ended {
    plan: Plan,
    run: bot::lockstep::Run,
    /// The tick the trap last cleared, if it did.
    out_at: Option<u64>,
    /// The feet height when the trap last cleared: what the planner does after (fx-stall: a bot
    /// shut in under rock climbs to the sky) is not the escape's.
    out_y: Option<f64>,
    /// The feet when the trap last cleared (fx-idle: after it the wood climb and explore may walk
    /// the bot anywhere on the flat world).
    out_pos: Option<[f64; 3]>,
    /// Every note of the run ("what (why)"): the planner keeps only its last 64 events.
    notes: Vec<String>,
}

/// The bot spawns at `spawn` in the flat world (grass at y 63) with `set` laid, a planner for
/// the table aim (nothing to gather on a flat world, so it explores) and the goal table's
/// always-rows, run for `ticks`.
fn escape(spawn: [f64; 3], set: &[((i32, i32, i32), BlockKind)], ticks: u64) -> Ended {
    escape_with(spawn, set, &[], ticks)
}

fn escape_with(
    spawn: [f64; 3],
    set: &[((i32, i32, i32), BlockKind)],
    give: &[(data::ItemKind, i32)],
    ticks: u64,
) -> Ended {
    escape_states(spawn, set, &[], give, ticks)
}

/// As `escape_with`, with `raw` block states laid after `set` (a flowing water's level).
fn escape_states(
    spawn: [f64; 3],
    set: &[((i32, i32, i32), BlockKind)],
    raw: &[((i32, i32, i32), u32)],
    give: &[(data::ItemKind, i32)],
    ticks: u64,
) -> Ended {
    let mut m = flat_world(2, 63).unwrap();
    for ((x, y, z), k) in set {
        m.set_block(*x, *y, *z, state(*k)).unwrap();
    }
    for ((x, y, z), s) in raw {
        m.set_block(*x, *y, *z, *s).unwrap();
    }
    m.spawn = spawn;
    let goals = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let table = std::sync::Arc::new(bot::goals_table(goals).unwrap());
    let mut p = Plan::with_table(Aim::Table, table);
    let mut out_at = None;
    let mut out_y = None;
    let mut out_pos = None;
    let mut was = false;
    let mut notes = Vec::new();
    let mut seen = 0;
    let mut sim = Sim::new(CONFIG, m);
    for g in give {
        sim.survival.give(*g);
    }
    let run = bot::lockstep::run_acting(sim, "rs-esc", 1, ticks, 0, |w, t| {
        let c = p.step(w);
        let now = p.traps.kind.is_some();
        if was && !now {
            out_at = Some(t);
            out_y = w.body.map(|b| b.pos[1]);
            out_pos = w.body.map(|b| b.pos);
        }
        was = now;
        notes.extend(
            p.events_since(seen)
                .iter()
                .map(|e| format!("{} {} ({})", e.tick, e.what, e.why)),
        );
        seen = p.event_count;
        (c, p.take_acts())
    });
    Ended {
        plan: p,
        run,
        out_at,
        out_y,
        out_pos,
        notes,
    }
}

fn cells(
    xs: std::ops::RangeInclusive<i32>,
    ys: std::ops::RangeInclusive<i32>,
    zs: std::ops::RangeInclusive<i32>,
    k: BlockKind,
) -> Vec<((i32, i32, i32), BlockKind)> {
    xs.flat_map(|x| {
        let zs = zs.clone();
        ys.clone()
            .flat_map(move |y| zs.clone().map(move |z| ((x, y, z), k)))
    })
    .collect()
}

fn assert_out(e: &Ended, kind: TrapKind) {
    let w = &e.run.world;
    // The escape counter, not the events: the planner keeps only its last 64 events, and one
    // that goes on after the escape (relocating, issue 13b) scrolls it out.
    assert!(
        e.plan.escapes >= 1,
        "never escaped from {}: {:#?}",
        kind.name(),
        e.plan.events
    );
    assert!(
        e.out_at.is_some(),
        "still trapped at {:?}: {:#?} {:#?}",
        e.run.world.body.map(|b| b.pos),
        e.plan.task,
        e.plan.events
    );
    assert!(!e.run.died, "died: {:#?}", e.plan.events);
    let body = w.body.unwrap();
    assert!(
        plan::escape::dry_land(w, &body),
        "not on dry land at {:?}",
        body.pos
    );
    assert!(
        e.run.sim.violations.is_empty(),
        "{:?}",
        e.run.sim.violations
    );
}

#[test]
fn a_pond_is_swum_out_of_onto_its_bank() {
    // A pool 7 wide and 4 deep, the bot at its bottom.
    let e = escape(
        [0.5, 60.0, 0.5],
        &cells(-3..=3, 60..=63, -3..=3, BlockKind::Water),
        600,
    );
    assert_out(&e, TrapKind::Water);
}

#[test]
fn a_shaft_under_a_lid_is_dug_out_of() {
    // A water shaft one wide, 6 deep, capped by dirt over the grass line: the bank beside the
    // lid is reached only once the lid is dug.
    let mut set = cells(0..=0, 58..=63, 0..=0, BlockKind::Water);
    set.push(((0, 64, 0), BlockKind::Dirt));
    let e = escape([0.5, 58.0, 0.5], &set, 1200);
    assert_out(&e, TrapKind::Water);
    assert_eq!(
        e.run.world.block_at(world::BlockPos::new(0, 64, 0)),
        Some(BlockKind::Air),
        "the lid was not dug"
    );
}

#[test]
fn lava_is_fled_at_once() {
    // A lava sheet one deep and 3 wide, the bot standing in its middle.
    let mut set = cells(-1..=1, 63..=63, -1..=1, BlockKind::Lava);
    set.extend(cells(-1..=1, 62..=62, -1..=1, BlockKind::Stone));
    let e = escape([0.5, 63.0, 0.5], &set, 400);
    assert_out(&e, TrapKind::Lava);
    assert!(e.out_at.unwrap() < 60, "out only at {:?}", e.out_at);
}

#[test]
fn a_fire_block_is_stepped_out_of() {
    let set = [
        ((0, 63, 0), BlockKind::Netherrack),
        ((0, 64, 0), BlockKind::Fire),
    ];
    let e = escape([0.5, 64.0, 0.5], &set, 200);
    assert_out(&e, TrapKind::Fire);
    assert!(e.out_at.unwrap() < 40, "out only at {:?}", e.out_at);
}

#[test]
fn a_pit_with_no_bank_is_notched() {
    // Water three wide at the bottom of a pit cut into the stone, its walls rising four over the
    // water: no bank is in reach, so a notch two high is cut just over the surface, with the
    // wooden pickaxe the race holds by then.
    let mut set = cells(-1..=1, 55..=58, -1..=1, BlockKind::Water);
    set.extend(cells(-1..=1, 59..=63, -1..=1, BlockKind::Air));
    let e = escape_with(
        [0.5, 56.0, 0.5],
        &set,
        &[(data::ItemKind::WoodenPickaxe, 1)],
        4000,
    );
    assert_out(&e, TrapKind::Water);
    assert!(
        e.out_y.is_some_and(|y| y < 61.0),
        "climbed out instead: out at {:?}",
        e.out_y
    );
}

#[test]
fn a_pit_with_no_bank_is_notched_by_hand() {
    // The same pit early in a race, nothing held: stone by hand from the surface, off the ground,
    // takes about 860 ticks a block.
    let mut set = cells(-1..=1, 55..=58, -1..=1, BlockKind::Water);
    set.extend(cells(-1..=1, 59..=63, -1..=1, BlockKind::Air));
    let e = escape([0.5, 56.0, 0.5], &set, 4000);
    assert_out(&e, TrapKind::Water);
}

#[test]
fn a_block_at_the_eyes_is_dug_out() {
    // Gravel in the eyes' cell (fallen into a tunnel): in_wall damage until it is dug.
    // With the stone pickaxe a miner holds: by hand, off the ground in a block, it takes 865.
    let e = escape_with(
        [0.5, 64.0, 0.5],
        &[((0, 65, 0), BlockKind::Stone)],
        &[(data::ItemKind::StonePickaxe, 1)],
        300,
    );
    assert!(e.plan.escapes >= 1, "never escaped: {:#?}", e.plan.events);
    assert!(!e.run.died);
    // Out of it, whether by the dig or by being pushed clear of the block.
    let body = e.run.world.body.unwrap();
    assert!(
        !plan::escape::eye_in_wall(&e.run.world, &body),
        "still in the wall at {:?}: {:#?}",
        body.pos,
        e.plan.task
    );
}

#[test]
fn an_island_in_a_lake_is_swum_off() {
    // A lake 41 wide and 3 deep with an island 3 wide at its middle, the bot on the island:
    // no walk leaves it, so the planner swims to a far shore (issue 13b, iron-kit wall 24).
    let mut set: Vec<_> = cells(-20..=20, 61..=63, -20..=20, BlockKind::Water)
        .into_iter()
        .filter(|((x, _, z), _)| x.abs() > 1 || z.abs() > 1)
        .collect();
    set.extend(cells(-20..=20, 60..=60, -20..=20, BlockKind::Dirt));
    let e = escape([0.5, 64.0, 0.5], &set, 6000);
    let body = e.run.world.body.unwrap();
    assert!(!e.run.died, "died: {:#?}", e.plan.events);
    assert!(
        body.pos[0].abs() > 20.5 || body.pos[2].abs() > 20.5,
        "still on the lake at {:?}: {:#?} {:#?}",
        body.pos,
        e.plan.task,
        e.plan.events
    );
    assert!(
        e.run.sim.violations.is_empty(),
        "{:?}",
        e.run.sim.violations
    );
}

#[test]
fn water_far_from_any_bank_is_notched_beside_the_body() {
    // Race 45343519424 lane 2: own stairs cut into an aquifer at y 55; the bot afloat in water
    // two deep, the stairs' cells beside it floored with water, and the only banks (nine, in a
    // pocket six blocks off) behind stone that holds water back. Each bank was refused in turn
    // and the list cleared, for 21,000 ticks. A bank refused, the notch beside the body comes
    // first; never one holding the water back (the column at x -2).
    let mut set = cells(-9..=9, 50..=62, -5..=5, BlockKind::Stone);
    set.extend(cells(0..=0, 54..=55, 0..=0, BlockKind::Water));
    set.extend(cells(1..=3, 55..=55, 0..=0, BlockKind::Water));
    set.extend(cells(0..=3, 56..=57, 0..=0, BlockKind::Air));
    set.extend(cells(-2..=-2, 55..=58, -2..=2, BlockKind::Water));
    set.extend(cells(-7..=-5, 56..=57, -1..=1, BlockKind::Air));
    let e = escape_with(
        [0.5, 55.0, 0.5],
        &set,
        &[(data::ItemKind::StonePickaxe, 1)],
        3000,
    );
    assert_out(&e, TrapKind::Water);
    // Where the escape left the feet, not where the planner walked after it.
    let out = e.out_pos.unwrap_or([f64::NAN; 3]);
    let air: Vec<&String> = e
        .notes
        .iter()
        .filter(|n| n.contains("air:") || n.contains("escape"))
        .collect();
    assert!(out[0] > -1.0, "went west at {out:?}: {air:#?}");
    let escape: Vec<&String> = e.notes.iter().filter(|n| n.contains("water")).collect();
    assert!(
        e.notes
            .iter()
            .any(|n| n.contains("notch before another bank")),
        "{escape:#?}"
    );
}

/// Issue 172 (race 47626280828, lane 0 bot 5, the world read from its stuck snapshot): water a
/// cell deep in a channel under a roof two cells over its floor, the bank a cell up beside it with
/// room for the head. The lift out needs the feet 0.4 off the floor and the box 0.6 up free of
/// stone: the roof over the feet's column is dug, and jump held until the feet are that high.
/// Before, the bank was refused in turn for 24,000 ticks, bobbing at 37.0 to 37.2.
fn channel() -> Vec<((i32, i32, i32), BlockKind)> {
    // The water at y 56 along x 0; the bank's floor at y 56 along x -1, two cells of air over it.
    let mut set = cells(0..=0, 56..=56, -3..=3, BlockKind::Water);
    set.extend(cells(0..=0, 57..=57, -3..=3, BlockKind::Air));
    set.extend(cells(-1..=-1, 57..=58, -3..=3, BlockKind::Air));
    set
}

#[test]
fn water_a_cell_deep_under_a_roof_is_climbed_out_of() {
    let e = escape_with(
        [0.5, 56.0, 0.5],
        &channel(),
        &[(data::ItemKind::StonePickaxe, 1)],
        4000,
    );
    assert_out(&e, TrapKind::Water);
    assert!(
        e.notes.iter().any(|n| n.contains("lid over the lift dug")),
        "{:#?}",
        e.notes
    );
}

/// Issue 170 (race 47626280828, lane 4 bot 6, from lane 4's stuck snapshot): the stairs cut into
/// a sealed aquifer, the eyes in water under stone, air one cell beside. The guard goes at once
/// and swims there; before, it waited for 99 air and dug the stone over the eye, off the ground
/// under water (25 times slower), and drowned.
#[test]
fn shut_over_the_eye_the_air_beside_is_swum_to() {
    let mut set = cells(-3..=3, 53..=60, -3..=3, BlockKind::Stone);
    set.extend(cells(0..=0, 55..=56, -1..=1, BlockKind::Water));
    set.push(((0, 57, 1), BlockKind::Air));
    let e = escape([0.5, 55.0, 0.5], &set, 1500);
    assert!(!e.run.died, "drowned: {:#?}", e.notes);
    assert!(
        e.notes.iter().any(|n| n.contains("swim to the air beside")),
        "{:#?}",
        e.notes
    );
}

/// Water band (race 47846948085 lane 0, jungle; `why --at 5000` in probe 47900984465), moved to
/// y 55: the feet in water at (0, 55, 0), low flowing water over them (the eyes just out), the
/// escape's cobblestone seal over the head with water over it, so no lift lid; one step south a
/// water column over a stone step, the bank beside its top. Three bots there refused every bank
/// in turn for 21,700 ticks; the step under the seal is dug and the column swum up.
#[test]
fn pinned_under_a_seal_the_step_is_dug_and_the_column_swum_up() {
    let mut set = cells(-3..=3, 50..=62, -3..=4, BlockKind::Stone);
    set.extend([
        ((0, 55, 0), BlockKind::Water),
        ((0, 57, 0), BlockKind::Cobblestone),
        ((0, 58, 0), BlockKind::Water),
        ((0, 56, 1), BlockKind::Water),
        ((0, 57, 1), BlockKind::Water),
        ((0, 58, 1), BlockKind::Water),
    ]);
    // Over the column and the bank the cave is open (the race's grid: air from y 1 up, grass
    // beside), here up through the grass to the sky.
    set.extend(cells(0..=0, 59..=63, 1..=1, BlockKind::Air));
    set.extend(cells(0..=0, 58..=63, 2..=2, BlockKind::Air));
    // Level 1: filled to 7/9, the eyes of a body afloat on it just out, as the race's were.
    let flowing = BlockKind::Water.info().unwrap().first_state + 1;
    let e = escape_states(
        [0.5, 55.0, 0.5],
        &set,
        &[((0, 56, 0), flowing)],
        &[(data::ItemKind::StonePickaxe, 1)],
        4000,
    );
    // Where the escape left the feet, not where the planner walked after it: up the column,
    // at the bank's level or over it.
    assert!(!e.run.died, "died: {:#?}", e.notes);
    let out = e.out_pos.unwrap_or([f64::NAN; 3]);
    assert!(
        e.out_at.is_some() && out[1] >= 58.0,
        "still trapped, out at {out:?}: {:#?}",
        e.notes
    );
    assert!(
        e.notes.iter().any(|n| n.contains("step under a lid dug")),
        "{:#?}",
        e.notes
    );
}
