//! Issue 78: the ledger's food facts (`Fact::Forage`): a rod cast, the bot's own bobber biting,
//! the catch, a crop seen at its age, an animal's hearts.

use data::{BlockKind, EntityKind, ItemKind};
use observe::{CROP_EVERY, Fact, Forage, diff, snapshot};
use protocol::S2c;
use protocol::metadata::MetaValue;
use protocol::slot::Slot;
use world::{Act, BOBBER_BITING, EVENT_LOVE, Event, World};

fn joined() -> World {
    let mut w = World::new();
    w.step(&Event::Packet(S2c::Login {
        entity_id: 7,
        view_distance: 8,
        simulation_distance: 3,
        dimension_type: 0,
        dimension: "minecraft:overworld".to_owned(),
        game_type: 0,
    }));
    w.step(&Event::Packet(S2c::PlayerPosition {
        teleport_id: 1,
        x: 0.5,
        y: 64.0,
        z: 0.5,
        yaw: 0.0,
        pitch: 0.0,
        flags: 0,
    }));
    w
}

fn first(kind: BlockKind) -> u32 {
    kind.info().map_or(0, |i| i.first_state)
}

fn block(w: &mut World, pos: (i32, i32, i32), state: u32) {
    w.step(&Event::Packet(S2c::BlockUpdate { pos, state }));
}

/// The facts of one change made by `f`, between snapshots before and after it.
fn facts_of(w: &mut World, f: impl FnOnce(&mut World)) -> Vec<Fact> {
    let a = snapshot(w);
    f(w);
    let mut b = snapshot(w);
    diff(&a, &mut b, w).into_iter().map(|s| s.fact).collect()
}

fn forage(facts: &[Fact]) -> Vec<Forage> {
    facts
        .iter()
        .filter_map(|f| {
            if let Fact::Forage(x) = f {
                Some(x.clone())
            } else {
                None
            }
        })
        .collect()
}

#[test]
fn a_cast_a_bite_and_a_catch_are_in_the_ledger() {
    let mut w = joined();
    w.step(&Event::Packet(S2c::ContainerSetSlot {
        window: 0,
        state_id: 1,
        slot: 36,
        item: Slot::item(ItemKind::FishingRod.id(), 1),
    }));
    let cast = facts_of(&mut w, |w| {
        w.step(&Event::Act(Act::UseItem));
    });
    assert_eq!(forage(&cast), vec![Forage::Cast { casts: 1 }]);
    assert_eq!(Fact::Forage(Forage::Cast { casts: 1 }).line(), "fish cast");
    w.step(&Event::Packet(S2c::AddFishingHook {
        id: 31,
        uuid: [1; 16],
        x: 4.5,
        y: 62.0,
        z: 0.5,
        velocity: [0.0; 3],
        owner: 7,
    }));
    let bite = facts_of(&mut w, |w| {
        w.step(&Event::Packet(S2c::SetEntityData {
            id: 31,
            entries: vec![(BOBBER_BITING, MetaValue::Bool(true))],
        }));
    });
    assert_eq!(forage(&bite), vec![Forage::Bite { bobber: 31 }]);
    // Still biting on the next look: no second bite.
    assert!(forage(&facts_of(&mut w, |_| {})).is_empty());
    w.step(&Event::Act(Act::UseItem));
    let catch = facts_of(&mut w, |w| {
        w.step(&Event::Packet(S2c::ContainerSetSlot {
            window: 0,
            state_id: 2,
            slot: 37,
            item: Slot::item(ItemKind::Salmon.id(), 1),
        }));
    });
    let want = Forage::Catch {
        item: "salmon".to_owned(),
        count: 1,
    };
    assert_eq!(forage(&catch), vec![want.clone()]);
    assert_eq!(Fact::Forage(want).line(), "fish catch salmon x1");
}

