//! lavanear: the lava nearest the feet while the bot is deep, seen or not (the lava search's
//! count, `docs/problems/lean-gate.md`; for counting only: the planner never reads an unseen
//! block). Folds a recording and, every `--every` server ticks in the overworld with the feet at
//! or under `--below`, looks through the loaded columns within `--chunks` of the feet for lava
//! at or under `--top` and prints the nearest cell, the nearest one seen with an exposed face
//! (`plan::cast::seen`), and how many lie within 8 blocks.
//!
//! ```text
//! cargo run -p replay --bin lavanear -- <file.rsr>... [--every 400] [--below -50] [--top -40] [--floor y]
//!     [--chunks 3] [--force]
//! ```

use std::path::Path;
use std::process::ExitCode;

use data::BlockKind;
use record::{COMMIT, EventRecord, Folder, Record, Recording, check_commit};
use world::{BlockPos, World};

/// The overworld's dimension name.
const OVERWORLD: &str = "minecraft:overworld";

type Cell = (i32, i32, i32);

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("lavanear: {e}");
            ExitCode::FAILURE
        }
    }
}

fn value<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .map(String::as_str)
}

fn dist(a: [f64; 3], c: Cell) -> f64 {
    let p = [
        f64::from(c.0) + 0.5,
        f64::from(c.1) + 0.5,
        f64::from(c.2) + 0.5,
    ];
    (0..3).map(|i| (p[i] - a[i]).powi(2)).sum::<f64>().sqrt()
}

/// Every lava cell at or under `top` in the loaded columns within `chunks` of the feet.
fn lava(w: &World, feet: [f64; 3], chunks: i32, (floor, top): (i32, i32)) -> Vec<Cell> {
    let is = |s: u32| data::block_of_state(s) == Some(BlockKind::Lava);
    let at = BlockPos::containing(feet[0], feet[1], feet[2]).chunk();
    let mut out = Vec::new();
    for (pos, col) in w
        .columns
        .range(..)
        .filter(|(p, _)| (p.x - at.x).abs() <= chunks && (p.z - at.z).abs() <= chunks)
    {
        for (i, s) in col.sections.iter().enumerate() {
            let base = col.min_y + 16 * i32::try_from(i).unwrap_or(0);
            if base > top || base + 15 < floor || !s.blocks.may_contain(is) {
                continue;
            }
            for idx in 0..4096i32 {
                let c = (
                    pos.x * 16 + (idx & 15),
                    base + (idx >> 8),
                    pos.z * 16 + ((idx >> 4) & 15),
                );
                if c.1 <= top
                    && c.1 >= floor
                    && w.block_at(BlockPos::new(c.0, c.1, c.2)) == Some(BlockKind::Lava)
                {
                    out.push(c);
                }
            }
        }
    }
    out
}

