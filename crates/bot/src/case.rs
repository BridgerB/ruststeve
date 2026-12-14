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
//! - `bot.rsw` (`Known`): what else the bot knew at the cut and the planner reads: the entities
//!   it had seen, its tools' wear, its player state (attributes, saturation, air). Put back as the
//!   run begins; the sim does not move the entities or wear the tools, so these are the cut's
//!   (`replay parity` names what the run's world still lacks). Absent in older cases.
//!
//! A case passes when the bot gets past the stop: a stage above the case's, or alive at the stop
//! tick plus `pass_ticks` (or `idle_limit` and a second, when longer: the stall must have room to
//! show) without dying or idling `idle_limit` ticks. A case not yet fixed is
//! `status = "fails"` with its issue: the runner then asserts it still fails, so CI stays green
//! and the case is flipped to `"passes"` in the PR that fixes it. A case the sim leaves
//! before the stop for a named parity gap is `status = "diverges"`: printed, not asserted, and
//! not that stop's replay.
//!
//! The sim counts only where the parity table covers the mechanic
//! (brain/ruststeve/decisions/measurement-rules.md). A cut with mobs near asks for them
//! (`summon`): they are placed under the ids and health the bot knew and moved along their
//! recorded tracks until they die (those that came into view after the cut too, placed at their tick), and a mob's own attack (a zombie's hit, a skeleton's arrow)
//! is not simulated: each blow the recording shows is played as the health it cost, at its tick. The items on the ground are placed; the server's open dig, food exhaustion
//! and tool wear are carried over. Other players are not played, only the blocks they changed.
//! The live case (a snapshot raced 8 times) stays the judge where the sim does not reach.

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
/// `Meta::route` of a case whose bot ran the current route (`World::route_current`).
pub const ROUTE_CURRENT: &str = "current";

/// Ticks added to a stall case's window: the sim may begin to stall a little after the bot did.
pub const IDLE_SLACK: u64 = 3000;

/// Chunk columns kept each way round the body's column: 17 by 17, 272 blocks across (it was 4: a bot that
/// walked past the 9 by 9 met columns the sim lacked, and the planner chose differently, #322 at tick
/// 23960; radius 8 follows the real run 1,300 ticks further, a case 1.9 MB against 0.8). Past the
/// bot's walks of a few minutes (nether_capture kept 7 by 11 for a 121-block walk).
pub const RADIUS: i32 = 8;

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
    /// The overworld clock's day count (its total ticks over 24,000), when the bot knew it: the
    /// plan keys a night's choices by it (`World::day_count`: a bed given up "tonight"), and a
    /// sim clock started at the time of day alone counts day 0 (#176: the bed given up on day 1
    /// at 36,440 was taken again in the case). `None` in older cases.
    #[serde(default)]
    pub day: Option<i64>,
    /// The sleepers the recording's server needed for a night's skip, from its first
    /// "sleep.players_sleeping <asleep> <needed>" after the cut (a race lane's
    /// server holds the race's bots: #176's "1 of 9"); `None` when none was told, or in an
    /// older case: the model's one player is enough.
    #[serde(default)]
    pub sleepers_needed: Option<i32>,
    /// Saturation and air as the bot knew them (the planner reads both: the sprint budget, the
    /// water escape); `None` in a case cut before they were kept, or when the server never said.
    #[serde(default)]
    pub saturation: Option<f32>,
    #[serde(default)]
    pub air: Option<i32>,
    /// The server's food exhaustion at the cut, which it never sends: estimated from the
    /// recording (`exhaustion_at`). `None` in older cases (the sim starts it at 0).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exhaustion: Option<f32>,
    /// The dig the server was timing at the cut (a cut inside a dig): the sim starts it as many
    /// ticks back, or the bot's FINISH would meet no START and the block would stay.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dig: Option<OpenDig>,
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
    /// A known divergence: the sim leaves the bot's path before the stop (a parity gap named
    /// in the case's comment), so the run is not that stop's replay. The runner prints the
    /// outcome and asserts nothing; it does not count toward k of n (director, Dec 13: case
    /// 342-stairs-lane7 under the falling-gravel model).
    Diverges,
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
    /// The stage the bot had reached at its stop, when above the cut's (it advanced between the
    /// cut and the stall): only a stage above it passes. Absent in older cases.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stop_stage: Option<String>,
    /// For a stop the race's cap made (the bot was alive and moving, with no stall to stop at):
    /// the bot's server tick by which a stage above the case's must be reached, else the case
    /// stops there ("no stage past gear by 288000"). Absent: the idle limit and the stop's tick.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stage_by: Option<u64>,
    pub status: Status,
}

/// A dig begun before the cut and not finished or aborted by it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct OpenDig {
    pub pos: [i32; 3],
    /// Bot ticks from its START to the cut.
    pub age: u64,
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
    /// The world's own tick count at the cut (`World::ticks`, since the join): the planner times
    /// its tasks by it, so a plan put back on a world counting from 0 waits out its tasks' clocks
    /// for ever (the first case's scoop never timed out). 0 in a case cut before it was kept.
    #[serde(default)]
    pub world_ticks: u64,
    /// The tick seed at the cut (`World::seed`): the run's seeds go on from it as the recording's
    /// did, so the planner's draws match. `None` in a case cut before it was kept.
    #[serde(default)]
    pub tick_seed: Option<u64>,
    /// The plan is the recording's own (`PlanCheckpoint`); false: a fresh one of `aim`.
    pub plan_recorded: bool,
    pub aim: String,
    /// Summon the entities listed (no AI: off the parity table, so off by default).
    #[serde(default)]
    pub summon: bool,
    /// The route the recording's bot ran when it is not the one compiled in: "current" (the
    /// armour and sword before the portal) for a recording made before the lean route became
    /// the default (Dec 11, config/route.toml). Empty: the compiled switch. Without it the sim
    /// gave such a bot the lean plan at the cut and it never met its wall (#186 and #168 both
    /// began "gear-lean" and passed).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub route: String,
    pub start: Start,
    pub expect: Expect,
}

