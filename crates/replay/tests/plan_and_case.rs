//! repro-case (brain/ruststeve/design/incident-to-regression.md): a run recorded the way
//! `bot::run` records one, planner and all, against the server model, then
//!
//! - `verify --plan` steps the planner again on the folded world and finds 0 decision
//!   mismatches, and finds the one decision changed by hand;
//! - `replay case` cuts it at a plan checkpoint into a case that reads back whole and runs.

use std::sync::Arc;

use bot::case::{self, Case, Cut, Expect, Status};
use plan::{Aim, Plan};
use protocol::decode;
use record::{EffectRecord, EventRecord, Header, Record};
use sim::{Config, In, Sim, Wire};
use world::{Effect, Event, World};

const CONFIG: Config = Config {
    view_distance: 4,
    simulation_distance: 3,
    peaceful: true,
};

fn table() -> Arc<plan::make::Table> {
    let goals = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    Arc::new(bot::goals_table(goals).unwrap())
}

/// A flat world with a tree of logs beside the spawn: work for the planner (a walk, digs).
fn sim() -> Sim {
    let mut w = sim::flat_world(3, 64).unwrap();
    let log = data::BlockKind::OakLog
        .info()
        .map_or(0, |i| i.default_state);
    for y in 65..70 {
        w.set_block(6, y, 4, log).unwrap();
    }
    Sim::new(CONFIG, w).seeded(7)
}

/// The recorder's side of `bot::run`: every event before its step, its effects after, a world
/// checkpoint and a plan checkpoint every `CHECKPOINT_TICKS`.
struct Rec {
    world: World,
    records: Vec<Record>,
    events: u64,
    next_checkpoint: u64,
    /// What the steps sent to the model, delivered after the tick (as `bot::lockstep` does).
    to_model: Vec<protocol::C2s>,
}

impl Rec {
    fn step(&mut self, record: EventRecord, event: Event) -> Vec<Effect> {
        self.records.push(Record::Event(record));
        let effects = self.world.step(&event);
        self.events += 1;
        self.records.push(Record::Effects(
            effects
                .iter()
                .map(|e| EffectRecord::of(e).unwrap())
                .collect(),
        ));
        let ticks = self.world.session.server_ticks;
        if ticks >= self.next_checkpoint {
            self.records.push(Record::Checkpoint {
                event_index: self.events,
                server_ticks: ticks,
                world: Box::new(self.world.clone()),
            });
            self.next_checkpoint =
                (ticks / record::CHECKPOINT_TICKS + 1) * record::CHECKPOINT_TICKS;
        }
        effects
    }

    fn send(&mut self, effects: Vec<Effect>) {
        self.to_model
            .extend(effects.into_iter().filter_map(|e| match e {
                Effect::Send(p) => Some(p),
                Effect::SetCompression(_) => None,
            }));
    }

    /// The model's packets to the world, and the world's answers back, until quiet.
    fn deliver(&mut self, sim: &mut Sim, mut wires: Vec<Wire>) {
        for _ in 0..64 {
            for p in self.to_model.drain(..) {
                wires.extend(sim.step(&In::Packet(p)).unwrap_or_default());
            }
            if wires.is_empty() {
                return;
            }
            for w in std::mem::take(&mut wires) {
                let Ok(p) = decode(w.state, w.id, &w.body) else {
                    continue;
                };
                let effects = self.step(
                    EventRecord::Packet {
                        state: w.state,
                        id: w.id,
                        body: w.body.to_vec(),
                    },
                    Event::Packet(p),
                );
                self.send(effects);
            }
        }
    }
}

