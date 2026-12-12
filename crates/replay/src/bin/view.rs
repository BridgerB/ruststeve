//! view: fold a recording from its start and write what a person needs to watch the bot on the
//! site's replay page (site/src/routes/replay): where it stood every second, and every five
//! seconds the blocks round it as it knew them, the mobs near it and what it held.
//!
//! ```text
//! cargo run -p replay --bin view -- <file.rsr> --out view.json [--every 100] [--radius 8] [--force]
//! ```
//!
//! The output is JSON, for the browser (a recording is never JSON; this is a rendering of one):
//!
//! - `palette`: block names; a frame's cells are indexes into it (0 is air, 1 is not loaded).
//! - `track`: `[ticks, x, y, z, yaw, health, food, dimension]` every 20 server ticks.
//! - `frames`: every `--every` ticks, `c` the feet cell, `rle` the cells of the cube round it as
//!   `[index, count, ...]` runs (y up from `c.y - below`, then z, then x), `e` the entities within
//!   16 blocks as `[kind, x, y, z]`, and `inv` the inventory when it changed since the last frame.
//! - `stages`: `[ticks, stage]` each time a stage was first reached.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;
use std::process::ExitCode;

use record::{COMMIT, Folder, Record, Recording, check_commit};
use world::{BlockPos, World};

/// Server ticks between two rows of the track: a second.
const TRACK_EVERY: u64 = 20;
/// Layers under and over the feet cell in a frame's cube: the floor the bot stands on and what
/// is under it, and its head, the roof and what is over that.
const BELOW: i32 = 5;
const ABOVE: i32 = 6;
/// Entities further than this from the bot are left out of a frame.
const ENTITY_RANGE: f64 = 16.0;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("view: {e}");
            ExitCode::FAILURE
        }
    }
}

