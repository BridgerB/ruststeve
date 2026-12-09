//! Phase B's triage (brain/ruststeve/design/triage.md): every bot that stopped short of the win
//! gets a signature (the stage it was working toward, how it ended, and a reason from closed
//! sets: a game death key or a planner task name, never free text, cells or ids). A race's
//! signatures go into `triage-<id>.toml` with each one's bots, seeds and the snapshot from before
//! the wall; ingest stores the same signature on every run, and hal keeps one GitHub issue per
//! signature from them.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use world::Stage;

use crate::{Batch, Ending, Ledger, Row, TaskRecord};

/// The triage file's format; grown by accretion.
pub const FORMAT: u32 = 1;

/// Words kept of a reason: a death key and its mob ("death.attack.arrow skeleton") or a task
/// name ("walk-to-log") are one or two; three leaves room and stops a stray sentence.
const REASON_WORDS: usize = 3;

/// One stop's signature.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Signature {
    /// The stage it was working toward: the one after the stage it reached.
    pub toward: String,
    /// `Ending::name`: death, cap, no-progress, kicked, lost, error.
    pub ending: String,
    /// A death's key and killer as the server names them, else the task running at the end.
    pub reason: String,
}

impl Signature {
    /// The key a store groups by and an issue is found by.
    pub fn key(&self) -> String {
        format!("{}|{}|{}", self.toward, self.ending, self.reason)
    }

    /// A signature back from its key; `None` when the key has fewer than three parts.
    pub fn from_key(key: &str) -> Option<Self> {
        let mut parts = key.splitn(3, '|');
        Some(Self {
            toward: parts.next()?.to_owned(),
            ending: parts.next()?.to_owned(),
            reason: parts.next()?.to_owned(),
        })
    }

    /// The issue title: "Bot stops at <stage>: <reason>".
    pub fn title(&self) -> String {
        let what = match self.ending.as_str() {
            "death" => death_words(&self.reason),
            "no-progress" => format!("no progress in {}", self.reason),
            "cap" => format!("the cap in {}", self.reason),
            other => format!("{other} in {}", self.reason),
        };
        format!("Bot stops at {}: {what}", self.toward)
    }
}

/// A death key and killer in words: "death.attack.arrow skeleton" is "killed by skeleton (arrow)",
/// "death.attack.mob zombie" is "killed by zombie", "death.attack.drown" is "drowned". The race
/// of Dec 6 (47626280828) read "killed by drown" and "killed by mob zombie" before this.
fn death_words(reason: &str) -> String {
    let rest = reason
        .strip_prefix("death.attack.")
        .or_else(|| reason.strip_prefix("death."))
        .unwrap_or(reason);
    let (kind, killer) = rest.split_once(' ').unwrap_or((rest, ""));
    // "explosion.player" is the server's key for an explosion that credits a player kill.
    let kind = kind.strip_suffix(".player").unwrap_or(kind);
    if !killer.is_empty() {
        return match kind {
            "mob" | "player" | "" => format!("killed by {killer}"),
            _ => format!("killed by {killer} ({kind})"),
        };
    }
    match kind {
        "drown" => "drowned".to_owned(),
        "fall" => "fell".to_owned(),
        "lava" => "died in lava".to_owned(),
        _ => format!("died of {kind}"),
    }
}

/// The stage after `reached` on the ladder (in_world with none); `None` past the top (a win).
pub fn toward(reached: Option<Stage>) -> Option<Stage> {
    match reached {
        None => Some(Stage::InWorld),
        Some(s) => Stage::ALL
            .iter()
            .position(|x| *x == s)
            .and_then(|i| Stage::ALL.get(i + 1))
            .copied(),
    }
}