fn one(
    file: &str,
    every: u64,
    below: f64,
    (floor, top): (i32, i32),
    chunks: i32,
    force: bool,
) -> Result<(), String> {
    let mut r = Recording::open(Path::new(file))?;
    let header = match r.next_record()? {
        Some(Record::Header(h)) => h,
        Some(_) | None => return Err("the recording has no header".to_owned()),
    };
    check_commit(&header, COMMIT, force)?;
    println!(
        "lavanear {} (recorded at {}, folded at {COMMIT}), every {every} ticks, feet at or under {below}, lava at or under {top}, {chunks} chunks",
        header.bot_name, header.commit
    );
    let mut folder = Folder::new();
    let mut next = 0u64;
    while let Some(rec) = r.next_record()? {
        match rec {
            Record::Event(e) => {
                let tick = matches!(e, EventRecord::Tick { .. });
                folder.step(&e)?;
                let w = &folder.world;
                let at = w.session.server_ticks;
                let over = w.dimension.as_ref().is_some_and(|d| d.name == OVERWORLD);
                if !tick || at < next || !over {
                    continue;
                }
                let Some(b) = w.body else { continue };
                if b.pos[1] > below {
                    continue;
                }
                next = at + every;
                let mut cells = lava(w, b.pos, chunks, (floor, top));
                cells.sort_by(|x, y| dist(b.pos, *x).total_cmp(&dist(b.pos, *y)));
                let nearest = cells.first();
                // The seen test walks to the eye: asked of the nearest 300 only.
                let seen = cells
                    .iter()
                    .take(300)
                    .find(|c| plan::cast::seen(w, **c).is_some());
                let within = cells.iter().filter(|c| dist(b.pos, **c) <= 8.0).count();
                // What the planner knows: the lava sources memory keeps (`plan::cast::lava_within`,
                // the cast-site choice's own list) within the hunt's far radius, at or over the
                // floor, and the nearest; and the nearest SOURCE seen now among the nearest 300.
                let known: Vec<Cell> = plan::cast::lava_within(w, plan::cast::FAR_RADIUS)
                    .into_iter()
                    .filter(|c| c.1 >= floor && c.1 <= top)
                    .collect();
                let known_near = known.iter().map(|c| dist(b.pos, *c)).min_by(f64::total_cmp);
                let seen_source = cells.iter().take(300).find(|c| {
                    plan::cast::seen(w, **c).is_some()
                        && w.state_at(BlockPos::new(c.0, c.1, c.2)).is_some_and(|s| {
                            // Level 0, the fluid's default state, is a source.
                            BlockKind::Lava.info().map(|i| i.default_state) == Some(s)
                        })
                });
                // The world's own waiting list of sources (`sight_pending_sources`, judged again
                // each look: the nearest 64 and a turning window of 64 more): how many wait, how
                // many of them memory could keep once seen (lava with an air neighbour, water with
                // air over it), and where the seen source stands in the list by taxicab from the
                // eye's cell, with the source that admits it now.
                let air = |c: Cell| {
                    matches!(
                        w.block_at(BlockPos::new(c.0, c.1, c.2)),
                        Some(BlockKind::Air | BlockKind::CaveAir)
                    )
                };
                // The nearest lava source memory would keep (an air neighbour) that a RAY from
                // the eye reaches now, among the nearest 300: sight in the narrow sense, without
                // the flood's joining through open air.
                let ray_source = cells.iter().take(300).find(|c| {
                    w.state_at(BlockPos::new(c.0, c.1, c.2))
                        .is_some_and(|s| BlockKind::Lava.info().map(|i| i.default_state) == Some(s))
                        && [
                            (c.0, c.1 - 1, c.2),
                            (c.0, c.1 + 1, c.2),
                            (c.0, c.1, c.2 - 1),
                            (c.0, c.1, c.2 + 1),
                            (c.0 - 1, c.1, c.2),
                            (c.0 + 1, c.1, c.2),
                        ]
                        .into_iter()
                        .any(air)
                        && format!("{:?}", plan::seen::source(w, **c)) == "Some(Ray)"
                });
                let waiting: Vec<Cell> = w
                    .sight_pending_sources
                    .values()
                    .flatten()
                    .copied()
                    .collect();
                let keepable = waiting
                    .iter()
                    .filter(|c| match w.block_at(BlockPos::new(c.0, c.1, c.2)) {
                        Some(BlockKind::Lava) => [
                            (c.0, c.1 - 1, c.2),
                            (c.0, c.1 + 1, c.2),
                            (c.0, c.1, c.2 - 1),
                            (c.0, c.1, c.2 + 1),
                            (c.0 - 1, c.1, c.2),
                            (c.0 + 1, c.1, c.2),
                        ]
                        .into_iter()
                        .any(air),
                        Some(_) => air((c.0, c.1 + 1, c.2)),
                        None => false,
                    })
                    .count();
                let taxi = |a: Cell, c: Cell| {
                    (i64::from(a.0) - i64::from(c.0)).abs()
                        + (i64::from(a.1) - i64::from(c.1)).abs()
                        + (i64::from(a.2) - i64::from(c.2)).abs()
                };
                let rank = match (seen_source, plan::seen::eye(w)) {
                    (Some(s), Some((_, goals))) => {
                        let d = taxi(goals[1], *s);
                        let nearer = waiting.iter().filter(|c| taxi(goals[1], **c) < d).count();
                        let by = plan::seen::source(w, *s);
                        if waiting.contains(s) {
                            format!("{nearer} by {by:?}")
                        } else {
                            format!("absent ({nearer} nearer) by {by:?}")
                        }
                    }
                    (Some(_), None) | (None, _) => "none".to_owned(),
                };
                // What a probing cut would meet: the highest lava in the feet's own column, and
                // the nearest lava on the plane at the floor's level or over it (an open lake
                // beside the line).
                let fc = BlockPos::containing(b.pos[0], b.pos[1], b.pos[2]);
                let under = cells
                    .iter()
                    .filter(|c| c.0 == fc.x && c.2 == fc.z && c.1 < fc.y)
                    .map(|c| c.1)
                    .max();
                let beside = cells
                    .iter()
                    .filter(|c| c.1 >= fc.y - 1 && c.1 <= fc.y + 1)
                    .map(|c| (c.0 - fc.x).abs().max((c.2 - fc.z).abs()))
                    .min();
                // The same with air over the lava: an open lake, which a bore at the feet's
                // height would open into.
                let lake = cells
                    .iter()
                    .filter(|c| c.1 >= fc.y - 1 && c.1 <= fc.y + 1)
                    .filter(|c| {
                        matches!(
                            w.block_at(BlockPos::new(c.0, c.1 + 1, c.2)),
                            Some(BlockKind::Air | BlockKind::CaveAir)
                        )
                    })
                    .map(|c| (c.0 - fc.x).abs().max((c.2 - fc.z).abs()))
                    .min();
                let show = |c: Option<&Cell>| {
                    c.map_or("none".to_owned(), |c| {
                        format!("{},{},{} d {:.1}", c.0, c.1, c.2, dist(b.pos, *c))
                    })
                };
                println!(
                    "{at:>8} feet {:.1},{:.1},{:.1} | nearest {} | seen {} | within8 {within} | cells {} | under {} | beside {} | lake {} | known {} nearest {} | seensource {} | waiting {} keepable {keepable} | rank {rank} | raysource {}",
                    b.pos[0],
                    b.pos[1],
                    b.pos[2],
                    show(nearest),
                    show(seen),
                    cells.len(),
                    under.map_or("none".to_owned(), |y| y.to_string()),
                    beside.map_or("none".to_owned(), |d| d.to_string()),
                    lake.map_or("none".to_owned(), |d| d.to_string()),
                    known.len(),
                    known_near.map_or("none".to_owned(), |d| format!("{d:.0}")),
                    show(seen_source),
                    waiting.len(),
                    show(ray_source)
                );
            }
            Record::Checkpoint {
                event_index, world, ..
            } => {
                folder.take_start(event_index, &world);
            }
            Record::Header(_)
            | Record::Effects(_)
            | Record::Note(_)
            | Record::PlanCheckpoint { .. } => {}
        }
    }
    Ok(())
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let force = args.iter().any(|a| a == "--force");
    let takes = ["--every", "--below", "--top", "--floor", "--chunks"];
    let files: Vec<String> = args
        .iter()
        .enumerate()
        .filter(|(i, a)| {
            !a.starts_with("--")
                && args
                    .get(i.wrapping_sub(1))
                    .is_none_or(|p| !takes.contains(&p.as_str()))
        })
        .map(|(_, a)| a.clone())
        .collect();
    if files.is_empty() {
        return Err("usage: lavanear <file.rsr>... [--every ticks] [--below y] [--top y] [--floor y] [--chunks n] [--force]".to_owned());
    }
    let every: u64 = value(&args, "--every")
        .map_or(Ok(400), str::parse)
        .map_err(|e| format!("--every: {e}"))?;
    let below: f64 = value(&args, "--below")
        .map_or(Ok(-50.0), str::parse)
        .map_err(|e| format!("--below: {e}"))?;
    let top: i32 = value(&args, "--top")
        .map_or(Ok(-40), str::parse)
        .map_err(|e| format!("--top: {e}"))?;
    // Lava under `--floor` is left out (40: surface lava only, for the choice before a descent).
    let floor: i32 = value(&args, "--floor")
        .map_or(Ok(i32::MIN), str::parse)
        .map_err(|e| format!("--floor: {e}"))?;
    let chunks: i32 = value(&args, "--chunks")
        .map_or(Ok(3), str::parse)
        .map_err(|e| format!("--chunks: {e}"))?;
    for f in &files {
        one(f, every, below, (floor, top), chunks, force)?;
    }
    Ok(())
}
