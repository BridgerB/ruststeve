//! results: read batch and case files.
//!
//! ```text
//! cargo run -p results -- summary <dir or batch.rsb>...   # k/n per stage, coverage, endings (markdown)
//! cargo run -p results -- diagnose <dir>...               # by place, note kinds, cast failures (markdown)
//! cargo run -p results -- case <file.case.rsc>            # one case as text
//! cargo run -p results -- offline-uuid <name>              # the player file's UUID (snapshots)
//! cargo run -p results -- player-dat <gunzipped .dat>     # a player file as text (issue 17a)
//! cargo run -p results -- endermen <dirs>...               # seconds near endermen by place (17a)
//! cargo run -p results -- memory <memory.rsw> [kind]...    # a snapshot memory by dimension and kind (19a)
//! cargo run -p results -- region-find <region dir> <block|*>... [--box x0,y0,z0,x1,y1,z1]  # a block's cells (19a)
//! cargo run -p results -- region-strip <region dir> x0,z0 x1,z1 step   # column tops and biomes (19a)
//! cargo run -p results -- region-loot <region dir> x,z radius    # unrolled loot chests near a place (84)
//! cargo run -p results -- triage --run <id> --lanes lanes.toml --assets names.txt --out <toml> <dirs>...  # stops by signature (Phase B)
//! ```

use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Every file under the given paths whose name `keep` accepts, sorted.
fn files_under(paths: &[String], keep: fn(&str) -> bool) -> Vec<PathBuf> {
    fn walk(p: &Path, keep: fn(&str) -> bool, out: &mut Vec<PathBuf>) {
        if p.is_dir() {
            if let Ok(rd) = std::fs::read_dir(p) {
                for e in rd.flatten() {
                    walk(&e.path(), keep, out);
                }
            }
        } else if p.file_name().and_then(|n| n.to_str()).is_some_and(keep) {
            out.push(p.to_path_buf());
        }
    }
    let mut out = Vec::new();
    for p in paths {
        walk(Path::new(p), keep, &mut out);
    }
    out.sort();
    out
}

