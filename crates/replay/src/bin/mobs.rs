//! mobs: where the entities stand while the bot is deep under ground (the lava search's count,
//! `docs/problems/lean-gate.md`): folds a recording and, every `--every` server ticks in the
//! overworld with the feet at or under `--below`, prints the feet and every entity within
//! `--range` blocks of them (kind, place, distance), items and orbs left out. The ledger and
//! senses give a mob's distance only; this gives the bearing.
//!
//! ```text
//! cargo run -p replay --bin mobs -- <file.rsr>... [--every 200] [--below -40] [--range 64] [--force]
//! ```

use std::fmt::Write as _;
use std::path::Path;
use std::process::ExitCode;

use record::{COMMIT, EventRecord, Folder, Record, Recording, check_commit};

/// The overworld's dimension name.
const OVERWORLD: &str = "minecraft:overworld";

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("mobs: {e}");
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

fn one(file: &str, every: u64, below: f64, range: f64, force: bool) -> Result<(), String> {
    let mut r = Recording::open(Path::new(file))?;
    let header = match r.next_record()? {
        Some(Record::Header(h)) => h,
        Some(_) | None => return Err("the recording has no header".to_owned()),
    };
    check_commit(&header, COMMIT, force)?;
    println!(
        "mobs {} (recorded at {}, folded at {COMMIT}), every {every} ticks, feet at or under {below}, within {range}",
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
                let mut line = format!(
                    "{at:>8} feet {:.1},{:.1},{:.1}",
                    b.pos[0], b.pos[1], b.pos[2]
                );
                for e in w.entities.values() {
                    let name = e.kind.name().unwrap_or("unknown");
                    if e.dead || matches!(name, "item" | "experience_orb" | "arrow") {
                        continue;
                    }
                    let d = (0..3)
                        .map(|i| (e.pos[i] - b.pos[i]).powi(2))
                        .sum::<f64>()
                        .sqrt();
                    if d <= range {
                        let _ = write!(
                            line,
                            " | {name} {:.1},{:.1},{:.1} d {d:.1}",
                            e.pos[0], e.pos[1], e.pos[2]
                        );
                    }
                }
                println!("{line}");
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
    let takes = ["--every", "--below", "--range"];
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
        return Err(
            "usage: mobs <file.rsr>... [--every ticks] [--below y] [--range blocks] [--force]"
                .to_owned(),
        );
    }
    let every: u64 = value(&args, "--every")
        .map_or(Ok(200), str::parse)
        .map_err(|e| format!("--every: {e}"))?;
    let below: f64 = value(&args, "--below")
        .map_or(Ok(-40.0), str::parse)
        .map_err(|e| format!("--below: {e}"))?;
    let range: f64 = value(&args, "--range")
        .map_or(Ok(64.0), str::parse)
        .map_err(|e| format!("--range: {e}"))?;
    for f in &files {
        one(f, every, below, range, force)?;
    }
    Ok(())
}
