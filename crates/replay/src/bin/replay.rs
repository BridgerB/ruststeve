//! replay: fold a recording at its own commit (brain/ruststeve/design/replay-and-why.md).
//!
//! ```text
//! cargo run -p replay -- verify <file.rsr> [--force]
//! cargo run -p replay -- export <file.rsr>
//! ```
//!
//! `verify` folds every event from the start and compares each step's effects, byte for byte,
//! with the recorded ones, and the world at each checkpoint with the recorded world; then it folds
//! again from the last checkpoint (`replay::verify_stream`: linear, a record at a time). Any
//! difference fails it. A recording from another
//! commit is refused unless `--force`: a fold with newer code drifts (the handoff's lesson 4.5).

use std::path::Path;
use std::process::ExitCode;

use record::{COMMIT, EffectRecord, Record, Recording, check_commit};

/// Flags that take a value (`--at 1200`); the rest (`--force`, `--plan`) stand alone.
const VALUED: [&str; 12] = [
    "--at",
    "--out",
    "--name",
    "--issue",
    "--signature",
    "--stop",
    "--idle",
    "--run",
    "--goal",
    "--goals",
    "--steps",
    "--radius",
];

const USAGE: &str = "usage: replay verify <file> [--force] [--plan [--at <ticks>] [--steps <n>] [--goals <toml>]] \
    | replay export <file> \
    | replay case <file> --at <ticks> --out <dir> --stop <ticks> [--name <n>] [--issue <n>] \
      [--signature <s>] [--idle <ticks>] [--run <id>] [--goal <aim>] [--radius <columns>] [--force]";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let force = args.iter().any(|a| a == "--force");
    let mut flags: std::collections::BTreeMap<&str, &str> = std::collections::BTreeMap::new();
    let mut positional: Vec<&String> = Vec::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if VALUED.contains(&a.as_str()) {
            if let Some(v) = it.next() {
                flags.insert(a.as_str(), v.as_str());
            }
        } else if !a.starts_with("--") {
            positional.push(a);
        }
    }
    let plan = args.iter().any(|a| a == "--plan");
    let result = match positional.as_slice() {
        [task, file] if task.as_str() == "verify" && plan => {
            verify_plan(Path::new(file), force, &flags)
        }
        [task, file] if task.as_str() == "verify" => verify(Path::new(file), force),
        [task, file] if task.as_str() == "export" => export(Path::new(file)),
        [task, file] if task.as_str() == "case" => case(Path::new(file), force, &flags),
        _ => Err(USAGE.to_owned()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("replay: {e}");
            ExitCode::FAILURE
        }
    }
}

