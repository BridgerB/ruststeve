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
const VALUED: [&str; 17] = [
    "--prewall",
    "--decide",
    "--at",
    "--case",
    "--out",
    "--name",
    "--issue",
    "--signature",
    "--stop",
    "--idle",
    "--stage-by",
    "--run",
    "--goal",
    "--goals",
    "--steps",
    "--radius",
    "--route",
];

const USAGE: &str = "usage: replay verify <file> [--force] [--plan [--at <ticks>] [--steps <n>] [--goals <toml>]] \
    | replay export <file> \
    | replay case <file> (--at <ticks> --stop <ticks> | --prewall <snapshot dir>) --out <dir> [--name <n>] [--issue <n>] \
      [--signature <s>] [--idle <ticks>] [--stage-by <tick>] [--run <id>] [--goal <aim>] [--radius <columns>] [--route current] [--force]";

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
        [task, file] if task.as_str() == "parity" => parity(Path::new(file), force, &flags),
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
         {} later plan checkpoints, {} differing; {} respawns{}",
        r.steps,
        r.mismatches,
        r.checkpoints,
        r.checkpoint_mismatches,
        r.respawns,
        r.first_at
            .map(|t| format!("; first difference at {t} ticks"))
            .unwrap_or_default()
    );
    if r.total() == 0 {
        println!("replay: plan verified, 0 decision mismatches");
        Ok(())
    } else {
        Err(format!("{} decision mismatches", r.total()))
    }
}

/// `parity`: run a case in the sim and set the bot's world there beside the recording's own at
/// each tick of `--at a,b,..`, naming the fields that differ (a sim gap until shown otherwise: the
/// planner verified on the recording, `verify --plan`, sees only the world, so where a case's run
/// leaves the recorded one the first differing field is why).
fn parity(
    path: &Path,
    force: bool,
    flags: &std::collections::BTreeMap<&str, &str>,
) -> Result<(), String> {
    let (header, records) = Recording::read_all(path)?;
    check_commit(&header, COMMIT, force)?;
    let dir = flags.get("--case").ok_or("parity needs --case <dir>")?;
    let case = bot::case::Case::read(Path::new(dir))?;
    let goals = flags.get("--goals").copied().unwrap_or("config/goals.toml");
    let mut at: Vec<u64> = flags
        .get("--at")
        .ok_or("parity needs --at <ticks>[,<ticks>..]")?
        .split(',')
        .map(|t| {
            t.trim()
                .parse::<u64>()
                .map_err(|e| format!("--at {t}: {e}"))
        })
        .collect::<Result<_, _>>()?;
    at.sort_unstable();
    let goal_items = {
        let text = std::fs::read_to_string(goals).map_err(|e| format!("{goals}: {e}"))?;
        let g: plan::make::Goals = toml::from_str(&text).map_err(|e| format!("{goals}: {e}"))?;
        bot::progress::goal_items(&g)
    };
    let mut seen: std::collections::BTreeMap<u64, world::World> = std::collections::BTreeMap::new();
    let mut decide: Option<(world::World, plan::Plan)> = None;
    let mut before: Option<(world::World, plan::Plan)> = None;
    let decide_at = number(flags, "--decide")?;
    let table = table(goals)?;
    let ran = bot::case::run_observed(&case, &table, goal_items, &mut |now, w, p| {
        if let Some(t) = at.iter().find(|t| **t <= now && !seen.contains_key(t)) {
            seen.insert(*t, w.clone());
        }
        // The step that starts a task at or after the tick: the world and plan before it.
        if decide_at.is_some_and(|d| d <= now) {
            match (&decide, &before) {
                (None, Some((_, bp))) if p.task_serial > bp.task_serial => decide = before.take(),
                (None, _) => before = Some((w.clone(), p.clone())),
                _ => {}
            }
        }
    });
    println!("case {}: {:?}", case.meta.name, ran.outcome);
    if let Some((sim, plan)) = &decide {
        bisect(decide_at.unwrap_or(0), &records, sim, plan, &table)?;
    }
    for t in &at {
        let Some(sim) = seen.get(t) else {
            println!("{t}: the case's run never reached it");
            continue;
        };
        let (folder, _) = replay::fold_to(&records, replay::At::Ticks(*t))?;
        let diffs = replay::plan_check::differing_fields(sim, &folder.world);
        let names: Vec<&str> = diffs.iter().map(|d| d.0.as_str()).collect();
        println!(
            "{t} (sim at {}, recording at {}): {} fields differ: {}",
            sim.session.server_ticks,
            folder.world.session.server_ticks,
            diffs.len(),
            names.join(", ")
        );
        let (blocks, unloaded) = block_differences(sim, &folder.world, 400);
        println!(
            "  blocks in the recording's columns: {} differ, {unloaded} in columns the run lacks",
            blocks.len()
        );
        for b in blocks.iter().take(12) {
            println!("    {b}");
        }
        if std::env::args().any(|a| a == "--show") {
            for (name, s, r) in &diffs {
                let (a, b) = around_first_difference(s, r, show_width());
                println!("  {name}: sim ..{a}..\n  {name}: recording ..{b}..");
            }
        }
    }
    Ok(())
}

