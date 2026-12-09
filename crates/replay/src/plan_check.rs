//! `replay verify --plan` (repro-case, brain/ruststeve/design/incident-to-regression.md): the
//! current planner stepped again on the recorded world, each decision compared with the one the
//! bot made. From the first `PlanCheckpoint` the plan is the recorded one; at each tick the bot
//! stepped it the fold steps it too, on the world folded to that moment, and the controls, acts
//! and notes it makes are compared with the recorded ones. The fold goes on with the recorded
//! events, so one difference is counted where it happens and not at every later tick. Each later
//! `PlanCheckpoint` is compared with the plan stepped here, then taken as the truth.
//!
//! When the bot steps its planner, in the record (`bot::run`): the step comes after the server's
//! packets of that tick and before its own events, which come in one run: the plan's notes, its
//! controls (only when they changed), its acts, then the tick. So the step is at the first record
//! after a tick that is not a packet, or at the tick itself when the step made nothing. A death's
//! respawn (an `Act::Respawn` before the step) is the shell's: `Plan::revived`, then the act.
//!
//! On an unmodified recording of this commit it finds 0 differences; on an older one, the first
//! difference is where today's planner decides otherwise: the wrong decision found again, or
//! the place a fix changes it.

use std::sync::Arc;

use plan::Plan;
use record::{EventRecord, Folder, Record};

/// Differences kept in words.
const LINES: u64 = 12;

/// What `verify_plan` found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlanReport {
    /// The plan checkpoint begun from: its event and server tick.
    pub start: Option<(u64, u64)>,
    /// Planner steps compared, and those whose events or notes differed.
    pub steps: u64,
    pub mismatches: u64,
    /// The server tick of the first difference.
    pub first_at: Option<u64>,
    /// Later plan checkpoints compared, and those the stepped plan did not equal.
    pub checkpoints: u64,
    pub checkpoint_mismatches: u64,
    pub respawns: u64,
    pub lines: Vec<String>,
}

impl PlanReport {
    pub fn total(&self) -> u64 {
        self.mismatches + self.checkpoint_mismatches
    }

    fn say(&mut self, line: String) {
        if (self.lines.len() as u64) < LINES {
            self.lines.push(line);
        }
    }
}

/// What one planner step made, in the record's words.
#[derive(Default)]
struct Made {
    events: Vec<EventRecord>,
    notes: Vec<String>,
}

struct Stepper {
    plan: Plan,
    last_controls: Option<physics::Controls>,
    seen: u64,
    deaths: u32,
}

impl Stepper {
    fn new(plan: Plan, last_controls: Option<physics::Controls>) -> Self {
        let seen = plan.event_count;
        Self {
            plan,
            last_controls,
            seen,
            deaths: 0,
        }
    }

    /// One step, as the bot's loop makes it.
    fn step(&mut self, w: &world::World) -> Made {
        let c = self.plan.step(w);
        let acts = self.plan.take_acts();
        let notes = self
            .plan
            .events_since(self.seen)
            .iter()
            .map(|e| format!("plan tick {}: {} ({})", e.tick, e.what, e.why))
            .collect();
        self.seen = self.plan.event_count;
        self.plan.take_records();
        let mut events = Vec::new();
        if Some(c) != self.last_controls {
            self.last_controls = Some(c);
            events.push(EventRecord::Controls(c));
        }
        events.extend(acts.into_iter().map(EventRecord::Act));
        Made { events, notes }
    }
}

fn is_respawn(e: &EventRecord) -> bool {
    matches!(e, EventRecord::Act(world::Act::Respawn))
}

/// Compare the planner's decisions with a recording's, a record at a time, from the first plan
/// checkpoint at or past `from` server ticks. `table` is put back into each recorded plan of a
/// goal aim (its `#[serde(skip)]`). Stops after `max_steps` steps when given.
pub fn verify_plan(
    next: impl FnMut() -> Result<Option<Record>, String>,
    table: Option<Arc<plan::make::Table>>,
    from: u64,
    max_steps: Option<u64>,
) -> Result<PlanReport, String> {
    verify_plan_observed(next, table, from, max_steps, &mut |_, _| false)
}