#[test]
fn an_item_long_after_a_reel_is_no_catch() {
    let mut w = joined();
    w.step(&Event::Packet(S2c::ContainerSetSlot {
        window: 0,
        state_id: 1,
        slot: 36,
        item: Slot::item(ItemKind::FishingRod.id(), 1),
    }));
    w.step(&Event::Act(Act::UseItem));
    w.step(&Event::Packet(S2c::AddFishingHook {
        id: 31,
        uuid: [1; 16],
        x: 4.5,
        y: 62.0,
        z: 0.5,
        velocity: [0.0; 3],
        owner: 7,
    }));
    w.step(&Event::Act(Act::UseItem));
    w.ticks += observe::CATCH_TICKS + 1;
    let late = facts_of(&mut w, |w| {
        w.step(&Event::Packet(S2c::ContainerSetSlot {
            window: 0,
            state_id: 2,
            slot: 37,
            item: Slot::item(ItemKind::Salmon.id(), 1),
        }));
    });
    assert!(forage(&late).is_empty(), "{late:?}");
}

#[test]
fn a_crop_is_seen_once_per_age_and_only_with_an_open_face() {
    let mut w = joined();
    // Wheat at age 3 two east, air over it; carrots three west closed in by stone.
    block(&mut w, (2, 64, 0), first(BlockKind::Wheat) + 3);
    block(&mut w, (2, 65, 0), first(BlockKind::Air));
    block(&mut w, (-3, 64, 0), first(BlockKind::Carrots) + 7);
    for (x, y, z) in [(-4, 64, 0), (-2, 64, 0), (-3, 63, 0), (-3, 65, 0)] {
        block(&mut w, (x, y, z), first(BlockKind::Stone));
    }
    for (x, y, z) in [(-3, 64, 1), (-3, 64, -1)] {
        block(&mut w, (x, y, z), first(BlockKind::Stone));
    }
    w.ticks = CROP_EVERY;
    let seen = facts_of(&mut w, |_| {});
    let want = Forage::Crop {
        kind: "wheat".to_owned(),
        age: 3,
        max: 7,
        cell: [2, 64, 0],
    };
    assert_eq!(forage(&seen), vec![want.clone()]);
    assert_eq!(Fact::Forage(want).line(), "crop wheat 3/7 at 2,64,0");
    // Between scans the crops are carried, and nothing is told again.
    let a = snapshot(&w);
    let mut b = snapshot(&w);
    diff(&a, &mut b, &w);
    w.ticks += 1;
    let mut c = snapshot(&w);
    let between: Vec<Fact> = diff(&b, &mut c, &w).into_iter().map(|s| s.fact).collect();
    assert!(forage(&between).is_empty());
    assert_eq!(c.crops.get(&[2, 64, 0]), Some(&3));
    // It grows: a fact at the next scan.
    block(&mut w, (2, 64, 0), first(BlockKind::Wheat) + 5);
    w.ticks = 2 * CROP_EVERY;
    let mut d = snapshot(&w);
    let grown: Vec<Fact> = diff(&c, &mut d, &w).into_iter().map(|s| s.fact).collect();
    assert!(
        matches!(forage(&grown)[..], [Forage::Crop { age: 5, .. }]),
        "{grown:?}"
    );
}

#[test]
fn hearts_on_an_animal_are_in_the_ledger() {
    let mut w = joined();
    w.step(&Event::Packet(S2c::AddEntity {
        id: 20,
        uuid: [2; 16],
        kind: EntityKind::Cow.id(),
        x: 2.5,
        y: 64.0,
        z: 0.5,
        velocity: [0.0; 3],
    }));
    let love = facts_of(&mut w, |w| {
        w.step(&Event::Packet(S2c::EntityEvent {
            id: 20,
            status: EVENT_LOVE,
        }));
    });
    let want = Forage::Love {
        id: 20,
        kind: EntityKind::Cow,
    };
    assert_eq!(forage(&love), vec![want.clone()]);
    assert_eq!(Fact::Forage(want).line(), "love cow 20");
}
