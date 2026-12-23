//! guard: tick by tick through a span of a recording, what a raised shield had to face (the
//! shield count of Dec 23, 2026, docs/problems/under-fire.md wall 10: does a raise block an
//! arrow). For every tick from `--from` to `--to` it prints the body, the yaw held, the acts sent
//! that tick (the off-hand use and its release among them), the off hand's item, each bow
//! shooter within 24 blocks with its bearing from the bot and how far that is off the yaw held
//! (a shield blocks only what comes from within 90 degrees of the look), each arrow within 24,
//! and what the server said that tick: a shield block heard, a bow loosed, an arrow landing, a
//! hit taken.
//!
//! ```text
//! cargo run -p replay --bin guard -- <file.rsr> --from <ticks> --to <ticks> [--force]
//! ```

use std::path::Path;
use std::process::ExitCode;

use data::EntityKind;
use record::{COMMIT, EventRecord, Folder, Record, Recording, check_commit};

/// Blocks within which shooters and arrows are printed.
const NEAR: f64 = 24.0;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("guard: {e}");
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

fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt()
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let force = args.iter().any(|a| a == "--force");
    let file = args
        .first()
        .filter(|a| !a.starts_with("--"))
        .ok_or("usage: guard <file.rsr> --from <ticks> --to <ticks> [--force]")?;
    let num = |name: &str| -> Result<u64, String> {
        value(&args, name)
            .ok_or(format!("{name} needs ticks"))?
            .parse::<u64>()
            .map_err(|e| format!("{name}: {e}"))
    };
    let (from, to) = (num("--from")?, num("--to")?);
    let mut r = Recording::open(Path::new(file))?;
    let header = match r.next_record()? {
        Some(Record::Header(h)) => h,
        Some(_) | None => return Err("no header".to_owned()),
    };
    check_commit(&header, COMMIT, force)?;
    println!("== {file} ({}) ticks {from} to {to}", header.bot_name);
    let mut folder = Folder::new();
    let mut held = physics::Controls::default();
    let mut acts: Vec<String> = Vec::new();
    while let Some(rec) = r.next_record()? {
        let e = match rec {
            Record::Event(e) => e,
            Record::Checkpoint {
                event_index, world, ..
            } => {
                folder.take_start(event_index, &world);
                continue;
            }
            Record::Header(_)
            | Record::Effects(_)
            | Record::Note(_)
            | Record::PlanCheckpoint { .. } => continue,
        };
        match &e {
            EventRecord::Controls(c) => held = *c,
            EventRecord::Act(a) => acts.push(format!("{a:?}")),
            EventRecord::Packet { .. } | EventRecord::Tick { .. } => {}
        }
        let tick = matches!(e, EventRecord::Tick { .. });
        folder.step(&e)?;
        if !tick {
            continue;
        }
        let w = &folder.world;
        let now = w.session.server_ticks;
        if now > to {
            break;
        }
        let sent = std::mem::take(&mut acts);
        if now < from {
            continue;
        }
        let Some(body) = w.body else {
            continue;
        };
        let off = w
            .inventory
            .slots
            .get(&plan::shield::OFF_HAND)
            .map_or("nothing".to_owned(), |(k, _)| format!("{k:?}"));
        let mut shooters: Vec<(f64, String)> = Vec::new();
        let mut arrows: Vec<(f64, String)> = Vec::new();
        for (id, m) in &w.entities {
            let d = dist(body.pos, m.pos);
            if m.dead || d > NEAR {
                continue;
            }
            match m.kind {
                EntityKind::Arrow | EntityKind::SpectralArrow => {
                    arrows.push((d, format!("arrow#{id} d{d:.1}")));
                }
                k if plan::defend::BOW_SHOOTERS.contains(&k) => {
                    let bearing = plan::walk::yaw_to(body.pos, m.pos);
                    let off_yaw = (bearing - held.yaw).rem_euclid(360.0);
                    let off_yaw = off_yaw.min(360.0 - off_yaw);
                    shooters.push((
                        d,
                        format!("{k:?}#{id} d{d:.1} bearing {bearing:.0} off-yaw {off_yaw:.0}"),
                    ));
                }
                _ => {}
            }
        }
        shooters.sort_by(|a, b| a.0.total_cmp(&b.0));
        arrows.sort_by(|a, b| a.0.total_cmp(&b.0));
        let heard: Vec<String> = w
            .sounds
            .iter()
            .filter(|h| h.at_tick == now)
            .filter(|h| {
                h.name.contains("shield") || h.name.contains("shoot") || h.name.contains("arrow")
            })
            .map(|h| h.name.clone())
            .collect();
        let hits: Vec<String> = w
            .hits
            .iter()
            .filter(|h| h.at_tick == now)
            .map(|h| format!("HIT {}", h.damage_type))
            .collect();
        println!(
            "{now} hp {:?} at {:.1},{:.1},{:.1} yaw {:.0} off-hand {off} | acts [{}] | {} | {} | {} {}",
            w.player.health,
            body.pos[0],
            body.pos[1],
            body.pos[2],
            held.yaw,
            sent.join(", "),
            shooters
                .into_iter()
                .map(|s| s.1)
                .collect::<Vec<_>>()
                .join("; "),
            arrows
                .into_iter()
                .map(|s| s.1)
                .collect::<Vec<_>>()
                .join("; "),
            heard.join(", "),
            hits.join(", ")
        );
    }
    Ok(())
}
