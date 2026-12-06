//! The road (brain/ruststeve/design/tracker.md): each run cut into the legs it entered, and the
//! funnel those legs fold into. Pure: `ingest` writes the legs as `leg_try` rows and `query road`
//! folds the rows read back; steve's Road page folds the same rows the same way.

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;
use world::Stage;

/// One leg a run entered: the climb from the stage before `stage` to `stage`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Leg {
    pub stage: Stage,
    /// The stage before on the ladder; `None` for the first (in_world, from spawn).
    pub prev: Option<Stage>,
    pub reached: bool,
    /// The session tick the stage was first reached (`Row::stage_ticks`), when known.
    pub tick: Option<u64>,
    /// `tick` minus the stage before's tick, when both are known.
    pub leg_ticks: Option<u64>,
}

/// A snapshot's kit lands up to this many ticks after its first stage tick: of the snapshot runs
/// whose held ladder read only in_world at the first tick (Dec 5 export), 44 had the rest a
/// second later. From spawn a log takes at least 60 ticks (hardness 2, 1.5 s a point by hand).
pub const SETTLE_TICKS: u64 = 20;

/// The stage a run started from: `Some(None)` from spawn, `Some(Some(s))` from a snapshot that
/// held `s`, `None` when it cannot be told (a non-spawn start with no stage ticks and no snapshot
/// name). A snapshot's held ladder is every stage reached within `SETTLE_TICKS` of the run's
/// first stage tick; its top is the start (results::stage_tick_lines calls these "held at the
/// start"). A run named `spawn` that held in_world and more at its first tick began from a played
/// world (a snapshot restored into the server's, as 2,698 runs of 318 races before the snapshot
/// start did), so it counts from that stage, never from spawn.
pub fn from_stage(start: &str, ticks: &[(Stage, u64)], snapshot: &str) -> Option<Option<Stage>> {
    let first = ticks.iter().map(|t| t.1).min();
    let settled = |t: &&(Stage, u64)| first.is_some_and(|f| t.1 <= f + SETTLE_TICKS);
    let held = ticks.iter().filter(settled).map(|t| t.0).max();
    // `fresh` is spawn with each bot walked to a spot of its own: nothing given (config/starts.toml).
    if start == "spawn" || start == "fresh" {
        let played = ticks.iter().filter(settled).any(|t| t.0 == Stage::InWorld)
            && held.is_some_and(|s| s > Stage::InWorld);
        return Some(if played { held } else { None });
    }
    if let Some(s) = held {
        return Some(Some(s));
    }
    // `<tag>/snapshot-<stage>-<run>-...`: the stage is the first word after "snapshot-".
    let name = snapshot.rsplit('/').next().unwrap_or(snapshot);
    let name = name.strip_prefix("dev-").unwrap_or(name);
    name.strip_prefix("snapshot-")
        .and_then(|r| r.split('-').next())
        .and_then(Stage::from_name)
        .map(Some)
}

/// The legs a run entered, in ladder order. A run enters the leg to `s` when it holds the stage
/// before `s` (at its start, or by reaching it); the last leg it entered is the one it stopped on,
/// unless it reached the top.
pub fn legs(from: Option<Stage>, reached: Option<Stage>, ticks: &[(Stage, u64)]) -> Vec<Leg> {
    let tick_of = |s: Stage| ticks.iter().find(|t| t.0 == s).map(|t| t.1);
    let holds = |s: Stage| from.is_some_and(|f| s <= f) || reached.is_some_and(|r| s <= r);
    let mut out = Vec::new();
    let mut prev: Option<Stage> = None;
    for s in Stage::ALL {
        let p = prev;
        prev = Some(s);
        if from.is_some_and(|f| s <= f) {
            continue;
        }
        if p.is_some_and(|p| !holds(p)) {
            break;
        }
        let got = holds(s);
        let tick = if got { tick_of(s) } else { None };
        let leg_ticks = match (tick, p.and_then(tick_of)) {
            (Some(t), Some(q)) if t >= q => Some(t - q),
            _ => None,
        };
        out.push(Leg {
            stage: s,
            prev: p,
            reached: got,
            tick,
            leg_ticks,
        });
        if !got {
            break;
        }
    }
    out
}