/// A reason as words from closed sets: lower case, `[a-z0-9_.-]`, words holding a digit (a cell,
/// an id, a count) dropped, at most `REASON_WORDS`. Empty reads `unknown`.
pub fn normal(text: &str) -> String {
    let words: Vec<String> = text
        .split_whitespace()
        .map(|w| {
            w.to_lowercase()
                .chars()
                .filter(|c| c.is_ascii_lowercase() || matches!(c, '_' | '.' | '-'))
                .collect::<String>()
        })
        .zip(text.split_whitespace())
        .filter(|(kept, raw)| !kept.is_empty() && !raw.chars().any(|c| c.is_ascii_digit()))
        .map(|(kept, _)| kept.trim_matches(['.', '-']).to_owned())
        .filter(|w| !w.is_empty())
        .take(REASON_WORDS)
        .collect();
    if words.is_empty() {
        "unknown".to_owned()
    } else {
        words.join(" ")
    }
}

/// The task running at the end: the last task the ledger saw begin (`Task::name`, a closed set).
/// The run's end closes it, so it is the last `Started`, whatever came after.
pub fn task_at_end(l: &Ledger) -> Option<String> {
    l.tasks.iter().rev().find_map(|t| match t {
        TaskRecord::Started { task, .. } => Some(normal(task)),
        _ => None,
    })
}

/// The task at the end of one row: a no-progress ending names it; else its ledger beside the
/// batch (`<dir>/<bot>.ledger.rsl`); else `unknown`.
pub fn row_task(row: &Row, dir: &Path) -> String {
    if let Ending::NoProgress { task, .. } = &row.ending {
        return normal(task);
    }
    crate::read::<Ledger>(&dir.join(format!("{}.ledger.rsl", row.bot)))
        .ok()
        .and_then(|l| task_at_end(&l))
        .unwrap_or_else(|| "unknown".to_owned())
}

/// A ledger reason as a kind: every number (a cell, a count, an id) shown as `…`, as the bot's
/// case shows its `doing`, so runs group by what they did, not where.
pub fn kind(text: &str) -> String {
    let mut out = String::new();
    let mut in_num = false;
    for c in text.chars() {
        let num = c.is_ascii_digit() || (in_num && matches!(c, '.' | ',' | '-'));
        if num && !in_num {
            out.push('…');
        }
        if !num {
            out.push(c);
        }
        in_num = num;
    }
    out
}

/// Why the task running at the end was chosen: the ledger's reason for it, as a kind; `None`
/// with no ledger or no reason.
pub fn row_why(row: &Row, dir: &Path) -> Option<String> {
    let l = crate::read::<Ledger>(&dir.join(format!("{}.ledger.rsl", row.bot))).ok()?;
    l.tasks.iter().rev().find_map(|t| match t {
        TaskRecord::Started { why, .. } => Some(why.as_deref().map(kind)),
        _ => None,
    })?
}

/// A stop's signature; `None` for a win and for a cut run (not counted).
pub fn signature(stage_reached: Option<Stage>, ending: &Ending, task: &str) -> Option<Signature> {
    if !ending.counted() {
        return None;
    }
    let toward = toward(stage_reached)?;
    let reason = match ending {
        Ending::Death { killer } => normal(killer),
        _ => normal(task),
    };
    Some(Signature {
        toward: toward.name().to_owned(),
        ending: ending.name().to_owned(),
        reason,
    })
}

/// One stopped bot in a triage file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TriageBot {
    pub bot: String,
    pub lane: u32,
    pub seed: String,
    /// The stage it reached, `none` for none.
    pub reached: String,
    pub server_ticks: u64,
    /// The task running at the end.
    pub task: String,
    /// The snapshot from before the wall: `race-<id>/<asset>`, `spawn` (race it from spawn on
    /// the seed), or empty when none was kept.
    pub snapshot: String,
    /// The bot's own stuck snapshot (taken as no-progress ended it), when it has one.
    #[serde(default)]
    pub stuck: String,
    /// The case as text, inside `batches-<id>.tar.zst`.
    #[serde(default)]
    pub case: String,
    /// The exact case cut from the bot's recording at its prewall (repro-case:
    /// `race-<id>/case-<bot>-<id>.tar.zst`, a `cases/<name>/` directory that runs in the sim and
    /// stops where the bot stopped), when the race made one.
    #[serde(default)]
    pub exact_case: String,
}