fn verify(path: &Path, force: bool) -> Result<(), String> {
    // Read a record at a time: a long recording's checkpoints are never all in memory.
    let mut recording = Recording::open(path)?;
    let header = match recording.next_record()? {
        Some(Record::Header(h)) => h,
        Some(other) => return Err(format!("the first record is not a header: {other:?}")),
        None => return Err("an empty recording".to_owned()),
    };
    if header.format_version != record::FORMAT_VERSION {
        return Err(format!(
            "recording format {} (this build reads {})",
            header.format_version,
            record::FORMAT_VERSION
        ));
    }
    check_commit(&header, COMMIT, force)?;
    if header.dirty {
        eprintln!("replay: warning: the recording was made from a tree with uncommitted changes");
    }
    if header.commit != COMMIT {
        eprintln!(
            "replay: --force: folding a {} recording with {COMMIT}",
            header.commit
        );
    }
    println!(
        "replay: {} ({} {} as {}, commit {})",
        path.display(),
        header.minecraft_version,
        header.server,
        header.bot_name,
        header.commit
    );
    let from = std::time::Instant::now();
    let (report, records) = replay::verify_stream(|| recording.next_record())?;
    println!("{records} records");
    for line in &report.lines {
        eprintln!("{line}");
    }
    let full = &report.full;
    println!(
        "from the start: {} events, {} effects, {} checkpoints, {} mismatches",
        full.events, full.effects, full.checkpoints, full.mismatches
    );
    if report.start_taken {
        println!("the start state is recorded (a run resumed from a snapshot)");
    }
    if report.memory_only {
        println!(
            "the first checkpoint differs from the fold in its memory alone: a resumed run \
             recorded before the start state was kept; taken as the truth, not a mismatch"
        );
    }
    for r in &report.refolds {
        println!(
            "from checkpoint at event {} ({} ticks): {} events, {} mismatches",
            r.event_index, r.server_ticks, r.tally.events, r.tally.mismatches
        );
    }
    println!(
        "{} events stepped in {:.1} s",
        report.events_stepped(),
        from.elapsed().as_secs_f64()
    );
    let total = report.mismatches();
    if total == 0 {
        println!("replay: verified, 0 mismatches");
        Ok(())
    } else {
        Err(format!("{total} mismatches"))
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn export(path: &Path) -> Result<(), String> {
    let (header, records) = Recording::read_all(path)?;
    println!("header {header:?}");
    let mut event = 0u64;
    for rec in &records {
        match rec {
            Record::Event(record::EventRecord::Packet { state, id, body }) => {
                println!(
                    "event {event} packet {state:?} id {id} {} bytes {}",
                    body.len(),
                    hex(body)
                );
                event += 1;
            }
            Record::Event(record::EventRecord::Tick { now_ms, seed }) => {
                println!("event {event} tick now_ms {now_ms} seed {seed}");
                event += 1;
            }
            Record::Event(record::EventRecord::Controls(c)) => {
                println!("event {event} controls {c:?}");
                event += 1;
            }
            Record::Event(record::EventRecord::Act(a)) => {
                println!("event {event} act {a:?}");
                event += 1;
            }
            Record::Effects(e) => {
                let list: Vec<String> = e
                    .iter()
                    .map(|x| match x {
                        EffectRecord::Send { id, body } => format!("send id {id} {}", hex(body)),
                        EffectRecord::SetCompression(t) => format!("compression {t}"),
                    })
                    .collect();
                println!("effects [{}]", list.join(", "));
            }
            Record::Checkpoint {
                event_index,
                server_ticks,
                world,
            } => println!(
                "checkpoint at event {event_index}, {server_ticks} server ticks: {} columns, {} entities, {} sightings",
                world.columns.len(),
                world.entities.len(),
                world.memory.log().len()
            ),
            Record::Note(n) => println!("note {n}"),
            Record::PlanCheckpoint {
                event_index,
                server_ticks,
                plan,
                ..
            } => println!(
                "plan checkpoint at event {event_index}, {server_ticks} server ticks: task {}",
                plan.task.name()
            ),
            Record::Header(h) => println!("header {h:?}"),
        }
    }
    Ok(())
}

fn number(
    flags: &std::collections::BTreeMap<&str, &str>,
    name: &str,
) -> Result<Option<u64>, String> {
    flags
        .get(name)
        .map(|v| v.parse().map_err(|e| format!("{name} {v}: {e}")))
        .transpose()
}

fn table(path: &str) -> Result<std::sync::Arc<plan::make::Table>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let goals: plan::make::Goals = toml::from_str(&text).map_err(|e| format!("{path}: {e}"))?;
    Ok(std::sync::Arc::new(plan::make::Table::new(&goals)?))
}

/// `verify --plan` (plan_check): the planner stepped again on the recorded world, every
/// decision compared with the bot's.
fn verify_plan(
    path: &Path,
    force: bool,
    flags: &std::collections::BTreeMap<&str, &str>,
) -> Result<(), String> {
    let mut recording = Recording::open(path)?;
    let header = match recording.next_record()? {
        Some(Record::Header(h)) => h,
        _ => return Err("the first record is not a header".to_owned()),
    };
    check_commit(&header, COMMIT, force)?;
    let goals = flags.get("--goals").copied().unwrap_or("config/goals.toml");
    let from = number(flags, "--at")?.unwrap_or(0);
    let steps = number(flags, "--steps")?;
    let r = replay::plan_check::verify_plan(
        || recording.next_record(),
        Some(table(goals)?),
        from,
        steps,
    )?;
    let Some((event, ticks)) = r.start else {
        return Err(format!(
            "no plan checkpoint at or past {from} ticks: a recording from before Dec 2026, or a run with no planner"
        ));
    };
    for line in &r.lines {
        eprintln!("{line}");
    }
    println!(
        "plan: from the plan checkpoint at event {event} ({ticks} ticks): {} steps, {} differing; \
         {} later plan checkpoints, {} differing; {} respawns; first difference at {:?} ticks",
        r.steps, r.mismatches, r.checkpoints, r.checkpoint_mismatches, r.respawns, r.first_at
    );
    if r.total() == 0 {
        println!("replay: plan verified, 0 decision mismatches");
        Ok(())
    } else {
        Err(format!("{} decision mismatches", r.total()))
    }
}

/// `case` (bot::case): cut an exact case from a recording into a directory.
fn case(
    path: &Path,
    force: bool,
    flags: &std::collections::BTreeMap<&str, &str>,
) -> Result<(), String> {
    let (header, records) = Recording::read_all(path)?;
    check_commit(&header, COMMIT, force)?;
    let at = number(flags, "--at")?.ok_or("--at <ticks>: the cut")?;
    let out = flags.get("--out").ok_or("--out <dir>: cases/<name>")?;
    let stop = number(flags, "--stop")?.ok_or("--stop <ticks>: the bot's stop tick")?;
    let name = flags.get("--name").map_or_else(
        || {
            Path::new(out)
                .file_name()
                .map_or_else(|| "case".to_owned(), |n| n.to_string_lossy().into_owned())
        },
        |n| (*n).to_owned(),
    );
    let issue = number(flags, "--issue")?
        .map(u32::try_from)
        .transpose()
        .map_err(|e| e.to_string())?;
    // The race's no-progress cap (config/race.toml), or the stretch from the cut to the stop
    // when the cut is inside it: the bot idled from there to its stop.
    let idle = match number(flags, "--idle")? {
        Some(n) => n,
        None => 24_000.min(stop.saturating_sub(at).max(1)),
    };
    let goal = flags.get("--goal").copied().unwrap_or("race");
    let aim = plan::Aim::parse(goal).ok_or_else(|| format!("--goal {goal}: no such aim"))?;
    let radius = number(flags, "--radius")?
        .map_or(Ok(bot::case::RADIUS), i32::try_from)
        .map_err(|e| e.to_string())?;
    let c = bot::case::Cut {
        name,
        at,
        run: flags.get("--run").map(|r| (*r).to_owned()),
        recording: path
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned()),
        aim,
        expect: bot::case::Expect {
            issue,
            signature: flags.get("--signature").copied().unwrap_or("").to_owned(),
            stop_tick: stop,
            idle_limit: idle,
            pass_ticks: bot::case::PASS_TICKS,
            status: bot::case::Status::Fails,
        },
        radius,
    };
    let case = bot::case::cut(&header, &records, &c)?;
    case.write(Path::new(out))?;
    let m = &case.meta;
    println!(
        "case {} at {} ticks (event {}), plan {}: {} at {:?} in {}, {} columns, {} block changes, \
         {} slots, {} entities in view, {} sightings; expect past {} ({} idle ends it) -> {out}",
        m.name,
        m.at,
        m.event_index,
        if m.plan_recorded {
            "recorded"
        } else {
            "fresh (the recording has none)"
        },
        case.plan.task.name(),
        m.start.pos,
        m.start.dimension,
        case.world.columns.len(),
        case.world.changes.len(),
        m.start.inventory.len(),
        m.start.entities.len(),
        case.memory.log().len(),
        m.expect.stop_tick,
        m.expect.idle_limit,
    );
    Ok(())
}