/// A `leg_try` row as read back for the road.
#[derive(Clone, Debug, Deserialize)]
pub struct LegRow {
    pub race_run: String,
    pub bot: String,
    #[serde(default)]
    pub seed: String,
    pub stage: String,
    pub from_rank: i64,
    pub reached: i64,
    #[serde(default)]
    pub tick: Option<u64>,
    #[serde(default)]
    pub leg_ticks: Option<u64>,
    pub ending: String,
    #[serde(default)]
    pub killer: String,
    #[serde(default)]
    pub doing: String,
}

impl LegRow {
    fn spawn_start(&self) -> bool {
        self.from_rank < 0
    }

    /// A stop's short name: the ending, and the killer for a death or the task otherwise.
    fn stop(&self) -> String {
        let what = if self.ending == "death" {
            self.killer
                .rsplit(' ')
                .next()
                .unwrap_or(&self.killer)
                .to_owned()
        } else {
            self.doing.split(':').next().unwrap_or("").trim().to_owned()
        };
        if what.is_empty() {
            self.ending.clone()
        } else {
            format!("{} {what}", self.ending)
        }
    }
}

/// One stage's row of the funnel.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StageRow {
    /// Runs from spawn that reached it, of all runs from spawn.
    pub spawn_k: u64,
    pub spawn_n: u64,
    /// Runs that entered the leg, and those that reached the stage.
    pub entered: u64,
    pub reached: u64,
    /// Legs reached on the same tick as the stage before (`leg_ticks` 0): the ladder's rungs that
    /// one item or one step meets together (gear, ready and the iron kit often are). They count in
    /// conversion, never in the leg's times, which they would pull to 0:00.
    pub same_tick: u64,
    /// p25, median, p75 of the leg's ticks that took time, and the fastest.
    pub leg: Option<[u64; 3]>,
    pub leg_fastest: Option<u64>,
    /// Median and fastest tick from spawn (runs from spawn only).
    pub cum_median: Option<u64>,
    pub cum_fastest: Option<u64>,
    /// Stops on this leg by short name, most first.
    pub stops: Vec<(String, u64)>,
}

/// A stage being folded: its row, its leg ticks, its ticks from spawn and its stops by name.
type Acc = (StageRow, Vec<u64>, Vec<u64>, BTreeMap<String, u64>);

/// The funnel: a row per stage some run entered, in ladder order.
pub fn road(rows: &[LegRow]) -> Vec<(Stage, StageRow)> {
    let spawn_n = rows
        .iter()
        .filter(|r| r.spawn_start())
        .map(|r| (&r.race_run, &r.bot))
        .collect::<BTreeSet<_>>()
        .len() as u64;
    let mut by: BTreeMap<Stage, Acc> = BTreeMap::new();
    for r in rows {
        let Some(stage) = Stage::from_name(&r.stage) else {
            continue;
        };
        let e = by.entry(stage).or_default();
        e.0.entered += 1;
        if r.reached == 1 {
            e.0.reached += 1;
            if r.spawn_start() {
                e.0.spawn_k += 1;
                e.2.extend(r.tick);
            }
            match r.leg_ticks {
                Some(0) => e.0.same_tick += 1,
                t => e.1.extend(t),
            }
        } else {
            *e.3.entry(r.stop()).or_default() += 1;
        }
    }
    by.into_iter()
        .map(|(stage, (mut row, mut leg, mut cum, stops))| {
            leg.sort_unstable();
            cum.sort_unstable();
            row.spawn_n = spawn_n;
            row.leg = results::quartiles(&leg);
            row.leg_fastest = leg.first().copied();
            row.cum_median = results::quartiles(&cum).map(|q| q[1]);
            row.cum_fastest = cum.first().copied();
            let mut stops: Vec<(String, u64)> = stops.into_iter().collect();
            stops.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
            row.stops = stops;
            (stage, row)
        })
        .collect()
}

