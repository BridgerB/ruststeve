//! gen-xray, "exposed" means seen (brain/ruststeve/decisions/strict-no-xray.md): a fleet guard
//! against the model. From the `stone` kit with the iron kit as the aim, on a flat world whose
//! rock holds sealed caves with iron ore in their walls (the ore's only open faces are the sealed
//! cave's air) and sealed single ores, beside iron ore exposed on the surface. The whole planner
//! runs closed loop (`Plan::step`): the walk to exposed ore, stairs down to the iron row's depth,
//! the level tunnel, the explore. Every tick each target the planner holds (a walk's goal, a dig's
//! cell, the dig toward's aim), and every 100 ticks each ore `exposed_near` returns, must not touch
//! a sealed feature the bot has not opened: before gen-xray an ore facing a sealed cave's air was
//! "exposed" to every mine row. A feature is opened once a cell of its shell is no longer the
//! stone it was built in (the bot cut into it).

use data::{BlockKind, ItemKind};
use plan::path::Cell;
use plan::{Aim, Plan, Task};
use sim::{Config, Sim, flat_world};
use world::{BlockPos, World};

const CONFIG: Config = Config {
    view_distance: 2,
    simulation_distance: 2,
    peaceful: true,
};

/// A sealed feature's box: a cave's air and the ore in its wall, or one ore.
#[derive(Clone, Copy, Debug)]
struct Sealed {
    lo: Cell,
    hi: Cell,
}

impl Sealed {
    fn holds(&self, c: Cell) -> bool {
        (self.lo.0..=self.hi.0).contains(&c.0)
            && (self.lo.1..=self.hi.1).contains(&c.1)
            && (self.lo.2..=self.hi.2).contains(&c.2)
    }

    /// Within a block of it: a walk's stand cell beside ore aims at the ore.
    fn near(&self, c: Cell) -> bool {
        (self.lo.0 - 1..=self.hi.0 + 1).contains(&c.0)
            && (self.lo.1 - 1..=self.hi.1 + 1).contains(&c.1)
            && (self.lo.2 - 1..=self.hi.2 + 1).contains(&c.2)
    }

    /// Opened: a shell cell is no longer stone (the bot cut into it and saw in).
    fn opened(&self, w: &World) -> bool {
        let rock = |k: Option<BlockKind>| matches!(k, Some(BlockKind::Stone) | None);
        (self.lo.0 - 1..=self.hi.0 + 1).any(|x| {
            (self.lo.1 - 1..=self.hi.1 + 1).any(|y| {
                (self.lo.2 - 1..=self.hi.2 + 1)
                    .any(|z| !self.holds((x, y, z)) && !rock(w.block_at(BlockPos::new(x, y, z))))
            })
        })
    }
}

fn targets(p: &Plan) -> Vec<(&'static str, Cell)> {
    let mut out = Vec::new();
    match &p.task {
        Task::ToLog(w) => out.push(("walk-to-log", w.target)),
        Task::Explore(w) => out.push(("explore", w.target)),
        Task::Dig(d) => out.push(("dig", d.target)),
        _ => {}
    }
    if let Some((c, _, _)) = p.toward {
        out.push(("dig toward", c));
    }
    out
}

