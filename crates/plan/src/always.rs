//! A task is always chosen (item 2b, config/always.toml): when the planner's tick has chosen
//! Idle past `idle_choices` times in a row, the first rung of a fixed ladder whose facts hold
//! is chosen instead. Pure over `AlwaysView`, which the planner fills from the world; the
//! planner turns the rung into a task.
//!
//! The ladder, from sprint 50241337631's twelve stuck cases (JOURNAL Dec 18): food first (two
//! bots starved idle at hp 1); then what boxes the feet (gravel over a step or at the feet,
//! three bots; water or lava beside a step, three); then the memory that refuses every way (the
//! explored-already ring, two wood bots and the peak with no water); the night's shelter dug
//! with the pickaxe held (one bot asked for a hand dig with an iron pickaxe in the pack); a dig
//! out of any block a pickaxe takes; and a bounded wait last, never the cap's.

use serde::Deserialize;

/// config/always.toml, compiled in.
pub const ALWAYS_TOML: &str = include_str!("../../../config/always.toml");

/// config/always.toml: each number with its source there.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct AlwaysRules {
    pub enabled: bool,
    pub idle_choices: u32,
    pub hungry_below: i32,
    pub rung_rest_ticks: u64,
}

impl AlwaysRules {
    pub fn parse(text: &str) -> Result<Self, String> {
        toml::from_str(text).map_err(|e| format!("config/always.toml: {e}"))
    }

    pub fn compiled() -> Result<Self, String> {
        Self::parse(ALWAYS_TOML)
    }
}

pub type Cell = (i32, i32, i32);

/// What the planner knows when it would idle.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AlwaysView {
    pub food: i32,
    /// Safe food held.
    pub food_held: bool,
    /// Uses left over the held pickaxes (any tier).
    pub pickaxe_uses: i32,
    /// A falling block (gravel, sand) in the feet or head cell, or over a cell a refused step
    /// would open: the nearest such cell.
    pub falling: Option<Cell>,
    /// Water or lava beside a cell a refused step would open: that fluid cell.
    pub fluid_beside: Option<Cell>,
    /// Every explore heading refused as explored already.
    pub explored_ring: bool,
    /// Night, and the night gate held the mining back with no shelter made.
    pub night_unsheltered: bool,
    /// A solid block beside the feet or head a pickaxe breaks (not a fluid's wall, not over a
    /// falling block): the cell to dig out through.
    pub dig_out: Option<Cell>,
    /// Rungs refused for a while (`rung_rest_ticks`) because they changed nothing.
    pub resting: Vec<Rung>,
}

/// A rung of the ladder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rung {
    /// Eat the safe food held.
    Eat,
    /// No food held and hungry: the food walk, the explored ring set aside.
    Forage,
    /// Dig the falling block at the cell (again as more falls into it).
    DigFalling(Cell),
    /// Place a block into the fluid cell beside the step.
    SealFluid(Cell),
    /// Forget the explored-already ring and explore on.
    ForgetExplored,
    /// Dig a shelter pocket into the wall with the pickaxe held.
    Shelter,
    /// Dig the solid cell beside the body to get out.
    DigOut(Cell),
    /// Nothing holds: a bounded wait (the rung rest), noted.
    Wait,
}

impl Rung {
    /// The rung's kind, for the rest list (cells aside).
    #[must_use]
    pub fn kind(self) -> &'static str {
        match self {
            Rung::Eat => "eat",
            Rung::Forage => "forage",
            Rung::DigFalling(_) => "dig falling",
            Rung::SealFluid(_) => "seal fluid",
            Rung::ForgetExplored => "forget explored",
            Rung::Shelter => "shelter",
            Rung::DigOut(_) => "dig out",
            Rung::Wait => "wait",
        }
    }
}

