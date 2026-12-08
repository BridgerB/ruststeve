//! Exact cases (brain/ruststeve/design/incident-to-regression.md): a bot's failure cut from its
//! own recording into `cases/<name>/`, a value that runs in the lockstep sim and fails or passes
//! the same way every time. A case holds what the bot had at the cut and nothing it had not:
//!
//! - `case.toml`: where it came from (recording, bot, commit, seed), the cut's server tick, the
//!   body's place and look, health and food, the inventory by slot, the entities in view, and
//!   the stop it must get past (`[expect]`), with the issue it belongs to.
//! - `world.rsw`: the chunk columns round the body as the server sent them, and every block
//!   change the server sent over them since: the server's side of the test. The bot still sees
//!   only what the model sends it, by exposed faces (no X-ray).
//! - `memory.rsw`: the bot's memory at the cut (its own sightings, never distrusted: it is the
//!   bot's memory of that moment).
//! - `plan.rsw`: the planner whole, from the recording's `PlanCheckpoint` (none in recordings
//!   before Dec 2026: a fresh plan is cut instead, and the case says so).
//!
//! A case passes when the bot gets past the stop: a stage above the case's, or alive at the stop
//! tick plus `pass_ticks` without dying or idling `idle_limit` ticks. A case not yet fixed is
//! `status = "fails"` with its issue: the runner then asserts it still fails, so CI stays green
//! and the case is flipped to `"passes"` in the PR that fixes it.
//!
//! The sim counts only where the parity table covers the mechanic
//! (brain/ruststeve/decisions/measurement-rules.md): mobs are listed, never summoned unless the
//! case asks, and items carry no damage. The live case (a snapshot raced 8 times) stays the
//! judge where the sim does not reach.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use plan::{Aim, Plan};
use record::{Folder, Record};
use serde::{Deserialize, Serialize};
use sim::{Config, ModelWorld, Sim};
use world::World;

use crate::captured::Column;

/// The case format's version; a reader refuses one it does not know.
pub const FORMAT_VERSION: u32 = 1;

/// Ticks past the stop a case must live to pass: the lifecycle's "6,000 ticks beyond the stop
/// point alive and moving" (FLEET-RULES, Dec 8).
pub const PASS_TICKS: u64 = 6000;

/// Chunk columns kept each way round the body's column: 9 by 9, 144 blocks across, past the
/// bot's walks of a few minutes (nether_capture kept 7 by 11 for a 121-block walk).
pub const RADIUS: i32 = 4;

/// Where a case came from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Source {
    /// The recording's file name, and the race and lane it came from when known.
    pub recording: String,
    #[serde(default)]
    pub run: Option<String>,
    pub bot: String,
    pub commit: String,
    /// The recording's shell seed (its tick seeds); the sim's run seed.
    pub seed: u64,
}

/// One inventory slot (window 0's numbering: 0 the craft result, 9 to 35 the main, 36 to 44 the
/// hotbar, 45 the offhand).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Slot {
    pub slot: i16,
    pub item: String,
    pub count: i32,
}

/// An entity in view at the cut.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Seen {
    pub kind: String,
    pub pos: [f64; 3],
}

/// The bot's body and state at the cut.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Start {
    pub dimension: String,
    pub pos: [f64; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub health: f32,
    pub food: i32,
    /// The selected hotbar slot, 0 to 8.
    pub held: u8,
    /// The highest stage reached (`world::Stage`'s name), kept: it only rises.
    #[serde(default)]
    pub stage: Option<String>,
    /// The overworld's time of day, when the bot knew it.
    #[serde(default)]
    pub day_time: Option<i64>,
    pub inventory: Vec<Slot>,
    #[serde(default)]
    pub entities: Vec<Seen>,
}

/// Whether a case is fixed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// Not yet fixed: the runner asserts the bot still stops (the bug is still there).
    Fails,
    /// Fixed: the runner asserts the bot gets past (a regression fails CI).
    Passes,
}

