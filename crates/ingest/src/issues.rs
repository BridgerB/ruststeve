//! Phase B's auto-issues (brain/ruststeve/design/triage.md): the stop signatures of the wide and
//! scoreboard races folded into one entry per signature, each with the GitHub issue body hal's
//! tracker loop keeps. Pure: the export calls it on the runs it read; hal only creates, edits,
//! closes nothing and reopens, at most a few calls an hour, and never comments (clojurecraft's
//! auto-issue #537 grew 2,500 comments). An issue never closes because its case did not
//! reproduce (Dec 8): hal's verify race writes the body's `Reproduces` line, and only a merged
//! fix with its before and after on the case closes it.

use std::collections::BTreeMap;

use serde_json::{Value, json};
use world::Stage;

/// The repository the issues and releases are in.
const REPO: &str = "BridgerB/ruststeve";

/// Bots a signature needs before it gets an issue: one or two is a race's noise, three is a
/// pattern (Phase B's first rule; the Road shows every stop either way).
pub const FILE_AT: u64 = 3;

/// Cases shown in a body, the ones with a snapshot first.
const TOP_CASES: usize = 3;

/// Occurrences kept for the reopen check (hal compares their commits with the close).
const OCCURRENCES_KEPT: usize = 50;

fn s<'a>(r: &'a Value, k: &str) -> &'a str {
    r.get(k).and_then(Value::as_str).unwrap_or("")
}

fn flag(r: &Value, k: &str) -> bool {
    r.get(k).and_then(Value::as_bool).unwrap_or(false)
}

/// Whether a run counts for the auto-issues: a wide, scoreboard or frontier-relay race, real,
/// from spawn or a snapshot of one. The frontier relays (hal's loop, from each seed's furthest
/// snapshot) are what reach the late game, so its walls get issues too.
pub fn counts(r: &Value) -> bool {
    (flag(r, "wide") || flag(r, "scoreboard") || flag(r, "frontier"))
        && flag(r, "real")
        && !s(r, "sig").is_empty()
}

/// The stage a snapshot asset's name says (`[tag/][dev-]snapshot-<stage>-...`).
fn asset_stage(asset: &str) -> Option<Stage> {
    let name = asset.rsplit('/').next().unwrap_or(asset);
    let name = name.strip_prefix("dev-").unwrap_or(name);
    name.strip_prefix("snapshot-")
        .and_then(|r| r.split('-').next())
        .and_then(Stage::from_name)
}

/// The snapshot a case resumes from, and how it was found. The bot's own prewall snapshot when
/// the race kept one (a full-state snapshot 1,200 to 3,600 ticks before its stop, resumed exact),
/// else its last stage snapshot. Never the stuck one: a snapshot of the stuck moment drops the
/// planner and does not stop again (Dec 6). The triage's pick first; for a race published before triage (Dec 6), the same pick named
/// from the lane: race.yml uploads each lane's `snapshot-<stage>-<run>-race-<run>-lane-<n>` when
/// the lane's first bot reaches the stage, or the lane started from that stage's snapshot.
pub fn case_snapshot(r: &Value) -> (String, Found) {
    let pre = s(r, "pre_wall");
    if pre == "spawn" {
        return ("spawn".to_owned(), Found::Spawn);
    }
    if is_prewall(pre) {
        return (pre.to_owned(), Found::Prewall);
    }
    if !pre.is_empty() {
        return (pre.to_owned(), Found::Triage);
    }
    let reached = Stage::from_name(s(r, "stage_reached"));
    let start = s(r, "snapshot");
    let spawn_start = r.get("from_rank").and_then(Value::as_i64) == Some(-1);
    match reached {
        Some(st) if st > Stage::InWorld => {
            if asset_stage(start) == Some(st) {
                return (start.to_owned(), Found::LaneStart);
            }
            let run = s(r, "race_run");
            let lane = r.get("lane").and_then(Value::as_u64).unwrap_or(0);
            (
                format!(
                    "race-{run}/snapshot-{}-{run}-race-{run}-lane-{lane}.tar.zst",
                    st.name()
                ),
                Found::Named,
            )
        }
        _ if spawn_start => ("spawn".to_owned(), Found::Spawn),
        _ => (String::new(), Found::None),
    }
}

