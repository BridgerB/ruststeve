//! Throwaway (not for merge): the real bot's view of the drops and the gravel round
//! (-176, 23, -479) in case 186's recording, 24,180 to 24,620, each server tick it changes:
//! what the sim's falling model must match (probe 804: the model's bot saw the drop
//! mid-fall and gave it up).
//!
//! ```text
//! cargo run -p replay --bin dbgitems -- <file.rsr>
//! ```

use std::path::Path;
use std::process::ExitCode;

use record::{EventRecord, Folder, Record, Recording};
use world::BlockPos;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("dbgitems: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let file = std::env::args()
        .nth(1)
        .ok_or("usage: dbgitems <file.rsr>")?;
    let mut r = Recording::open(Path::new(&file))?;
    let mut folder = Folder::new();
    let mut last = String::new();
    while let Some(rec) = r.next_record()? {
        match rec {
            Record::Event(e) => {
                let tick = matches!(e, EventRecord::Tick { .. });
                folder.step(&e)?;
                let w = &folder.world;
                let at = w.session.server_ticks;
                // The window round the second dig (24,195) and the real drop's end (24,563).
                if !tick || !(24_180..=24_620).contains(&at) {
                    continue;
                }
                let mut s = String::new();
                for y in 22..=25 {
                    for z in [-479, -478] {
                        let b = w.block_at(BlockPos::new(-176, y, z));
                        s.push_str(&format!(" ({y},{z}):{b:?}"));
                    }
                }
                s.push('\n');
                for (id, e) in &w.entities {
                    let d = (e.pos[0] + 175.5).abs().max((e.pos[2] + 478.5).abs());
                    if d < 6.0 && (e.pos[1] - 20.0).abs() < 12.0 {
                        s.push_str(&format!(
                            "  entity {id} {:?} {:?} v {:?}\n",
                            e.kind, e.pos, e.velocity
                        ));
                    }
                }
                if s != last {
                    println!("tick {at}{s}");
                    last = s;
                }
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