/// The planner's choice in one step from `plan` on a world: the task it starts, if any.
fn choice(
    plan: &plan::Plan,
    w: &world::World,
    table: &std::sync::Arc<plan::make::Table>,
) -> String {
    let mut p = plan.clone();
    bot::case::rearm(&mut p, table);
    let _ = p.step(w);
    p.take_records()
        .into_iter()
        .find_map(|r| match r {
            plan::TaskRecord::Started { task, what, .. } => {
                Some(format!("{task}: {}", what.unwrap_or_default()))
            }
            _ => None,
        })
        .unwrap_or_else(|| format!("no task started (still {})", p.task.name()))
}

/// `--decide <tick>`: the planner's choice at the case run's first step at or after the tick,
/// on the run's world and on the recording's world at the same world tick; where they differ,
/// each differing field of the recording's world swapped in alone, to name the field that
/// turns the choice (the plan is the run's at that step, so only the world differs).
fn bisect(
    decide_at: u64,
    records: &[Record],
    sim: &world::World,
    plan: &plan::Plan,
    table: &std::sync::Arc<plan::make::Table>,
) -> Result<(), String> {
    // The recording's world and plan at the same step: the plan stepped from the cut's plan
    // checkpoint on the recorded world (`verify --plan` holds them equal to the bot's).
    let mut found: Option<(world::World, plan::Plan)> = None;
    let mut prev: Option<(world::World, plan::Plan)> = None;
    let mut it = records.iter().cloned();
    replay::plan_check::verify_plan_observed(
        || Ok(it.next()),
        Some(std::sync::Arc::clone(table)),
        decide_at.saturating_sub(1_200),
        None,
        &mut |w, p| {
            if w.session.server_ticks < decide_at {
                return false;
            }
            if let Some((_, pp)) = &prev
                && p.task_serial > pp.task_serial
            {
                found = prev.take();
                return true;
            }
            prev = Some((w.clone(), p.clone()));
            false
        },
    )?;
    let (rec_world, rec_plan) = found.ok_or("the recording never reached that world tick")?;
    let rec = &rec_world;
    let plans = replay::plan_check::differing_fields(plan, &rec_plan);
    println!(
        "the run's plan and the recording's at that step: {} fields differ",
        plans.len()
    );
    for (name, a, b) in &plans {
        let (a, b) = around_first_difference(a, b, show_width());
        println!("  plan {name}: run ..{a}..\n  plan {name}: recording ..{b}..");
    }
    println!("the run's own step: {}", choice(plan, sim, table));
    // The recording's plan throughout: what the world alone does to its choice.
    let plan = &rec_plan;
    let on_sim = choice(plan, sim, table);
    let on_rec = choice(plan, rec, table);
    println!(
        "decide at world tick {} (server {}): on the run's world {on_sim}; on the recording's (world tick {}) {on_rec}",
        sim.ticks, sim.session.server_ticks, rec.ticks
    );
    if on_sim == on_rec {
        return Ok(());
    }
    macro_rules! swap {
        ($($f:ident),*) => {$(
            let mut w = sim.clone();
            w.$f = rec.$f.clone();
            let c = choice(plan, &w, table);
            if c != on_sim {
                println!("  the recording's {} alone turns it: {c}", stringify!($f));
            }
        )*};
    }
    swap!(
        player,
        entities,
        inventory,
        overlay,
        columns,
        hits,
        sounds,
        level_events,
        cracks,
        hurt_from,
        game_events,
        chat,
        sounds_heard,
        level_events_seen,
        chat_seen,
        pickups,
        item_takes,
        kills,
        game_time,
        day_clock,
        sight_looks,
        sight_pending,
        sight_pending_sources,
        sight_pending_signs,
        memory,
        held,
        body,
        stage_reached,
        seed,
        ticks
    );
    // Blocks: the run's columns with the recording's overlay and columns together.
    let mut w = sim.clone();
    w.columns = rec.columns.clone();
    w.overlay = rec.overlay.clone();
    let c = choice(plan, &w, table);
    if c != on_sim {
        println!("  the recording's blocks (columns and overlay) turn it: {c}");
        // Then cell by cell: each differing block of the recording's put alone into the run's.
        let mut tried = 0;
        for (key, o) in &rec.overlay {
            for (p, state) in o {
                if sim.state_at(*p) == Some(*state) || tried >= 256 {
                    continue;
                }
                tried += 1;
                let mut w = sim.clone();
                w.overlay.entry(*key).or_default().insert(*p, *state);
                let c = choice(plan, &w, table);
                if c != on_sim {
                    println!(
                        "  the recording's block at ({}, {}, {}) alone turns it ({:?} for {:?}): {c}",
                        p.x,
                        p.y,
                        p.z,
                        data::block_of_state(*state),
                        sim.state_at(*p).and_then(data::block_of_state)
                    );
                }
            }
        }
        println!("  {tried} cells of the recording's overlay differ from the run's world");
    }
    Ok(())
}