/// Whether a snapshot asset is a bot's prewall snapshot (`[tag/]snapshot-prewall-<bot>-...`):
/// the full state of the bot's run, which race.yml resumes with `exact=true`.
pub fn is_prewall(asset: &str) -> bool {
    asset
        .rsplit('/')
        .next()
        .is_some_and(|n| n.starts_with("snapshot-prewall-"))
}

/// How a case's snapshot was found, best first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Found {
    /// The bot's own prewall snapshot: its full state shortly before the stop.
    Prewall,
    /// The race's triage named it.
    Triage,
    /// The lane started from a snapshot of the stage the bot stopped at.
    LaneStart,
    /// A race from before triage: the lane's stage snapshot, by race.yml's asset name.
    Named,
    /// It stopped before its first stage, from spawn.
    Spawn,
    /// No snapshot was kept (a lane started from a snapshot past the bot's last stage).
    None,
}

impl Found {
    fn says(self) -> &'static str {
        match self {
            Found::Prewall => "the bot's own state shortly before the stop",
            Found::Triage => "the race's triage picked it",
            Found::LaneStart => "the snapshot its lane started from",
            Found::Named => "named from its lane: a race published before triage",
            Found::Spawn => "it stopped before its first stage",
            Found::None => "none kept",
        }
    }
}

/// Lanes of a verify race, one bot each (FLEET-RULES, Dec 8): one bot a lane, so no crowd of
/// bots resumed at one cell fakes or hides the wall; 8 so k/8 reads as a rate.
pub const VERIFY_LANES: u64 = 8;

/// Ticks a verify race runs past the original stop (the plan of Dec 8: the stop tick + 12,000,
/// ten game minutes, the "6,000 ticks beyond the stop alive and moving" bar with room).
const PAST_STOP: u64 = 12_000;

/// A prewall snapshot is taken at most this many ticks before the stop (2,400 a roll plus the
/// 1,200 kept clear of it), so its verify needs only that much before `PAST_STOP`.
const PREWALL_LEAD: u64 = 3_600;

/// The cap of a case's verify race in server ticks: the ticks the bot played to its stop (an
/// upper bound on the ticks from its snapshot to the stop) plus `PAST_STOP`.
pub fn verify_cap(snapshot: &str, stop_ticks: u64) -> u64 {
    let lead = if is_prewall(snapshot) {
        stop_ticks.min(PREWALL_LEAD)
    } else {
        stop_ticks
    };
    lead + PAST_STOP
}

/// The job's minutes for a cap: 20 ticks a second (one bot a lane runs at full rate) plus the
/// 20 minutes race.yml's pre-flight keeps (5 to build and start the server, 15 for the end); a
/// race asked for fewer fails before any lane runs (verify race 48154314469: cap 62660, 67).
fn minutes(cap: u64) -> u64 {
    cap.div_ceil(1_200) + 20
}

/// The reproduce command for one case: 8 lanes of one bot from its snapshot (`exact=true` on a
/// prewall snapshot: its plan, world, progress and seeds restored), or from spawn on its seed,
/// to the stop plus 12,000 ticks.
pub fn command(seed: &str, snapshot: &str, stop_ticks: u64) -> String {
    let seed = if seed.is_empty() { "typecraft" } else { seed };
    let cap = verify_cap(snapshot, stop_ticks);
    let min = minutes(cap);
    let start = if snapshot.is_empty() || snapshot == "spawn" {
        "-f start=spawn".to_owned()
    } else if is_prewall(snapshot) {
        format!("-f start=snapshot -f snapshot={snapshot} -f exact=true")
    } else {
        format!("-f start=snapshot -f snapshot={snapshot}")
    };
    format!(
        "gh workflow run race.yml -R {REPO} --ref main -f seed={seed} -f lanes={VERIFY_LANES} -f bots=1 {start} -f goal=race -f cap={cap} -f minutes={min}"
    )
}

