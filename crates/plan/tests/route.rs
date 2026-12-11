//! The route switch (config/route.toml, fx-gear's lean-route experiment): the compiled-in constant
//! is the file's parse, the lean row exists, and the gate reads as the switch says.

use world::World;

#[test]
fn the_route_switch_is_the_files() {
    let t: toml::Value = toml::from_str(world::stage::ROUTE_TOML).unwrap();
    let lean = t["switch"]["lean"].as_bool().unwrap();
    assert_eq!(lean, world::stage::ROUTE_LEAN);
}

#[test]
fn the_lean_row_provides_an_iron_pickaxe_and_is_in_the_table() {
    let t: toml::Value = toml::from_str(include_str!("../../../config/goals.toml")).unwrap();
    let rows = t["goal"].as_array().unwrap();
    let row = rows
        .iter()
        .find(|r| r["id"].as_str() == Some("gear-lean"))
        .expect("a gear-lean row");
    assert_eq!(row["provides"][0][0].as_str(), Some("item:iron_pickaxe"));
    assert_eq!(row["until"].as_str(), Some("gear-lean"));
}

#[test]
fn an_empty_pack_is_not_geared_on_either_route() {
    assert!(!plan::geared(&World::new()));
}

fn give(w: &mut World, slot: i16, item: data::ItemKind, n: i32) {
    w.inventory.slots.insert(slot, (item, n));
}

/// The gate follows the switch: an iron pickaxe alone is geared on the lean route only, and the
/// helmet, chestplate, leggings and sword without a pickaxe are geared on the current route only.
/// The stage reads the same (`Stage::Gear`), so the scoreboard and the planner agree.
#[test]
fn the_gear_gate_is_the_pickaxe_on_the_lean_route_and_the_armour_on_the_current() {
    use data::ItemKind::{IronChestplate, IronHelmet, IronLeggings, IronPickaxe, IronSword};
    let lean = world::stage::ROUTE_LEAN;

    let mut pick = World::new();
    give(&mut pick, 36, IronPickaxe, 1);
    assert_eq!(plan::geared(&pick), lean);
    assert_eq!(world::stage::Stage::Gear.holds(&pick), lean);

    let mut armour = World::new();
    for (slot, item) in [
        (5, IronHelmet),
        (6, IronChestplate),
        (7, IronLeggings),
        (36, IronSword),
    ] {
        give(&mut armour, slot, item, 1);
    }
    assert_eq!(plan::geared(&armour), !lean);
    assert_eq!(world::stage::Stage::Gear.holds(&armour), !lean);
}

/// The armour arm of the lean route asks for armour only with the ingots in hand, and never off
/// the lean route or with the switch off.
#[test]
fn lean_armour_is_wanted_only_with_the_switch_the_pickaxe_and_the_ingots() {
    use data::ItemKind::{IronIngot, IronPickaxe};
    let on = world::stage::ROUTE_LEAN && world::stage::ROUTE_ARMOUR;
    let mut w = World::new();
    give(&mut w, 36, IronPickaxe, 1);
    give(&mut w, 37, IronIngot, plan::ARMOUR_INGOTS - 1);
    assert!(!plan::lean_armour_wanted(&w), "too few ingots");
    give(&mut w, 37, IronIngot, plan::ARMOUR_INGOTS);
    assert_eq!(plan::lean_armour_wanted(&w), on);
    let mut no_pick = World::new();
    give(&mut no_pick, 37, IronIngot, plan::ARMOUR_INGOTS);
    assert!(
        !plan::lean_armour_wanted(&no_pick),
        "the pickaxe gate first"
    );
}
