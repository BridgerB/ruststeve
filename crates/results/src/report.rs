//! The race report (the stage gym, 2026-12-18): each leg of the ladder a race played, as tries and
//! passes, on every world and on the fresh ones, with the leg's median ticks and what stopped the
//! bots that stopped in it. It is folded from the batches and the triage the publish job already
//! has; it reads no recording. Written as `report-<id>.toml` and as a table in the summary, so a
//! reader does not recount a race by hand.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use world::Stage;

use crate::Batch;
use crate::triage::{LaneStart, TriageFile};

/// The format of `report-<id>.toml`.
pub const FORMAT: u32 = 1;

/// The causes listed for a leg: the summary's "three bots to read".
const CAUSES: usize = 3;

/// One cause that stopped bots in a leg, with a bot to read.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cause {
    pub title: String,
    pub bots: u64,
    /// An example: its bot, seed, the snapshot from before its wall and its case, as the triage
    /// names them (empty when the triage had none).
    pub bot: String,
    pub seed: String,
    pub snapshot: String,
    pub case: String,
}

/// One leg: from a stage to the next.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Leg {
    pub from: String,
    pub to: String,
    /// Bots that began the leg, and those that finished it.
    pub tries: u64,
    pub passed: u64,
    /// The same on `fresh-<n>` seeds only.
    pub fresh_tries: u64,
    pub fresh_passed: u64,
    /// The median server ticks the passing bots spent in the leg; absent when none passed or the
    /// rows carry no stage ticks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub median_ticks: Option<u64>,
    /// Most bots first, `CAUSES` at most.
    #[serde(default)]
    pub cause: Vec<Cause>,
}

/// `report-<id>.toml`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReportFile {
    pub format: u32,
    pub run: String,
    pub commit: String,
    pub start: String,
    /// The stage the race began at: the highest stage the bots held at their first tick.
    pub from: String,
    pub runs: u64,
    pub wins: u64,
    pub leg: Vec<Leg>,
}

/// The stage a run began at: the highest stage it held at its first recorded stage tick.
fn began(ticks: &[(Stage, u64)]) -> Option<(Stage, u64)> {
    let first = ticks.iter().map(|(_, t)| *t).min()?;
    ticks
        .iter()
        .filter(|(_, t)| *t == first)
        .map(|(s, _)| *s)
        .max()
        .map(|s| (s, first))
}

fn median(mut v: Vec<u64>) -> Option<u64> {
    v.sort_unstable();
    v.get(v.len() / 2).copied()
}

/// The report of a race, from its batches, its lanes' seeds and its triage.
pub fn report(
    batches: &[Batch],
    lanes: &BTreeMap<u32, LaneStart>,
    triage: &TriageFile,
) -> ReportFile {
    let rows: Vec<(&crate::Row, bool)> = batches
        .iter()
        .flat_map(|b| {
            let fresh = lanes
                .get(&b.lane)
                .is_some_and(|l| crate::config::fresh_value(&l.seed).is_some());
            b.rows
                .iter()
                .filter(|r| r.ending.counted())
                .map(move |r| (r, fresh))
        })
        .collect();
    // The race began where its lowest-starting bot began; a row with no stage ticks says nothing.
    let from = rows
        .iter()
        .filter_map(|(r, _)| began(&r.stage_ticks).map(|(s, _)| s))
        .min()
        .unwrap_or(Stage::ALL[0]);
    let leg = Stage::ALL
        .windows(2)
        .filter(|w| w[0] >= from)
        .filter_map(|w| {
            let (a, b) = (w[0], w[1]);
            let tried: Vec<&(&crate::Row, bool)> = rows
                .iter()
                .filter(|(r, _)| r.stage_reached.is_some_and(|s| s >= a))
                .collect();
            if tried.is_empty() {
                return None;
            }
            let passed = |r: &crate::Row| r.stage_reached.is_some_and(|s| s >= b);
            let tick = |r: &crate::Row, s: Stage| {
                r.stage_ticks.iter().find(|(x, _)| *x == s).map(|(_, t)| *t)
            };
            let spent: Vec<u64> = tried
                .iter()
                .filter_map(|(r, _)| {
                    let end = tick(r, b)?;
                    let begin = tick(r, a).or(began(&r.stage_ticks).map(|(_, t)| t))?;
                    end.checked_sub(begin)
                })
                .collect();
            let mut cause: Vec<Cause> = triage
                .signature
                .iter()
                .filter_map(|s| {
                    let here: Vec<_> = s.cases.iter().filter(|c| c.reached == a.name()).collect();
                    let first = here.first()?;
                    Some(Cause {
                        title: s.title.clone(),
                        bots: here.len() as u64,
                        bot: first.bot.clone(),
                        seed: first.seed.clone(),
                        snapshot: first.snapshot.clone(),
                        case: first.case.clone(),
                    })
                })
                .collect();
            cause.sort_by(|x, y| y.bots.cmp(&x.bots).then(x.title.cmp(&y.title)));
            cause.truncate(CAUSES);
            Some(Leg {
                from: a.name().to_owned(),
                to: b.name().to_owned(),
                tries: tried.len() as u64,
                passed: tried.iter().filter(|(r, _)| passed(r)).count() as u64,
                fresh_tries: tried.iter().filter(|(_, f)| *f).count() as u64,
                fresh_passed: tried.iter().filter(|(r, f)| *f && passed(r)).count() as u64,
                median_ticks: median(spent),
                cause,
            })
        })
        .collect();
    ReportFile {
        format: FORMAT,
        run: triage.run.clone(),
        commit: triage.commit.clone(),
        start: triage.start.clone(),
        from: from.name().to_owned(),
        runs: triage.runs,
        wins: triage.wins,
        leg,
    }
}