/// The body's line hal's verify race fills (tracker-issues.sh replaces the line that starts with
/// it): `Reproduces: k/8 on <commit> (race <id>)`, `verifying (race <id>)` or
/// `pending: <why>` with the `repro:pending` label.
pub const REPRO_LINE: &str = "**Reproduces:**";
/// The body line naming the issue's exact case (repro-case): the newest case cut from a bot's
/// recording at its prewall, which runs in the sim and stops where the bot stopped.
pub const EXACT_LINE: &str = "**Exact case:**";

/// The exact-case line: the newest run's `exact_case` asset, or none yet.
fn exact_line(rs: &[&Value]) -> String {
    let newest = rs
        .iter()
        .filter(|r| !s(r, "exact_case").is_empty())
        .max_by(|a, b| s(a, "at").cmp(s(b, "at")));
    match newest {
        Some(r) => {
            let asset = s(r, "exact_case");
            let name = asset.rsplit('/').next().unwrap_or(asset);
            format!(
                "{EXACT_LINE} [`{name}`](https://github.com/{REPO}/releases/download/{asset}): `{}`'s recording cut at its prewall; unpack it into `cases/<issue>/` and `cargo test -p bot --test cases` runs it in the sim, stopping where the bot stopped.",
                s(r, "bot"),
            )
        }
        None => format!(
            "{EXACT_LINE} none yet (a race with prewall snapshots cuts one per bot that stops)."
        ),
    }
}

/// One signature's entry: key, title, counts, and the body.
pub fn failures(runs: &[Value]) -> Value {
    let mut by: BTreeMap<&str, Vec<&Value>> = BTreeMap::new();
    for r in runs.iter().filter(|r| counts(r)) {
        by.entry(s(r, "sig")).or_default().push(r);
    }
    let mut out: Vec<Value> = by
        .into_iter()
        .filter(|(_, rs)| rs.len() as u64 >= FILE_AT)
        .map(|(key, rs)| entry(key, &rs))
        .collect();
    out.sort_by(|a, b| {
        b["bots"]
            .as_u64()
            .cmp(&a["bots"].as_u64())
            .then(s(a, "key").cmp(s(b, "key")))
    });
    Value::Array(out)
}

fn count_line(m: &BTreeMap<&str, u64>) -> String {
    let mut v: Vec<(&&str, &u64)> = m.iter().collect();
    v.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
    v.iter()
        .map(|(k, n)| format!("{} {n}", if k.is_empty() { "-" } else { k }))
        .collect::<Vec<_>>()
        .join(", ")
}

