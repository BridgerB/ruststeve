//! A world held to the current route (`World::route_current`, set by an exact case cut from a
//! recording made before the lean route was the default) reads the gear gate as the armour and
//! the sword whatever config/route.toml's switch says, so the sim gives that bot its own plan.

use world::World;

fn give(w: &mut World, slot: i16, item: data::ItemKind, n: i32) {
    w.inventory.slots.insert(slot, (item, n));
}

/// Held to the current route, an iron pickaxe alone is not geared and the armour with the sword
/// is, for the planner's gate and for the stage alike; a world not held follows the switch.
#[test]
fn a_world_held_to_the_current_route_gears_by_the_armour_whatever_the_switch() {
    use data::ItemKind::{IronChestplate, IronHelmet, IronLeggings, IronPickaxe, IronSword};

    let mut pick = World::new();
    pick.route_current = true;
    give(&mut pick, 36, IronPickaxe, 1);
    assert!(!pick.lean_route());
    assert!(!plan::geared(&pick));
    assert!(!world::stage::Stage::Gear.holds(&pick));

    let mut armour = World::new();
    armour.route_current = true;
    for (slot, item) in [
        (5, IronHelmet),
        (6, IronChestplate),
        (7, IronLeggings),
        (36, IronSword),
    ] {
        give(&mut armour, slot, item, 1);
    }
    assert!(plan::geared(&armour));
    assert!(world::stage::Stage::Gear.holds(&armour));

    let free = World::new();
    assert_eq!(free.lean_route(), world::stage::ROUTE_LEAN);
}