/// `verify_plan`, with the world and the stepped plan shown to `observe` before each step; it
/// stops there when `observe` says so (`replay parity --decide` takes the recording's own plan
/// and world at a step this way).
pub fn verify_plan_observed(
    mut next: impl FnMut() -> Result<Option<Record>, String>,
    table: Option<Arc<plan::make::Table>>,
    from: u64,
    max_steps: Option<u64>,
    observe: &mut dyn FnMut(&world::World, &Plan) -> bool,
) -> Result<PlanReport, String> {
    let rearm = |p: &mut Plan| {
        if p.aim.is_goal() {
            p.table.clone_from(&table);
        }
    };
    let mut report = PlanReport::default();
    // Before the start: the records since the last world checkpoint, folded only at the start.
    let mut folder = Folder::new();
    let mut window: Vec<Record> = Vec::new();
    let mut stepper: Option<Stepper> = None;
    // After a tick (or the plan checkpoint), the step is due at the next record not a packet.
    let mut due = false;
    let mut made = Made::default();
    let mut got = Made::default();
    while let Some(rec) = next()? {
        let Some(s) = stepper.as_mut() else {
            match rec {
                Record::Checkpoint {
                    event_index, world, ..
                } => {
                    if event_index == 0 {
                        folder.take_start(0, &world);
                    } else {
                        folder = Folder::from_checkpoint(*world, event_index);
                    }
                    window.clear();
                }
                Record::PlanCheckpoint {
                    event_index,
                    server_ticks,
                    mut plan,
                    last_controls,
                } if server_ticks >= from => {
                    for r in window.drain(..) {
                        if let Record::Event(e) = r {
                            folder.step(&e)?;
                        }
                    }
                    if folder.events != event_index {
                        return Err(format!(
                            "the fold is at event {}, the plan checkpoint says {event_index}",
                            folder.events
                        ));
                    }
                    rearm(&mut plan);
                    report.start = Some((event_index, server_ticks));
                    stepper = Some(Stepper::new(*plan, last_controls));
                    due = true;
                }
                other => window.push(other),
            }
            continue;
        };
        match rec {
            Record::Event(e) => {
                let packet = matches!(e, EventRecord::Packet { .. });
                let tick = matches!(e, EventRecord::Tick { .. });
                if due && is_respawn(&e) {
                    s.deaths += 1;
                    report.respawns += 1;
                    let killer = folder.world.death.as_ref().map_or_else(String::new, killer);
                    s.plan
                        .revived(folder.world.session.server_ticks, &killer, s.deaths);
                } else if due && !packet {
                    if observe(&folder.world, &s.plan) {
                        break;
                    }
                    made = s.step(&folder.world);
                    due = false;
                    report.steps += 1;
                }
                if !packet && !tick && !due {
                    got.events.push(e.clone());
                }
                folder.step(&e)?;
                if tick {
                    // The step's events and notes, against what the bot made.
                    if made.events != got.events || made.notes != got.notes {
                        report.mismatches += 1;
                        report
                            .first_at
                            .get_or_insert(folder.world.session.server_ticks);
                        let at = folder.world.session.server_ticks;
                        report.say(format!(
                            "at {at} ticks (event {}): stepped {:?} {:?}, recorded {:?} {:?}",
                            folder.events, made.events, made.notes, got.events, got.notes
                        ));
                    }
                    made = Made::default();
                    got = Made::default();
                    due = true;
                    if max_steps.is_some_and(|n| report.steps >= n) {
                        break;
                    }
                }
            }
            Record::Note(n) => got.notes.push(n),
            Record::PlanCheckpoint {
                plan, server_ticks, ..
            } => {
                report.checkpoints += 1;
                // Both as a recording on disk carries them: skipped caches and per-tick fields
                // reset (a checkpoint read from a file has them reset; one still in memory not).
                let mut plan = match record::as_recorded(&*plan) {
                    Ok(p) => Box::new(p),
                    Err(e) => return Err(format!("the plan checkpoint does not encode: {e}")),
                };
                rearm(&mut plan);
                let mut ours = match record::as_recorded(&s.plan) {
                    Ok(p) => p,
                    Err(e) => return Err(format!("the stepped plan does not encode: {e}")),
                };
                rearm(&mut ours);
                if ours != *plan {
                    report.checkpoint_mismatches += 1;
                    report.first_at.get_or_insert(server_ticks);
                    let diffs = differing_fields(&ours, &plan);
                    let names: Vec<&str> = diffs.iter().map(|d| d.0.as_str()).collect();
                    report.say(format!(
                        "the plan stepped here differs from the plan checkpoint at {server_ticks} ticks in {}",
                        names.join(", ")
                    ));
                    if report.checkpoint_mismatches == 1 {
                        for (name, stepped, recorded) in &diffs {
                            report.say(format!(
                                "  {name}: stepped {}\n  {name}: recorded {}",
                                clip(stepped),
                                clip(recorded)
                            ));
                        }
                    }
                    s.plan = *plan;
                }
            }
            Record::Checkpoint {
                event_index, world, ..
            } => {
                // The recorded world is the truth (`replay verify` judges the world itself).
                if folder.events == event_index && folder.world != *world {
                    folder.world = *world;
                }
            }
            Record::Header(_) | Record::Effects(_) => {}
        }
    }
    Ok(report)
}

/// The killer as the bot's shell words it (`bot::killer`): the key and the killer's name.
/// The top-level fields whose values differ between two plans, with each side's pretty `Debug`
/// of that field (a field starts on a line indented four spaces), so a checkpoint mismatch says
/// where and how.
pub fn differing_fields<T: std::fmt::Debug>(a: &T, b: &T) -> Vec<(String, String, String)> {
    fn fields<T: std::fmt::Debug>(p: &T) -> Vec<(String, String)> {
        let text = format!("{p:#?}");
        let mut out: Vec<(String, String)> = Vec::new();
        for line in text.lines() {
            let top = line.strip_prefix("    ").filter(|r| !r.starts_with(' '));
            match top.and_then(|r| r.split_once(':')) {
                Some((name, _)) => out.push((name.to_owned(), line.trim().to_owned())),
                None => {
                    if let Some(last) = out.last_mut() {
                        last.1.push(' ');
                        last.1.push_str(line.trim());
                    }
                }
            }
        }
        out
    }
    let (fa, fb) = (fields(a), fields(b));
    let mut diffs: Vec<(String, String, String)> = fa
        .iter()
        .zip(fb.iter())
        .filter(|(x, y)| x != y)
        .map(|(x, y)| (x.0.clone(), x.1.clone(), y.1.clone()))
        .collect();
    if fa.len() != fb.len() {
        diffs.push((
            format!("({} fields against {})", fa.len(), fb.len()),
            String::new(),
            String::new(),
        ));
    }
    diffs
}

/// At most 1,500 characters of a field's `Debug`, for the report.
pub fn clip(s: &str) -> String {
    match s.char_indices().nth(1500) {
        Some((i, _)) => format!("{} ...", &s[..i]),
        None => s.to_owned(),
    }
}

fn killer(d: &protocol::nbt::Death) -> String {
    match (&d.key, &d.by) {
        (Some(k), Some(by)) => format!("{k} {by}"),
        (Some(k), None) => k.clone(),
        (None, _) => d.text.clone(),
    }
}
