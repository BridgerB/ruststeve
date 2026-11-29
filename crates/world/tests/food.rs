//! Issue 78: a crop's age read from its block state, a fishing bobber's angler, bite and
//! hook, and an animal's love.

use data::BlockKind;
use protocol::metadata::MetaValue;
use protocol::slot::Slot;
use protocol::{C2s, S2c};
use world::{
    Act, BOBBER_BITING, BOBBER_HOOKED, BlockPos, Bobber, CropAge, EVENT_LOVE, Effect, Event,
    LOVE_TICKS, World,
};

/// A world holding `state` at (1, 64, 1), as a `block_update` puts it there.
fn with(state: u32) -> World {
    let mut w = World::new();
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos: (1, 64, 1),
        state,
    }));
    w
}

fn first(kind: BlockKind) -> u32 {
    kind.info().map_or(0, |i| i.first_state)
}

const AT: BlockPos = BlockPos { x: 1, y: 64, z: 1 };

#[test]
fn wheat_counts_its_age_from_its_first_state() {
    let w = with(first(BlockKind::Wheat) + 3);
    assert_eq!(
        w.crop_age(AT),
        Some(CropAge {
            kind: BlockKind::Wheat,
            age: 3,
            max: 7,
        })
    );
    assert!(!w.crop_age(AT).is_some_and(CropAge::ripe));
    let ripe = with(first(BlockKind::Wheat) + 7);
    assert!(ripe.crop_age(AT).is_some_and(CropAge::ripe));
}

#[test]
fn beetroots_grow_to_three_and_carrots_and_potatoes_to_seven() {
    let b = with(first(BlockKind::Beetroots) + 3).crop_age(AT);
    assert_eq!(b.map(|c| (c.age, c.max)), Some((3, 3)));
    for kind in [BlockKind::Carrots, BlockKind::Potatoes] {
        let c = with(first(kind)).crop_age(AT);
        assert_eq!(c.map(|c| (c.kind, c.age, c.max)), Some((kind, 0, 7)));
    }
}

#[test]
fn no_age_for_other_blocks_or_unloaded_ground() {
    assert_eq!(with(first(BlockKind::Stone)).crop_age(AT), None);
    assert_eq!(World::new().crop_age(AT), None);
}

/// A world logged in as entity 7.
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
    w
}

fn hook(w: &mut World, id: i32, owner: i32) {
    w.step(&Event::Packet(S2c::AddFishingHook {
        id,
        uuid: [1; 16],
        x: 4.5,
        y: 62.0,
        z: 0.5,
        velocity: [0.0; 3],
        owner,
    }));
}

fn data(w: &mut World, id: i32, entries: Vec<(u8, MetaValue)>) {
    w.step(&Event::Packet(S2c::SetEntityData { id, entries }));
}

#[test]
fn the_bots_bobber_bites_and_hooks() {
    let mut w = joined();
    hook(&mut w, 30, 99);
    hook(&mut w, 31, 7);
    let (id, e) = w.own_bobber().unwrap();
    assert_eq!(id, 31);
    assert_eq!(e.kind, data::EntityKind::FishingBobber);
    assert_eq!(
        e.bobber,
        Some(Bobber {
            owner: Some(7),
            hooked: None,
            biting: false,
        })
    );
    data(&mut w, 31, vec![(BOBBER_BITING, MetaValue::Bool(true))]);
    assert!(w.own_bobber().unwrap().1.bobber.unwrap().biting);
    // Sent as id + 1: 0 is nothing on the hook.
    data(&mut w, 31, vec![(BOBBER_HOOKED, MetaValue::Int(13))]);
    assert_eq!(w.own_bobber().unwrap().1.bobber.unwrap().hooked, Some(12));
    data(&mut w, 31, vec![(BOBBER_HOOKED, MetaValue::Int(0))]);
    assert_eq!(w.own_bobber().unwrap().1.bobber.unwrap().hooked, None);
    // Another angler's bite is not the bot's.
    data(&mut w, 30, vec![(BOBBER_BITING, MetaValue::Bool(true))]);
    assert_eq!(w.own_bobber().unwrap().0, 31);
    w.step(&Event::Packet(S2c::RemoveEntities { ids: vec![31] }));
    assert!(w.own_bobber().is_none());
}

fn add(w: &mut World, id: i32, kind: data::EntityKind) {
    w.step(&Event::Packet(S2c::AddEntity {
        id,
        uuid: [2; 16],
        kind: kind.id(),
        x: 0.5,
        y: 64.0,
        z: 0.5,
        velocity: [0.0; 3],
    }));
}

#[test]
fn hearts_put_an_animal_in_love_for_its_love_time() {
    let mut w = joined();
    add(&mut w, 20, data::EntityKind::Cow);
    add(&mut w, 21, data::EntityKind::Zombie);
    assert!(!w.in_love(&w.entities[&20]));
    for id in [20, 21] {
        w.step(&Event::Packet(S2c::EntityEvent {
            id,
            status: EVENT_LOVE,
        }));
    }
    let now = w.session.server_ticks;
    assert_eq!(w.entities[&20].in_love_until, Some(now + LOVE_TICKS));
    assert!(w.in_love(&w.entities[&20]));
    assert_eq!(w.entities[&21].in_love_until, None);
}

#[test]
fn a_rod_use_casts_then_reels_its_bobber_once() {
    let mut w = joined();
    // A use with no rod held is not a rod's.
    w.step(&Event::Act(Act::UseItem));
    assert_eq!((w.rod_casts, w.rod_reels, w.last_rod), (0, 0, None));
    w.step(&Event::Packet(S2c::ContainerSetSlot {
        window: 0,
        state_id: 1,
        slot: 36,
        item: Slot::item(data::ItemKind::FishingRod.id(), 1),
    }));
    let out = w.step(&Event::Act(Act::UseItem));
    assert!(matches!(
        out[..],
        [Effect::Send(C2s::UseItem { hand: 0, .. })]
    ));
    assert_eq!((w.rod_casts, w.rod_reels), (1, 0));
    assert_eq!(w.last_rod.map(|r| r.reeled), Some(None));
    hook(&mut w, 31, 7);
    assert!(!w.reeled(31));
    w.step(&Event::Act(Act::UseItem));
    assert_eq!((w.rod_casts, w.rod_reels), (1, 1));
    assert!(w.reeled(31));
}

#[test]
fn a_hook_with_no_owner_names_itself() {
    let mut w = joined();
    hook(&mut w, 32, 32);
    assert_eq!(w.entities[&32].bobber.and_then(|b| b.owner), None);
    assert!(w.own_bobber().is_none());
}
