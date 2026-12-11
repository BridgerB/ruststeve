//! #277 / #356 (race 48441686200 rs-l00-b00 and rs-l00-b01; BEFORE arm 48874411290, 8 of 8
//! bots): at 5.7 health, food 17, no food held, a heal pocket's rest cannot heal (no natural
//! regeneration under 18). On a hand-built world: the rest is futile only with the bar under 18
//! and nothing to eat or cook held.

use data::ItemKind;
use plan::heal_pocket::rest_futile;
use protocol::S2c;
use protocol::slot::{Slot, Wear};
use world::{Event, World};

fn table() -> std::sync::Arc<plan::make::Table> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let goals: plan::make::Goals = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    std::sync::Arc::new(plan::make::Table::new(&goals).unwrap())
}

fn world(food: i32, held: Option<(ItemKind, i32)>) -> World {
    let mut w = World::new();
    w.step(&Event::Packet(S2c::SetHealth {
        health: 5.7,
        food,
        saturation: 0.0,
    }));
    if let Some((item, count)) = held {
        w.step(&Event::Packet(S2c::SetPlayerInventory {
            slot: 0,
            item: Slot::Item {
                item: item.id(),
                count,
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
fn a_rest_with_no_food_under_18_is_futile() {
    let t = table();
    let rules = &t.survival;
    // The case of record: food 17, nothing held.
    assert!(rest_futile(&world(17, None), rules));
    // Food 18: the bar heals by itself.
    assert!(!rest_futile(&world(18, None), rules));
    // Cooked meat held: the eat row heals it.
    assert!(!rest_futile(
        &world(17, Some((ItemKind::CookedPorkchop, 2))),
        rules
    ));
    // Raw meat held: it cooks into food.
    assert!(!rest_futile(
        &world(17, Some((ItemKind::Porkchop, 2))),
        rules
    ));
}
