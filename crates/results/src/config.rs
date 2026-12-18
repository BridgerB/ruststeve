//! The race's shared config and its starts, as data (`config/race.toml`, `config/starts.toml`).
//! The race, the server it starts and (from issue 08) the model read the same files
//! (brain/ruststeve/decisions/measurement-rules.md).

use data::ItemKind;
use serde::{Deserialize, Serialize};
use world::Stage;

/// `config/race.toml`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RaceConfig {
    pub server: ServerConfig,
    pub race: RaceRules,
    /// The brain's CPU budget per bot per tick (issue 09).
    #[serde(default)]
    pub budget: Option<Budget>,
}

/// `[budget]`: microseconds of the planner's step per tick, mean and 99th percentile.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Budget {
    pub plan_tick_mean_us: u64,
    pub plan_tick_p99_us: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerConfig {
    pub simulation_distance: u32,
    pub view_distance: u32,
    pub seed: String,
    pub difficulty: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RaceRules {
    pub bots_per_server: u32,
    pub join_stagger_ms: u64,
    pub cap_ticks: u64,
    /// A bot with no stage, no item gained and no new place for this many server ticks ends
    /// `NoProgress` with its case (issue 16e). `None` never ends a run that way.
    #[serde(default)]
    pub no_progress_ticks: Option<u64>,
}

/// Where a start puts the bot: where it spawned, or a dimension and a position.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Place {
    /// `place = "spawn"`.
    Named(String),
    At {
        dimension: String,
        x: f64,
        y: f64,
        z: f64,
    },
}

/// One row of `config/starts.toml`: a kit and a place for a stage.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Start {
    pub name: String,
    /// The stage this start begins (a `Stage` name).
    pub stage: String,
    pub place: Place,
    /// `[item name, count]` pairs, given over RCON.
    #[serde(default)]
    pub kit: Vec<(String, u32)>,
    /// The cap for this start, in server ticks; the race config's when absent.
    #[serde(default)]
    pub cap_ticks: Option<u64>,
    /// Each bot moved to a random surface spot within this many blocks of where it joined
    /// (vanilla's `spreadplayers`): a lane's bots apart, so they do not dig up each other's tables
    /// and furnaces (issue 13, docs/problems/iron-kit.md wall 4).
    #[serde(default)]
    pub spread: Option<u32>,
    /// The highest floor `spread` may land a bot on (`spreadplayers … under`): in the Nether, under
    /// the bedrock roof at y 127 (issue 15's `nether` start).
    #[serde(default)]
    pub spread_under: Option<u32>,
    /// Commands run after the bot is placed, `{bot}` its name: what the checkpoint builds round
    /// it (issue 15c: a lit portal beside it). Setup only; the bot reads the world it sees.
    #[serde(default)]
    pub setup: Vec<String>,
    /// Overworld feet positions a checkpoint start puts its bots at, one each in turn (issue 14:
    /// beside lava, so a race works the cast from its first tick instead of an hour's hunt).
    #[serde(default)]
    pub places: Vec<(f64, f64, f64)>,
    /// The place is the same on every seed (spawn, the Nether's origin, the End's platform and
    /// island), so the start may be raced on a seed nobody measured (the stage gym, 2026-12-18).
    /// A start at coordinates read from one world leaves this false and stays on that world.
    #[serde(default)]
    pub any_world: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Starts {
    pub start: Vec<Start>,
}

impl RaceConfig {
    pub fn parse(text: &str) -> Result<Self, String> {
        toml::from_str(text).map_err(|e| format!("race config: {e}"))
    }

    pub fn read(path: &str) -> Result<(Self, String), String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
        Ok((Self::parse(&text)?, fnv_hex(text.as_bytes())))
    }
}

impl Starts {
    pub fn parse(text: &str) -> Result<Self, String> {
        let s: Starts = toml::from_str(text).map_err(|e| format!("starts: {e}"))?;
        s.check()?;
        Ok(s)
    }

    pub fn read(path: &str) -> Result<Self, String> {
        Self::parse(&std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?)
    }

    pub fn find(&self, name: &str) -> Option<&Start> {
        self.start.iter().find(|s| s.name == name)
    }