/// One signature of a race and its bots.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TriageSig {
    pub key: String,
    pub title: String,
    pub toward: String,
    pub ending: String,
    pub reason: String,
    pub bots: u64,
    pub seeds: Vec<String>,
    pub cases: Vec<TriageBot>,
}

/// `triage-<id>.toml`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TriageFile {
    pub format: u32,
    pub run: String,
    pub commit: String,
    pub start: String,
    /// Counted runs, and those that won.
    pub runs: u64,
    pub wins: u64,
    /// Most bots first.
    pub signature: Vec<TriageSig>,
}

/// A lane's seed and the snapshot it started from (`lanes.toml`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LaneStart {
    pub seed: String,
    pub snapshot: String,
}

#[derive(Deserialize)]
struct LanesFile {
    #[serde(default)]
    lane: Vec<LaneRow>,
}

#[derive(Deserialize)]
struct LaneRow {
    lane: u32,
    #[serde(default)]
    seed: String,
    #[serde(default)]
    snapshot: String,
}

/// A `lanes.toml` as lane → its seed and starting snapshot.
pub fn read_lanes(path: &Path) -> Result<BTreeMap<u32, LaneStart>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let f: LanesFile = toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(f.lane
        .into_iter()
        .map(|l| {
            (
                l.lane,
                LaneStart {
                    seed: l.seed,
                    snapshot: l.snapshot,
                },
            )
        })
        .collect())
}

/// The stage a snapshot asset's name says (`[tag/][dev-]snapshot-<stage>-...`).
fn snapshot_stage(asset: &str) -> Option<Stage> {
    let name = asset.rsplit('/').next().unwrap_or(asset);
    let name = name.strip_prefix("dev-").unwrap_or(name);
    name.strip_prefix("snapshot-")
        .and_then(|r| r.split('-').next())
        .and_then(Stage::from_name)
}

/// The snapshot from before the wall for `bot`, which reached `reached` on `lane`: its own
/// prewall snapshot (repro-snap: the lane's rolling capture from 1,200 to 2,400 ticks before its
/// stop, with its plan, progress and seeds, resumed with `exact=true`), else the lane's
/// snapshot of that stage (taken by the lane's first bot to reach it, the same world), else the
/// snapshot the lane started from when the bot got no further than it, else `spawn` for a spawn
/// start that got no stage past in_world; empty when none was kept.
fn pre_wall(
    run: &str,
    bot: &str,
    lane: u32,
    start: &str,
    reached: Option<Stage>,
    from: &LaneStart,
    assets: &[String],
) -> String {
    // >>> prewall (repro-snap)
    let prewall = format!("snapshot-prewall-{bot}-");
    if let Some(a) = assets.iter().find(|a| a.starts_with(&prewall)) {
        return format!("race-{run}/{a}");
    }
    // <<< prewall
    let suffix = format!("-lane-{lane}.tar.zst");
    if let Some(s) = reached {
        let prefix = format!("snapshot-{}-{run}-", s.name());
        if let Some(a) = assets
            .iter()
            .find(|a| a.starts_with(&prefix) && a.ends_with(&suffix))
        {
            return format!("race-{run}/{a}");
        }
        if !from.snapshot.is_empty() && snapshot_stage(&from.snapshot) == Some(s) {
            return from.snapshot.clone();
        }
    }
    let spawn = matches!(start, "spawn" | "fresh") && from.snapshot.is_empty();
    if spawn && reached.is_none_or(|s| s <= Stage::InWorld) {
        return "spawn".to_owned();
    }
    String::new()
}

