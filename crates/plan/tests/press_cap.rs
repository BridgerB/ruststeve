//! #257 family (race 48557168811 lane 0): stone over the junk keep is pressed into furnaces only
//! while fewer than `press_furnaces_max` are held; past it the junk keep's drop holds the stone.

use data::ItemKind;
use protocol::S2c;
use protocol::slot::{Slot, Wear};
use world::{Event, World};

fn table() -> std::sync::Arc<plan::make::Table> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let goals: plan::make::Goals = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    std::sync::Arc::new(plan::make::Table::new(&goals).unwrap())
}

fn put(w: &mut World, slot: i32, item: ItemKind, n: i32) {
    w.step(&Event::Packet(S2c::SetPlayerInventory {
        slot,
        item: Slot::Item {
            item: item.id(),
            count: n,
            wear: Wear {
                damage: None,
                max_damage: None,
            },
        },
    }));
}

#[test]
fn stone_is_pressed_only_under_the_furnace_cap() {
    let t = table();
    let rules = &t.survival;
    assert_eq!(rules.press_furnaces_max, 16);
    // 200 cobblestone (136 over the keep of 64) in four slots.
    let mut w = World::new();
    for (i, n) in [64, 64, 64, 8].into_iter().enumerate() {
        put(&mut w, 9 + i as i32, ItemKind::Cobblestone, n);
    }
    put(&mut w, 20, ItemKind::Furnace, 15);
    assert!(
        plan::press_recipe(&w, rules).is_some(),
        "15 furnaces: pressed"
    );
    put(&mut w, 20, ItemKind::Furnace, 16);
    assert!(plan::press_recipe(&w, rules).is_none(), "16 furnaces: kept");
}
