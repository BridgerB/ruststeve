//! Armour after the kit (config/route.toml [switch] `armour_after_kit`, off by default; director
//! Dec 18 11:00 AM). Lead's count of the 5 AM sprint 50291155715: 52 of 84 bots died and none of
//! the 52 had made one piece of armour; 32 died defending. On the lean route the gate is an iron
//! pickaxe and armour is never made. This row asks for a shield, the iron helmet, chestplate and leggings
//! once the cast's kit is whole and before a portal is lit, bounded by a clock
//! (config/armour.toml): past it the race casts bare, as before. A pure step decides it; the
//! planner (`Plan::armour_wanted`) notes each start, the made set and the clock running out.

use serde::Deserialize;
use world::World;

/// The rules, compiled in (an edit needs a rebuild).
pub const ARMOUR_TOML: &str = include_str!("../../../config/armour.toml");

/// The goal row's id in config/goals.toml.
pub const ROW: &str = "armour-after-kit";

/// The pieces the row makes (config/goals.toml `armour-after-kit` provides).
pub const PIECES: [data::ItemKind; 4] = [
    data::ItemKind::Shield,
    data::ItemKind::IronHelmet,
    data::ItemKind::IronChestplate,
    data::ItemKind::IronLeggings,
];

/// config/armour.toml [armour]: each number with its source there.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct ArmourRules {
    /// Ticks the row may run from the first tick it is chosen.
    pub clock_ticks: u64,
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

    /// The compiled-in rules; a file that does not parse is a clock of 0 (the row never runs),
    /// and the unit test below holds that it parses.
    pub fn compiled() -> Self {
        Self::parse(ARMOUR_TOML).unwrap_or(Self { clock_ticks: 0 })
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
    /// Pieces of `PIECES` neither worn nor held.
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

/// Pieces of `PIECES` neither worn nor held.
pub fn missing(w: &World) -> usize {
    PIECES
        .iter()
        .filter(|k| crate::craft::count(w, **k) == 0)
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
            missing: 4,
        }
    }

    #[test]
    fn the_compiled_rules_parse_and_the_row_is_in_the_goal_table() {
        let r = ArmourRules::parse(ARMOUR_TOML).unwrap();
        assert!(r.clock_ticks > 0);
        let t: toml::Value = toml::from_str(include_str!("../../../config/goals.toml")).unwrap();
        let row = t["goal"]
            .as_array()
            .unwrap()
            .iter()
            .find(|g| g["id"].as_str() == Some(ROW))
            .unwrap();
        assert_eq!(row["until"].as_str(), Some(ROW));
        let provides: Vec<&str> = row["provides"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p[0].as_str().unwrap())
            .collect();
        assert_eq!(
            provides,
            [
                "item:shield",
                "item:iron_helmet",
                "item:iron_chestplate",
                "item:iron_leggings"
            ]
        );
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
        let r = ArmourRules { clock_ticks: 100 };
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
        let r = ArmourRules { clock_ticks: 100 };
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
        let mut w = World::new();
        assert_eq!(missing(&w), 4);
        w.inventory.slots.insert(5, (data::ItemKind::IronHelmet, 1));
        w.inventory
            .slots
            .insert(20, (data::ItemKind::IronLeggings, 1));
        assert_eq!(missing(&w), 2);
        w.inventory.slots.insert(45, (data::ItemKind::Shield, 1));
        assert_eq!(missing(&w), 1);
    }
}