fn entry(key: &str, rs: &[&Value]) -> Value {
    // From the key with today's wording, so a better title needs no re-walk of the store.
    let title = results::triage::Signature::from_key(key)
        .map_or_else(|| s(rs[0], "sig_title").to_owned(), |g| g.title());
    let mut seeds: BTreeMap<&str, u64> = BTreeMap::new();
    let mut tasks: BTreeMap<&str, u64> = BTreeMap::new();
    let mut races: BTreeMap<&str, u64> = BTreeMap::new();
    for r in rs {
        *seeds.entry(s(r, "seed")).or_default() += 1;
        *tasks.entry(s(r, "task_end")).or_default() += 1;
        *races.entry(s(r, "race_run")).or_default() += 1;
    }
    let mut by_time: Vec<&&Value> = rs.iter().collect();
    by_time.sort_by(|a, b| {
        s(a, "at")
            .cmp(s(b, "at"))
            .then(s(a, "bot").cmp(s(b, "bot")))
    });
    let first = by_time.first().map_or("", |r| s(r, "at"));
    let last = by_time.last().map_or("", |r| s(r, "at"));
    let last_commit = by_time.last().map_or("", |r| s(r, "commit"));
    // The newest cases with a stage snapshot before the wall first (the triage's pick ahead of
    // one named from the lane), then spawn: the ones a fixer races from.
    let found = |r: &Value| match case_snapshot(r).1 {
        Found::Prewall => 0,
        Found::Triage | Found::LaneStart => 1,
        Found::Named => 2,
        Found::Spawn => 3,
        Found::None => 4,
    };
    let mut top: Vec<&&Value> = by_time.clone();
    top.sort_by(|a, b| found(a).cmp(&found(b)).then(s(b, "at").cmp(s(a, "at"))));
    top.truncate(TOP_CASES);
    let mut body = vec![
        format!("<!-- bot-failure {key} -->"),
        format!(
            "**{} bots** stopped here in wide, scoreboard and frontier-relay races: {} race{}, first seen {}, last seen {} on `{}`.",
            rs.len(),
            races.len(),
            if races.len() == 1 { "" } else { "s" },
            first.get(..10).unwrap_or(first),
            last.get(..16).unwrap_or(last).replace('T', " "),
            last_commit.get(..8).unwrap_or(last_commit),
        ),
        String::new(),
        format!("- seeds: {}", count_line(&seeds)),
        format!("- task at the end: {}", count_line(&tasks)),
        String::new(),
        "### Cases".to_owned(),
        String::new(),
    ];
    for r in &top {
        let race = s(r, "race_run");
        let (snap, how) = case_snapshot(r);
        body.push(format!(
            "- [race-{race}](https://github.com/{REPO}/releases/tag/race-{race}) `{}` on {}, reached {}, {} ticks; the case is `{}.case.txt` in `batches-{race}.tar.zst`; snapshot before the wall: {}",
            s(r, "bot"),
            s(r, "seed"),
            r.get("stage_reached").and_then(Value::as_str).unwrap_or("none"),
            r.get("server_ticks").and_then(Value::as_u64).unwrap_or(0),
            s(r, "bot"),
            if snap.is_empty() { how.says().to_owned() } else { format!("`{snap}` ({})", how.says()) },
        ));
    }
    let lead = top.first();
    let (lead_snap, lead_how) = lead.map_or((String::new(), Found::None), |r| case_snapshot(r));
    let resumes = match lead_how {
        Found::Prewall => format!(
            "Resumes `{}`'s own state shortly before its stop, `{lead_snap}`, exact (its plan, world and seeds), on its seed: {VERIFY_LANES} lanes of 1 bot, to the stop plus {PAST_STOP} ticks.",
            lead.map_or("", |r| s(r, "bot")),
        ),
        Found::Triage | Found::LaneStart | Found::Named => format!(
            "Resumes `{}`'s last stage snapshot before the wall, `{lead_snap}` ({}), on its seed: {VERIFY_LANES} lanes of 1 bot, to the stop plus {PAST_STOP} ticks.",
            lead.map_or("", |r| s(r, "bot")),
            lead_how.says(),
        ),
        Found::Spawn => format!(
            "These bots stopped before their first stage, so it races from spawn on the case's seed: {VERIFY_LANES} lanes of 1 bot, to the stop plus {PAST_STOP} ticks."
        ),
        Found::None => format!(
            "No case kept a snapshot before the wall, so this races from spawn on the case's seed: {VERIFY_LANES} lanes of 1 bot, to the stop plus {PAST_STOP} ticks."
        ),
    };
    let ticks = |r: &Value| r.get("server_ticks").and_then(Value::as_u64).unwrap_or(0);
    // The cases hal's verify race tries in turn (a case that stops 0 of 8 gives way to the next).
    let verify: Vec<Value> = top
        .iter()
        .map(|r| {
            let (snap, how) = case_snapshot(r);
            let snap = if how == Found::None {
                "spawn".to_owned()
            } else {
                snap
            };
            let cap = verify_cap(&snap, ticks(r));
            json!({
                "race": s(r, "race_run"),
                "bot": s(r, "bot"),
                "seed": if s(r, "seed").is_empty() { "typecraft" } else { s(r, "seed") },
                "snapshot": snap,
                "exact": is_prewall(&snap),
                "cap": cap,
                "minutes": minutes(cap),
            })
        })
        .collect();
    body.extend([
        String::new(),
        "### Reproduce".to_owned(),
        String::new(),
        format!("{REPRO_LINE} not verified yet (hal's verify race resumes the lead case)."),
        String::new(),
        exact_line(rs),
        String::new(),
        resumes,
        String::new(),
        "```".to_owned(),
        command(
            lead.map_or("", |r| s(r, "seed")),
            &lead_snap,
            lead.map_or(0, |r| ticks(r)),
        ),
        "```".to_owned(),
        String::new(),
        "This issue never closes because a case did not reproduce. It closes only by a merged fix with, on the case that reproduces: before (main) k/8 stops, after (the fix) 0/8 and the bots past the stop, and the new path's ledger firings counted (brain/ruststeve/design/triage.md). hal rewrites this body at most hourly; there are no per-occurrence comments.".to_owned(),
    ]);
    let occurrences: Vec<Value> = by_time
        .iter()
        .rev()
        .take(OCCURRENCES_KEPT)
        .map(|r| json!([s(r, "at"), s(r, "commit")]))
        .collect();
    json!({
        "key": key,
        "title": title,
        "bots": rs.len(),
        "races": races.len(),
        "first": first,
        "last": last,
        "last_commit": last_commit,
        "occurrences": occurrences,
        "verify": verify,
        "body": body.join("\n"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(race: &str, bot: &str, at: &str, wide: bool, pre_wall: &str) -> Value {
        json!({
            "race_run": race, "bot": bot, "commit": "abcdef1234", "seed": "jungle", "at": at,
            "real": true, "wide": wide, "scoreboard": false,
            "sig": "fortress|death|death.attack.arrow skeleton",
            "sig_title": "Bot stops at fortress: killed by arrow skeleton",
            "task_end": "defend", "stage_reached": "nether", "server_ticks": 9000,
            "pre_wall": pre_wall,
        })
    }

    #[test]
    fn a_signature_of_three_wide_bots_gets_one_entry_with_its_body() {
        let runs = vec![
            run("1", "rs-l00-b00", "2026-12-06T23:00:00Z", true, ""),
            run(
                "2",
                "rs-l00-b01",
                "2026-12-07T01:00:00Z",
                true,
                "race-2/snapshot-nether-2-race-2-lane-0.tar.zst",
            ),
            run("2", "rs-l00-b02", "2026-12-07T01:00:00Z", true, ""),
            // An agent race: never counted.
            run("3", "rs-l00-b00", "2026-12-07T02:00:00Z", false, ""),
        ];
        let f = failures(&runs);
        let f = f.as_array().unwrap();
        assert_eq!(f.len(), 1);
        let e = &f[0];
        assert_eq!(e["bots"], 3);
        assert_eq!(e["races"], 2);
        assert_eq!(e["first"], "2026-12-06T23:00:00Z");
        assert_eq!(
            e["title"],
            "Bot stops at fortress: killed by skeleton (arrow)"
        );
        let body = e["body"].as_str().unwrap();
        assert!(
            body.starts_with("<!-- bot-failure fortress|death|"),
            "{body}"
        );
        assert!(body.contains("**3 bots**"), "{body}");
        assert!(body.contains("- task at the end: defend 3"), "{body}");
        assert!(
            body.contains(
                "-f lanes=8 -f bots=1 -f start=snapshot -f snapshot=race-2/snapshot-nether-2-race-2-lane-0.tar.zst -f goal=race -f cap=21000 -f minutes=38"
            ),
            "the case with a snapshot leads, 8 lanes of one bot to the stop plus 12,000: {body}"
        );
        assert!(body.contains("**Reproduces:** not verified yet"), "{body}");
        assert!(!body.contains("stuck moment"), "{body}");
        assert!(
            body.contains("never closes because a case did not reproduce"),
            "{body}"
        );
        assert_eq!(
            e["verify"][0]["snapshot"],
            "race-2/snapshot-nether-2-race-2-lane-0.tar.zst"
        );
        assert_eq!(e["verify"][0]["cap"], 21000);
        assert_eq!(e["verify"][0]["exact"], false);
        assert_eq!(e["verify"].as_array().map(Vec::len), Some(3));
        assert_eq!(e["occurrences"].as_array().map(Vec::len), Some(3));
    }

    #[test]
    fn two_bots_are_not_yet_an_issue() {
        let runs = vec![
            run("1", "a", "2026-12-06T23:00:00Z", true, ""),
            run("1", "b", "2026-12-06T23:00:00Z", true, ""),
        ];
        assert_eq!(failures(&runs), json!([]));
    }

    /// The frontier relays (hal's loop, from each seed's furthest snapshot) count like the wide
    /// runs: they are where the late-game walls show.
    #[test]
    fn frontier_relay_bots_count() {
        let relay = |bot: &str| {
            let mut r = run("4", bot, "2026-12-07T03:00:00Z", false, "");
            r["frontier"] = json!(true);
            r
        };
        assert!(counts(&relay("a")));
        let f = failures(&[relay("a"), relay("b"), relay("c")]);
        assert_eq!(f.as_array().map(Vec::len), Some(1));
        assert_eq!(f[0]["bots"], 3);
        let body = f[0]["body"].as_str().unwrap_or("");
        assert!(body.contains("frontier-relay races"), "{body}");
    }

    #[test]
    fn a_race_before_triage_resumes_its_lanes_last_stage_snapshot() {
        // Issue #172's cases (scoreboard race 47626280828, before triage): no pre_wall, yet the
        // lane's stone_pickaxe snapshot is in the release.
        let mut runs = vec![
            run(
                "47626280828",
                "rs-l00-b05",
                "2026-12-06T09:00:00Z",
                false,
                "",
            ),
            run(
                "47626280828",
                "rs-l02-b07",
                "2026-12-06T09:10:00Z",
                false,
                "",
            ),
            run(
                "47626280828",
                "rs-l04-b11",
                "2026-12-06T09:19:00Z",
                false,
                "",
            ),
        ];
        for (r, lane) in runs.iter_mut().zip([0, 2, 4]) {
            r["scoreboard"] = json!(true);
            r["stage_reached"] = json!("stone_pickaxe");
            r["lane"] = json!(lane);
            r["from_rank"] = json!(-1);
            r["snapshot"] = json!("");
        }
        let f = failures(&runs);
        let body = f[0]["body"].as_str().unwrap();
        assert!(
            body.contains("-f start=snapshot -f snapshot=race-47626280828/snapshot-stone_pickaxe-47626280828-race-47626280828-lane-4.tar.zst"),
            "the newest case leads, from its lane's stage snapshot: {body}"
        );
        assert!(
            body.contains("Resumes `rs-l04-b11`'s last stage snapshot before the wall"),
            "{body}"
        );
        assert!(
            body.contains("`race-47626280828/snapshot-stone_pickaxe-47626280828-race-47626280828-lane-0.tar.zst` (named from its lane: a race published before triage)"),
            "each case names its own: {body}"
        );
    }

    #[test]
    fn case_snapshots_by_how_they_were_found() {
        let r = |pre: &str, reached: &str, from_rank: i64, start: &str| {
            json!({"race_run": "9", "lane": 1, "pre_wall": pre, "stage_reached": reached,
                   "from_rank": from_rank, "snapshot": start})
        };
        assert_eq!(
            case_snapshot(&r("race-9/x.tar.zst", "gear", -1, "")),
            ("race-9/x.tar.zst".to_owned(), Found::Triage)
        );
        assert_eq!(
            case_snapshot(&r("spawn", "", -1, "")),
            ("spawn".to_owned(), Found::Spawn)
        );
        assert_eq!(
            case_snapshot(&r("", "in_world", -1, "")),
            ("spawn".to_owned(), Found::Spawn)
        );
        let s = "race-5/snapshot-nether-5-race-5-lane-0.tar.zst";
        assert_eq!(
            case_snapshot(&r("", "nether", 7, s)),
            (s.to_owned(), Found::LaneStart)
        );
        assert_eq!(
            case_snapshot(&r("", "fortress", 7, s)),
            (
                "race-9/snapshot-fortress-9-race-9-lane-1.tar.zst".to_owned(),
                Found::Named
            )
        );
        // From a snapshot, stopped before any stage: nothing before its wall was kept.
        assert_eq!(
            case_snapshot(&r("", "", 7, s)),
            (String::new(), Found::None)
        );
    }

    #[test]
    fn a_spawn_case_reproduces_from_spawn() {
        assert!(
            command("cold", "spawn", 30_000)
                .contains("-f seed=cold -f lanes=8 -f bots=1 -f start=spawn -f goal=race -f cap=42000 -f minutes=55")
        );
        assert!(command("", "", 0).contains("-f seed=typecraft"));
    }

    /// A bot's prewall snapshot (repro-snap's B) leads, resumed exact, its cap the prewall lead
    /// (at most 3,600 ticks) plus 12,000 whatever the bot's ticks.
    #[test]
    fn a_prewall_snapshot_leads_and_resumes_exact() {
        let pw = "race-2/snapshot-prewall-rs-l00-b01-2-race-2-lane-0.tar.zst";
        let mut runs = vec![
            run(
                "1",
                "rs-l00-b00",
                "2026-12-06T23:00:00Z",
                true,
                "race-1/snapshot-nether-1-race-1-lane-0.tar.zst",
            ),
            run("2", "rs-l00-b01", "2026-12-07T01:00:00Z", true, pw),
            run("2", "rs-l00-b02", "2026-12-07T02:00:00Z", true, ""),
        ];
        runs[1]["server_ticks"] = json!(80_000);
        assert_eq!(case_snapshot(&runs[1]), (pw.to_owned(), Found::Prewall));
        let f = failures(&runs);
        let body = f[0]["body"].as_str().unwrap_or("");
        assert!(
            body.contains(&format!(
                "-f start=snapshot -f snapshot={pw} -f exact=true -f goal=race -f cap=15600"
            )),
            "{body}"
        );
        assert!(
            body.contains("Resumes `rs-l00-b01`'s own state shortly before its stop"),
            "{body}"
        );
        assert_eq!(f[0]["verify"][0]["exact"], true);
        assert!(!is_prewall("race-2/snapshot-gear-2-race-2-lane-0.tar.zst"));
    }

    /// The body names the newest exact case (repro-case) as a release link, or says none yet.
    #[test]
    fn the_body_names_the_newest_exact_case() {
        let mut runs = vec![
            run("1", "rs-l00-b00", "2026-12-06T23:00:00Z", true, ""),
            run("2", "rs-l00-b01", "2026-12-07T01:00:00Z", true, ""),
            run("3", "rs-l00-b02", "2026-12-07T02:00:00Z", true, ""),
        ];
        let none = failures(&runs);
        let body = none[0]["body"].as_str().unwrap_or("");
        assert!(body.contains("**Exact case:** none yet"), "{body}");
        runs[0]["exact_case"] = json!("race-1/case-rs-l00-b00-1.tar.zst");
        runs[1]["exact_case"] = json!("race-2/case-rs-l00-b01-2.tar.zst");
        let f = failures(&runs);
        let body = f[0]["body"].as_str().unwrap_or("");
        assert!(
            body.contains(&format!(
                "**Exact case:** [`case-rs-l00-b01-2.tar.zst`](https://github.com/{REPO}/releases/download/race-2/case-rs-l00-b01-2.tar.zst): `rs-l00-b01`'s recording"
            )),
            "{body}"
        );
        assert!(!body.contains("case-rs-l00-b00-1"), "{body}");
    }
}
