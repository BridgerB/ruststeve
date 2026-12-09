//! What memory would hold of each watched kind if a recording were folded with today's code
//! (issue 82: how much gold `memory::BARTER_WATCHED` adds to a Nether run). It folds the world from
//! the start (a resumed run from its recorded start state) and never takes a later checkpoint's
//! world, so every sighting is today's rule applied to the recorded packets.
//!
//!     memkinds <recording.rsr> [<more.rsr> ...]
//!
//! For each file: the sightings in the log and on record at the start and at the end, and the
//! latest sighting of each position counted by dimension and block kind.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::ExitCode;

use record::{Folder, Record, Recording};
use world::World;

fn main() -> ExitCode {
    let files: Vec<String> = std::env::args().skip(1).collect();
    if files.is_empty() {
        eprintln!("usage: memkinds <recording.rsr> [<more.rsr> ...]");
        return ExitCode::FAILURE;
    }
    let mut failed = false;
    for f in &files {
        if let Err(e) = one(Path::new(f)) {
            eprintln!("memkinds: {f}: {e}");
            failed = true;
        }
    }
    if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

/// The latest sighting of each position, by dimension and block kind.
fn kinds(w: &World) -> BTreeMap<(String, String), u64> {
    let mut out = BTreeMap::new();
    for ((dim, _), i) in w.memory.latest_index() {
        let Some(s) = w.memory.log().get(*i) else {
            continue;
        };
        let kind = data::block_of_state(s.state)
            .and_then(|k| k.name())
            .unwrap_or("unknown")
            .to_owned();
        *out.entry((dim.clone(), kind)).or_default() += 1;
    }
    out
}

fn one(path: &Path) -> Result<(), String> {
    let mut rec = Recording::open(path)?;
    let mut folder = Folder::new();
    let mut start: Option<(usize, usize)> = None;
    let mut ticks = 0u64;
    while let Some(r) = rec.next_record()? {
        match r {
            Record::Event(e) => {
                if start.is_none() {
                    start = Some((
                        folder.world.memory.log().len(),
                        folder.world.memory.latest_index().len(),
                    ));
                }
                folder.step(&e)?;
                ticks = folder.world.session.server_ticks;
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
    let (log0, cells0) = start.unwrap_or_default();
    println!(
        "{}: {} events, {ticks} server ticks; sightings {log0} -> {}, cells on record {cells0} -> {}",
        path.display(),
        folder.events,
        folder.world.memory.log().len(),
        folder.world.memory.latest_index().len()
    );
    for ((dim, kind), n) in kinds(&folder.world) {
        println!("  {dim} {kind} {n}");
    }
    Ok(())
}