/// A recorded run of `ticks` server ticks with the race planner; at tick `tamper` the controls
/// recorded (and pressed) are not the planner's: a decision the bot did not make.
fn recorded(ticks: u64, tamper: Option<u64>) -> (Header, Vec<Record>) {
    let mut sim = sim();
    let mut rec = Rec {
        world: World::new(),
        records: Vec::new(),
        events: 0,
        next_checkpoint: record::CHECKPOINT_TICKS,
        to_model: Vec::new(),
    };
    let protocol = i32::try_from(data::VERSION.protocol).unwrap_or(0);
    rec.to_model
        .extend(protocol::session::opening(protocol, "model", 0, "rs-case"));
    rec.deliver(&mut sim, Vec::new());
    let mut plan = Plan::with_table(Aim::Race, table());
    let mut last_controls: Option<physics::Controls> = None;
    let mut seen = 0u64;
    let mut next_plan_checkpoint = 0u64;
    let mut seed = 99u64;
    for t in 0..ticks {
        let wires = sim.step(&In::Tick).unwrap_or_default();
        rec.deliver(&mut sim, wires);
        if rec.world.body.is_some() && t >= 20 {
            let now = rec.world.session.server_ticks;
            if now >= next_plan_checkpoint {
                next_plan_checkpoint =
                    (now / record::CHECKPOINT_TICKS + 1) * record::CHECKPOINT_TICKS;
                rec.records.push(Record::PlanCheckpoint {
                    event_index: rec.events,
                    server_ticks: now,
                    plan: Box::new(plan.clone()),
                    last_controls,
                });
            }
            let mut c = plan.step(&rec.world);
            let acts = plan.take_acts();
            for e in plan.events_since(seen) {
                rec.records.push(Record::Note(format!(
                    "plan tick {}: {} ({})",
                    e.tick, e.what, e.why
                )));
            }
            seen = plan.event_count;
            plan.take_records();
            if tamper == Some(t) {
                c.jump = !c.jump;
            }
            if Some(c) != last_controls {
                last_controls = Some(c);
                let effects = rec.step(EventRecord::Controls(c), Event::Controls(c));
                rec.send(effects);
            }
            for a in acts {
                let effects = rec.step(EventRecord::Act(a), Event::Act(a));
                rec.send(effects);
            }
        }
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let tick = EventRecord::Tick {
            now_ms: t * 50,
            seed,
        };
        let effects = rec.step(
            tick,
            Event::Tick {
                now_ms: t * 50,
                seed,
            },
        );
        rec.send(effects);
        rec.deliver(&mut sim, Vec::new());
    }
    (Header::new("rs-case", "model", 99), rec.records)
}

fn verify_plan(records: &[Record], from: u64) -> replay::plan_check::PlanReport {
    let mut it = records.iter().cloned();
    replay::plan_check::verify_plan(|| Ok(it.next()), Some(table()), from, None).unwrap()
}

#[test]
fn an_unmodified_recording_replays_every_decision() {
    let (_, records) = recorded(3000, None);
    let plan_checkpoints = records
        .iter()
        .filter(|r| matches!(r, Record::PlanCheckpoint { .. }))
        .count();
    assert!(plan_checkpoints >= 3, "{plan_checkpoints} plan checkpoints");
    // The world itself verifies as `replay verify` judges it.
    let world = replay::verify(&records).unwrap();
    assert_eq!(world.mismatches(), 0, "{:?}", world.lines);
    let r = verify_plan(&records, 0);
    assert!(r.steps > 2500, "{r:?}");
    assert!(r.checkpoints >= 2, "{r:?}");
    assert_eq!(r.total(), 0, "{:#?}", r.lines);
    // From a later checkpoint as well: the plan restored there decides as the bot did.
    let later = verify_plan(&records, 1200);
    assert!(later.start.is_some_and(|(_, t)| t >= 1200), "{later:?}");
    assert_eq!(later.total(), 0, "{:#?}", later.lines);
}

#[test]
fn a_decision_the_planner_did_not_make_is_found() {
    let (_, records) = recorded(1500, Some(700));
    let r = verify_plan(&records, 0);
    assert!(r.mismatches >= 1, "{r:?}");
    let first = r.first_at.unwrap();
    assert!((690..=720).contains(&first), "{r:#?}");
}

#[test]
fn a_case_cut_at_a_plan_checkpoint_reads_back_and_runs() {
    let (header, records) = recorded(2600, None);
    let cut = Cut {
        name: "flat-logs".to_owned(),
        at: 2500,
        run: None,
        recording: "rs-case.rsr".to_owned(),
        aim: Aim::Race,
        expect: Expect {
            issue: None,
            signature: "test|no-progress|none".to_owned(),
            stop_tick: 3000,
            idle_limit: 2400,
            pass_ticks: 600,
            status: Status::Passes,
            stop_stage: None,
            stage_by: None,
        },
        radius: 2,
    };
    let c = case::cut(&header, &records, &cut).unwrap();
    assert!(c.meta.plan_recorded);
    // The cut is the last plan checkpoint at or before 2500: its plan, its tick.
    let recorded_plan = records
        .iter()
        .rev()
        .find_map(|r| match r {
            Record::PlanCheckpoint {
                server_ticks, plan, ..
            } if *server_ticks <= 2500 => Some((*server_ticks, plan.clone())),
            _ => None,
        })
        .unwrap();
    assert_eq!(c.meta.at, recorded_plan.0);
    assert!(c.plan == *recorded_plan.1);
    assert!(!c.world.columns.is_empty());
    let dir = std::env::temp_dir().join(format!("ruststeve-case-{}", std::process::id()));
    c.write(&dir).unwrap();
    let back = Case::read(&dir).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(back.meta == c.meta, "meta");
    assert!(back.world == c.world, "world");
    assert!(back.known == c.known, "known");
    assert!(back.plan == record::as_recorded(&c.plan).unwrap(), "plan");
    let ran = case::run(&back, &table(), std::collections::BTreeMap::new());
    assert!(!ran.ledger.is_empty() || ran.ticks > 0, "{ran:?}");
    println!("{:?} after {} ticks", ran.outcome, ran.ticks);
}
