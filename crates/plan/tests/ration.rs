//! Wall 26 of docs/problems/fortress-search.md (#218): the last-resort ration. Rotten flesh is
//! eaten only hurt under the engage line with the bar under `eat::HEALS_FROM` and no safe food
//! held; with it held the cover rest is no longer a rest that cannot heal.

use data::ItemKind;
use plan::eat;
use plan::make::{Goals, Table};

fn rules() -> plan::make::SurvivalRules {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let goals: Goals = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    Table::new(&goals).unwrap().survival
}

/// Race 48209683892 lane 3 at the end: health 3.6, food 17, an iron sword and no food.
fn hurt(food: i32, health: f32) -> world::World {
    let mut w = world::World::new();
    w.inventory.slots.insert(36, (ItemKind::IronSword, 1));
    w.held = 0;
    w.player.health = Some(health);
    w.player.food = Some(food);
    w
}

#[test]
fn hurt_under_18_with_only_rotten_flesh_the_ration_is_eaten() {
    let r = rules();
    let mut w = hurt(17, 3.6);
    assert_eq!(eat::meal(&w, &r), None, "nothing held");
    assert!(!plan::can_heal(w.player.food, eat::meal(&w, &r).is_some()));
    w.inventory.slots.insert(20, (ItemKind::RottenFlesh, 8));
    assert_eq!(eat::ration(&w, &r), Some(ItemKind::RottenFlesh));
    assert_eq!(eat::meal(&w, &r), Some(ItemKind::RottenFlesh));
    assert!(plan::can_heal(w.player.food, eat::meal(&w, &r).is_some()));
    assert!(eat::eat_to_heal(&w, &r), "the eat row's trigger holds");
}

#[test]
fn the_ration_waits_for_safe_food_a_full_bar_and_health() {
    let r = rules();
    let mut w = hurt(17, 3.6);
    w.inventory.slots.insert(20, (ItemKind::RottenFlesh, 8));
    w.inventory.slots.insert(21, (ItemKind::CookedPorkchop, 1));
    assert_eq!(eat::ration(&w, &r), None, "safe food first");
    assert_eq!(eat::meal(&w, &r), Some(ItemKind::CookedPorkchop));
    let mut w = hurt(18, 3.6);
    w.inventory.slots.insert(20, (ItemKind::RottenFlesh, 8));
    assert_eq!(eat::ration(&w, &r), None, "the bar heals by itself");
    let mut w = hurt(17, 20.0);
    w.inventory.slots.insert(20, (ItemKind::RottenFlesh, 8));
    assert_eq!(eat::ration(&w, &r), None, "not hurt");
}