/// The race's triage: every counted bot short of the win, by signature, most bots first. Each
/// batch comes with its directory (ledgers and cases beside it).
pub fn triage(
    run: &str,
    batches: &[(Batch, &Path)],
    lanes: &BTreeMap<u32, LaneStart>,
    assets: &[String],
) -> TriageFile {
    let mut by: BTreeMap<Signature, Vec<TriageBot>> = BTreeMap::new();
    let (mut runs, mut wins) = (0u64, 0u64);
    for (b, dir) in batches {
        let from = lanes.get(&b.lane).cloned().unwrap_or_default();
        for row in &b.rows {
            if !row.ending.counted() {
                continue;
            }
            runs += 1;
            let task = row_task(row, dir);
            let Some(sig) = signature(row.stage_reached, &row.ending, &task) else {
                wins += 1;
                continue;
            };
            let stuck_prefix = format!("snapshot-stuck-{}-", row.bot);
            let stuck = assets
                .iter()
                .find(|a| a.starts_with(&stuck_prefix))
                .map_or(String::new(), |a| format!("race-{run}/{a}"));
            let exact_name = format!("case-{}-{run}.tar.zst", row.bot);
            let exact_case = assets
                .iter()
                .find(|a| **a == exact_name)
                .map_or(String::new(), |a| format!("race-{run}/{a}"));
            let case = row
                .case
                .as_ref()
                .map(|c| dir.join(c.replace(".case.rsc", ".case.txt")))
                .map_or(String::new(), |p| p.display().to_string());
            by.entry(sig).or_default().push(TriageBot {
                bot: row.bot.clone(),
                lane: b.lane,
                seed: from.seed.clone(),
                reached: row.stage_reached.map_or("none", Stage::name).to_owned(),
                server_ticks: row.server_ticks,
                task,
                snapshot: pre_wall(
                    run,
                    &row.bot,
                    b.lane,
                    &b.start,
                    row.stage_reached,
                    &from,
                    assets,
                ),
                stuck,
                case,
                exact_case,
            });
        }
    }
    let commit = batches
        .first()
        .map_or(String::new(), |(b, _)| b.commit.clone());
    let start = batches
        .first()
        .map_or(String::new(), |(b, _)| b.start.clone());
    let mut signature: Vec<TriageSig> = by
        .into_iter()
        .map(|(sig, mut cases)| {
            // A case with a snapshot first: it is the one a fixer races from.
            cases.sort_by(|a, b| {
                a.snapshot
                    .is_empty()
                    .cmp(&b.snapshot.is_empty())
                    .then(a.bot.cmp(&b.bot))
            });
            let mut seeds: Vec<String> = cases.iter().map(|c| c.seed.clone()).collect();
            seeds.sort();
            seeds.dedup();
            TriageSig {
                key: sig.key(),
                title: sig.title(),
                toward: sig.toward,
                ending: sig.ending,
                reason: sig.reason,
                bots: cases.len() as u64,
                seeds,
                cases,
            }
        })
        .collect();
    signature.sort_by(|a, b| b.bots.cmp(&a.bots).then(a.key.cmp(&b.key)));
    TriageFile {
        format: FORMAT,
        run: run.to_owned(),
        commit,
        start,
        runs,
        wins,
        signature,
    }
}