/// The report as a markdown table for the race summary.
pub fn render(r: &ReportFile) -> String {
    let mut out = format!(
        "\n### report (`report-{}.toml`): each leg from `{}`, {} runs\n\n| leg | passed | fresh seeds | median ticks | what stopped the rest (bots; a bot to read) |\n|---|---|---|---|---|\n",
        r.run, r.from, r.runs
    );
    for l in &r.leg {
        let causes = l
            .cause
            .iter()
            .map(|c| format!("{} ({}; {} on {})", c.title, c.bots, c.bot, c.seed))
            .collect::<Vec<_>>()
            .join("; ");
        out.push_str(&format!(
            "| {} > {} | {}/{} | {}/{} | {} | {} |\n",
            l.from,
            l.to,
            l.passed,
            l.tries,
            l.fresh_passed,
            l.fresh_tries,
            l.median_ticks.map_or("-".to_owned(), |t| t.to_string()),
            if causes.is_empty() { "-" } else { &causes },
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::triage::triage;
    use crate::{Ending, Row, Source};
    use std::path::Path;

    fn row(bot: &str, reached: Stage, ticks: &[(Stage, u64)]) -> Row {
        Row {
            bot: bot.to_owned(),
            stage_reached: Some(reached),
            ending: Ending::Cap,
            signature: Default::default(),
            server_ticks: 100,
            wall_ms: 0,
            case: None,
            recording: None,
            aim: None,
            pearls: None,
            eyes: None,
            end: None,
            stage_ticks: ticks.to_vec(),
            aim_tick: None,
        }
    }

    #[test]
    fn legs_start_where_the_race_began_and_count_fresh_seeds_apart() {
        let batch = |lane: u32, rows: Vec<Row>| Batch {
            format_version: crate::FORMAT_VERSION,
            run: "9".to_owned(),
            commit: "abc".to_owned(),
            lane,
            start: "snapshot".to_owned(),
            source: Source::Real,
            config_hash: String::new(),
            bots: rows.len() as u32,
            server: String::new(),
            server_tick_rate: 20.0,
            rows,
            coverage: Default::default(),
        };
        let n = Stage::Nether;
        let batches = vec![
            batch(
                0,
                vec![
                    row(
                        "a",
                        Stage::Spawner,
                        &[(n, 20), (Stage::Fortress, 520), (Stage::Spawner, 900)],
                    ),
                    row("b", n, &[(n, 20)]),
                ],
            ),
            batch(
                1,
                vec![row(
                    "c",
                    Stage::Fortress,
                    &[(n, 40), (Stage::Fortress, 1040)],
                )],
            ),
        ];
        let lanes: BTreeMap<u32, LaneStart> = [
            (
                0,
                LaneStart {
                    seed: "cold".to_owned(),
                    snapshot: String::new(),
                },
            ),
            (
                1,
                LaneStart {
                    seed: "fresh-12".to_owned(),
                    snapshot: String::new(),
                },
            ),
        ]
        .into();
        let with: Vec<(Batch, &Path)> = batches
            .iter()
            .cloned()
            .map(|b| (b, Path::new(".")))
            .collect();
        let t = triage("9", &with, &lanes, &[]);
        let r = report(&batches, &lanes, &t);
        assert_eq!(r.from, "nether");
        let first = &r.leg[0];
        assert_eq!(
            (first.from.as_str(), first.to.as_str()),
            ("nether", "fortress")
        );
        assert_eq!((first.tries, first.passed), (3, 2));
        assert_eq!((first.fresh_tries, first.fresh_passed), (1, 1));
        // 500 and 1000 ticks: the upper median.
        assert_eq!(first.median_ticks, Some(1000));
        assert_eq!(first.cause.iter().map(|c| c.bots).sum::<u64>(), 1);
        let second = &r.leg[1];
        assert_eq!((second.tries, second.passed), (2, 1));
        // No leg nobody began.
        assert_eq!(r.leg.len(), 3);
        assert!(render(&r).contains("| nether > fortress | 2/3 | 1/1 | 1000 |"));
    }
}
