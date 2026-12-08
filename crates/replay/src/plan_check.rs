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
    mut next: impl FnMut() -> Result<Option<Record>, String>,
    table: Option<Arc<plan::make::Table>>,
    from: u64,
    max_steps: Option<u64>,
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
                mut plan,
                server_ticks,
                ..
            } => {
                report.checkpoints += 1;
                rearm(&mut plan);
                let mut ours = s.plan.clone();
                ours.records.clear();
                if ours != *plan {
                    report.checkpoint_mismatches += 1;
                    report.first_at.get_or_insert(server_ticks);
                    report.say(format!(
                        "the plan stepped here differs from the plan checkpoint at {server_ticks} ticks"
                    ));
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
fn killer(d: &protocol::nbt::Death) -> String {
    match (&d.key, &d.by) {
        (Some(k), Some(by)) => format!("{k} {by}"),
        (Some(k), None) => k.clone(),
        (None, _) => d.text.clone(),
    }
}
