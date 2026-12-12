//! The stronghold search in the closed loop (docs/problems/eyes-stronghold.md, fx-eyes Dec 12): the
//! bot's own world, fed by the model in lockstep, the planner and not a script. Flat ground with
//! what race 47824376629 had under its fix: a stone-brick well whose corner is 2 past the fix on
//! both axes and whose top is under the old search depth (the start stairs: probe 48960800692,
//! the jar's `StairsDown` at the chunk's block 2, 5 by 5; this world's top brick at y 27), a
//! corridor from the well's foot, and the portal room at its end (`sim::stronghold`). The bot
//! stands on the fix with the eyes' fix held and the kit of an overland arrival.
//!
//! Not vanilla's generator: one well, one straight corridor, one room. Development evidence only
//! (measurement-rules): the race is the metric.

use data::{BlockKind, ItemKind};
use sim::{Config, Sim};

const CONFIG: Config = Config {
    view_distance: 4,
    simulation_distance: 3,
    peaceful: true,
};
/// Grass at 64: the feet at 65.
const GROUND: i32 = 64;
/// The well's floor: its 11 heights end at y 27, the top brick race 45689919380 saw at
/// (1650, 27, -10), 2 and 6 past the fix (1648, -16).
const WELL_FLOOR: i32 = 17;
const WELL_TOP: i32 = WELL_FLOOR + 10;
/// The well's cells past the fix on both axes (the jar's 5 by 5 at the chunk's block 2).
const WELL: (i32, i32) = (2, 6);
/// The corridor's length from the well's south wall to the room's door.
const CORRIDOR: i32 = 20;
/// Under the first dusk (`dusk_near` begins at 11,342): the search alone, no hut.
const TICKS: u64 = 9_000;

fn state(k: BlockKind) -> u32 {
    k.info().map_or(0, |i| i.default_state)
}

fn record_line(r: plan::TaskRecord) -> String {
    match r {
        plan::TaskRecord::Started { at, task, what, .. } => {
            format!("{at:>6} start {task}: {}", what.unwrap_or_default())
        }
        plan::TaskRecord::Ended {
            at, task, outcome, ..
        } => format!("{at:>6} end   {task}: {}", outcome.unwrap_or_default()),
        plan::TaskRecord::Note { at, what, why } => format!("{at:>6} note  {what} ({why})"),
    }
}

struct Search {
    ledger: Vec<String>,
    run: bot::lockstep::Run,
    lowest: f64,
}

impl Search {
    fn count(&self, what: &str) -> usize {
        self.ledger.iter().filter(|l| l.contains(what)).count()
    }