/// The stop the case is about, as the race saw it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Expect {
    /// The bot-failure issue, if one.
    #[serde(default)]
    pub issue: Option<u32>,
    /// The issue's signature (`gear|no-progress|escape`), for the reader.
    #[serde(default)]
    pub signature: String,
    /// The bot's server tick at the stop.
    pub stop_tick: u64,
    /// Ticks with no progress that end the case a failure: the race's `no_progress_ticks`, or
    /// fewer when the cut is inside the bot's idle stretch (it idled from the cut to the stop).
    pub idle_limit: u64,
    /// Ticks past the stop to live.
    pub pass_ticks: u64,
    pub status: Status,
}

/// `case.toml`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Meta {
    pub format_version: u32,
    pub name: String,
    pub source: Source,
    /// The cut: the server tick and event the plan was checkpointed at.
    pub at: u64,
    pub event_index: u64,
    /// The plan is the recording's own (`PlanCheckpoint`); false: a fresh one of `aim`.
    pub plan_recorded: bool,
    pub aim: String,
    /// Summon the entities listed (no AI: off the parity table, so off by default).
    #[serde(default)]
    pub summon: bool,
    pub start: Start,
    pub expect: Expect,
}

/// `world.rsw`: the server's side.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CaseWorld {
    pub format_version: u32,
    pub columns: Vec<Column>,
    /// Block changes the server sent over those columns since each was sent: (x, y, z, state).
    pub changes: Vec<(i32, i32, i32, u32)>,
}

/// A case in memory.
#[derive(Clone, Debug, PartialEq)]
pub struct Case {
    pub meta: Meta,
    pub world: CaseWorld,
    pub memory: memory::Memory,
    pub plan: Plan,
}

/// What `cut` is asked.
#[derive(Clone, Debug)]
pub struct Cut {
    pub name: String,
    /// The latest plan checkpoint at or before this server tick is the cut.
    pub at: u64,
    pub run: Option<String>,
    pub recording: String,
    /// The aim of a fresh plan when the recording has no plan checkpoint.
    pub aim: Aim,
    pub expect: Expect,
    pub radius: i32,
}

/// The plan's table put back after a read (`#[serde(skip)]`): the goals table for a goal aim.
pub fn rearm(plan: &mut Plan, table: &Arc<plan::make::Table>) {
    if plan.aim.is_goal() {
        plan.table = Some(Arc::clone(table));
    }
}