/// A JSON string: quotes, backslashes and control characters escaped.
fn quoted(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if u32::from(c) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn feet(w: &World) -> Option<[f64; 3]> {
    w.body.map(|b| b.pos).or(w.player.pos)
}

/// The palette index of a block name, added on first sight.
fn index(palette: &mut Vec<String>, by_name: &mut BTreeMap<String, usize>, name: &str) -> usize {
    if let Some(i) = by_name.get(name) {
        return *i;
    }
    palette.push(name.to_owned());
    by_name.insert(name.to_owned(), palette.len() - 1);
    palette.len() - 1
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let force = args.iter().any(|a| a == "--force");
    let mut file = None;
    let mut out_path = None;
    let mut every: u64 = 100;
    let mut radius: i32 = 8;
    let mut it = args.iter().filter(|a| a.as_str() != "--force");
    while let Some(a) = it.next() {
        match a.as_str() {
            "--out" => out_path = Some(it.next().ok_or("--out needs a path")?.clone()),
            "--every" => {
                every = it
                    .next()
                    .ok_or("--every needs ticks")?
                    .parse()
                    .map_err(|e| format!("--every: {e}"))?;
            }
            "--radius" => {
                radius = it
                    .next()
                    .ok_or("--radius needs a number")?
                    .parse()
                    .map_err(|e| format!("--radius: {e}"))?;
            }
            other => file = Some(other.to_owned()),
        }
    }
    let file = file.ok_or("usage: view <file.rsr> --out <view.json> [--every 100] [--radius 8]")?;
    let out_path = out_path.ok_or("say --out <view.json>")?;
    if every == 0 || radius < 1 {
        return Err("--every and --radius must be 1 or more".to_owned());
    }
    let (header, records) = Recording::read_all(Path::new(&file))?;
    check_commit(&header, COMMIT, force)?;

    let mut palette: Vec<String> = vec!["air".to_owned(), "?".to_owned()];
    let mut by_name: BTreeMap<String, usize> = BTreeMap::new();
    by_name.insert("air".to_owned(), 0);
    by_name.insert("cave_air".to_owned(), 0);
    by_name.insert("void_air".to_owned(), 0);
    let mut dims: Vec<String> = Vec::new();
    let mut track = String::new();
    let mut frames = String::new();
    let mut stages = String::new();
    let mut last_stage = None;
    let mut last_inv = String::new();
    let mut next_track = 0u64;
    let mut next_frame = 0u64;
    let mut frame_count = 0u64;

    let mut folder = Folder::new();
    for rec in &records {
        match rec {
            Record::Event(e) => {
                folder.step(e)?;
            }
            Record::Checkpoint {
                event_index, world, ..
            } => {
                // A resumed run starts from its first checkpoint, as `replay verify` takes it.
                folder.take_start(*event_index, world);
                continue;
            }
            Record::Header(_)
            | Record::Effects(_)
            | Record::Note(_)
            | Record::PlanCheckpoint { .. } => continue,
        }
        let w = &folder.world;
        let ticks = w.session.server_ticks;
        let Some([x, y, z]) = feet(w) else {
            continue;
        };
        if w.stage_reached != last_stage {
            last_stage = w.stage_reached;
            if let Some(s) = last_stage {
                if !stages.is_empty() {
                    stages.push(',');
                }
                let _ = write!(stages, "[{ticks},{}]", quoted(s.name()));
            }
        }
        if ticks >= next_track {
            next_track = ticks - ticks % TRACK_EVERY + TRACK_EVERY;
            let dim_name = w.dimension.as_ref().map_or("", |d| d.name.as_str());
            let dim = match dims.iter().position(|d| d == dim_name) {
                Some(i) => i,
                None => {
                    dims.push(dim_name.to_owned());
                    dims.len() - 1
                }
            };
            if !track.is_empty() {
                track.push(',');
            }
            let _ = write!(
                track,
                "[{ticks},{x:.1},{y:.1},{z:.1},{:.0},{:.0},{},{dim}]",
                w.player.yaw,
                w.player.health.unwrap_or(-1.0),
                w.player.food.unwrap_or(-1)
            );
        }
        if ticks >= next_frame {
            next_frame = ticks - ticks % every + every;
            let (cx, cy, cz) = (x.floor() as i32, y.floor() as i32, z.floor() as i32);
            let mut rle = String::new();
            let mut run: Option<(usize, u32)> = None;
            for by in cy - BELOW..=cy + ABOVE {
                for bz in cz - radius..=cz + radius {
                    for bx in cx - radius..=cx + radius {
                        let i = match w.block_at(BlockPos::new(bx, by, bz)) {
                            None => 1,
                            Some(k) => {
                                index(&mut palette, &mut by_name, k.name().unwrap_or("unknown"))
                            }
                        };
                        run = match run {
                            Some((j, n)) if j == i => Some((j, n + 1)),
                            Some((j, n)) => {
                                let _ = write!(rle, "{j},{n},");
                                Some((i, 1))
                            }
                            None => Some((i, 1)),
                        };
                    }
                }
            }
            if let Some((j, n)) = run {
                let _ = write!(rle, "{j},{n}");
            }
            let mut ents = String::new();
            for e in w.entities.values() {
                let d = ((e.pos[0] - x).powi(2) + (e.pos[1] - y).powi(2) + (e.pos[2] - z).powi(2))
                    .sqrt();
                if d > ENTITY_RANGE {
                    continue;
                }
                if !ents.is_empty() {
                    ents.push(',');
                }
                let _ = write!(
                    ents,
                    "[{},{:.1},{:.1},{:.1}]",
                    quoted(&format!("{:?}", e.kind)),
                    e.pos[0],
                    e.pos[1],
                    e.pos[2]
                );
            }
            let mut totals: BTreeMap<String, i64> = BTreeMap::new();
            for (item, n) in w.inventory.slots.values() {
                *totals.entry(format!("{item:?}")).or_default() += i64::from(*n);
            }
            let inv = totals
                .iter()
                .map(|(k, n)| format!("{}:{n}", quoted(k)))
                .collect::<Vec<_>>()
                .join(",");
            if frame_count > 0 {
                frames.push(',');
            }
            frame_count += 1;
            let _ = write!(
                frames,
                "{{\"t\":{ticks},\"c\":[{cx},{cy},{cz}],\"rle\":[{rle}],\"e\":[{ents}]"
            );
            if inv != last_inv {
                let _ = write!(frames, ",\"inv\":{{{inv}}}");
                last_inv = inv;
            }
            frames.push('}');
        }
    }

    let names = palette
        .iter()
        .map(|n| quoted(n))
        .collect::<Vec<_>>()
        .join(",");
    let dim_names = dims.iter().map(|n| quoted(n)).collect::<Vec<_>>().join(",");
    let json = format!(
        "{{\"commit\":{},\"every\":{every},\"radius\":{radius},\"below\":{BELOW},\"above\":{ABOVE},\"palette\":[{names}],\"dims\":[{dim_names}],\"stages\":[{stages}],\"track\":[{track}],\"frames\":[{frames}]}}\n",
        quoted(&header.commit)
    );
    std::fs::write(&out_path, &json).map_err(|e| format!("write {out_path}: {e}"))?;
    println!(
        "view: {frame_count} frames, {} palette names, {} bytes to {out_path}",
        palette.len(),
        json.len()
    );
    Ok(())
}