    /// Every stage, item and place named must exist: a typo fails here, not in a race.
    fn check(&self) -> Result<(), String> {
        for s in &self.start {
            Stage::from_name(&s.stage)
                .ok_or_else(|| format!("start {}: no stage {}", s.name, s.stage))?;
            for (item, n) in &s.kit {
                ItemKind::from_name(item)
                    .ok_or_else(|| format!("start {}: no item {item}", s.name))?;
                if *n == 0 {
                    return Err(format!("start {}: {item} count 0", s.name));
                }
            }
            if let Place::Named(p) = &s.place
                && p != "spawn"
            {
                return Err(format!("start {}: no place {p}", s.name));
            }
        }
        Ok(())
    }
}

/// The RCON commands that apply a start to a bot: the kit, then the place. `index` picks the
/// bot's place from `places`, by its number in its lane (bots on one server never share one).
pub fn start_commands(start: &Start, bot: &str, index: usize) -> Vec<String> {
    let mut out: Vec<String> = start
        .kit
        .iter()
        .map(|(item, n)| format!("give {bot} minecraft:{item} {n}"))
        .collect();
    if let Place::At { dimension, x, y, z } = &start.place {
        out.push(format!("execute in {dimension} run tp {bot} {x} {y} {z}"));
    }
    if let Some((x, y, z)) = start.places.get(index % start.places.len().max(1)) {
        out.push(format!(
            "execute in minecraft:overworld run tp {bot} {x} {y} {z}"
        ));
    }
    if let Some(r) = start.spread {
        let under = start
            .spread_under
            .map(|h| format!("under {h} "))
            .unwrap_or_default();
        out.push(format!(
            "execute at {bot} run spreadplayers ~ ~ 0 {} {under}false {bot}",
            r.max(1)
        ));
    }
    out.extend(start.setup.iter().map(|c| c.replace("{bot}", bot)));
    out
}

/// A seed's `level-seed`: vanilla takes a string (hashed) or a 64-bit number as it is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum SeedValue {
    Number(i64),
    Text(String),
}

impl std::fmt::Display for SeedValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Number(n) => write!(f, "{n}"),
            Self::Text(t) => f.write_str(t),
        }
    }
}

/// One `[[seed]]` of `config/seeds.toml` (issue 69): a world the relay races on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seed {
    /// `[a-z0-9-]+`: a lane's `SEED`, a file name under `config/frontier/`.
    pub name: String,
    pub value: SeedValue,
    /// What this world tests.
    pub tests: String,
}

/// `config/seeds.toml`: the fixed list of seeds, in the order the relay runs them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seeds {
    pub seed: Vec<Seed>,
}

/// A fresh world's seed name, `fresh-<n>` (Phase B's wide runs, two new worlds a day): its value
/// is `n`, a non-negative 64-bit number taken as it is (`level-seed`). It is never in
/// config/seeds.toml, and nothing is known of it before its race.
pub fn fresh_value(name: &str) -> Option<i64> {
    name.strip_prefix("fresh-")
        .filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        .and_then(|n| n.parse::<i64>().ok())
}

impl Seeds {
    pub fn parse(text: &str) -> Result<Self, String> {
        let s: Seeds = toml::from_str(text).map_err(|e| format!("seeds: {e}"))?;
        s.check()?;
        Ok(s)
    }

    pub fn read(path: &str) -> Result<Self, String> {
        Self::parse(&std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?)
    }

    pub fn find(&self, name: &str) -> Option<&Seed> {
        self.seed.iter().find(|s| s.name == name)
    }

    /// Names are `[a-z0-9-]+` and unique; a value is never empty (vanilla would pick a random
    /// world, and the list is meant to be fixed).
    fn check(&self) -> Result<(), String> {
        if self.seed.is_empty() {
            return Err("seeds: no [[seed]]".to_owned());
        }
        for (i, s) in self.seed.iter().enumerate() {
            let well_formed = !s.name.is_empty()
                && s.name
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
            if !well_formed {
                return Err(format!("seed {:?}: a name is [a-z0-9-]+", s.name));
            }
            if self.seed[..i].iter().any(|t| t.name == s.name) {
                return Err(format!("seed {}: named twice", s.name));
            }
            if matches!(&s.value, SeedValue::Text(t) if t.trim().is_empty()) {
                return Err(format!("seed {}: an empty value", s.name));
            }
        }
        Ok(())
    }
}

/// FNV-1a 64 of the config's bytes: which config a batch ran under.
pub fn fnv_hex(bytes: &[u8]) -> String {
    let h = bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{h:016x}")
}

#[cfg(test)]
mod nether_start {
    use super::*;