/// The cells of every column both worlds hold, `up` blocks over and under the recording's body,
/// whose block differs (sim first), nearest the body first, by block, not by how each world
/// holds it (a case's changes are baked into its columns). Cells one world has no column for are
/// counted apart.
fn block_differences(sim: &world::World, rec: &world::World, up: i32) -> (Vec<String>, usize) {
    let Some(body) = rec.body else {
        return (Vec::new(), 0);
    };
    let c = [
        body.pos[0].floor() as i32,
        body.pos[1].floor() as i32,
        body.pos[2].floor() as i32,
    ];
    let mut out: Vec<(i64, String)> = Vec::new();
    let mut unloaded = 0;
    let mut extra = 0;
    for at in sim.columns.keys() {
        if !rec.columns.contains_key(at) {
            extra += 1;
        }
    }
    if extra > 0 {
        out.push((
            -1,
            format!("{extra} columns the run holds and the recording does not"),
        ));
    }
    for at in rec.columns.keys() {
        for lx in 0..16 {
            for lz in 0..16 {
                let (x, z) = (at.x * 16 + lx, at.z * 16 + lz);
                for y in c[1] - up..=c[1] + up {
                    let p = world::BlockPos { x, y, z };
                    let (a, b) = (sim.state_at(p), rec.state_at(p));
                    if a == b {
                        continue;
                    }
                    if a.is_none() || b.is_none() {
                        unloaded += 1;
                        continue;
                    }
                    let d = [x - c[0], y - c[1], z - c[2]]
                        .iter()
                        .map(|v| i64::from(*v).pow(2))
                        .sum();
                    out.push((
                        d,
                        format!(
                            "({x}, {y}, {z}) {:.0} off: sim {:?} {a:?}, recording {:?} {b:?}",
                            (d as f64).sqrt(),
                            a.and_then(data::block_of_state),
                            b.and_then(data::block_of_state)
                        ),
                    ));
                }
            }
        }
    }
    out.sort();
    (out.into_iter().map(|(_, s)| s).collect(), unloaded)
}

/// The text of two `Debug`s round where they first differ, `span` characters each side.
fn around_first_difference(a: &str, b: &str, span: usize) -> (String, String) {
    let at = a
        .chars()
        .zip(b.chars())
        .position(|(x, y)| x != y)
        .unwrap_or_else(|| a.chars().count().min(b.chars().count()));
    let cut = |s: &str| -> String {
        s.chars()
            .skip(at.saturating_sub(span))
            .take(2 * span)
            .collect()
    };
    (cut(a), cut(b))
}