    /// The notes and the tasks' starts (the ends left out: a line a task).
    fn story(&self) -> String {
        self.ledger
            .iter()
            .filter(|l| !l.contains(" end   "))
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// The world: the well at 2 to 6 past the fix (0, 0), solid brick but for its lowest three
/// heights, the corridor south from it and the room at the corridor's end.
fn world(more: impl Fn(&mut sim::ModelWorld)) -> sim::ModelWorld {
    // The room's shell is 11 wide with its door at its x 5; the corridor's inside is its x 4
    // to 6: over the well's inside (3 to 5) with the origin at x -1.
    let origin = (-1, WELL_FLOOR, WELL.1 + 1 + CORRIDOR);
    let (mut m, _room) = sim::stronghold::stronghold_world(4, GROUND, origin, CORRIDOR).unwrap();
    let (bricks, air) = (state(BlockKind::StoneBricks), state(BlockKind::Air));
    for x in WELL.0..=WELL.1 {
        for z in WELL.0..=WELL.1 {
            for y in WELL_FLOOR..=WELL_TOP {
                m.set_block(x, y, z, bricks).unwrap();
            }
        }
    }
    // The well's foot, and the way through its south wall and the corridor's end wall.
    for x in WELL.0 + 1..WELL.1 {
        for y in WELL_FLOOR + 1..=WELL_FLOOR + 3 {
            for z in WELL.0 + 1..=WELL.1 + 1 {
                m.set_block(x, y, z, air).unwrap();
            }
        }
    }
    more(&mut m);
    m
}

fn search(more: impl Fn(&mut sim::ModelWorld)) -> Search {
    let goals = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let table = std::sync::Arc::new(bot::goals_table(goals).unwrap());
    let mut plan = plan::Plan::with_table(plan::Aim::Race, table);
    // The eyes' fix, as two crossed throws leave it (race 47824376629: err 2 to 3).
    plan.fix = Some(plan::eyes::Fix {
        point: [0.5, 0.5],
        err_along: 3.0,
        err_across: 3.0,
    });
    let mut sim = Sim::new(CONFIG, world(more)).seeded(19);
    // An overland arrival's kit (race 47824376629 lane 5 at the fix: eyes, pickaxes, blocks, food).
    for stack in [
        (ItemKind::IronPickaxe, 1),
        (ItemKind::StonePickaxe, 1),
        (ItemKind::StonePickaxe, 1),
        (ItemKind::StonePickaxe, 1),
        (ItemKind::IronSword, 1),
        (ItemKind::EnderEye, 12),
        (ItemKind::Cobblestone, 64),
        (ItemKind::Cobblestone, 64),
        (ItemKind::OakLog, 16),
        (ItemKind::CraftingTable, 1),
        (ItemKind::CookedPorkchop, 16),
    ] {
        sim.survival.give(stack);
    }
    let mut ledger = Vec::new();
    let mut lowest = f64::from(GROUND + 1);
    // Stepped until the End kit's climb is over: its wood points after that are typecraft's.
    let mut found = false;
    let run = bot::lockstep::run_acting(sim, "rs-search", 19, TICKS, 20, |w, _| {
        if found {
            return (physics::Controls::default(), Vec::new());
        }
        if let Some(b) = w.body {
            lowest = lowest.min(b.pos[1]);
        }
        let seen = plan.event_count;
        let c = plan.step(w);
        for e in plan.events_since(seen) {
            found |= e.what.starts_with("end kit: up over");
            ledger.push(format!("{:>6} note  {} ({})", e.tick, e.what, e.why));
        }
        ledger.extend(plan.take_records().into_iter().map(record_line));
        (c, plan.take_acts())
    });
    Search {
        ledger,
        run,
        lowest,
    }
}

/// From the fix to the room and back up: down to the well's bricks, through its wall, along the
/// corridor, the room read from its frames, and the End kit's climb on the bot's own marks.
/// Race 47824376629's three searches went down to y 28 to 31 beside the fix and tunnelled 4 to 11
/// spiral legs over the well's top, every leg "0 stone bricks seen exposed".
#[test]
fn the_search_goes_down_to_the_well_and_along_the_corridor_to_the_room_and_back_up() {
    let s = search(|_| {});
    let feet = s.run.world.body.map(|b| b.pos);
    println!(
        "search: {} stairs legs, {} bricks on the way down, {} walls broken, {} corridor walks, \
         {} no route, {} spiral legs, {} rooms found, {} ways kept, {} own-way walks, {} old \
         legs, {} up over; lowest y {:.0}, feet {feet:?}, health {:?}, dead {}",
        s.count("stronghold search stairs down"),
        s.count("stone bricks seen at"),
        s.count("stronghold wall broken"),
        s.count("stronghold corridor walk"),
        s.count("stronghold corridor: no route"),
        s.count("stronghold search leg"),
        s.count("portal room found"),
        s.count("stronghold way kept"),
        s.count("end kit: up its own way to"),
        s.count("end kit: up the old leg"),
        s.count("end kit: up over"),
        s.lowest,
        s.run.min_health_in_script,
        s.run.world.death.is_some(),
    );
    println!("{}", s.story());
    assert!(s.run.world.death.is_none(), "the bot died");
    assert_eq!(
        s.count("portal room found"),
        1,
        "no portal room found in {TICKS} ticks"
    );
    // The first search of race 47824376629 to see a brick did so 18,800 ticks in; none found
    // the room. Here the room is read under 3,000 ticks from the fix (probe 49002524906: 2,316).
    assert_eq!(s.count("stronghold search leg"), 0, "a spiral leg in rock");
    assert!(
        s.count("end kit: up its own way to") >= 1,
        "the End kit did not climb the bot's own way"
    );
    assert_eq!(
        s.count("end kit: up over"),
        1,
        "the End kit's climb did not reach the surface in {TICKS} ticks"
    );
}

/// A grate across the corridor (a stronghold's corridors hold iron bars, wooden doors and iron
/// doors): iron bars over the corridor's whole inside, 9 past the well. The walker's moves do
/// not pass bars, so the corridor walk's flood ends there.
#[test]
fn a_grate_across_the_corridor_is_passed() {
    passed(BlockKind::IronBars);
}

/// An iron door across the corridor (no button is pressed: it is dug).
#[test]
fn an_iron_door_across_the_corridor_is_passed() {
    passed(BlockKind::IronDoor);
}

/// A wooden door across the corridor.
#[test]
fn an_oak_door_across_the_corridor_is_passed() {
    passed(BlockKind::OakDoor);
}

/// The corridor closed 9 past the well by `kind` over its whole inside: the search gets past it
/// to the room and the End kit back up.
fn passed(kind: BlockKind) {
    let s = search(|m| {
        let bars = state(kind);
        for x in WELL.0 + 1..WELL.1 {
            for y in WELL_FLOOR + 1..=WELL_FLOOR + 3 {
                m.set_block(x, y, WELL.1 + 10, bars).unwrap();
            }
        }
    });
    println!(
        "{kind:?}: {} stairs legs, {} bricks on the way down, {} walls broken, {} corridor walks, \
         {} no route, {} bars opened, {} spiral legs, {} rooms found, {} up over; lowest y {:.0}, \
         feet {:?}",
        s.count("stronghold search stairs down"),
        s.count("stone bricks seen at"),
        s.count("stronghold wall broken"),
        s.count("stronghold corridor walk"),
        s.count("stronghold corridor: no route"),
        s.count("stronghold corridor: bars opened"),
        s.count("stronghold search leg"),
        s.count("portal room found"),
        s.count("end kit: up over"),
        s.lowest,
        s.run.world.body.map(|b| b.pos),
    );
    println!("{}", s.story());
    assert!(s.run.world.death.is_none(), "the bot died");
    // Once or more: a ring first read from one frame is noted again when its centre moves
    // (probe 49013265224: 1 frame through the opened door, then 9).
    assert!(
        s.count("portal room found") >= 1,
        "no portal room found past the {kind:?} in {TICKS} ticks"
    );
    // Probe 49007057109: the room found from one cell outside its box, then a walk of 0 cells
    // every tick to the end.
    assert!(
        s.count("stronghold walk to") <= 20,
        "{} walks to the room's floor",
        s.count("stronghold walk to")
    );
    assert_eq!(
        s.count("end kit: up over"),
        1,
        "the End kit's climb did not reach the surface in {TICKS} ticks"
    );
}
