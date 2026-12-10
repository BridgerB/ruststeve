//! #321 family (race 48548655082): a pack with no main slot free, nothing the keep rule drops,
//! throws away one stack of the cheap leftovers (`slot_sacrifice`) so a craft has a slot.

use data::ItemKind;
use plan::{Aim, Plan, Task};
use protocol::S2c;
use protocol::slot::{Slot, Wear};
use world::{Act, Event, World};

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

/// 36 main slots, each a different kind; `granite` among them in slot 20 when asked.
fn full(with_granite: bool) -> World {
    let kinds = [
        ItemKind::Andesite,
        ItemKind::Dirt,
        ItemKind::Cobblestone,
        ItemKind::CookedBeef,
        ItemKind::CookedChicken,
        ItemKind::CookedMutton,
        ItemKind::CookedPorkchop,
        ItemKind::Furnace,
        ItemKind::Chest,
        ItemKind::Ladder,
        ItemKind::Stick,
        ItemKind::Bucket,
        ItemKind::WaterBucket,
        ItemKind::FlintAndSteel,
        ItemKind::Bow,
        ItemKind::Arrow,
        ItemKind::Shield,
        ItemKind::StoneSword,
        ItemKind::StonePickaxe,
        ItemKind::WoodenPickaxe,
        ItemKind::IronSword,
        ItemKind::IronPickaxe,
        ItemKind::OakPlanks,
        ItemKind::BirchPlanks,
        ItemKind::BirchLog,
        ItemKind::OakLog,
        ItemKind::Coal,
        ItemKind::RawIron,
        ItemKind::IronIngot,
        ItemKind::CraftingTable,
        ItemKind::Torch,
        ItemKind::Sand,
        ItemKind::Flint,
        ItemKind::Bone,
        ItemKind::GrayWool,
        ItemKind::WhiteBed,
    ];
    let mut w = World::new();
    for (i, k) in kinds.iter().enumerate() {
        put(&mut w, 9 + i as i32, *k, 3);
    }
    if with_granite {
        put(&mut w, 20, ItemKind::Granite, 11);
    }
    w
}

#[test]
fn a_full_pack_throws_away_a_cheap_leftover_for_a_craft() {
    let mut p = Plan::with_table(Aim::Race, table());
    let w = full(true);
    let t = p.sacrifice_slot(&w, 100);
    assert!(matches!(t, Some(Task::Idle)), "{t:?}");
    let drops: Vec<_> = p
        .acts
        .iter()
        .filter(|a| {
            matches!(
                a,
                Act::Click {
                    slot: 20,
                    button: 1,
                    mode: 4
                }
            )
        })
        .collect();
    assert_eq!(drops.len(), 1, "{:?}", p.acts);
    assert!(
        p.events.iter().any(|e| e
            .what
            .starts_with("a main slot freed: drop Granite from slot 20")),
        "{:?}",
        p.events
    );
}

#[test]
fn with_no_cheap_leftover_nothing_is_thrown_away() {
    let mut p = Plan::with_table(Aim::Race, table());
    let w = full(false);
    assert!(p.sacrifice_slot(&w, 100).is_none());
    assert!(p.acts.is_empty());
}