/// The first rung whose facts hold and that is not resting; `Wait` when none.
#[must_use]
pub fn choose(v: &AlwaysView, r: &AlwaysRules) -> Rung {
    let hungry = v.food < r.hungry_below;
    let digs = v.pickaxe_uses > 0;
    let ladder = [
        (hungry && v.food_held).then_some(Rung::Eat),
        (hungry && !v.food_held).then_some(Rung::Forage),
        v.falling.map(Rung::DigFalling),
        v.fluid_beside.map(Rung::SealFluid),
        v.explored_ring.then_some(Rung::ForgetExplored),
        (v.night_unsheltered && digs).then_some(Rung::Shelter),
        v.dig_out.filter(|_| digs).map(Rung::DigOut),
    ];
    ladder
        .into_iter()
        .flatten()
        .find(|rung| !v.resting.iter().any(|s| s.kind() == rung.kind()))
        .unwrap_or(Rung::Wait)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules() -> AlwaysRules {
        AlwaysRules::compiled().unwrap_or(AlwaysRules {
            enabled: false,
            idle_choices: 2,
            hungry_below: 14,
            rung_rest_ticks: 1200,
        })
    }

    fn fed() -> AlwaysView {
        AlwaysView {
            food: 20,
            food_held: true,
            pickaxe_uses: 100,
            ..AlwaysView::default()
        }
    }

    #[test]
    fn compiled_rules_parse_and_are_off() {
        let r = AlwaysRules::compiled().unwrap();
        assert!(!r.enabled);
        assert_eq!(r.hungry_below, 14);
    }

    #[test]
    fn a_starved_bot_forages_and_a_hungry_one_eats() {
        // Cases 1049 and 1050: hp 1, food 0, no food held, idle to the cap.
        let v = AlwaysView {
            food: 0,
            food_held: false,
            pickaxe_uses: 0,
            ..AlwaysView::default()
        };
        assert_eq!(choose(&v, &rules()), Rung::Forage);
        let v = AlwaysView { food: 11, ..fed() };
        assert_eq!(choose(&v, &rules()), Rung::Eat);
    }

    #[test]
    fn gravel_over_the_step_is_dug_before_anything_but_food() {
        // Cases 1026/1034: (-67,43,-129), every heading "falling block over".
        let v = AlwaysView {
            falling: Some((-67, 45, -130)),
            dig_out: Some((-67, 44, -130)),
            ..fed()
        };
        assert_eq!(choose(&v, &rules()), Rung::DigFalling((-67, 45, -130)));
    }

    #[test]
    fn water_beside_the_step_is_sealed() {
        // Case 1028: every stair refused "water beside (64, 61, -75)".
        let v = AlwaysView {
            fluid_beside: Some((64, 61, -75)),
            ..fed()
        };
        assert_eq!(choose(&v, &rules()), Rung::SealFluid((64, 61, -75)));
    }

    #[test]
    fn the_explored_ring_is_forgotten() {
        // Case 1051: four wood explores "explored already", 148 waits.
        let v = AlwaysView {
            explored_ring: true,
            ..fed()
        };
        assert_eq!(choose(&v, &rules()), Rung::ForgetExplored);
    }

    #[test]
    fn the_night_shelter_is_dug_with_the_pickaxe_held() {
        // Case 1053: iron pickaxe 231 uses, "no shelter: granite does not dig by hand".
        let v = AlwaysView {
            night_unsheltered: true,
            ..fed()
        };
        assert_eq!(choose(&v, &rules()), Rung::Shelter);
        let v = AlwaysView {
            pickaxe_uses: 0,
            ..v
        };
        assert_eq!(choose(&v, &rules()), Rung::Wait);
    }

    #[test]
    fn granite_digs_in_with_a_pickaxe_not_by_hand() {
        // Case 1053: "Granite under the feet does not dig by hand", an iron pickaxe held.
        use data::{BlockKind, ItemKind};
        let granite = Some(BlockKind::Granite);
        assert!(!crate::food::night::tool_diggable(granite, &[], 40));
        assert!(crate::food::night::tool_diggable(
            granite,
            &[ItemKind::IronPickaxe],
            40
        ));
        assert!(crate::food::night::tool_diggable(
            Some(BlockKind::Deepslate),
            &[ItemKind::StonePickaxe],
            40
        ));
        // Dirt still digs by hand; a shovel is not a pickaxe for stone.
        assert!(crate::food::night::tool_diggable(
            Some(BlockKind::Dirt),
            &[],
            40
        ));
        assert!(!crate::food::night::tool_diggable(
            granite,
            &[ItemKind::WoodenShovel],
            40
        ));
    }

    #[test]
    fn a_resting_rung_gives_the_next_its_turn_and_none_left_waits() {
        let v = AlwaysView {
            falling: Some((0, 2, 1)),
            dig_out: Some((1, 0, 0)),
            resting: vec![Rung::DigFalling((0, 0, 0))],
            ..fed()
        };
        assert_eq!(choose(&v, &rules()), Rung::DigOut((1, 0, 0)));
        assert_eq!(choose(&fed(), &rules()), Rung::Wait);
    }
}
