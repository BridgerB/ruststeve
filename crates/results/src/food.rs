//! Issue 78, the food line of a run (docs/problems/food.md): food gained by source, food spent
//! a thousand ticks, and the time under `hungry_below`, read from the ledger's item facts and
//! the senses rows (a row every 10 s). Nothing here is the planner's: it is counted after the
//! run, from what the bot sensed.
//!
//! - **Gained**: every rise of a food item's count (`Fact::Item`), at its hunger plus saturation
//!   (the generated food components), by source: `crop` for a crop's drop, `fish` for the
//!   `#fishes` tag, `cook` while a smelt runs (the cooked piece's worth less the raw one's is
//!   not split out: the whole cooked item counts), `hunt` while a hunt runs, else `picked up`.
//! - **Spent**: the sum of every fall in food plus saturation from one senses row to the next
//!   (a meal is a rise and adds nothing; a respawn's full bar is a rise too), over the rows'
//!   span.
//! - **Hungry**: senses rows with food under `hungry_below`, of the rows with a food reading.

use std::collections::BTreeMap;

use data::ItemKind;
use observe::{Fact, Senses};
use serde::{Deserialize, Serialize};

use crate::Ledger;

/// `[survival] hungry_below` from the goal table the bot ran with (config/goals.toml).
pub fn hungry_below() -> i32 {
    const GOALS: &str = include_str!("../../../config/goals.toml");
    toml::from_str::<toml::Table>(GOALS)
        .ok()
        .and_then(|t| t.get("survival")?.get("hungry_below")?.as_integer())
        .and_then(|n| i32::try_from(n).ok())
        .unwrap_or(14)
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FoodCounts {
    /// Food points gained by source.
    pub gained: BTreeMap<String, f64>,
    /// Food points (food and saturation) spent over `ticks`.
    pub spent: f64,
    pub ticks: u64,
    /// Senses rows under `hungry_below`, of `rows` with a food reading.
    pub hungry_rows: u64,
    pub rows: u64,
    pub hungry_below: i32,
}

impl FoodCounts {
    pub fn spent_per_1000(&self) -> f64 {
        if self.ticks == 0 {
            return 0.0;
        }
        self.spent * 1000.0 / self.ticks as f64
    }

    pub fn hungry_share(&self) -> f64 {
        if self.rows == 0 {
            return 0.0;
        }
        self.hungry_rows as f64 / self.rows as f64
    }

    /// Pools another run's counts (a race's food line).
    pub fn add(&mut self, o: &FoodCounts) {
        for (k, v) in &o.gained {
            *self.gained.entry(k.clone()).or_default() += v;
        }
        self.spent += o.spent;
        self.ticks += o.ticks;
        self.hungry_rows += o.hungry_rows;
        self.rows += o.rows;
        self.hungry_below = o.hungry_below;
    }

    /// `food: gained 41.6 points (hunt 28.8, crop 12.8); spent 9.3, 0.13 a 1,000 ticks; under
    /// hungry_below 14 in 12 of 360 rows (3.3%)`.
    pub fn line(&self) -> String {
        let total: f64 = self.gained.values().sum();
        let by: Vec<String> = self
            .gained
            .iter()
            .map(|(k, v)| format!("{k} {v:.1}"))
            .collect();
        format!(
            "food: gained {total:.1} points ({}); spent {:.1}, {:.3} a 1,000 ticks; under hungry_below {} in {} of {} rows ({:.1}%)",
            if by.is_empty() {
                "none".to_owned()
            } else {
                by.join(", ")
            },
            self.spent,
            self.spent_per_1000(),
            self.hungry_below,
            self.hungry_rows,
            self.rows,
            self.hungry_share() * 100.0
        )
    }
}

/// The task kind running at a tick, from the ledger's task records.
fn kind_at(l: &Ledger, at: u64) -> Option<String> {
    let mut open: Option<String> = None;
    for t in &l.tasks {
        match t {
            plan::TaskRecord::Started { at: s, task, .. } if *s <= at => open = Some(task.clone()),
            plan::TaskRecord::Ended { at: e, .. } if *e < at => open = None,
            plan::TaskRecord::Started { .. }
            | plan::TaskRecord::Ended { .. }
            | plan::TaskRecord::Note { .. } => {}
        }
    }
    open
}

/// Where a food item came from (see the module's doc).
pub fn source(item: ItemKind, task: Option<&str>) -> &'static str {
    let crops: Vec<ItemKind> = plan::food::FoodRules::compiled()
        .map(|r| r.crops().into_iter().map(|c| c.1).collect())
        .unwrap_or_default();
    let fish = data::generated::tags::item_tag("fishes").unwrap_or_default();
    if crops.contains(&item) {
        "crop"
    } else if fish.contains(&item) {
        "fish"
    } else {
        match task {
            Some("smelt") => "cook",
            Some("hunt") => "hunt",
            Some(_) | None => "picked up",
        }
    }
}

/// The run's food line.
pub fn food_counts(l: &Ledger, rows: &[Senses], hungry_below: i32) -> FoodCounts {
    let readings: Vec<(u64, Option<i32>, Option<f32>)> =
        rows.iter().map(|r| (r.at, r.food, r.saturation)).collect();
    counts(l, &readings, hungry_below)
}

