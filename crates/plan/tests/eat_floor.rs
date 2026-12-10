//! #218 (race 48222665856 lane 0): the pack's last meals are kept for a food bar under 18, on a
//! hand-built world: a meal only for saturation at a bar that already heals waits at the floor.

use data::ItemKind;
use plan::{Aim, Plan, eat};
use protocol::S2c;
use protocol::slot::{Slot, Wear};
use world::{Event, World};

fn table() -> std::sync::Arc<plan::make::Table> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let goals: plan::make::Goals = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    std::sync::Arc::new(plan::make::Table::new(&goals).unwrap())
}

fn world(health: f32, food: i32, porkchops: i32) -> World {
    let mut w = World::new();
    w.step(&Event::Packet(S2c::SetHealth {
        health,
        food,
        saturation: 0.0,
    }));
    if porkchops > 0 {
        w.step(&Event::Packet(S2c::SetPlayerInventory {
            slot: 0,
            item: Slot::Item {
                item: ItemKind::CookedPorkchop.id(),
                count: porkchops,
                wear: Wear {
                    damage: None,
                    max_damage: None,
                },
            },
        }));
    }
    w
}

#[test]
fn the_floor_keeps_the_last_meals_for_a_bar_under_18() {
    let t = table();
    let rules = &t.survival;
    assert_eq!(rules.heal_eat_floor, 24);
    // Three porkchops (24 points) at food 19, hurt: kept. Four (32): eaten.
    assert!(!eat::eat_to_heal(&world(10.0, 19, 3), rules));
    assert!(eat::floor_holds(&world(10.0, 19, 3), rules));
    assert!(eat::eat_to_heal(&world(10.0, 19, 4), rules));
    assert!(!eat::floor_holds(&world(10.0, 19, 4), rules));
    // Food 17 (nothing heals): the meal is needed at any count.
    assert!(eat::eat_to_heal(&world(10.0, 17, 1), rules));
    assert!(!eat::floor_holds(&world(10.0, 17, 1), rules));
    // Plan keeps its note field default.
    let p = Plan::with_table(Aim::Race, t);
    assert_eq!(p.floor_noted_at, 0);
}

/// In the overworld with no blaze rod held (the Nether not yet worked) the floor is the portal's
/// food: the pack stocked for the Nether is not spent on saturation boosts on the way.
#[test]
fn before_the_portal_the_floor_is_the_portal_food() {
    let t = table();
    let rules = &t.survival;
    let overworld = |health: f32, food: i32, chops: i32, rods: i32| {
        let mut w = world(health, food, chops);
        w.step(&Event::Packet(S2c::Login {
            entity_id: 1,
            view_distance: 8,
            simulation_distance: 3,
            dimension_type: 0,
            dimension: "minecraft:overworld".to_owned(),
            game_type: 0,
        }));
        w.step(&Event::Packet(S2c::SetHealth {
            health,
            food,
            saturation: 0.0,
        }));
        if rods > 0 {
            w.step(&Event::Packet(S2c::SetPlayerInventory {
                slot: 1,
                item: Slot::Item {
                    item: ItemKind::BlazeRod.id(),
                    count: rods,
                    wear: Wear {
                        damage: None,
                        max_damage: None,
                    },
                },
            }));
        }
        w
    };
    assert_eq!(eat::heal_floor(&overworld(10.0, 19, 4, 0), rules), 36);
    // Four porkchops (32 points) at food 19: kept for the portal; five (40): eaten.
    assert!(!eat::eat_to_heal(&overworld(10.0, 19, 4, 0), rules));
    assert!(eat::eat_to_heal(&overworld(10.0, 19, 5, 0), rules));
    // Food 17: a meal is a need, at any count.
    assert!(eat::eat_to_heal(&overworld(10.0, 17, 1, 0), rules));
    // With a blaze rod the Nether is worked: the plain floor (24) again.
    assert_eq!(eat::heal_floor(&overworld(10.0, 19, 4, 1), rules), 24);
    assert!(eat::eat_to_heal(&overworld(10.0, 19, 4, 1), rules));
}