/// The triage as a short markdown table for the race summary.
pub fn render(t: &TriageFile) -> String {
    let mut out = format!(
        "\n### triage (`triage-{}.toml`): {} runs, {} won, {} signatures\n\n| bots | signature | seeds | snapshot before the wall |\n|---|---|---|---|\n",
        t.run,
        t.runs,
        t.wins,
        t.signature.len()
    );
    for s in &t.signature {
        let snap = s
            .cases
            .iter()
            .map(|c| c.snapshot.as_str())
            .find(|s| !s.is_empty())
            .unwrap_or("-");
        out.push_str(&format!(
            "| {} | {} | {} | {snap} |\n",
            s.bots,
            s.title,
            s.seeds.join(", ")
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Source;

    fn row(bot: &str, reached: Option<Stage>, ending: Ending) -> Row {
        Row {
            bot: bot.to_owned(),
            stage_reached: reached,
            ending,
            signature: Default::default(),
            server_ticks: 100,
            wall_ms: 0,
            case: Some(format!("{bot}.case.rsc")),
            recording: None,
            aim: None,
            pearls: None,
            eyes: None,
            end: None,
            stage_ticks: Vec::new(),
            aim_tick: None,
        }
    }

    fn batch(lane: u32, start: &str, rows: Vec<Row>) -> Batch {
        Batch {
            format_version: crate::FORMAT_VERSION,
            run: "9".to_owned(),
            commit: "abc".to_owned(),
            lane,
            start: start.to_owned(),
            source: Source::Real,
            config_hash: String::new(),
            bots: rows.len() as u32,
            server: String::new(),
            server_tick_rate: 20.0,
            rows,
            coverage: Default::default(),
        }
    }

    #[test]
    fn a_reason_keeps_closed_words_and_drops_cells_and_ids() {
        assert_eq!(
            normal("death.attack.arrow skeleton"),
            "death.attack.arrow skeleton"
        );
        assert_eq!(normal("walk-to-log"), "walk-to-log");
        assert_eq!(
            normal("tunnel level toward the fortress at 12,40,-3"),
            "tunnel level toward"
        );
        assert_eq!(normal("rs-l00-b03 42"), "unknown");
        assert_eq!(normal(""), "unknown");
    }

    #[test]
    fn a_reason_reads_as_a_kind() {
        assert_eq!(
            kind("ore seen at 12,-40,7 after 300 ticks"),
            "ore seen at … after … ticks"
        );
        assert_eq!(kind("no numbers"), "no numbers");
    }

    #[test]
    fn the_stage_toward_is_the_next_rung_and_a_win_has_none() {
        assert_eq!(toward(None), Some(Stage::InWorld));
        assert_eq!(toward(Some(Stage::IronKit)), Some(Stage::Nether));
        assert_eq!(toward(Some(Stage::Win)), None);
    }

    #[test]
    fn a_death_signs_by_its_killer_and_a_cap_by_its_task() {
        let d = signature(
            Some(Stage::Nether),
            &Ending::Death {
                killer: "death.attack.fireball ghast".to_owned(),
            },
            "stairs",
        )
        .unwrap();
        assert_eq!(d.key(), "fortress|death|death.attack.fireball ghast");
        assert_eq!(
            d.title(),
            "Bot stops at fortress: killed by ghast (fireball)"
        );
        assert_eq!(Signature::from_key(&d.key()), Some(d.clone()));
        assert_eq!(Signature::from_key("a|b"), None);
        let t = |r: &str| {
            Signature::from_key(&format!("gear|death|{r}"))
                .unwrap()
                .title()
        };
        assert_eq!(
            t("death.attack.mob zombie"),
            "Bot stops at gear: killed by zombie"
        );
        assert_eq!(t("death.attack.drown"), "Bot stops at gear: drowned");
        assert_eq!(
            t("death.attack.explosion.player creeper"),
            "Bot stops at gear: killed by creeper (explosion)"
        );
        assert_eq!(
            t("death.attack.infire"),
            "Bot stops at gear: died of infire"
        );
        let c = signature(Some(Stage::End), &Ending::Cap, "explore").unwrap();
        assert_eq!(c.title(), "Bot stops at island: the cap in explore");
        assert_eq!(signature(Some(Stage::Win), &Ending::Cap, "x"), None);
        assert_eq!(signature(None, &Ending::Cut, "x"), None);
    }

    #[test]
    fn a_race_triages_by_signature_with_the_snapshot_before_the_wall() {
        let rows0 = vec![
            row(
                "rs-l00-b00",
                Some(Stage::Nether),
                Ending::NoProgress {
                    for_ticks: 24000,
                    task: "explore".to_owned(),
                },
            ),
            row(
                "rs-l00-b01",
                Some(Stage::Nether),
                Ending::NoProgress {
                    for_ticks: 24000,
                    task: "explore".to_owned(),
                },
            ),
            row("rs-l00-b02", Some(Stage::Win), Ending::Cap),
            row("rs-l00-b03", None, Ending::Cut),
        ];
        let rows1 = vec![row(
            "rs-l01-b00",
            Some(Stage::InWorld),
            Ending::Death {
                killer: "death.attack.mob zombie".to_owned(),
            },
        )];
        let dir = Path::new("/nonexistent");
        let batches = vec![
            (batch(0, "spawn", rows0), dir),
            (batch(1, "spawn", rows1), dir),
        ];
        let lanes = BTreeMap::from([
            (
                0,
                LaneStart {
                    seed: "jungle".to_owned(),
                    snapshot: String::new(),
                },
            ),
            (
                1,
                LaneStart {
                    seed: "cold".to_owned(),
                    snapshot: String::new(),
                },
            ),
        ]);
        let assets = vec![
            "snapshot-nether-9-race-9-lane-0.tar.zst".to_owned(),
            "snapshot-nether-9-race-9-lane-10.tar.zst".to_owned(),
            "snapshot-stuck-rs-l00-b01-9-race-9-lane-0.tar.zst".to_owned(),
            "snapshot-prewall-rs-l00-b01-9-race-9-lane-0.tar.zst".to_owned(),
            "case-rs-l00-b01-9.tar.zst".to_owned(),
        ];
        let t = triage("9", &batches, &lanes, &assets);
        assert_eq!((t.runs, t.wins), (4, 1), "the cut run is not counted");
        assert_eq!(t.signature.len(), 2);
        let top = &t.signature[0];
        assert_eq!(top.key, "fortress|no-progress|explore");
        assert_eq!(top.bots, 2);
        assert_eq!(top.seeds, ["jungle"]);
        assert_eq!(
            top.cases[0].snapshot,
            "race-9/snapshot-nether-9-race-9-lane-0.tar.zst"
        );
        // A bot with its own prewall snapshot is named by it, before the lane's stage snapshot.
        assert_eq!(
            top.cases[1].snapshot,
            "race-9/snapshot-prewall-rs-l00-b01-9-race-9-lane-0.tar.zst"
        );
        // Its exact case, cut at the prewall, beside it; the other bot has none.
        assert_eq!(top.cases[1].exact_case, "race-9/case-rs-l00-b01-9.tar.zst");
        assert_eq!(top.cases[0].exact_case, "");
        assert_eq!(
            top.cases[1].stuck,
            "race-9/snapshot-stuck-rs-l00-b01-9-race-9-lane-0.tar.zst"
        );
        let zombie = &t.signature[1];
        assert_eq!(zombie.title, "Bot stops at log: killed by zombie");
        assert_eq!(zombie.cases[0].snapshot, "spawn");
        assert!(
            render(&t).contains("| 2 | Bot stops at fortress: no progress in explore | jungle |")
        );
        let text = toml::to_string(&t).unwrap();
        assert_eq!(toml::from_str::<TriageFile>(&text).unwrap(), t);
    }

    #[test]
    fn a_snapshot_start_that_got_no_further_names_its_own_snapshot() {
        let from = LaneStart {
            seed: "typecraft".to_owned(),
            snapshot: "race-1/snapshot-fortress-1-race-1-lane-2.tar.zst".to_owned(),
        };
        assert_eq!(
            pre_wall(
                "9",
                "rs-l00-b00",
                0,
                "snapshot",
                Some(Stage::Fortress),
                &from,
                &[]
            ),
            from.snapshot
        );
        assert_eq!(
            pre_wall(
                "9",
                "rs-l00-b00",
                0,
                "snapshot",
                Some(Stage::Spawner),
                &from,
                &[]
            ),
            ""
        );
    }
}
