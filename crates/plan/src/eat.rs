//! Eating (issue 12c, brain/ruststeve/design/food-and-hunting.md): the `eat` always-row, a port
//! of the core of clojurecraft's eat.clj. Under `hungry_below` food with something edible held:
//! hold the best food, `use_item`, keep it in hand the food's eating time, done when the server
//! says the use finished (entity event 9) or the food rose. Food values come from the generated
//! item components; what is never eaten is data (`[survival] unsafe_foods`).

use data::ItemKind;
use world::{Act, World};

use crate::hold::{self, Hold};
use crate::make::SurvivalRules;

/// Past the eating time, how long the server's answer may take (clojurecraft's `answer-ms`, 3 s).
pub const ANSWER_TICKS: u64 = 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum EatFailure {
    /// The food is no longer held or in the inventory.
    Missing,
    /// No answer from the server in the eating time and `ANSWER_TICKS`.
    NoAnswer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EatStatus {
    Running,
    Done,
    Failed(EatFailure),
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Eat {
    pub item: ItemKind,
    /// The uses finished and the food when it began.
    pub uses_before: u64,
    pub food_before: Option<i32>,
    /// When `use_item` went.
    pub used_at: Option<u64>,
    pub started: u64,
}

/// Is the food the server last sent under the hungry line?
pub fn hungry(w: &World, rules: &SurvivalRules) -> bool {
    w.player.food.is_some_and(|f| f < rules.hungry_below)
}

/// Food at or over this lets health come back by itself (vanilla's natural regeneration).
pub const HEALS_FROM: i32 = 18;

/// Hurt under the engage line with the food bar too low to heal (issue 16: eat to heal between
/// blaze fights, not only when hungry).
///
/// With a food held whose saturation is at least its hunger points (cooked meat: 8 and 12.8),
/// any food bar under 20 is eaten at: health comes back a point every 10 ticks only while there
/// is saturation, and a fed bot at food 20 with none healed 2 health in 200 ticks holding 25
/// cooked beef (race 45343424571, ticks 3,400 to 3,600; docs/problems/blaze-fight.md wall 9).
pub fn eat_to_heal(w: &World, rules: &SurvivalRules) -> bool {
    let rich = best_food(w, rules)
        .and_then(data::generated::item_props::food_of)
        .is_some_and(|f| f.saturation >= f32::from(f.nutrition));
    // #218: a meal at a bar that already heals (18 or over) is only a boost; it is not taken
    // once the pack is down to `heal_eat_floor` points, which are kept for a bar under 18.
    let boost_ok = food_points(w, rules) > heal_floor(w, rules);
    let under = if rich && boost_ok { 20 } else { HEALS_FROM };
    w.player.health.is_some_and(|h| h < rules.engage_health)
        && w.player.food.is_some_and(|f| f < under)
}

/// Whether the floor alone keeps a meal back (#218): hurt under the engage line, the food bar at
/// 18 or over, safe food held, and the pack at or under `heal_eat_floor` points.
pub fn floor_holds(w: &World, rules: &SurvivalRules) -> bool {
    w.player.health.is_some_and(|h| h < rules.engage_health)
        && w.player.food.is_some_and(|f| (HEALS_FROM..20).contains(&f))
        && best_food(w, rules).is_some()
        && food_points(w, rules) <= heal_floor(w, rules)
}

/// The points a meal only for saturation leaves in the pack (#218): `heal_eat_floor`, and in the
/// overworld before any blaze rod is held (the Nether not yet worked) the portal's own food
/// (`portal_food`), so the pack the bot goes in with is the pack it stocked. Race 48222665856 lane
/// 0 went in with 58 points and had none at the spawner; lanes 4 and 5 of race 48507379181 went
/// in with 12 and could not heal there.
pub fn heal_floor(w: &World, rules: &SurvivalRules) -> i32 {
    let to_portal =
        world::stage::in_overworld(w) && crate::craft::count(w, ItemKind::BlazeRod) == 0;
    if to_portal {
        rules.heal_eat_floor.max(crate::portal_food(rules))
    } else {
        rules.heal_eat_floor
    }
}

/// Hunger points of safe food held: what a reserve is counted in (issue 16a).
pub fn food_points(w: &World, rules: &SurvivalRules) -> i32 {
    crate::held(w)
        .into_iter()
        .filter(|(k, n)| *n > 0 && !rules.unsafe_foods.contains(k))
        .filter_map(|(k, n)| {
            data::generated::item_props::food_of(k).map(|f| i32::from(f.nutrition) * n)
        })
        .sum()
}

/// The furnace recipe that cooks `item` into food, if it is raw food (beef, porkchop, mutton,
/// chicken, rabbit, the fish, a potato): what the cook phase works (overworld-leg wall 4).
pub fn cooks(item: ItemKind) -> Option<&'static data::types::Smelt> {
    data::generated::item_props::food_of(item)?;
    data::generated::recipes::SMELTING.iter().find(|r| {
        r.input.contains(&item) && data::generated::item_props::food_of(r.result).is_some()
    })
}

/// Raw food held that cooks into safe food, by kind, with its recipe: raw chicken counts (it is
/// never eaten raw, and cooked it is safe).
pub fn raw_held(
    counts: &crate::make::Counts,
    rules: &SurvivalRules,
) -> Vec<(ItemKind, i32, &'static data::types::Smelt)> {
    counts
        .iter()
        .filter(|(_, n)| **n > 0)
        .filter_map(|(k, n)| cooks(*k).map(|r| (*k, *n, r)))
        .filter(|(_, _, r)| !rules.unsafe_foods.contains(&r.result))
        .collect()
}

/// Pieces of meat held: every safe food item, and raw food that cooks into one.
pub fn meat_pieces(counts: &crate::make::Counts, rules: &SurvivalRules) -> i32 {
    counts
        .iter()
        .filter(|(k, n)| {
            **n > 0
                && data::generated::item_props::food_of(**k).is_some()
                && (!rules.unsafe_foods.contains(k)
                    || cooks(**k).is_some_and(|r| !rules.unsafe_foods.contains(&r.result)))
        })
        .map(|(_, n)| *n)
        .sum()
}

/// The food to eat: safe food in the inventory (hotbar and main, window 0's slots 9-44), the
/// most nutritious first, ties by item id.
pub fn best_food(w: &World, rules: &SurvivalRules) -> Option<ItemKind> {
    crate::held(w)
        .into_iter()
        .filter(|(k, n)| *n > 0 && !rules.unsafe_foods.contains(k))
        .filter_map(|(k, _)| data::generated::item_props::food_of(k).map(|f| (k, f.nutrition)))
        .max_by_key(|(k, n)| (*n, std::cmp::Reverse(k.id())))
        .map(|(k, _)| k)
}

impl Eat {
    pub fn new(w: &World, item: ItemKind, tick: u64) -> Self {
        Self {
            item,
            uses_before: w.player.uses_finished,
            food_before: w.player.food,
            used_at: None,
            started: tick,
        }
    }

    pub fn step(&mut self, w: &World, tick: u64) -> (Option<Act>, EatStatus) {
        if w.player.uses_finished > self.uses_before
            || w.player
                .food
                .zip(self.food_before)
                .is_some_and(|(n, b)| n > b)
        {
            return (None, EatStatus::Done);
        }
        if let Some(at) = self.used_at {
            let ticks =
                data::generated::item_props::food_of(self.item).map_or(32, |f| u64::from(f.ticks));
            let slow = crate::dig::slowdown(w);
            if (tick.saturating_sub(at) as f64) > (ticks + ANSWER_TICKS) as f64 * slow {
                return (
                    Some(Act::ReleaseUse),
                    EatStatus::Failed(EatFailure::NoAnswer),
                );
            }
            // The held item must stay put while the server counts the use down.
            return (None, EatStatus::Running);
        }
        match hold::toward(w, self.item) {
            Hold::Held => {
                self.used_at = Some(tick);
                (Some(Act::UseItem), EatStatus::Running)
            }
            Hold::Act(a) => (Some(a), EatStatus::Running),
            // A window left open by the task this meal cut (a furnace a smelt's collect opened)
            // holds the hand for ever: a meal never needs one, so it is closed (issue 85 wall
            // 19: race 47431655179, 4 of 8 bots cut a smelt's collect and looped "eat beef" /
            // "eat cut: over the meal's cap" 229 times, the beef never in hand).
            Hold::Wait if w.window.is_some() && w.click.is_none() => {
                (Some(Act::CloseWindow), EatStatus::Running)
            }
            Hold::Wait => (None, EatStatus::Running),
            Hold::Missing => (None, EatStatus::Failed(EatFailure::Missing)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use world::Window;

    /// Wall 19 (race 47431655179 b01, tick 840): a stone pickaxe in hand, beef in the hotbar, the
    /// furnace window a cut smelt's collect opened still up. The meal closes it, then holds the
    /// beef and eats; before, `hold::toward` waited on the window for ever.
    #[test]
    fn a_window_left_open_is_closed_for_the_meal() {
        let mut w = World::new();
        w.inventory.slots.insert(36, (ItemKind::StonePickaxe, 1));
        w.inventory.slots.insert(38, (ItemKind::Beef, 6));
        w.held = 0;
        w.window = Some(Window {
            id: 3,
            menu: 14,
            size: 39,
            ..Window::default()
        });
        let mut e = Eat::new(&w, ItemKind::Beef, 840);
        assert_eq!(
            e.step(&w, 841),
            (Some(Act::CloseWindow), EatStatus::Running)
        );
        // A click still in flight in the window: it is waited for, not closed under.
        w.click = Some(world::PendingClick {
            window: 3,
            slot: 0,
            state_id: 1,
            at_tick: 840,
        });
        assert_eq!(e.step(&w, 842), (None, EatStatus::Running));
        w.click = None;
        w.window = None;
        assert_eq!(
            e.step(&w, 843),
            (Some(Act::Hold { slot: 2 }), EatStatus::Running)
        );
        w.held = 2;
        assert_eq!(e.step(&w, 844), (Some(Act::UseItem), EatStatus::Running));
    }
}