/// Game time: ticks as m:ss (20 ticks a second).
pub fn mmss(ticks: u64) -> String {
    let s = ticks / 20;
    format!("{}:{:02}", s / 60, s % 60)
}

fn pct(k: u64, n: u64) -> String {
    if n == 0 {
        "-".to_owned()
    } else {
        format!("{:.0}%", 100.0 * k as f64 / n as f64)
    }
}

fn ticks_cell(t: Option<u64>) -> String {
    t.map_or("-".to_owned(), |t| format!("{t} ({})", mmss(t)))
}

/// The furthest stage each seed's runs from spawn reached, with the run that first did (lowest
/// race run id).
pub fn frontier(rows: &[LegRow]) -> BTreeMap<String, (Stage, String, String)> {
    let mut out: BTreeMap<String, (Stage, String, String)> = BTreeMap::new();
    for r in rows.iter().filter(|r| r.spawn_start() && r.reached == 1) {
        let Some(s) = Stage::from_name(&r.stage) else {
            continue;
        };
        let better = match out.get(&r.seed) {
            None => true,
            Some((b, run, _)) => s > *b || (s == *b && r.race_run < *run),
        };
        if better {
            out.insert(r.seed.clone(), (s, r.race_run.clone(), r.bot.clone()));
        }
    }
    out
}

/// The wall: the leg below 50% conversion with the most stops.
pub fn wall(road: &[(Stage, StageRow)]) -> Option<(Stage, u64)> {
    road.iter()
        .filter(|(_, r)| r.entered > 0 && 2 * r.reached < r.entered)
        .map(|(s, r)| (*s, r.entered - r.reached))
        .max_by_key(|(s, stops)| (*stops, std::cmp::Reverse(*s)))
}