/// The food line from the ledger and each senses row's tick, food and saturation.
pub fn counts(
    l: &Ledger,
    rows: &[(u64, Option<i32>, Option<f32>)],
    hungry_below: i32,
) -> FoodCounts {
    let mut c = FoodCounts {
        hungry_below,
        ..FoodCounts::default()
    };
    for f in &l.facts {
        let Fact::Item { item, from, to } = &f.fact else {
            continue;
        };
        if to <= from {
            continue;
        }
        let Some(kind) = ItemKind::from_name(item) else {
            continue;
        };
        let Some(food) = data::generated::item_props::food_of(kind) else {
            continue;
        };
        let each = f64::from(food.nutrition) + f64::from(food.saturation);
        let task = kind_at(l, f.at);
        *c.gained
            .entry(source(kind, task.as_deref()).to_owned())
            .or_default() += each * f64::from(to - from);
    }
    let fed: Vec<(u64, f64, i32)> = rows
        .iter()
        .filter_map(|(at, food, saturation)| {
            let food = (*food)?;
            Some((
                *at,
                f64::from(food) + f64::from(saturation.unwrap_or(0.0)),
                food,
            ))
        })
        .collect();
    c.rows = fed.len() as u64;
    c.hungry_rows = fed.iter().filter(|x| x.2 < hungry_below).count() as u64;
    c.spent = fed.windows(2).map(|w| (w[0].1 - w[1].1).max(0.0)).sum();
    c.ticks = match (fed.first(), fed.last()) {
        (Some(a), Some(b)) => b.0.saturating_sub(a.0),
        _ => 0,
    };
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(at: u64, food: i32, saturation: f32) -> (u64, Option<i32>, Option<f32>) {
        (at, Some(food), Some(saturation))
    }

    fn ledger() -> Ledger {
        Ledger {
            format_version: 0,
            run: "r".to_owned(),
            bot: "b".to_owned(),
            commit: "c".to_owned(),
            tasks: Vec::new(),
            dropped: 0,
            facts: Vec::new(),
        }
    }

    #[test]
    fn spent_counts_falls_only_and_hungry_counts_rows_under_the_line() {
        let rows = [
            row(0, 20, 5.0),
            row(1000, 20, 1.0),
            row(2000, 18, 0.0),
            // A meal: a rise, nothing spent.
            row(3000, 20, 12.8),
            row(4000, 13, 0.0),
        ];
        let c = counts(&ledger(), &rows, 14);
        // 4 + 3 + 0 + 19.8
        assert!((c.spent - 26.8).abs() < 1e-3, "{c:?}");
        assert_eq!(c.ticks, 4000);
        assert_eq!((c.hungry_rows, c.rows), (1, 5));
        assert!(c.line().contains("under hungry_below 14 in 1 of 5 rows"));
    }

    #[test]
    fn gained_food_is_counted_by_source() {
        let mut l = ledger();
        l.tasks.push(plan::TaskRecord::Started {
            id: 1,
            at: 100,
            task: "hunt".to_owned(),
            what: None,
            why: None,
        });
        l.tasks.push(plan::TaskRecord::Ended {
            id: 1,
            at: 300,
            task: "hunt".to_owned(),
            ticks: 200,
            outcome: None,
            why: None,
        });
        for (at, item, from, to) in [
            (200, "porkchop", 0, 2),
            (500, "carrot", 0, 3),
            (600, "cod", 1, 2),
            (700, "cobblestone", 0, 9),
            (800, "porkchop", 2, 1),
        ] {
            l.facts.push(observe::Stamped {
                at,
                fact: Fact::Item {
                    item: item.to_owned(),
                    from,
                    to,
                },
            });
        }
        let c = counts(&l, &[], 14);
        let get = |k: &str| c.gained.get(k).copied().unwrap_or(0.0);
        // Raw porkchop 3 + 1.8, carrot 3 + 3.6, cod 2 + 0.4 (the generated food components).
        assert!((get("hunt") - 9.6).abs() < 1e-3, "{c:?}");
        assert!((get("crop") - 19.8).abs() < 1e-3, "{c:?}");
        assert!((get("fish") - 2.4).abs() < 1e-3, "{c:?}");
        assert_eq!(c.gained.len(), 3, "{c:?}");
    }
}

#[cfg(test)]
mod format_tests {
    /// The story grows by accretion: one written before `food` was kept still reads, as `None`
    /// (its other fields are read as before).
    #[test]
    fn an_old_story_without_food_still_reads() {
        let mut s = crate::story::Story {
            onsets: vec!["starving (food 0): from tick 800, 1 spans, 200 ticks in all".to_owned()],
            food: Some(super::FoodCounts::default()),
            ..crate::story::Story::default()
        };
        let mut t = toml::Table::try_from(&s).unwrap();
        assert!(t.remove("food").is_some());
        let old = toml::to_string(&t).unwrap();
        let read: crate::story::Story = toml::from_str(&old).unwrap();
        s.food = None;
        assert_eq!(read, s);
    }
}