    /// Issue 15: the `nether` start goes to the Nether, then spreads each bot to a floor under
    /// the bedrock roof.
    #[test]
    fn a_nether_start_spreads_under_the_roof() {
        let starts = Starts::read("../../config/starts.toml").expect("starts");
        let nether = starts.find("nether").expect("a nether start");
        let commands = start_commands(nether, "rs-l00-b00", 0);
        assert!(
            commands
                .iter()
                .any(|c| c.starts_with("execute in minecraft:the_nether run tp rs-l00-b00"))
        );
        assert!(commands.iter().any(
            |c| c.contains("spreadplayers ~ ~ 0") && c.contains(" under 100 false rs-l00-b00")
        ));
    }
}

#[cfg(test)]
mod portal_start {
    use super::*;

    /// Issue 15c: the `portal` start builds a lit portal at the bot after spreading it.
    #[test]
    fn a_portal_start_builds_its_portal_after_the_spread() {
        let starts = Starts::read("../../config/starts.toml").expect("starts");
        let portal = starts.find("portal").expect("a portal start");
        let commands = start_commands(portal, "rs-l00-b03", 3);
        let spread = commands.iter().position(|c| c.contains("spreadplayers"));
        let lit = commands
            .iter()
            .position(|c| c.contains("nether_portal") && c.contains("execute at rs-l00-b03"));
        assert!(spread.is_some() && lit.is_some() && spread < lit);
        assert!(commands.iter().all(|c| !c.contains("{bot}")));
    }
}

#[cfg(test)]
mod snapshot_start {
    use super::*;

    /// One-bot-first: the `snapshot` start gives nothing over RCON; the player file is the place.
    #[test]
    fn the_snapshot_start_sends_no_commands() {
        let starts = Starts::read("../../config/starts.toml").expect("starts");
        let snap = starts.find("snapshot").expect("a snapshot start");
        assert!(start_commands(snap, "rs-l00-b00", 0).is_empty());
    }
}

#[cfg(test)]
mod seeds {
    use super::*;

    /// Issue 69: the committed list parses, `typecraft` (the issue-20 lineage) first, and its
    /// value is the race seed.
    #[test]
    fn the_committed_seeds_start_with_the_race_seed() {
        let seeds = Seeds::read("../../config/seeds.toml").expect("seeds");
        let (race, _) = RaceConfig::read("../../config/race.toml").expect("race config");
        let first = seeds.seed.first().expect("a seed");
        assert_eq!(first.name, "typecraft");
        assert_eq!(first.value.to_string(), race.server.seed);
    }

    #[test]
    fn numbers_and_strings_are_values() {
        let s = Seeds::parse(
            "[[seed]]\nname = \"a\"\nvalue = -42\ntests = \"x\"\n\
             [[seed]]\nname = \"b-2\"\nvalue = \"text\"\ntests = \"y\"\n",
        )
        .expect("seeds");
        assert_eq!(
            s.find("a").map(|x| x.value.to_string()).as_deref(),
            Some("-42")
        );
        assert_eq!(
            s.find("b-2").map(|x| x.value.to_string()).as_deref(),
            Some("text")
        );
        assert!(s.find("c").is_none());
    }

    #[test]
    fn bad_names_twins_and_empty_values_are_refused() {
        let one = |name: &str, value: &str| {
            Seeds::parse(&format!(
                "[[seed]]\nname = \"{name}\"\nvalue = {value}\ntests = \"x\"\n"
            ))
        };
        assert!(one("Upper", "1").is_err());
        assert!(one("a_b", "1").is_err());
        assert!(one("", "1").is_err());
        assert!(one("a", "\" \"").is_err());
        assert!(Seeds::parse("seed = []\n").is_err());
        assert!(
            Seeds::parse(
                "[[seed]]\nname = \"a\"\nvalue = 1\ntests = \"x\"\n\
                 [[seed]]\nname = \"a\"\nvalue = 2\ntests = \"y\"\n"
            )
            .is_err()
        );
    }
}

#[cfg(test)]
mod fresh_tests {
    use super::fresh_value;

    #[test]
    fn a_fresh_name_carries_its_value() {
        assert_eq!(fresh_value("fresh-8675309"), Some(8_675_309));
        assert_eq!(fresh_value("fresh-"), None);
        assert_eq!(fresh_value("fresh--1"), None);
        assert_eq!(fresh_value("typecraft"), None);
        assert_eq!(fresh_value("fresh-99999999999999999999"), None, "past i64");
    }
}