/// A block another changed after the cut: (the bot's world tick, x, y, z, state).
pub type Later = (u64, i32, i32, i32, u32);

/// `world.rsw`: the server's side.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CaseWorld {
    pub format_version: u32,
    pub columns: Vec<Column>,
    /// Block changes the server sent over those columns since each was sent: (x, y, z, state).
    pub changes: Vec<(i32, i32, i32, u32)>,
    /// Blocks others changed after the cut (`later_changes`), set in the sim as the bot's world
    /// tick reaches each: (world tick, x, y, z, state). Empty in older cases.
    #[serde(default)]
    pub later: Vec<Later>,
    /// Each mob the bot knew at the cut, where the recording saw it after, up to the stop:
    /// (world tick, position) at each move. The sim steers it along this until the bot hurts it
    /// (a mob's wander is the server's random draws: only its track is exact). Empty in older
    /// cases.
    #[serde(default)]
    pub tracks: BTreeMap<i32, Vec<Mark>>,
    /// The damage a mob dealt the bot after the cut, as the recording shows it (the health it
    /// lost after armour): the sim does not play a mob's attack, so the case plays the blow.
    /// Empty in older cases.
    #[serde(default)]
    pub hurts: Vec<Blow>,
    /// Mobs that first came into the bot's view after the cut (a creeper that found it in a
    /// cave): world tick, id, kind (the registry name), place. The sim places each at its tick
    /// and steers it along `tracks`. Empty in older cases.
    #[serde(default)]
    pub spawns: Vec<Spawn>,
    /// The drops of blocks broken after the cut as the recording shows them: the block's cell,
    /// where the item first stood and its velocity (the server's random spread; the sim's own
    /// seed would put the item elsewhere and the bot would miss it). Empty in older cases.
    #[serde(default)]
    pub drops: Vec<Drop>,
    /// Damage the bot took after the cut that no mob dealt (fire, lava, a fall, drowning, hunger,
    /// a fireball with no known owner), by damage type: how many hits and the health lost. The
    /// sim runs these itself; the tally says what the recording had that it should match.
    #[serde(default)]
    pub other_hurts: BTreeMap<String, (u32, f32)>,
}

/// An item that first appeared after the cut: the cell it stood in, its place and velocity.
pub type Drop = ([i32; 3], [f64; 3], [f64; 3]);

/// A mob that appeared after the cut: world tick, id, kind name, place.
pub type Spawn = (u64, i32, String, [f64; 3]);

/// A mob's blow on the bot: world tick, health lost, damage type name.
pub type Blow = (u64, f32, String);

/// A mob's place at a world tick.
pub type Mark = (u64, [f64; 3]);

/// What a cut keeps from after it: others' block changes, the stage at the stop, mob tracks.
type After = (
    Vec<Later>,
    Option<world::Stage>,
    BTreeMap<i32, Vec<Mark>>,
    Vec<Blow>,
    Vec<Spawn>,
    Vec<Drop>,
    BTreeMap<String, (u32, f32)>,
);

/// `bot.rsw`: the bot's own knowledge at the cut, beyond its memory and plan.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Known {
    pub entities: BTreeMap<i32, world::Entity>,
    pub wear: BTreeMap<i16, protocol::slot::Wear>,
    pub player: world::Player,
    /// The bot's kill count: a hunt begun before the cut counts its kill against it.
    #[serde(default)]
    pub kills: u64,
    /// The hits on the bot in the minute before the cut (`World::hits`), its last hurt flash and
    /// its last attack: the planner reads them ("under fire": an arrow within 200 ticks), so a
    /// bot cut mid-fight with none of them walked on where the recorded one took cover (#168's
    /// case at 16,800: three arrows at 16,580 to 16,700, "under fire" at 16,900 live, never in
    /// the sim). Empty in a case cut before they were kept.
    #[serde(default)]
    pub hits: Vec<world::Hit>,
    #[serde(default)]
    pub hurt_from: Option<(u64, f32)>,
    #[serde(default)]
    pub last_attack: Option<(u64, i32)>,
    #[serde(default)]
    pub attacks_sent: u64,
}

/// A case in memory.
#[derive(Clone, Debug, PartialEq)]
pub struct Case {
    pub meta: Meta,
    pub world: CaseWorld,
    pub memory: memory::Memory,
    pub plan: Plan,
    pub known: Option<Known>,
    /// `progress.rsw`: the bot's progress watcher (places, biomes and most of each item seen,
    /// the tick of its last progress), from its prewall snapshot. A fresh one counts every
    /// place as new, so a sim bot looping where the real one stalled never stalls (12 of 13
    /// no-progress cases of the k-of-n table passed so). Absent: a fresh one.
    pub progress: Option<crate::progress::Progress>,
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
    let (folder, next) = replay_fold(records, event_index)?;
    let (later, stop_stage, tracks, hurts, spawns, drops, other_hurts) = later_changes(
        &records[next..],
        Folder::from_checkpoint(folder.world.clone(), folder.events),
        c.expect.stop_tick,
    )?;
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
        day: w.day_count(),
        sleepers_needed: sleepers_needed(&records[next..]),
        saturation: w.player.saturation,
        air: w.player.air,
        dig: open_dig(&records[..next]),
        exhaustion: Some(exhaustion_at(records, c.at, next)?),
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
            world_ticks: w.ticks,
            tick_seed: Some(w.seed),
            plan_recorded,
            aim: plan.aim.name().to_owned(),
            // The mobs the bot knew are placed under their ids (mob parity); none, nothing.
            summon: !spawns.is_empty()
                || w.entities.values().any(|e| {
                    !e.dead
                        && data::generated::mobs::MOBS
                            .iter()
                            .any(|m| m.entity == e.kind)
                }),
            route: String::new(),
            start,
            expect: Expect {
                stop_stage: stop_stage
                    .filter(|s| w.stage_reached.is_none_or(|c| *s > c))
                    .map(|s| s.name().to_owned()),
                ..c.expect.clone()
            },
        },
        world: CaseWorld {
            format_version: FORMAT_VERSION,
            columns,
            changes,
            later,
            tracks,
            hurts,
            spawns,
            drops,
            other_hurts,
        },
        memory: w.memory.clone(),
        plan,
        known: Some(Known {
            entities: w.entities.clone(),
            wear: w.inventory.wear.clone(),
            player: w.player.clone(),
            kills: w.kills,
            hits: w.hits.clone(),
            hurt_from: w.hurt_from,
            last_attack: w.last_attack,
            attacks_sent: w.attacks_sent,
        }),
        progress: None,
    })
}