/// A prewall snapshot's `snap.toml`, as a case reads it.
struct Prewall {
    at: u64,
    stop: u64,
    bot: String,
    run: String,
}

fn read_prewall(dir: &Path) -> Result<Prewall, String> {
    let path = dir.join("snap.toml");
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let t: toml::Table = toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    let int = |k: &str| {
        t.get(k)
            .and_then(toml::Value::as_integer)
            .and_then(|v| u64::try_from(v).ok())
            .ok_or_else(|| format!("{}: no {k}", path.display()))
    };
    let string = |k: &str| {
        t.get(k)
            .and_then(toml::Value::as_str)
            .unwrap_or("")
            .to_owned()
    };
    Ok(Prewall {
        at: int("server_ticks")?,
        stop: int("stop_ticks")?,
        bot: string("bot"),
        run: string("run"),
    })
}

/// The race's no-progress cap (`config/race.toml`'s `no_progress_ticks`).
const RACE_NO_PROGRESS: u64 = 24_000;

/// A case's idle limit when none is given: the race's no-progress cap (`config/race.toml`'s
/// `no_progress_ticks`), or the ticks from the checkpoint cut to the stop when fewer; the cap when
/// the cut is at or past the stop.
fn default_idle(stop: u64, cut: u64) -> u64 {
    match stop.saturating_sub(cut) {
        0 => RACE_NO_PROGRESS,
        n => n.min(RACE_NO_PROGRESS),
    }
}

