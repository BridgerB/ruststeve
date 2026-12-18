//! A shield after the kit (config/route.toml [switch] `armour_after_kit`, off by default;
//! director Dec 18 11:00 AM). On the lean route the gate is an iron pickaxe: no armour is made,
//! and the shield made on arriving in the Nether fails beside its portal (1 of 26 and 0 of 22
//! attempts in races 50310904416 and 50340631747). This row makes the pieces listed in
//! config/armour.toml once the cast's kit is whole and before a portal is lit, bounded by a
//! clock: past it the race casts with what it has. The first row asked for three iron pieces
//! too and cost the Nether from spawn (race 50364813659: 27 bots against 41), so the pieces are
//! data and the list is the shield alone. A pure step decides; the planner
//! (`Plan::armour_wanted`) notes each start, the made set and the clock running out.

use serde::Deserialize;
use world::World;

/// The rules, compiled in (an edit needs a rebuild).
pub const ARMOUR_TOML: &str = include_str!("../../../config/armour.toml");

/// The goal row's id in config/goals.toml.
pub const ROW: &str = "armour-after-kit";

/// config/armour.toml [armour]: each number with its source there.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct ArmourRules {
    /// Ticks the row may run from the first tick it is chosen.
    pub clock_ticks: u64,
    /// The items the row makes, by name: the goal row's `provides` (a test holds them equal).
    pub pieces: Vec<String>,
}

#[derive(Deserialize)]
struct File {
    armour: ArmourRules,
}

impl ArmourRules {
    /// Parses config/armour.toml's text.
    pub fn parse(text: &str) -> Result<Self, String> {
        toml::from_str::<File>(text)
            .map(|f| f.armour)
            .map_err(|e| e.to_string())
    }

    /// The compiled-in rules; a file that does not parse is no pieces and a clock of 0 (the row
    /// never runs), and the unit test below holds that it parses.
    pub fn compiled() -> Self {
        Self::parse(ARMOUR_TOML).unwrap_or(Self {
            clock_ticks: 0,
            pieces: Vec::new(),
        })
    }
}

/// What the step reads of the plan and the world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArmourView {
    /// The switch (config/route.toml `armour_after_kit`, on the plan so a test can set it).
    pub on: bool,
    /// The race aim on the lean route.
    pub lean_race: bool,
    /// In the overworld.
    pub overworld: bool,
    /// The cast's kit is whole (`kit_made`).
    pub kit: bool,
    /// A portal is lit or the shield / nether-kit rows at the portal run.
    pub at_portal: bool,
    /// Pieces of the rules neither worn nor held.
    pub missing: usize,
}

/// The step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArmourStep {
    /// Not this row: the switch off, not yet the kit, at the portal, or all made.
    Off,
    /// The row runs.
    Make,
    /// The clock ran out: the race casts without the rest.
    Over,
}

/// The pure step: `since` is the first tick the row was chosen.
pub fn step(v: &ArmourView, since: Option<u64>, tick: u64, r: &ArmourRules) -> ArmourStep {
    if !v.on || !v.lean_race || !v.overworld || !v.kit || v.at_portal || v.missing == 0 {
        return ArmourStep::Off;
    }
    match since {
        Some(s) if tick.saturating_sub(s) >= r.clock_ticks => ArmourStep::Over,
        _ => ArmourStep::Make,
    }
}

/// Pieces of the rules neither worn nor held (a name the game does not know is not counted).
pub fn missing(w: &World, r: &ArmourRules) -> usize {
    r.pieces
        .iter()
        .filter_map(|n| data::ItemKind::from_name(n))
        .filter(|k| crate::craft::count(w, *k) == 0)
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view() -> ArmourView {
        ArmourView {
            on: true,
            lean_race: true,
            overworld: true,
            kit: true,
            at_portal: false,
            missing: 1,
        }
    }

    fn rules(clock_ticks: u64, pieces: &[&str]) -> ArmourRules {
        ArmourRules {
            clock_ticks,
            pieces: pieces.iter().map(|s| (*s).to_owned()).collect(),
        }
    }

    #[test]
    fn the_compiled_pieces_are_the_goal_rows_and_every_one_is_an_item() {
        let r = ArmourRules::parse(ARMOUR_TOML).unwrap();
        assert!(r.clock_ticks > 0);
        assert!(!r.pieces.is_empty());
        for p in &r.pieces {
            assert!(data::ItemKind::from_name(p).is_some(), "{p}");
        }
        let t: toml::Value = toml::from_str(include_str!("../../../config/goals.toml")).unwrap();
        let row = t["goal"]
            .as_array()
            .unwrap()
            .iter()
            .find(|g| g["id"].as_str() == Some(ROW))
            .unwrap();
        assert_eq!(row["until"].as_str(), Some(ROW));
        let provides: Vec<String> = row["provides"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| {
                p[0].as_str()
                    .unwrap()
                    .trim_start_matches("item:")
                    .to_owned()
            })
            .collect();
        assert_eq!(provides, r.pieces);
    }

    #[test]
    fn the_switch_is_off_by_default_and_the_files() {
        let t: toml::Value = toml::from_str(world::stage::ROUTE_TOML).unwrap();
        let on = t["switch"]["armour_after_kit"].as_bool().unwrap();
        assert_eq!(on, world::stage::ROUTE_ARMOUR_AFTER_KIT);
        assert!(!on, "armour_after_kit ships off; a paired race turns it on");
    }

    #[test]
    fn the_row_runs_after_the_kit_until_made_or_the_clock() {
        let r = rules(100, &["shield"]);
        assert_eq!(step(&view(), None, 5, &r), ArmourStep::Make);
        assert_eq!(step(&view(), Some(5), 104, &r), ArmourStep::Make);
        assert_eq!(step(&view(), Some(5), 105, &r), ArmourStep::Over);
        let made = ArmourView {
            missing: 0,
            ..view()
        };
        assert_eq!(step(&made, Some(5), 50, &r), ArmourStep::Off);
    }

    #[test]
    fn the_row_waits_for_the_kit_and_stops_at_the_portal() {
        let r = rules(100, &["shield"]);
        for v in [
            ArmourView {
                on: false,
                ..view()
            },
            ArmourView {
                lean_race: false,
                ..view()
            },
            ArmourView {
                overworld: false,
                ..view()
            },
            ArmourView {
                kit: false,
                ..view()
            },
            ArmourView {
                at_portal: true,
                ..view()
            },
        ] {
            assert_eq!(step(&v, None, 5, &r), ArmourStep::Off, "{v:?}");
        }
    }

    #[test]
    fn worn_or_held_pieces_count_as_made() {
        let r = rules(100, &["shield", "iron_helmet", "iron_leggings"]);
        let mut w = World::new();
        assert_eq!(missing(&w, &r), 3);
        w.inventory.slots.insert(5, (data::ItemKind::IronHelmet, 1));
        assert_eq!(missing(&w, &r), 2);
        w.inventory.slots.insert(45, (data::ItemKind::Shield, 1));
        assert_eq!(missing(&w, &r), 1);
    }
}
