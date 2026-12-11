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