/// Cut a case from a recording's records (the header's commit, bot and seed given).
pub fn cut(header: &record::Header, records: &[Record], c: &Cut) -> Result<Case, String> {
    // The cut: the last plan checkpoint at or before `at`.
    let checkpoint = records.iter().rev().find_map(|r| match r {
        Record::PlanCheckpoint {
            event_index,
            server_ticks,
            plan,
            ..
        } if *server_ticks <= c.at => Some((*event_index, *server_ticks, (**plan).clone())),
        _ => None,
    });
    let (event_index, plan, plan_recorded) = match checkpoint {
        Some((e, _, p)) => (e, p, true),
        None => {
            // An older recording: the world at the tick, a fresh plan (the case says so).
            let (f, _) = fold_ticks(records, c.at)?;
            (f.events, Plan::new(c.aim), false)
        }
    };
    let (folder, _) = replay_fold(records, event_index)?;
    let w = &folder.world;
    let body = w.body.ok_or("no body at the cut")?;
    let dimension = w
        .dimension
        .as_ref()
        .map_or_else(|| "minecraft:overworld".to_owned(), |d| d.name.clone());
    let (cx, cz) = (
        (body.pos[0].floor() as i32) >> 4,
        (body.pos[2].floor() as i32) >> 4,
    );
    let near = |x: i32, z: i32| (x - cx).abs() <= c.radius && (z - cz).abs() <= c.radius;
    let columns = w
        .columns
        .iter()
        .filter(|(p, _)| near(p.x, p.z))
        .map(|(p, column)| {
            column.packet_body(p.x, p.z).map(|body| Column {
                x: p.x,
                z: p.z,
                body,
            })
        })
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    let changes = w
        .overlay
        .iter()
        .filter(|(p, _)| near(p.x, p.z))
        .flat_map(|(_, o)| o.iter().map(|(b, s)| (b.x, b.y, b.z, *s)))
        .collect();
    let inventory = w
        .inventory
        .slots
        .iter()
        .map(|(slot, (item, count))| Slot {
            slot: *slot,
            item: item
                .name()
                .map_or_else(|| format!("unknown:{}", item.id()), str::to_owned),
            count: *count,
        })
        .collect();
    let entities = w
        .entities
        .values()
        .filter(|e| !e.dead)
        .filter(|e| {
            let d = (0..3)
                .map(|i| (e.pos[i] - body.pos[i]).powi(2))
                .sum::<f64>();
            d <= f64::from(c.radius * 16).powi(2)
        })
        .map(|e| Seen {
            kind: e.kind.name().unwrap_or("unknown").to_owned(),
            pos: e.pos,
        })
        .collect();
    let start = Start {
        dimension,
        pos: body.pos,
        yaw: w.player.yaw,
        pitch: w.player.pitch,
        health: w.player.health.unwrap_or(20.0),
        food: w.player.food.unwrap_or(20),
        held: w.held,
        stage: w.stage_reached.map(|s| s.name().to_owned()),
        day_time: w.day_time(),
        inventory,
        entities,
    };
    Ok(Case {
        meta: Meta {
            format_version: FORMAT_VERSION,
            name: c.name.clone(),
            source: Source {
                recording: c.recording.clone(),
                run: c.run.clone(),
                bot: header.bot_name.clone(),
                commit: header.commit.clone(),
                seed: header.seed,
            },
            at: w.session.server_ticks,
            event_index,
            plan_recorded,
            aim: plan.aim.name().to_owned(),
            summon: false,
            start,
            expect: c.expect.clone(),
        },
        world: CaseWorld {
            format_version: FORMAT_VERSION,
            columns,
            changes,
        },
        memory: w.memory.clone(),
        plan,
    })
}

/// The world folded to `event_index` events, from the last world checkpoint at or before it.
fn replay_fold(records: &[Record], event_index: u64) -> Result<(Folder, ()), String> {
    fold_by(
        records,
        |f| f.events >= event_index,
        |e, _| e <= event_index,
    )
}

/// The world folded to the first event at or past `ticks`.
fn fold_ticks(records: &[Record], ticks: u64) -> Result<(Folder, ()), String> {
    fold_by(
        records,
        |f| f.world.session.server_ticks >= ticks,
        |_, t| t <= ticks,
    )
}

fn fold_by(
    records: &[Record],
    reached: impl Fn(&Folder) -> bool,
    before: impl Fn(u64, u64) -> bool,
) -> Result<(Folder, ()), String> {
    let mut folder = Folder::new();
    let mut start = 0;
    for (i, rec) in records.iter().enumerate() {
        if let Record::Checkpoint {
            event_index,
            server_ticks,
            world,
        } = rec
        {
            if *event_index == 0 {
                folder.take_start(0, world);
                start = i + 1;
            } else if before(*event_index, *server_ticks) {
                folder = Folder::from_checkpoint((**world).clone(), *event_index);
                start = i + 1;
            }
        }
    }
    for rec in &records[start..] {
        if reached(&folder) {
            break;
        }
        if let Record::Event(e) = rec {
            folder.step(e)?;
        }
    }
    Ok((folder, ()))
}

impl Case {
    /// Write `case.toml`, `world.rsw`, `memory.rsw` and `plan.rsw` into `dir`.
    pub fn write(&self, dir: &Path) -> Result<(), String> {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let text = toml::to_string(&self.meta).map_err(|e| e.to_string())?;
        std::fs::write(dir.join("case.toml"), text).map_err(|e| e.to_string())?;
        results::write(&dir.join("world.rsw"), &self.world)?;
        results::write(&dir.join("memory.rsw"), &self.memory)?;
        results::write(&dir.join("plan.rsw"), &self.plan)
    }