fn run(args: &[String]) -> Result<(), String> {
    match args.first().map(String::as_str) {
        Some("summary") => {
            let files = files_under(args.get(1..).unwrap_or(&[]), |n| n == "batch.rsb");
            if files.is_empty() {
                return Err("no batch.rsb found".to_owned());
            }
            let mut batches = files
                .iter()
                .map(|f| results::read_batch(f))
                .collect::<Result<Vec<_>, _>>()?;
            // Rows from before issue 56 carry no stage ticks: read them from the ledgers.
            for (b, f) in batches.iter_mut().zip(&files) {
                results::fill_stage_ticks(b, f.parent().unwrap_or(Path::new(".")));
            }
            print!(
                "{}",
                results::render_summary(
                    &results::summarize(&batches),
                    &batches,
                    results::observe::Observe::from_repo().as_ref(),
                )
            );
            // The keep row (issue 77's dropped-then-wanted bar), in every summary.
            print!(
                "\n{}",
                results::keep::summary_line(&results::keep::runs(&files)?)
            );
            Ok(())
        }
        Some("diagnose") => {
            let files = files_under(args.get(1..).unwrap_or(&[]), |n| n.ends_with(".case.rsc"));
            if files.is_empty() {
                return Err("no .case.rsc found".to_owned());
            }
            let cases = files
                .iter()
                .map(|f| results::read_case(f))
                .collect::<Result<Vec<_>, _>>()?;
            print!("{}", results::diagnose::diagnose(&cases));
            Ok(())
        }
        // >>> keep (issue 77): keep <dirs>...: per run the drops, the wants by source, the
        // dropped-then-wanted kinds with their ticks and the stash paths; a total a seed, then all.
        Some("keep") => {
            let files = files_under(args.get(1..).unwrap_or(&[]), |n| n == "batch.rsb");
            if files.is_empty() {
                return Err("no batch.rsb found".to_owned());
            }
            print!("{}", results::keep::render(&results::keep::runs(&files)?));
            Ok(())
        }
        // <<< keep
        Some("offline-uuid") => {
            let name = args.get(1).ok_or("offline-uuid needs a name")?;
            println!("{}", results::snapshot::offline_uuid(name));
            Ok(())
        }
        Some("ledger") => {
            let path = args.get(1).ok_or("ledger needs a file")?;
            let l: results::Ledger = results::read(Path::new(path))?;
            print!("{}", l.render());
            Ok(())
        }
        Some("senses") => {
            let path = args.get(1).ok_or("senses needs a file")?;
            let every = args
                .iter()
                .position(|a| a == "--every")
                .and_then(|i| args.get(i + 1))
                .and_then(|v| v.parse().ok())
                .unwrap_or(10);
            let s: results::SensesFile = results::read(Path::new(path))?;
            print!("{}", s.render(every));
            Ok(())
        }
        Some("case") => {
            let path = args.get(1).ok_or("case needs a file")?;
            print!("{}", results::read_case(Path::new(path))?.render());
            Ok(())
        }
        Some("player-dat") => {
            let path = args.get(1).ok_or("player-dat needs a gunzipped .dat")?;
            let raw = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
            print!("{}", results::census::player_dat(&raw)?);
            Ok(())
        }
        Some("memory") => {
            let path = args.get(1).ok_or("memory needs a memory.rsw")?;
            let m = results::snapshot::read_memory(Path::new(path))?;
            print!(
                "{}",
                results::snapshot::memory_report(&m, args.get(2..).unwrap_or(&[]))
            );
            Ok(())
        }
        Some("region-find") => {
            let dir = args.get(1).ok_or("region-find needs a region directory")?;
            // --box x0,y0,z0,x1,y1,z1 keeps the cells inside two corners.
            let boxed = args.iter().position(|a| a == "--box");
            let within = match boxed.and_then(|i| args.get(i + 1)) {
                Some(s) => {
                    let v: Vec<i32> = s
                        .split(',')
                        .map(|p| p.trim().parse().map_err(|e| format!("--box {s}: {e}")))
                        .collect::<Result<_, String>>()?;
                    match v[..] {
                        [a, b, c, d, e, f] => Some(([a, b, c], [d, e, f])),
                        _ => return Err("--box needs six numbers".to_owned()),
                    }
                }
                None => None,
            };
            let names: Vec<String> = args
                .get(2..boxed.unwrap_or(args.len()))
                .unwrap_or(&[])
                .iter()
                .map(|n| {
                    if n.contains(':') {
                        n.clone()
                    } else {
                        format!("minecraft:{n}")
                    }
                })
                .collect();
            for (n, p, biome) in results::region::find(Path::new(dir), &names, within)? {
                println!("{n} {} {} {} {biome}", p[0], p[1], p[2]);
            }
            Ok(())
        }
        Some("region-loot") => {
            // region-loot <dir> x,z radius: each block entity whose loot table is not yet rolled
            // (a structure chest no one opened) within the radius (flat) of x,z, nearest first.
            // Development knowledge for choosing worlds (issue 84); no bot reads a world file.
            let dir = args.get(1).ok_or("region-loot needs a region directory")?;
            let at = args.get(2).ok_or("region-loot needs x,z")?;
            let (x, z) = at
                .split_once(',')
                .and_then(|(a, b)| Some((a.parse::<i32>().ok()?, b.parse::<i32>().ok()?)))
                .ok_or("region-loot: x,z")?;
            let radius: f64 = args
                .get(3)
                .and_then(|s| s.parse().ok())
                .ok_or("region-loot needs a radius")?;
            let chunks = results::region::all_chunks(Path::new(dir))?;
            let flat = |p: &(i32, i32, i32)| f64::from(p.0 - x).hypot(f64::from(p.2 - z));
            let mut found: Vec<_> = chunks
                .iter()
                .flat_map(|c| c.loot.iter())
                .filter(|(p, ..)| flat(p) <= radius)
                .collect();
            found.sort_by(|a, b| flat(&a.0).total_cmp(&flat(&b.0)).then(a.0.cmp(&b.0)));
            for (p, id, t) in found {
                println!("{:.0} {p:?} {id} {t}", flat(p));
            }
            Ok(())
        }
        Some("region-strip") => {
            // region-strip <dir> x0,z0 x1,z1 step: the top block, its y and biome every step.
            let dir = args.get(1).ok_or("region-strip needs a region directory")?;
            let point = |i: usize| -> Result<(i32, i32), String> {
                let s = args.get(i).ok_or("region-strip needs x0,z0 x1,z1 step")?;
                let (a, b) = s.split_once(',').ok_or("a point is x,z")?;
                Ok((
                    a.trim().parse().map_err(|e| format!("{s}: {e}"))?,
                    b.trim().parse().map_err(|e| format!("{s}: {e}"))?,
                ))
            };
            let ((x0, z0), (x1, z1)) = (point(2)?, point(3)?);
            let step: f64 = args
                .get(4)
                .and_then(|s| s.parse().ok())
                .ok_or("region-strip needs a step")?;
            let chunks = results::region::all_chunks(Path::new(dir))?;
            let (dx, dz) = (f64::from(x1 - x0), f64::from(z1 - z0));
            let len = dx.hypot(dz);
            let n = (len / step).floor() as i32;
            for k in 0..=n {
                let t = f64::from(k) * step / len.max(1.0);
                let x = x0 + (dx * t).round() as i32;
                let z = z0 + (dz * t).round() as i32;
                match results::region::top(&chunks, x, z) {
                    Some((b, y, biome)) => {
                        println!("{:>5} {x} {z} {y} {b} {biome}", (f64::from(k) * step) as i32)
                    }
                    None => println!("{:>5} {x} {z} not generated", (f64::from(k) * step) as i32),
                }
            }
            Ok(())
        }
        Some("level-time") => {
            // level-time <level.dat>: Data.Time and every seed and time in the world's files (69).
            let path = args.get(1).ok_or("level-time needs a level.dat")?;
            print!(
                "{}",
                results::seeds::render_level(&results::seeds::level(Path::new(path))?)
            );
            Ok(())
        }
        Some("lineage-assets") => {
            // lineage-assets <lineage.toml>: `<tag> <asset>` a line, for a probe to download (69).
            let path = args.get(1).ok_or("lineage-assets needs a lineage file")?;
            for k in results::seeds::Lineage::read(Path::new(path))?.links {
                println!("{} {}", k.tag, k.asset);
            }
            Ok(())
        }
        Some("triage") => {
            // triage --run <id> --lanes <lanes.toml> --assets <names.txt> --out <triage.toml>
            // <dirs>... (Phase B, results::triage): every bot short of the win by signature,
            // with the snapshot from before its wall; the table to stdout for the summary.
            let (mut run, mut lanes, mut assets, mut out, mut report, mut dirs) =
                (None, None, None, None, None, Vec::new());
            let mut it = args.iter().skip(1);
            while let Some(a) = it.next() {
                let mut val = || it.next().cloned().ok_or(format!("{a} needs a value"));
                match a.as_str() {
                    "--run" => run = Some(val()?),
                    "--lanes" => lanes = Some(val()?),
                    "--assets" => assets = Some(val()?),
                    "--out" => out = Some(val()?),
                    // The race report beside it (results::report): each leg's tries and passes.
                    "--report" => report = Some(val()?),
                    _ => dirs.push(a.clone()),
                }
            }
            let run = run.ok_or("triage needs --run")?;
            let out = out.ok_or("triage needs --out")?;
            let files = files_under(&dirs, |n| n == "batch.rsb");
            let batches = files
                .iter()
                .map(|f| results::read_batch(f))
                .collect::<Result<Vec<_>, _>>()?;
            let with_dirs: Vec<(results::Batch, &Path)> = batches
                .into_iter()
                .zip(&files)
                .map(|(b, f)| (b, f.parent().unwrap_or(Path::new("."))))
                .collect();
            let lanes = match lanes {
                Some(p) => results::triage::read_lanes(Path::new(&p))?,
                None => Default::default(),
            };
            let assets: Vec<String> = match assets {
                Some(p) => std::fs::read_to_string(&p)
                    .map_err(|e| format!("{p}: {e}"))?
                    .lines()
                    .map(str::trim)
                    .filter(|l| !l.is_empty())
                    .map(str::to_owned)
                    .collect(),
                None => Vec::new(),
            };
            let t = results::triage::triage(&run, &with_dirs, &lanes, &assets);
            let text = toml::to_string(&t).map_err(|e| e.to_string())?;
            std::fs::write(&out, text).map_err(|e| format!("{out}: {e}"))?;
            print!("{}", results::triage::render(&t));
            if let Some(path) = report {
                let only: Vec<results::Batch> = with_dirs.iter().map(|(b, _)| b.clone()).collect();
                let r = results::report::report(&only, &lanes, &t);
                let text = toml::to_string(&r).map_err(|e| e.to_string())?;
                std::fs::write(&path, text).map_err(|e| format!("{path}: {e}"))?;
                print!("{}", results::report::render(&r));
            }
            Ok(())
        }
        Some("seeds") => {
            // seeds [--lineage <file> <root>] [--rows <out.toml>] <dirs>... (issue 69): per seed
            // the game ticks from spawn to each stage, then the table.
            let (mut lineage, mut rows_out, mut dirs) = (None, None, Vec::new());
            let mut it = args.iter().skip(1);
            while let Some(a) = it.next() {
                match a.as_str() {
                    "--lineage" => {
                        let file = it.next().ok_or("--lineage needs a file and a root")?;
                        let root = it.next().ok_or("--lineage needs a file and a root")?;
                        lineage = Some((file.clone(), root.clone()));
                    }
                    "--rows" => rows_out = Some(it.next().ok_or("--rows needs a file")?.clone()),
                    _ => dirs.push(a.clone()),
                }
            }
            let mut snaps = Vec::new();
            if let Some((file, root)) = lineage {
                let l = results::seeds::Lineage::read(Path::new(&file))?;
                for k in &l.links {
                    let dir = results::seeds::Lineage::link_dir(Path::new(&root), k);
                    let found =
                        results::seeds::snapshot_dirs(&[dir.to_string_lossy().into_owned()]);
                    let one = found.first().ok_or_else(|| {
                        format!("{}: no snapshot under {}", k.asset, dir.display())
                    })?;
                    if let Some(mut s) = results::seeds::read_snapshot(one)? {
                        if s.stage != k.stage {
                            eprintln!(
                                "seeds: {} says {}, the lineage {}",
                                k.asset, s.stage, k.stage
                            );
                        }
                        s.seed.clone_from(&l.seed);
                        eprintln!("seeds: link {} {} {}", s.stage, s.ticks, k.asset);
                        snaps.push(s);
                    }
                }
            }
            for d in results::seeds::snapshot_dirs(&dirs) {
                if let Some(s) = results::seeds::read_snapshot(&d)? {
                    snaps.push(s);
                }
            }
            // The runs under the same dirs (issue 56's stage ticks; the stalls): each batch's
            // seed from the nearest lanes.toml, its ledgers beside it.
            let mut batches = Vec::new();
            for f in files_under(&dirs, |n| n == "batch.rsb") {
                let mut b = results::read_batch(&f)?;
                let dir = f.parent().unwrap_or(Path::new(".")).to_path_buf();
                results::fill_stage_ticks(&mut b, &dir);
                batches.push((results::seeds::batch_seed(&f, b.lane), dir, b));
            }
            let stalls = results::seeds::stalls(&batches);
            if let Some(out) = rows_out {
                std::fs::write(&out, results::seeds::rows_toml(&snaps, &stalls)?)
                    .map_err(|e| format!("{out}: {e}"))?;
            }
            print!("{}", results::seeds::render(&results::seeds::fold(&snaps)));
            print!("{}", results::seeds::render_stalls(&stalls));
            print!(
                "{}",
                results::seeds::render_run_ticks(&results::seeds::run_ticks(&batches))
            );
            Ok(())
        }
        Some("endermen") => {
            let files = files_under(args.get(1..).unwrap_or(&[]), |n| n.ends_with(".senses.rss"));
            let mut census = results::census::EndermanCensus::default();
            for f in &files {
                match results::read::<results::SensesFile>(f) {
                    Ok(s) => census.add(&s.rows),
                    Err(e) => {
                        eprintln!("skipped {e}");
                        census.unreadable += 1;
                    }
                }
            }
            print!("{}", census.render());
            Ok(())
        }
        _ => Err(
            "usage: results summary <paths>... | results diagnose <paths>... | results case <file> | results ledger <file> | results senses <file> [--every N] | results offline-uuid <name>"
                .to_owned(),
        ),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("results: {e}");
            ExitCode::FAILURE
        }
    }
}