/// The server's food exhaustion at record `cut` (`FoodData.exhaustionLevel`), which no packet
/// carries: the recording folded from up to 6,000 ticks before, adding what the sim adds
/// (`sim::life`: a ground sprint 0.1 a metre, a swim 0.01, a jump 0.05 or 0.2 sprinting, a hit
/// 0.1, a block 0.005, a hurt 0.1, a healed point 6), back to 0 at each food or saturation
/// point the server took (it takes one past 4 and keeps the small rest, read as 0).
fn exhaustion_at(records: &[Record], at: u64, cut: usize) -> Result<f32, String> {
    use sim::life as l;
    let (mut f, from) = fold_ticks(records, at.saturating_sub(6000))?;
    let mut e = 0.0f32;
    let mut body = f.world.body;
    let p = &f.world.player;
    let mut was = (p.health, p.food, p.saturation);
    for rec in records.get(from..cut).unwrap_or_default() {
        let Record::Event(ev) = rec else {
            continue;
        };
        match ev {
            record::EventRecord::Act(world::Act::Attack { .. }) => e += l::EXHAUSTION_ATTACK,
            record::EventRecord::Act(world::Act::Dig {
                step: world::DigStep::Finish,
                ..
            }) => e += l::EXHAUSTION_MINE,
            _ => {}
        }
        f.step(ev)?;
        let p = &f.world.player;
        let now = (p.health, p.food, p.saturation);
        if now.1 < was.1 || now.2 < was.2 {
            e = 0.0;
        }
        if let (Some(h), Some(g)) = (now.0, was.0) {
            if h < g {
                e += l::EXHAUSTION_HURT;
            } else if h > g && now.1 >= was.1 {
                e += l::EXHAUSTION_HEAL * (h - g);
            }
        }
        was = now;
        if let (record::EventRecord::Tick { .. }, Some(b), Some(a)) = (ev, f.world.body, body) {
            let sprint = f.world.sent_sprinting;
            let flat = (b.pos[0] - a.pos[0]).hypot(b.pos[2] - a.pos[2]);
            if b.eye_in_water {
                let d = (flat * flat + (b.pos[1] - a.pos[1]).powi(2)).sqrt();
                e += l::EXHAUSTION_SWIM_PER_METRE * ((d * 100.0).round() as f32) * 0.01;
            } else if b.on_ground && sprint {
                e += l::EXHAUSTION_SPRINT_PER_METRE * ((flat * 100.0).round() as f32) * 0.01;
            }
            if a.on_ground && !b.on_ground && b.pos[1] > a.pos[1] {
                e += if sprint {
                    l::EXHAUSTION_SPRINT_JUMP
                } else {
                    l::EXHAUSTION_JUMP
                };
            }
        }
        body = f.world.body;
        e = e.min(l::EXHAUSTION_CAP);
    }
    Ok(e)
}

/// The bot's dig open at the end of `records`: its last dig action a START, within a minute.
/// The first "sleep.players_sleeping <asleep> <needed>" the server told in `records`: its
/// `needed`.
fn sleepers_needed(records: &[Record]) -> Option<i32> {
    records.iter().find_map(|rec| {
        let Record::Event(record::EventRecord::Packet { state, id, body }) = rec else {
            return None;
        };
        let Ok(protocol::S2c::SystemChat { text, .. }) = protocol::decode(*state, *id, body) else {
            return None;
        };
        let rest = text.strip_prefix("sleep.players_sleeping ")?;
        rest.split(' ').nth(1)?.parse().ok()
    })
}

fn open_dig(records: &[Record]) -> Option<OpenDig> {
    let mut age = 0u64;
    for rec in records.iter().rev() {
        match rec {
            Record::Event(record::EventRecord::Tick { .. }) => {
                age += 1;
                if age > 1200 {
                    return None;
                }
            }
            Record::Event(record::EventRecord::Act(world::Act::Dig { step, pos, .. })) => {
                return matches!(step, world::DigStep::Start).then_some(OpenDig {
                    pos: [pos.x, pos.y, pos.z],
                    age,
                });
            }
            _ => {}
        }
    }
    None
}

/// The world folded to `event_index` events, from the last world checkpoint at or before it.
fn replay_fold(records: &[Record], event_index: u64) -> Result<(Folder, usize), String> {
    fold_by(
        records,
        |f| f.events >= event_index,
        |e, _| e <= event_index,
    )
}

/// The world folded to the first event at or past `ticks`.
fn fold_ticks(records: &[Record], ticks: u64) -> Result<(Folder, usize), String> {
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
) -> Result<(Folder, usize), String> {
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
    let mut at = start;
    for rec in &records[start..] {
        if reached(&folder) {
            break;
        }
        if let Record::Event(e) = rec {
            folder.step(e)?;
        }
        at += 1;
    }
    Ok((folder, at))
}