/// The idle limit a cut gets when none is asked for: the race's cap for a bot that ended dead; from a
/// prewall the stretch from the stop to the recording's end (at most the cap); else none (the
/// default from the cut applies).
fn idle_after(died: bool, prewall: bool, ended: u64, stop: u64) -> Option<u64> {
    if died {
        Some(RACE_NO_PROGRESS)
    } else if prewall {
        (ended > stop).then(|| (ended - stop).min(RACE_NO_PROGRESS))
    } else {
        None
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
    // A prewall snapshot (race.rs, repro-snap) names the cut, the stop, the bot and the run.
    let prewall = flags
        .get("--prewall")
        .map(|d| read_prewall(Path::new(d)))
        .transpose()?;
    let at = match number(flags, "--at")? {
        Some(t) => t,
        None => prewall
            .as_ref()
            .map(|p| p.at)
            .ok_or("--at <ticks> or --prewall <dir>: the cut")?,
    };
    let out = flags.get("--out").ok_or("--out <dir>: cases/<name>")?;
    let stop = match number(flags, "--stop")? {
        Some(t) => t,
        None => prewall
            .as_ref()
            .map(|p| p.stop)
            .ok_or("--stop <ticks> or --prewall <dir>: the bot's stop tick")?,
    };
    let name = flags.get("--name").map_or_else(
        || match &prewall {
            Some(p) => format!("{}-{}", p.bot, p.run),
            None => Path::new(out)
                .file_name()
                .map_or_else(|| "case".to_owned(), |n| n.to_string_lossy().into_owned()),
        },
        |n| (*n).to_owned(),
    );
    let issue = number(flags, "--issue")?
        .map(u32::try_from)
        .transpose()
        .map_err(|e| e.to_string())?;
    // From a prewall the bot's own idle stretch: from its stop to the recording's end (a stall
    // ended by the race's no-progress cap or by the run's), else the race's cap below.
    // A bot that ended dead was not stopped by idling: its case must not idle-stop at the cut
    // (the stretch from the cut to a death is not an idle limit; #277 stopped at the cut), so it
    // gets the race's own no-progress cap.
    let idle = match (number(flags, "--idle")?, &prewall) {
        (Some(n), _) => Some(n),
        (None, p) => {
            let (end, _) = replay::fold_to(&records, replay::At::Event(u64::MAX))?;
            let ended = end.world.session.server_ticks;
            idle_after(end.world.death.is_some(), p.is_some(), ended, stop)
        }
    };
    let goal = flags.get("--goal").copied().unwrap_or("race");
    let aim = plan::Aim::parse(goal).ok_or_else(|| format!("--goal {goal}: no such aim"))?;
    let radius = number(flags, "--radius")?
        .map_or(Ok(bot::case::RADIUS), i32::try_from)
        .map_err(|e| e.to_string())?;
    let c = bot::case::Cut {
        name,
        at,
        run: flags
            .get("--run")
            .map(|r| (*r).to_owned())
            .or_else(|| prewall.as_ref().map(|p| p.run.clone())),
        recording: path
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned()),
        aim,
        expect: bot::case::Expect {
            issue,
            signature: flags.get("--signature").copied().unwrap_or("").to_owned(),
            stop_tick: stop,
            // Set from the checkpoint actually cut, below.
            idle_limit: 0,
            pass_ticks: bot::case::PASS_TICKS,
            status: bot::case::Status::Fails,
            stop_stage: None,
            stage_by: number(flags, "--stage-by")?,
        },
        radius,
    };
    let mut case = bot::case::cut(&header, &records, &c)?;
    // A recording from before the lean route was the default: the case holds its bot to the
    // route it ran.
    match flags.get("--route").copied() {
        None | Some("lean") => {}
        Some(bot::case::ROUTE_CURRENT) => bot::case::ROUTE_CURRENT.clone_into(&mut case.meta.route),
        Some(other) => return Err(format!("--route {other}: current or lean")),
    }
    // The bot's progress watcher from its prewall snapshot (the capture's: its places and items).
    if let Some(d) = flags.get("--prewall") {
        let p = Path::new(d).join("progress.rsw");
        if p.exists() {
            case.progress = Some(results::snapshot::read_rsw(&p)?);
        }
    }
    // The race's no-progress cap (config/race.toml), or the stretch from the checkpoint cut to the
    // stop when that is shorter (the cut is inside the bot's idle stretch); never 0.
    case.meta.expect.idle_limit = idle.unwrap_or_else(|| default_idle(stop, case.meta.at));
    case.write(Path::new(out))?;
    println!(
        "{} block changes by others after the cut, set in the sim at their ticks",
        case.world.later.len()
    );
    println!(
        "{} mobs came into view after the cut, {} mob tracks, {} mob blows played, {} drops placed as recorded",
        case.world.spawns.len(),
        case.world.tracks.len(),
        case.world.hurts.len(),
        case.world.drops.len()
    );
    for (kind, (n, lost)) in &case.world.other_hurts {
        println!("  other damage {kind}: {n} hits, {lost:.1} health (the sim runs these itself)");
    }
    for (t, id, kind, pos) in case
        .world
        .spawns
        .iter()
        .filter(|s| matches!(s.2.as_str(), "creeper" | "zombie" | "skeleton" | "spider"))
        .take(25)
    {
        println!("  spawn {t} #{id} {kind} at {pos:?}");
    }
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

#[cfg(test)]
mod tests {
    #[test]
    fn a_bot_that_died_gets_the_race_cap_not_the_stretch_to_its_stop() {
        // #277: cut 12,000, death 13,780: the stretch (1,780) stopped the case at the cut.
        assert_eq!(super::idle_after(true, false, 13_780, 13_780), Some(24_000));
        assert_eq!(super::idle_after(true, true, 13_780, 13_780), Some(24_000));
        // A stall from a prewall: the stretch from its stop to the recording's end.
        assert_eq!(super::idle_after(false, true, 30_000, 26_000), Some(4_000));
        assert_eq!(super::idle_after(false, true, 60_000, 26_000), Some(24_000));
        assert_eq!(super::idle_after(false, false, 30_000, 26_000), None);
    }

    #[test]
    fn the_idle_limit_is_the_stretch_from_the_cut_to_the_stop_or_the_race_cap() {
        for (stop, cut, want) in [
            (36_000, 31_200, 4_800),
            (31_200, 31_200, 24_000),
            (100, 200, 24_000),
            (60_000, 1_200, 24_000),
        ] {
            assert_eq!(
                super::default_idle(stop, cut),
                want,
                "stop {stop}, cut {cut}"
            );
        }
    }
}

/// How much of a differing field `--show` prints round its first difference (wip: `SHOW_WIDTH`).
fn show_width() -> usize {
    std::env::var("SHOW_WIDTH")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(160)
}