/// The road as text lines, about 40: the header, then a row per stage.
pub fn road_lines(rows: &[LegRow], title: &str) -> Vec<String> {
    let road = road(rows);
    let runs = rows
        .iter()
        .map(|r| (&r.race_run, &r.bot))
        .collect::<BTreeSet<_>>()
        .len();
    let spawn_n = road.first().map_or(0, |r| r.1.spawn_n);
    let mut out = vec![format!("road: {runs} runs ({spawn_n} from spawn), {title}")];
    for (seed, (s, run, bot)) in frontier(rows) {
        out.push(format!("frontier {seed}: {} (race-{run} {bot})", s.name()));
    }
    if let Some((s, n)) = wall(&road) {
        out.push(format!("wall: the leg to {} ({n} stops)", s.name()));
    }
    out.push(
        "| stage | from spawn | leg | leg median | p25-p75 | leg fastest | from spawn median | fastest | top stop | same tick |"
            .to_owned(),
    );
    out.push("|---|---|---|---|---|---|---|---|---|---|".to_owned());
    for (s, r) in &road {
        let top = r
            .stops
            .first()
            .map_or("-".to_owned(), |(n, k)| format!("{n} x{k}"));
        let (median, spread) = match r.leg {
            Some([p25, m, p75]) => (ticks_cell(Some(m)), format!("{p25}-{p75}")),
            None => ("-".to_owned(), "-".to_owned()),
        };
        out.push(format!(
            "| {} | {}/{} | {}/{} {} | {median} | {spread} | {} | {} | {} | {top} | {} |",
            s.name(),
            r.spawn_k,
            r.spawn_n,
            r.reached,
            r.entered,
            pct(r.reached, r.entered),
            ticks_cell(r.leg_fastest),
            ticks_cell(r.cum_median),
            ticks_cell(r.cum_fastest),
            r.same_tick,
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(run: &str, stage: Stage, from: i64, reached: bool, tick: Option<u64>) -> LegRow {
        LegRow {
            race_run: "r".to_owned(),
            bot: run.to_owned(),
            seed: "s".to_owned(),
            stage: stage.name().to_owned(),
            from_rank: from,
            reached: i64::from(reached),
            tick,
            leg_ticks: None,
            ending: "cap".to_owned(),
            killer: String::new(),
            doing: "iron search: x".to_owned(),
        }
    }

    #[test]
    fn a_run_from_spawn_enters_each_leg_up_to_the_one_it_stopped_on() {
        let ticks = [
            (Stage::InWorld, 20),
            (Stage::Log, 540),
            (Stage::Table, 2060),
        ];
        let l = legs(None, Some(Stage::Table), &ticks);
        let stages: Vec<Stage> = l.iter().map(|l| l.stage).collect();
        assert_eq!(
            stages,
            [
                Stage::InWorld,
                Stage::Log,
                Stage::Table,
                Stage::StonePickaxe
            ]
        );
        assert_eq!(l[0].prev, None);
        assert_eq!(l[0].leg_ticks, None, "no stage before in_world");
        assert_eq!((l[1].tick, l[1].leg_ticks), (Some(540), Some(520)));
        assert_eq!((l[2].tick, l[2].leg_ticks), (Some(2060), Some(1520)));
        assert!(!l[3].reached, "it stopped on the leg to stone_pickaxe");
        assert_eq!((l[3].tick, l[3].leg_ticks), (None, None));
    }

    #[test]
    fn a_snapshot_start_counts_only_the_legs_after_its_stage() {
        // An iron_kit snapshot: its ladder is held at the first tick.
        let ticks = [
            (Stage::InWorld, 20),
            (Stage::Log, 20),
            (Stage::Gear, 20),
            (Stage::IronKit, 20),
            (Stage::Nether, 9000),
        ];
        assert_eq!(
            from_stage("snapshot", &ticks, ""),
            Some(Some(Stage::IronKit))
        );
        let l = legs(Some(Stage::IronKit), Some(Stage::Nether), &ticks);
        let stages: Vec<Stage> = l.iter().map(|l| l.stage).collect();
        assert_eq!(stages, [Stage::Nether, Stage::Fortress]);
        assert_eq!(l[0].leg_ticks, Some(8980), "from the held tick");
        assert!(l[1].reached.eq(&false));
        // With no ticks, the snapshot's name says its stage; a stuck snapshot says none.
        assert_eq!(
            from_stage(
                "snapshot",
                &[],
                "race-1/snapshot-iron_kit-1-race-1-lane-0.tar.zst"
            ),
            Some(Some(Stage::IronKit))
        );
        assert_eq!(
            from_stage(
                "snapshot",
                &[],
                "race-1/snapshot-stuck-rs-l02-b03-1.tar.zst"
            ),
            None
        );
        // Named spawn but holding the kit at its first tick: a played world (ingest 3).
        assert_eq!(from_stage("spawn", &ticks, ""), Some(Some(Stage::IronKit)));
        assert_eq!(from_stage("spawn", &[(Stage::InWorld, 20)], ""), Some(None));
    }

    #[test]
    fn a_run_named_spawn_that_held_a_ladder_at_its_first_tick_is_a_snapshot_start() {
        // Race 45758211666: start spawn, every stage to the nether at tick 20 (a played world).
        let ticks = [
            (Stage::InWorld, 20),
            (Stage::Log, 20),
            (Stage::IronKit, 20),
            (Stage::Nether, 20),
        ];
        assert_eq!(from_stage("spawn", &ticks, ""), Some(Some(Stage::Nether)));
        // A real spawn: in_world alone at the first tick.
        let real = [(Stage::InWorld, 20), (Stage::Log, 400)];
        assert_eq!(from_stage("spawn", &real, ""), Some(None));
        // A spawn row whose ledger lost in_world is never taken for a snapshot.
        assert_eq!(from_stage("spawn", &[(Stage::Log, 400)], ""), Some(None));
        // A snapshot's kit a second after its first tick is still held at the start.
        let late = [
            (Stage::InWorld, 20),
            (Stage::Gear, 40),
            (Stage::Nether, 900),
        ];
        assert_eq!(from_stage("snapshot", &late, ""), Some(Some(Stage::Gear)));
        assert_eq!(
            from_stage("snapshot", &[(Stage::InWorld, 20), (Stage::Log, 41)], ""),
            Some(Some(Stage::InWorld))
        );
    }

    #[test]
    fn a_leg_reached_on_the_same_tick_counts_in_conversion_not_in_its_times() {
        let mut rows = vec![
            row("a", Stage::IronKit, 4, true, Some(9000)),
            row("b", Stage::IronKit, 4, true, Some(9500)),
            row("c", Stage::IronKit, 4, false, None),
        ];
        rows[0].leg_ticks = Some(0);
        rows[1].leg_ticks = Some(600);
        let r = road(&rows);
        let kit = &r[0].1;
        assert_eq!((kit.reached, kit.entered, kit.same_tick), (2, 3, 1));
        assert_eq!(
            kit.leg,
            Some([600, 600, 600]),
            "the same-tick leg is not a 0:00"
        );
        assert_eq!(kit.leg_fastest, Some(600));
    }

    #[test]
    fn a_run_that_never_got_in_stops_on_the_first_leg() {
        let l = legs(None, None, &[]);
        assert_eq!(l.len(), 1);
        assert_eq!((l[0].stage, l[0].reached), (Stage::InWorld, false));
    }

    #[test]
    fn the_funnel_counts_conversion_cap_stops_and_spawn_only_times() {
        let rows = vec![
            // a: spawn, reached log at 540, stopped (cap) on the leg to table.
            row("a", Stage::InWorld, -1, true, Some(20)),
            row("a", Stage::Log, -1, true, Some(540)),
            row("a", Stage::Table, -1, false, None),
            // b: spawn, stopped on the leg to log.
            row("b", Stage::InWorld, -1, true, Some(20)),
            row("b", Stage::Log, -1, false, None),
            // c: a log snapshot (rank 1): enters only the leg to table, and reaches it.
            row("c", Stage::Table, 1, true, Some(3000)),
        ];
        let road = road(&rows);
        let get = |s: Stage| road.iter().find(|r| r.0 == s).unwrap().1.clone();
        let log = get(Stage::Log);
        assert_eq!((log.spawn_k, log.spawn_n), (1, 2));
        assert_eq!((log.reached, log.entered), (1, 2));
        assert_eq!(log.stops, vec![("cap iron search".to_owned(), 1)]);
        let table = get(Stage::Table);
        // The snapshot run counts in the leg, never from spawn.
        assert_eq!((table.spawn_k, table.spawn_n), (0, 2));
        assert_eq!((table.reached, table.entered), (1, 2));
        assert_eq!(
            table.cum_median, None,
            "a snapshot's ticks are not from spawn"
        );
        assert_eq!(get(Stage::InWorld).cum_median, Some(20));
        assert_eq!(wall(&road), None, "no leg under half");
        let lines = road_lines(&rows, "test");
        assert!(
            lines[0].starts_with("road: 3 runs (2 from spawn)"),
            "{lines:?}"
        );
        assert!(
            lines
                .iter()
                .any(|l| l.starts_with("| log | 1/2 | 1/2 50% |")),
            "{lines:?}"
        );
    }

    #[test]
    fn the_wall_is_the_leakiest_leg_under_half() {
        let rows: Vec<LegRow> = (0..4)
            .flat_map(|i| {
                let b = format!("b{i}");
                vec![
                    row(&b, Stage::InWorld, -1, true, Some(20)),
                    row(&b, Stage::Log, -1, i == 0, None),
                ]
            })
            .collect();
        assert_eq!(wall(&road(&rows)), Some((Stage::Log, 3)));
        assert_eq!(mmss(2060), "1:43");
    }
}