/// The blocks others changed after the cut, up to the stop: each block update the server sent
/// that the bot's own acts did not make (not a cell it dug, nor one beside a cell it used an
/// item on) and that is no fluid running (the sim runs the fluids), with the bot's world tick it
/// came at. In a lane of several bots, another bot's dig is part of the world the bot met (the
/// first case's choice turned on an ore another bot dug 90 ticks after the cut).
/// Also the stage the bot had reached at the stop, and the tracks of the mobs it knew at the cut.
fn later_changes(records: &[Record], mut folder: Folder, stop: u64) -> Result<After, String> {
    let mut tracks: BTreeMap<i32, Vec<Mark>> = folder
        .world
        .entities
        .iter()
        .filter(|(_, e)| {
            !e.dead
                && data::generated::mobs::MOBS
                    .iter()
                    .any(|m| m.entity == e.kind)
        })
        .map(|(id, _)| (*id, Vec::new()))
        .collect();
    let mut last: BTreeMap<i32, [f64; 3]> = tracks
        .keys()
        .filter_map(|id| Some((*id, folder.world.entities.get(id)?.pos)))
        .collect();
    use std::collections::BTreeSet;
    let fluid = |s: Option<u32>| {
        s.and_then(data::block_of_state)
            .is_some_and(|k| matches!(k, data::BlockKind::Water | data::BlockKind::Lava))
    };
    let mut own: BTreeSet<(i32, i32, i32)> = BTreeSet::new();
    let mut out = Vec::new();
    let mut hurts: Vec<Blow> = Vec::new();
    let mut spawns: Vec<Spawn> = Vec::new();
    let mut drops: Vec<Drop> = Vec::new();
    let mut known: std::collections::BTreeSet<i32> =
        folder.world.entities.keys().copied().collect();
    let mut blow: Option<String> = None;
    let mut other_blow: Option<String> = None;
    let mut other_hurts: BTreeMap<String, (u32, f32)> = BTreeMap::new();
    // What the recording shows is kept past the stop by the window the case runs: a stall ends
    // the case `pass_ticks` after the stop, and the fight that went on (a blaze's fireballs
    // at a spawner, #218) must be there to be played. The stage the bot had at the stop is kept
    // apart: only a stage above it passes.
    let horizon = stop + PASS_TICKS;
    let mut stage_at_stop = None;
    for rec in records {
        if stage_at_stop.is_none() && folder.world.session.server_ticks > stop {
            stage_at_stop = Some(folder.world.stage_reached);
        }
        if folder.world.session.server_ticks > horizon {
            break;
        }
        let Record::Event(e) = rec else {
            continue;
        };
        match e {
            record::EventRecord::Act(world::Act::Dig { pos, .. }) => {
                own.insert((pos.x, pos.y, pos.z));
            }
            record::EventRecord::Act(world::Act::UseOn { pos, .. }) => {
                for (dx, dy, dz) in [
                    (0, 0, 0),
                    (1, 0, 0),
                    (-1, 0, 0),
                    (0, 1, 0),
                    (0, -1, 0),
                    (0, 0, 1),
                    (0, 0, -1),
                ] {
                    own.insert((pos.x + dx, pos.y + dy, pos.z + dz));
                }
            }
            record::EventRecord::Packet { state, id, body } => {
                let decoded = protocol::decode(*state, *id, body);
                let is_mob = |i: &Option<i32>| {
                    i.and_then(|i| folder.world.entities.get(&i))
                        .is_some_and(|e| {
                            data::generated::mobs::MOBS
                                .iter()
                                .any(|m| m.entity == e.kind)
                        })
                };
                match &decoded {
                    Ok(protocol::S2c::DamageEvent {
                        entity_id,
                        source_type,
                        cause,
                        direct,
                    }) if Some(*entity_id) == folder.world.player.entity_id
                        && (is_mob(cause)
                            || is_mob(direct)
                            || matches!(
                                usize::try_from(*source_type).ok().and_then(|i| {
                                    data::generated::registries::DAMAGE_TYPE.get(i)
                                }),
                                Some(&("on_fire" | "in_fire"))
                            )) =>
                    {
                        blow = usize::try_from(*source_type)
                            .ok()
                            .and_then(|i| data::generated::registries::DAMAGE_TYPE.get(i))
                            .map(|n| (*n).to_owned());
                    }
                    Ok(protocol::S2c::DamageEvent {
                        entity_id,
                        source_type,
                        ..
                    }) if Some(*entity_id) == folder.world.player.entity_id => {
                        other_blow = usize::try_from(*source_type)
                            .ok()
                            .and_then(|i| data::generated::registries::DAMAGE_TYPE.get(i))
                            .map(|n| (*n).to_owned());
                    }
                    Ok(protocol::S2c::SetHealth { health, .. }) => {
                        let other = other_blow.take();
                        if let (Some(kind), Some(was)) = (blow.take(), folder.world.player.health)
                            && *health < was
                        {
                            hurts.push((folder.world.ticks, was - *health, kind));
                        } else if let (Some(kind), Some(was)) = (other, folder.world.player.health)
                            && *health < was
                        {
                            let e = other_hurts.entry(kind).or_default();
                            e.0 += 1;
                            e.1 += was - *health;
                        }
                    }
                    _ => {}
                }
                let changes = match decoded {
                    Ok(protocol::S2c::BlockUpdate { pos, state }) => vec![(pos, state)],
                    Ok(protocol::S2c::SectionBlocksUpdate { changes }) => changes,
                    _ => Vec::new(),
                };
                for ((x, y, z), s) in changes {
                    let old = folder.world.state_at(world::BlockPos::new(x, y, z));
                    if own.contains(&(x, y, z)) || old == Some(s) || fluid(old) || fluid(Some(s)) {
                        continue;
                    }
                    out.push((folder.world.ticks, x, y, z, s));
                }
            }
            _ => {}
        }
        folder.step(e)?;
        if matches!(e, record::EventRecord::Tick { .. }) {
            // A mob first seen after the cut: placed at its tick, then steered along its track.
            for (id, ent) in &folder.world.entities {
                if !ent.dead && ent.kind == data::EntityKind::Item && known.insert(*id) {
                    let cell = [
                        ent.pos[0].floor() as i32,
                        ent.pos[1].floor() as i32,
                        ent.pos[2].floor() as i32,
                    ];
                    // The launch the spawn packet carried (an item's motion packets come later:
                    // `velocity` is None at its first tick, and the cut stored the drop at rest).
                    let v = ent.velocity.or(ent.spawn_velocity).unwrap_or([0.0; 3]);
                    drops.push((cell, ent.pos, v));
                    continue;
                }
                if ent.dead
                    || !data::generated::mobs::MOBS
                        .iter()
                        .any(|m| m.entity == ent.kind)
                    || !known.insert(*id)
                {
                    continue;
                }
                if let Some(name) = ent.kind.name() {
                    spawns.push((folder.world.ticks, *id, name.to_owned(), ent.pos));
                    tracks.insert(*id, Vec::new());
                    last.insert(*id, ent.pos);
                }
            }
            for (id, track) in &mut tracks {
                let Some(p) = folder
                    .world
                    .entities
                    .get(id)
                    .filter(|e| !e.dead)
                    .map(|e| e.pos)
                else {
                    continue;
                };
                let moved = last
                    .get(id)
                    .is_none_or(|q| (0..3).any(|a| (p[a] - q[a]).abs() > 1e-3));
                if moved {
                    track.push((folder.world.ticks, p));
                    last.insert(*id, p);
                }
            }
        }
    }
    tracks.retain(|_, t| !t.is_empty());
    Ok((
        out,
        stage_at_stop.unwrap_or(folder.world.stage_reached),
        tracks,
        hurts,
        spawns,
        drops,
        other_hurts,
    ))
}