    pub fn read(dir: &Path) -> Result<Self, String> {
        let path = dir.join("case.toml");
        let text =
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let meta: Meta = toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        if meta.format_version != FORMAT_VERSION {
            return Err(format!(
                "{}: case format {}",
                path.display(),
                meta.format_version
            ));
        }
        let world: CaseWorld = results::read(&dir.join("world.rsw"))?;
        let mut memory: memory::Memory = results::read(&dir.join("memory.rsw"))?;
        memory.reindex();
        let plan = results::read(&dir.join("plan.rsw"))?;
        Ok(Self {
            meta,
            world,
            memory,
            plan,
        })
    }

    /// The model world: the columns, the changes over them, the dimension.
    pub fn model(&self) -> Result<ModelWorld, String> {
        let mut m = ModelWorld::captured(
            self.world
                .columns
                .iter()
                .map(|c| ((c.x, c.z), c.body.clone())),
            self.meta.start.pos,
        )
        .map_err(|e| e.to_string())?;
        for &(x, y, z, s) in &self.world.changes {
            m.set_block(x, y, z, s).map_err(|e| e.to_string())?;
        }
        match self.meta.start.dimension.as_str() {
            sim::nether::NETHER => {
                m.dimension = sim::nether::NETHER.to_owned();
                m.dimension_type = sim::nether::nether_type();
            }
            sim::end::THE_END => {
                m.dimension = sim::end::THE_END.to_owned();
                m.dimension_type = sim::end::end_type();
            }
            _ => {}
        }
        Ok(m)
    }
}

/// How a case run ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Past the stop: a stage above the case's at this tick, or alive and moving to the end.
    Passed { at: u64, why: String },
    /// Stopped again: idle `idle_limit` ticks in this task, or dead.
    Stopped { at: u64, why: String, task: String },
}

impl Outcome {
    pub fn passed(&self) -> bool {
        matches!(self, Outcome::Passed { .. })
    }
}

/// A case run: its outcome and the ledger lines, for the reader of a failing test.
#[derive(Clone, Debug)]
pub struct Ran {
    pub outcome: Outcome,
    pub ledger: Vec<String>,
    /// Ticks the planner was stepped.
    pub ticks: u64,
}

const CONFIG: Config = Config {
    view_distance: 8,
    simulation_distance: 3,
    peaceful: false,
};

fn line(r: plan::TaskRecord) -> String {
    match r {
        plan::TaskRecord::Started {
            at,
            task,
            what,
            why,
            ..
        } => format!(
            "{at:>6} start {task}: {} ({})",
            what.unwrap_or_default(),
            why.unwrap_or_default()
        ),
        plan::TaskRecord::Ended {
            at,
            task,
            ticks,
            outcome,
            why,
            ..
        } => format!(
            "{at:>6} end   {task} after {ticks}: {} ({})",
            outcome.unwrap_or_default(),
            why.unwrap_or_default()
        ),
        plan::TaskRecord::Note { at, what, why } => format!("{at:>6} note  {what} ({why})"),
    }
}

