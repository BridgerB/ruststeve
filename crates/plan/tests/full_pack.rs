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
        ItemKind::Stone,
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

/// A birch log on the cursor with the pack full (lane 2 of race 48557168811): it swaps with the
/// first leftover's slot, then the leftover on the cursor is thrown out of the window.
#[test]
fn a_stack_on_the_cursor_swaps_into_a_leftover_slot_and_the_leftover_goes() {
    let mut p = Plan::with_table(Aim::Race, table());
    let mut w = full(true);
    w.step(&Event::Packet(S2c::SetCursorItem {
        item: Slot::Item {
            item: ItemKind::BirchLog.id(),
            count: 1,
            wear: Wear {
                damage: None,
                max_damage: None,
            },
        },
    }));
    assert!(w.inventory.carried.is_some());
    let t = p.sacrifice_slot(&w, 100);
    assert!(matches!(t, Some(Task::Idle)), "{t:?}");
    assert!(
        p.acts.iter().any(|a| matches!(
            a,
            Act::Click {
                slot: 20,
                button: 0,
                mode: 0
            }
        )),
        "{:?}",
        p.acts
    );
}

/// 301 cobblestone in five slots and no leftover kind: the smallest stack goes (a full stack's
/// worth stays beside it); 40 cobblestone alone is kept.
#[test]
fn a_surplus_stack_of_stone_goes_from_a_full_pack() {
    let mut p = Plan::with_table(Aim::Race, table());
    let mut w = full(false);
    put(&mut w, 21, ItemKind::Cobblestone, 64);
    put(&mut w, 22, ItemKind::Cobblestone, 64);
    put(&mut w, 23, ItemKind::Cobblestone, 13); // with slot 11's 3: 144 held
    let t = p.sacrifice_slot(&w, 100);
    assert!(matches!(t, Some(Task::Idle)), "{t:?}");
    assert!(
        p.acts.iter().any(|a| matches!(
            a,
            Act::Click {
                slot: 11,
                button: 1,
                mode: 4
            }
        )),
        "{:?}",
        p.acts
    );
    let mut q = Plan::with_table(Aim::Race, table());
    let mut w2 = full(false);
    put(&mut w2, 11, ItemKind::Cobblestone, 40);
    assert!(q.sacrifice_slot(&w2, 100).is_none());
}

/// A full pack in rock (no heading open to throw along, no sky) with a pickaxe: stairs up, three
/// times at most in a run.
#[test]
fn a_full_pack_in_rock_climbs_to_open_ground_before_throwing() {
    let mut p = Plan::with_table(Aim::Race, table());
    let mut w = full(true);
    put(&mut w, 9, ItemKind::StonePickaxe, 1);
    w.step(&Event::Packet(S2c::PlayerPosition {
        teleport_id: 1,
        x: 0.5,
        y: 5.0,
        z: 0.5,
        yaw: 0.0,
        pitch: 0.0,
        flags: 0,
    }));
    // No terrain loaded: every cell is shut, so each look finds a cell to dig first.
    for n in 1..=8 {
        let t = p.full_to_open_ground(&w, 100 * n);
        assert!(matches!(t, Some(Task::Dig(_))), "{n} {t:?} {:#?}", p.events);
    }
    for n in 9..=11 {
        let t = p.full_to_open_ground(&w, 100 * n);
        assert!(
            matches!(t, Some(Task::Stairs(_))),
            "{n} {t:?} {:#?}",
            p.events
        );
    }
    assert!(p.full_to_open_ground(&w, 1200).is_none());
    assert!(
        p.events
            .iter()
            .any(|e| e.what.starts_with("full pack: no room to throw, stairs up")),
        "{:?}",
        p.events
    );
}
