//! docs/problems/under-fire.md wall 10: the first ingot the race can spare makes a shield.
//! `shield::first_makeable` over the held counts: none of 34 overworld arrow deaths in 672
//! from-spawn bots ever held a shield, 19 of them at the iron kit or past it.

use data::ItemKind;
use plan::make::{Counts, Goals, Table};
use plan::shield::first_makeable;

fn counts(items: &[(ItemKind, i32)]) -> Counts {
    items.iter().copied().collect()
}

#[test]
fn an_ingot_with_the_iron_pickaxe_made_is_spare() {
    let c = counts(&[
        (ItemKind::IronPickaxe, 1),
        (ItemKind::IronIngot, 1),
        (ItemKind::OakPlanks, 6),
    ]);
    assert!(first_makeable(&c, true));
    // No table at hand and none held: not from the pack.
    assert!(!first_makeable(&c, false));
    let with_table = counts(&[
        (ItemKind::IronPickaxe, 1),
        (ItemKind::IronIngot, 1),
        (ItemKind::OakPlanks, 6),
        (ItemKind::CraftingTable, 1),
    ]);
    assert!(first_makeable(&with_table, false));
}

#[test]
fn before_the_pickaxe_only_the_fourth_ingot_is_spare() {
    let three = counts(&[(ItemKind::IronIngot, 3), (ItemKind::OakLog, 2)]);
    assert!(!first_makeable(&three, true));
    let four = counts(&[(ItemKind::IronIngot, 4), (ItemKind::OakLog, 2)]);
    assert!(first_makeable(&four, true));
}

#[test]
fn wood_short_of_six_planks_or_a_shield_held_makes_none() {
    // A log is four planks: one log and a plank are five.
    let short = counts(&[
        (ItemKind::IronPickaxe, 1),
        (ItemKind::IronIngot, 2),
        (ItemKind::OakLog, 1),
        (ItemKind::OakPlanks, 1),
    ]);
    assert!(!first_makeable(&short, true));
    let held = counts(&[
        (ItemKind::IronPickaxe, 1),
        (ItemKind::IronIngot, 2),
        (ItemKind::OakLog, 2),
        (ItemKind::Shield, 1),
    ]);
    assert!(!first_makeable(&held, true));
    // Raw iron is not an ingot: no smelt is begun for the first shield.
    let raw = counts(&[
        (ItemKind::IronPickaxe, 1),
        (ItemKind::RawIron, 3),
        (ItemKind::OakLog, 2),
    ]);
    assert!(!first_makeable(&raw, true));
}

#[test]
fn the_rule_is_on_in_the_goals() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let goals: Goals = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert!(Table::new(&goals).unwrap().survival.first_shield);
}