/// Run a case in the lockstep sim: the model world, the kit by slot, the bot's memory and plan
/// put back after the join, the planner stepped every tick, judged by `[expect]`.
pub fn run(case: &Case, table: &Arc<plan::make::Table>, goal_items: BTreeMap<String, i32>) -> Ran {
    let m = &case.meta;
    let mut sim = Sim::new(
        CONFIG,
        match case.model() {
            Ok(w) => w,
            Err(e) => {
                return Ran {
                    outcome: Outcome::Stopped {
                        at: m.at,
                        why: format!("the case's world will not load: {e}"),
                        task: String::new(),
                    },
                    ledger: Vec::new(),
                    ticks: 0,
                };
            }
        },
    )
    .seeded(m.source.seed);
    for s in &m.start.inventory {
        let (Some(item), Ok(i)) = (data::ItemKind::from_name(&s.item), usize::try_from(s.slot))
        else {
            continue;
        };
        if let Some(slot) = sim.survival.slots.get_mut(i) {
            *slot = Some((item, s.count));
        }
    }
    sim.survival.held = m.start.held;
    sim.health = m.start.health;
    sim.survival.life.food = m.start.food;
    if let Some(t) = m.start.day_time {
        sim.day_time = t;
    }
    if m.summon {
        for e in &m.start.entities {
            if let Some(k) = data::EntityKind::from_name(&e.kind) {
                sim.summon(k, e.pos);
            }
        }
    }
    sim.wake_fluids();
    let mut plan = case.plan.clone();
    rearm(&mut plan, table);
    let stage = m.start.stage.clone();
    let memory = case.memory.clone();
    let at = m.at;
    let window = m.expect.stop_tick.saturating_sub(at) + m.expect.pass_ticks;
    let mut progress = crate::progress::Progress::new(goal_items);
    let mut last_snap: Option<observe::Snapshot> = None;
    let mut ledger: Vec<String> = Vec::new();
    let mut outcome: Option<Outcome> = None;
    let mut ticks = 0u64;
    let run = crate::lockstep::run_prepared(
        sim,
        &m.source.bot,
        m.source.seed,
        window,
        20,
        |w| {
            w.memory = memory;
            w.session.server_ticks = at;
            w.stage_reached = stage.as_deref().and_then(world::Stage::from_name);
        },
        |w, t| {
            ticks = t;
            let c = plan.step(w);
            ledger.extend(plan.take_records().into_iter().map(line));
            let now = w.session.server_ticks;
            let mut snap = observe::snapshot(w);
            let facts = last_snap
                .as_ref()
                .map(|prev| observe::diff(prev, &mut snap, w))
                .unwrap_or_default();
            last_snap = Some(snap);
            progress.see(now, &facts, w.body.map(|b| b.pos));
            if outcome.is_none() {
                outcome = judge(m, w, &progress, now, plan.task.name());
            }
            (c, plan.take_acts())
        },
    );
    let end = run.world.session.server_ticks;
    let outcome = outcome.unwrap_or_else(|| {
        if run.died {
            Outcome::Stopped {
                at: end,
                why: "died".to_owned(),
                task: plan.task.name().to_owned(),
            }
        } else {
            Outcome::Passed {
                at: end,
                why: format!(
                    "alive and moving {} ticks past the stop",
                    m.expect.pass_ticks
                ),
            }
        }
    });
    Ran {
        outcome,
        ledger,
        ticks,
    }
}

/// The judge, a tick: past the case's stage passes; dead or idle `idle_limit` stops.
fn judge(
    m: &Meta,
    w: &World,
    progress: &crate::progress::Progress,
    now: u64,
    task: &str,
) -> Option<Outcome> {
    let above = |s: world::Stage| {
        m.start
            .stage
            .as_deref()
            .and_then(world::Stage::from_name)
            .is_none_or(|c| s > c)
    };
    if let Some(s) = w.stage_reached.filter(|s| above(*s)) {
        return Some(Outcome::Passed {
            at: now,
            why: format!("reached {}", s.name()),
        });
    }
    if w.death.is_some() {
        return Some(Outcome::Stopped {
            at: now,
            why: "died".to_owned(),
            task: task.to_owned(),
        });
    }
    let idle = progress.idle(now);
    (idle >= m.expect.idle_limit).then(|| Outcome::Stopped {
        at: now,
        why: format!("no progress for {idle} ticks"),
        task: task.to_owned(),
    })
}

/// Every case directory under `root` (`cases/`), sorted.
pub fn dirs(root: &Path) -> Vec<std::path::PathBuf> {
    let mut out: Vec<std::path::PathBuf> = std::fs::read_dir(root)
        .map(|d| {
            d.filter_map(Result::ok)
                .map(|e| e.path())
                .filter(|p| p.join("case.toml").is_file())
                .collect()
        })
        .unwrap_or_default();
    out.sort();
    out
}