#[test]
fn ore_facing_sealed_air_is_never_a_target() {
    let mut m = flat_world(2, 63).unwrap();
    let st = |k: BlockKind| k.info().unwrap().default_state;
    // The bot starts underground at the iron row's depth, in a chamber 3 by 3 by 3 round the
    // origin (feet y 16) with one iron ore in its wall: a staircase from the surface ends some 48
    // blocks along its heading, out of reach of anything placed round the spawn (CI 46170818367:
    // no ore facing sealed air was ever in reach).
    for x in -1..=1 {
        for z in -1..=1 {
            for y in 16..=18 {
                m.set_block(x, y, z, st(BlockKind::Air)).unwrap();
            }
        }
    }
    m.set_block(2, 16, 0, st(BlockKind::IronOre)).unwrap();
    let mut sealed: Vec<Sealed> = Vec::new();
    // Sealed caves 5 by 5 by 3 at the iron row's depth, an iron ore set in each one's west wall
    // and floor: their only open faces are the cave's air.
    for (cx, cz) in [(0, 10), (0, -10), (10, 0), (-10, 0), (8, 8), (-8, -8)] {
        let (lo, hi) = ((cx - 2, 14, cz - 2), (cx + 2, 16, cz + 2));
        for x in lo.0..=hi.0 {
            for y in lo.1..=hi.1 {
                for z in lo.2..=hi.2 {
                    m.set_block(x, y, z, st(BlockKind::Air)).unwrap();
                }
            }
        }
        m.set_block(cx - 3, 15, cz, st(BlockKind::IronOre)).unwrap();
        m.set_block(cx, 13, cz, st(BlockKind::IronOre)).unwrap();
        sealed.push(Sealed {
            lo: (cx - 3, 13, cz - 2),
            hi,
        });
    }
    // Sealed single ores in the rock round the descent.
    for c in [(5, 20, -5), (-5, 20, 5), (5, 22, 3), (-5, 22, -3)] {
        m.set_block(c.0, c.1, c.2, st(BlockKind::IronOre)).unwrap();
        sealed.push(Sealed { lo: c, hi: c });
    }
    m.spawn = [0.5, 16.0, 0.5];
    let goals = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let table = std::sync::Arc::new(bot::goals_table(goals).unwrap());
    let mut p = Plan::with_table(Aim::IronKit, table);
    let mut sim = Sim::new(CONFIG, m).seeded(7);
    for g in [
        (ItemKind::StonePickaxe, 1),
        (ItemKind::StoneSword, 1),
        (ItemKind::WoodenPickaxe, 1),
        (ItemKind::CraftingTable, 1),
        (ItemKind::OakLog, 3),
        (ItemKind::Stick, 3),
        (ItemKind::Cobblestone, 4),
    ] {
        sim.survival.give(g);
    }
    let ores = [BlockKind::IronOre, BlockKind::DeepslateIronOre];
    let mut bad: Vec<String> = Vec::new();
    let mut checked = 0u64;
    let mut lowest = i32::MAX;
    // The planner keeps its last 64 events only: count the refusals as they are written.
    let mut said = 0u64;
    let mut refusals = 0usize;
    let run = bot::lockstep::run_acting(sim, "rs-seen", 1, 20000, 20, |w, tick| {
        let c = p.step(w);
        refusals += p
            .events_since(said)
            .iter()
            .filter(|e| e.why.starts_with("its open face is unseen air"))
            .count();
        said = p.event_count;
        if let Some(b) = w.body {
            lowest = lowest.min(plan::path::feet_cell(b.pos).1);
        }
        let mut cells = targets(&p);
        if tick % 100 == 0 {
            cells.extend(
                plan::exposed_near(w, &ores)
                    .into_iter()
                    .map(|c| ("exposed_near", c)),
            );
        }
        for (what, t) in cells {
            checked += 1;
            if let Some(s) = sealed.iter().find(|s| s.near(t) && !s.opened(w))
                && bad.len() < 20
            {
                bad.push(format!("tick {tick}: {what} at {t:?}, in sealed {s:?}"));
            }
        }
        (c, p.take_acts())
    });
    assert!(
        bad.is_empty(),
        "targets in rock never seen: {bad:#?}\nlast events {:#?}",
        p.events.iter().rev().take(20).collect::<Vec<_>>()
    );
    assert!(checked > 0);
    assert!(
        lowest <= 20,
        "the bot never went down (lowest feet y {lowest}); last events {:#?}",
        p.events.iter().rev().take(20).collect::<Vec<_>>()
    );
    // The count, for the report: `cargo test -p bot --test seen_faces -- --nocapture`.
    println!(
        "seen_faces: {refusals} unseen-face refusals noted, {checked} targets checked, lowest feet y {lowest}"
    );
    // The guard means something only if an ore facing sealed air was in reach and refused.
    assert!(
        refusals > 0,
        "no unseen-face refusal noted; lowest feet y {lowest}"
    );
    assert!(!run.died);
}