impl Case {
    /// Write `case.toml`, `world.rsw`, `memory.rsw` and `plan.rsw` into `dir`.
    pub fn write(&self, dir: &Path) -> Result<(), String> {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let text = toml::to_string(&self.meta).map_err(|e| e.to_string())?;
        std::fs::write(dir.join("case.toml"), text).map_err(|e| e.to_string())?;
        results::write(&dir.join("world.rsw"), &self.world)?;
        results::write(&dir.join("memory.rsw"), &self.memory)?;
        results::write(&dir.join("plan.rsw"), &self.plan)?;
        if let Some(p) = &self.progress {
            results::snapshot::write_rsw(&dir.join("progress.rsw"), p)?;
        }
        match &self.known {
            Some(k) => results::write(&dir.join("bot.rsw"), k),
            None => Ok(()),
        }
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
        let bot = dir.join("bot.rsw");
        let known = if bot.exists() {
            Some(results::read(&bot)?)
        } else {
            None
        };
        let progress = dir.join("progress.rsw");
        let progress = if progress.exists() {
            Some(results::snapshot::read_rsw(&progress)?)
        } else {
            None
        };
        Ok(Self {
            meta,
            world,
            memory,
            plan,
            known,
            progress,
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
    run_observed(case, table, goal_items, &mut |_, _, _| {})
}

/// `run`, with the bot's world shown to `observe` each planner tick before the plan steps (by
/// server tick): `replay parity` sets it beside the recording's own world at the same tick.
pub fn run_observed(
    case: &Case,
    table: &Arc<plan::make::Table>,
    goal_items: BTreeMap<String, i32>,
    observe: &mut dyn FnMut(u64, &World, &Plan),
) -> Ran {
    let m = &case.meta;
    // The view reaches every column the case holds: the bot held them all at the cut, and a
    // column it never gets is a cell it knows nothing of (the first case's choice turned on it).
    let (bx, bz) = (
        (m.start.pos[0].floor() as i32) >> 4,
        (m.start.pos[2].floor() as i32) >> 4,
    );
    let reach = case
        .world
        .columns
        .iter()
        .map(|c| (c.x - bx).abs().max((c.z - bz).abs()))
        .max()
        .unwrap_or(0);
    let config = Config {
        view_distance: CONFIG.view_distance.max(reach),
        ..CONFIG
    };
    let mut sim = Sim::new(
        config,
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
    // The server's wear on each tool and shield at the cut (`tool_wear`, `shield_wear`): the sim
    // wears them on from there, and a tool breaks when the bot's did (rs-l01-b01: its stone
    // pickaxe broke 1,600 ticks after the cut, and the bot turned back for wood).
    if let Some(k) = &case.known {
        for (slot, w) in &k.wear {
            let (Ok(i), Some(d)) = (usize::try_from(*slot), w.damage) else {
                continue;
            };
            let shield = matches!(
                sim.survival.slots.get(i).copied().flatten(),
                Some((data::ItemKind::Shield, _))
            );
            let life = &mut sim.survival.life;
            if shield {
                life.shield_wear.insert(i, d);
            } else {
                life.tool_wear.insert(i, d);
            }
        }
    }
    sim.survival.held = m.start.held;
    sim.health = m.start.health;
    sim.survival.life.food = m.start.food;
    if let Some(s) = m.start.saturation {
        sim.survival.life.saturation = s;
    }
    // Skeletons loose their own arrows (`Sim::tick_skeletons`), so the recording's arrow hits
    // are not played as blows on top of them.
    sim.survival.life.mobs_shoot = true;
    if let Some(a) = m.start.air {
        sim.survival.life.air = a;
    }
    if let Some(e) = m.start.exhaustion {
        sim.survival.life.exhaustion = e;
    }
    if let Some(n) = m.start.sleepers_needed {
        sim.sleep.needed = n;
    }
    if let Some(t) = m.start.day_time {
        // The clock's total ticks: the day count kept, the time of day as cut.
        sim.day_time = m.start.day.unwrap_or(0) * world::time::DAY_TICKS + t;
    }
    // The items on the ground the bot knew, under their ids: it walks into them and picks them
    // up. A block's drop waits 10 ticks (`ItemEntity.setDefaultPickUpDelay`), less its age.
    if let Some(k) = &case.known {
        for (id, e) in &k.entities {
            if let (data::EntityKind::Item, false, Some(stack)) = (e.kind, e.dead, e.item()) {
                let age = u32::try_from(m.at.saturating_sub(e.first_seen)).unwrap_or(u32::MAX);
                let v = e.velocity.unwrap_or([0.0; 3]);
                sim.place_item_as(*id, stack, e.pos, v, 10u32.saturating_sub(age));
            }
        }
    }
    if m.summon {
        // The mobs the bot knew at the cut, under their recorded ids and health (its plan names
        // its target by id); a case cut before the bot's entities were kept places the listed ones.
        match &case.known {
            Some(k) => {
                for (id, e) in &k.entities {
                    let mob = data::generated::mobs::MOBS
                        .iter()
                        .any(|m| m.entity == e.kind);
                    if mob && !e.dead {
                        sim.summon_as(*id, e.kind, e.pos, e.health());
                    }
                }
            }
            None => {
                for e in &m.start.entities {
                    if let Some(k) = data::EntityKind::from_name(&e.kind) {
                        sim.summon(k, e.pos);
                    }
                }
            }
        }
    }
    // No `wake_fluids`: the columns are the server's settled state, and a server ticks a fluid
    // only once a neighbour changes. Waking every fluid ran flows the server never ran (the
    // first case saw lava spread into a cell the recording held as air, 52 blocks off, and the
    // planner's choice turn on it); the sim still ticks the fluids the run's own changes wake.
    let mut plan = case.plan.clone();
    rearm(&mut plan, table);
    let stage = m.start.stage.clone();
    let route_current = m.route == ROUTE_CURRENT;
    let memory = case.memory.clone();
    let at = m.at;
    let world_ticks = m.world_ticks;
    let tick_seed = m.tick_seed;
    let known = case.known.clone();
    let mut later = case.world.later.iter().peekable();
    let (saturation, air, yaw, pitch) =
        (m.start.saturation, m.start.air, m.start.yaw, m.start.pitch);
    let mut dig = m.start.dig;
    let tracks = &case.world.tracks;
    let mut blows = case.world.hurts.iter().peekable();
    let mut arrivals = case.world.spawns.iter().peekable();
    sim.survival.recorded_drops = case.world.drops.iter().copied().collect();
    let mut along: BTreeMap<i32, usize> = BTreeMap::new();
    let mut shooters: Vec<String> = Vec::new();
    let mut shooters_due = 0u64;
    let mut ends_told = 0usize;
    // Past the stop by pass_ticks, or by the idle limit and a second when that is longer: a
    // bot that stalled for its whole idle limit (a prewall cut, 24,000 ticks) must have the
    // room to stall again, or the window ending would pass it. The sim's stall may begin a little
    // after the recorded one (#218: the same idle spot, 2,160 ticks later, from the mob damage's
    // timing), so a stalled run gets `IDLE_SLACK` more to fill its idle limit.
    let window = (m.expect.stop_tick.saturating_sub(at)
        + m.expect
            .pass_ticks
            .max(m.expect.idle_limit + 20 + IDLE_SLACK))
    .max(m.expect.stage_by.map_or(0, |t| t.saturating_sub(at) + 20));
    let mut progress = case
        .progress
        .clone()
        .unwrap_or_else(|| crate::progress::Progress::new(goal_items));
    let mut last_snap: Option<observe::Snapshot> = None;
    let mut ledger: Vec<String> = Vec::new();
    // The planner's notes too: a fix's firings are counted in the case's ledger (issue 172).
    let mut notes_seen = 0u64;
    let mut outcome: Option<Outcome> = None;
    let mut ticks = 0u64;
    let run = crate::lockstep::run_prepared(
        sim,
        &m.source.bot,
        m.source.seed,
        window,
        20,
        crate::lockstep::Hooks {
            prepare: |w: &mut World| {
                w.memory = memory;
                // Sightings in the settle are stamped near the cut, not at the sim's tick 0.
                w.session.server_ticks = at;
                w.stage_reached = stage.as_deref().and_then(world::Stage::from_name);
                // The route its bot ran, set before the first planner step.
                w.route_current = route_current;
            },
            begin: |w: &mut World| {
                // The clocks as the recording's next planner step saw them (the server tick moves
                // only with the server's time packets, each 20 ticks).
                w.session.server_ticks = at;
                w.ticks = w.ticks.max(world_ticks + 1);
                if saturation.is_some() {
                    w.player.saturation = saturation;
                }
                if air.is_some() {
                    w.player.air = air;
                }
                w.player.yaw = yaw;
                w.player.pitch = pitch;
                if let Some(k) = known {
                    // The sim's own ids and place stand; the rest is what the bot knew.
                    let (id, pos) = (w.player.entity_id, w.player.pos);
                    w.player = k.player;
                    w.player.entity_id = id;
                    w.player.pos = pos;
                    w.inventory.wear = k.wear;
                    w.kills = k.kills;
                    w.hits = k.hits;
                    w.hurt_from = k.hurt_from;
                    w.last_attack = k.last_attack;
                    w.attacks_sent = k.attacks_sent;
                    for (eid, e) in k.entities {
                        w.entities.entry(eid).or_insert(e);
                    }
                }
                tick_seed
            },
            between: |sim: &mut Sim, w: &World| {
                // The open dig, once: started its age back from the cut on the sim's clock.
                if let Some(d) = dig.take() {
                    let back = d.age + w.ticks.saturating_sub(world_ticks);
                    sim.survival.dig = Some(sim::survival::Dig {
                        pos: (d.pos[0], d.pos[1], d.pos[2]),
                        start: sim.ticks.saturating_sub(back),
                    });
                }
                // The skeletons in range and the gates on their shot, every 300 ticks: a case whose
                // bot was shot in the recording and is not here says why (#168's shielded bot).
                if w.ticks >= shooters_due && shooters.len() < SHOOTER_LINES {
                    shooters_due = w.ticks + 300;
                    let now = w.session.server_ticks;
                    shooters.extend(
                        sim.shooters_report()
                            .into_iter()
                            .map(|s| format!("{now:>6} mobs  {s}")),
                    );
                    // Where the mobs' first arrows ended (the sim keeps a few), once each.
                    let ends = &sim.survival.life.mob_arrow_ends;
                    shooters.extend(
                        ends.iter()
                            .skip(ends_told)
                            .map(|s| format!("{now:>6} mobs  by now: {s}")),
                    );
                    ends_told = ends.len();
                }
                let mut out = Vec::new();
                // Each mob to its recorded place of this tick, until it dies.
                for (id, track) in tracks {
                    let i = along.entry(*id).or_insert(0);
                    let from = *i;
                    while track.get(*i).is_some_and(|m| m.0 <= w.ticks) {
                        *i += 1;
                    }
                    if *i > from {
                        out.extend(sim.steer_mob(*id, track[*i - 1].1));
                    }
                }
                // Mobs that came into view after the cut, each at its tick.
                while let Some((_, id, name, pos)) = arrivals.next_if(|a| a.0 <= w.ticks) {
                    if let Some(kind) = data::EntityKind::from_name(name) {
                        out.extend(sim.spawn_late(*id, kind, *pos));
                    }
                }
                // A mob's blow the recording shows, as the health it cost.
                while let Some((_, lost, kind)) = blows.next_if(|b| b.0 <= w.ticks) {
                    if kind.as_str() == "arrow" {
                        continue;
                    }
                    out.extend(sim.replay_blow(*lost, kind));
                }
                while let Some((_, x, y, z, s)) = later.next_if(|l| l.0 <= w.ticks) {
                    out.extend(sim.setblock((*x, *y, *z), *s).unwrap_or_default());
                }
                out
            },
            done: || false,
        },
        |w, t| {
            ticks = t;
            observe(w.session.server_ticks, w, &plan);
            let c = plan.step(w);
            ledger.extend(plan.take_records().into_iter().map(line));
            ledger.extend(
                plan.events_since(notes_seen)
                    .iter()
                    .map(|e| format!("{:>6} note  {} ({})", e.tick, e.what, e.why)),
            );
            notes_seen = plan.event_count;
            let now = w.session.server_ticks;
            // Where the bot is, every minute, for the reader of a case that stops.
            if t % 1_200 == 0 {
                ledger.push(format!(
                    "{now:>6} at    {:?} task {} health {:?} air {:?}",
                    w.body.map(|b| b.pos),
                    plan.task.name(),
                    w.player.health,
                    w.player.air
                ));
            }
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
            // The plan's aim met (a portal aim: the portal lit) leaves the bot nothing to do:
            // standing there is the end of the job, not a stall (342-stairs-underground lit its
            // portal at 38,960 and was stopped for 24,000 idle ticks at 59,460).
            if outcome.is_none() && plan.met {
                outcome = Some(aim_met(now));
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
        } else if missed_stage_by(&m.expect, end + 20) {
            // The window ends a few ticks short of the tick itself: a bot that was still alive
            // and moving at it got no stage past the case's.
            Outcome::Stopped {
                at: end,
                why: format!("no stage past the case's by tick {end}"),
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
    // Ahead of the run's lines: a failing case's tail stays the bot's last tasks.
    shooters.extend(ledger);
    let ledger = shooters;
    Ran {
        outcome,
        ledger,
        ticks,
    }
}

/// The most lines of `Sim::shooters_report` a case's ledger keeps.
const SHOOTER_LINES: usize = 64;

/// A cap-made case (`Expect::stage_by`) has failed once its tick is reached with no stage above the
/// case's: the bot may be alive and moving, the wall is that it got nowhere.
fn missed_stage_by(e: &Expect, now: u64) -> bool {
    e.stage_by.is_some_and(|t| now >= t)
}

/// The outcome of a run whose plan met its aim: past the stop, whatever the idle clock reads.
fn aim_met(now: u64) -> Outcome {
    Outcome::Passed {
        at: now,
        why: "the plan's aim is met".to_owned(),
    }
}

/// The bot got past a stall case's stop: `pass_ticks` beyond it, and its last progress came more
/// than `IDLE_SLACK` after it, so whatever stillness follows is not the recorded stall begun a
/// little late: the window's slack (`IDLE_SLACK`, for #218) must not stop a bot for a stillness
/// that begins long after the stop. (It is not what stopped 342-stairs-underground: the progress
/// watcher last counted that bot at 35,460, inside the slack, though it cast and lit its portal
/// after; `aim_met` passes it.) A cap-made case (`stage_by`) passes by its stage only.
fn moved_on(e: &Expect, now: u64, idle: u64) -> bool {
    e.stage_by.is_none()
        && now >= e.stop_tick + e.pass_ticks
        && now.saturating_sub(idle) > e.stop_tick + IDLE_SLACK
}

/// The judge, a tick: past the case's stage passes; dead or idle `idle_limit` stops.
fn judge(
    m: &Meta,
    w: &World,
    progress: &crate::progress::Progress,
    now: u64,
    task: &str,
) -> Option<Outcome> {
    // Above the stage at the stop when the bot advanced after the cut, else the cut's.
    let above = |s: world::Stage| {
        m.expect
            .stop_stage
            .as_deref()
            .or(m.start.stage.as_deref())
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
    if missed_stage_by(&m.expect, now) {
        return Some(Outcome::Stopped {
            at: now,
            why: format!("no stage past the case's by tick {now}"),
            task: task.to_owned(),
        });
    }
    let idle = progress.idle(now);
    if moved_on(&m.expect, now, idle) {
        return Some(Outcome::Passed {
            at: now,
            why: format!(
                "alive and moving {} ticks past the stop",
                m.expect.pass_ticks
            ),
        });
    }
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

#[cfg(test)]
mod stage_by_tests {
    use super::*;

    fn expect(stage_by: Option<u64>) -> Expect {
        Expect {
            issue: None,
            signature: String::new(),
            stop_tick: 267_460,
            idle_limit: 20_540,
            pass_ticks: PASS_TICKS,
            stop_stage: None,
            stage_by,
            status: Status::Fails,
        }
    }

    /// A cap-made case (#167: no stage past gear by 288,000, the bot alive and moving) stops
    /// at its tick and not before; a case with no `stage_by` never does.
    #[test]
    fn a_case_with_a_stage_by_stops_at_that_tick_only() {
        let e = expect(Some(288_000));
        assert!(!missed_stage_by(&e, 287_999));
        assert!(missed_stage_by(&e, 288_000));
        assert!(!missed_stage_by(&expect(None), 999_999));
    }

    /// A stall begun within `IDLE_SLACK` of the stop is the recorded one and runs on to its idle
    /// limit (#218: 1,900 ticks late); progress made later than that, seen `pass_ticks` past the
    /// stop, is a bot that moved on; a cap-made case never passes this way.
    #[test]
    fn progress_well_past_the_stop_passes_and_a_late_start_of_the_same_stall_does_not() {
        let stall = Expect {
            stop_tick: 32_860,
            idle_limit: 24_000,
            stage_by: None,
            ..expect(None)
        };
        // Still working 6,000 past the stop.
        assert!(moved_on(&stall, 38_860, 40));
        // Idle since the portal was lit at 39,010: passed, whenever it is asked.
        assert!(moved_on(&stall, 59_460, 20_450));
        // Not yet pass_ticks past the stop.
        assert!(!moved_on(&stall, 38_859, 0));
        // The recorded stall, begun 1,900 late: it must fill its idle limit and stop.
        assert!(!moved_on(&stall, 38_860, 38_860 - 34_760));
        assert!(!moved_on(&stall, 58_760, 24_000));
        // A cap-made case passes by its stage only.
        let cap = Expect {
            stop_tick: 32_860,
            ..expect(Some(72_000))
        };
        assert!(!moved_on(&cap, 38_860, 40));
    }

    /// A plan that met its aim (the portal lit under a portal aim) has passed, not stalled.
    #[test]
    fn a_met_aim_is_a_pass() {
        let o = aim_met(39_010);
        assert!(o.passed());
        assert_eq!(
            o,
            Outcome::Passed {
                at: 39_010,
                why: "the plan's aim is met".to_owned()
            }
        );
    }

    /// `stage_by` survives the case's TOML, and an older case without it reads as none.
    #[test]
    fn stage_by_round_trips_and_defaults_to_none() {
        let text = toml::to_string(&expect(Some(288_000))).unwrap();
        assert_eq!(
            toml::from_str::<Expect>(&text).unwrap().stage_by,
            Some(288_000)
        );
        let old = toml::to_string(&expect(None)).unwrap();
        assert!(!old.contains("stage_by"));
        assert_eq!(toml::from_str::<Expect>(&old).unwrap().stage_by, None);
    }
}

#[cfg(test)]
mod known_tests {
    use super::*;

    /// `bot.rsw` as it was before the hits were kept.
    #[derive(Serialize)]
    struct OldKnown {
        entities: BTreeMap<i32, world::Entity>,
        wear: BTreeMap<i16, protocol::slot::Wear>,
        player: world::Player,
        kills: u64,
    }

    /// The hits on the bot before the cut, its hurt flash and its last attack go into `bot.rsw`
    /// and come back; a `bot.rsw` written before they were kept reads with none.
    #[test]
    fn the_hits_before_the_cut_are_kept_and_an_older_file_reads_without_them() {
        let dir = std::env::temp_dir().join(format!("rs-case-known-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let arrow = world::Hit {
            at_tick: 16_700,
            damage_type: "arrow".to_owned(),
            cause: Some(data::EntityKind::Skeleton),
            direct: Some(data::EntityKind::Arrow),
        };
        let k = Known {
            entities: BTreeMap::new(),
            wear: BTreeMap::new(),
            player: world::Player::default(),
            kills: 3,
            hits: vec![arrow.clone()],
            hurt_from: Some((16_700, -268.8)),
            last_attack: Some((16_740, 10_143)),
            attacks_sent: 25,
        };
        let new = dir.join("new.rsw");
        results::write(&new, &k).unwrap();
        let back: Known = results::read(&new).unwrap();
        assert_eq!(back.hits, vec![arrow]);
        assert_eq!(back.hurt_from.map(|h| h.0), Some(16_700));
        assert_eq!(back.last_attack, Some((16_740, 10_143)));
        assert_eq!(back.attacks_sent, 25);

        let old = dir.join("old.rsw");
        let o = OldKnown {
            entities: BTreeMap::new(),
            wear: BTreeMap::new(),
            player: world::Player::default(),
            kills: 3,
        };
        results::write(&old, &o).unwrap();
        let back: Known = results::read(&old).unwrap();
        assert_eq!(back.kills, 3);
        assert!(back.hits.is_empty());
        assert_eq!(back.hurt_from, None);
        assert_eq!(back.last_attack, None);
        std::fs::remove_dir_all(&dir).ok();
    }
}
