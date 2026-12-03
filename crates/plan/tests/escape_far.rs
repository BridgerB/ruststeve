//! G3 (61c9ec8a pale-garden rs-l01-b13): afloat in a lake with no bank within `BANK_RADIUS` and
//! no wall to notch, the water escape held still ("no bank or notch") until the run ended. A bank
//! past it, within `FAR_BANK_RADIUS`, is taken instead and counted.

use std::sync::Arc;

use data::BlockKind;
use plan::escape::{BANK_RADIUS, Escape, FAR_BANK_RADIUS, TrapKind};
use protocol::S2c;
use protocol::chunk::{Column, Paletted, Section};
use world::{Event, World};

fn state(k: BlockKind) -> u32 {
    k.info().map(|i| i.default_state).unwrap_or(0)
}

fn section(k: BlockKind) -> Section {
    let n = if k == BlockKind::Air { 0 } else { 4096 };
    Section {
        block_count: n,
        fluid_count: if k == BlockKind::Water { 4096 } else { 0 },
        blocks: Paletted::Single(state(k)),
        biomes: Paletted::Single(0),
    }
}

/// Stone to y 47, water from 48 to 63, air over it, chunk columns -1 to 2 each way (a lake 64
/// wide); the feet afloat at (8.5, 62.5, 8.5).
fn lake() -> World {
    let mut sections = vec![section(BlockKind::Stone); 3];
    sections.push(section(BlockKind::Water));
    sections.extend(std::iter::repeat_n(section(BlockKind::Air), 12));
    let col = Arc::new(Column { min_y: 0, sections });
    let mut w = World::new();
    w.step(&Event::Packet(S2c::Login {
        entity_id: 1,
        view_distance: 8,
        simulation_distance: 3,
        dimension_type: 0,
        dimension: "minecraft:overworld".to_owned(),
        game_type: 0,
    }));
    for x in -1..=2 {
        for z in -1..=2 {
            w.step(&Event::Packet(S2c::LevelChunkWithLight {
                x,
                z,
                column: Arc::clone(&col),
            }));
        }
    }
    let pos = [8.5, 62.5, 8.5];
    w.body = Some(physics::Body {
        pos,
        in_water: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(pos);
    w.player.health = Some(20.0);
    w.player.food = Some(20);
    w
}

#[test]
fn a_lake_with_no_near_bank_takes_a_far_one() {
    const { assert!(FAR_BANK_RADIUS > BANK_RADIUS) };
    let mut w = lake();
    // An islet 25 east: stone at the water's top, dry over it.
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos: (33, 63, 8),
        state: state(BlockKind::Stone),
    }));
    let mut e = Escape::new(TrapKind::Water, &w, 0);
    let _ = e.step(&w, 0);
    assert_eq!(e.target, Some((33, 64, 8)), "{}", e.report());
    assert_eq!(e.far_banks, 1);
    assert!(e.report().contains("1 far banks"), "{}", e.report());
}

#[test]
fn a_lake_with_no_bank_in_reach_still_has_none() {
    let w = lake();
    let mut e = Escape::new(TrapKind::Water, &w, 0);
    let _ = e.step(&w, 0);
    assert_eq!(e.target, None, "{}", e.report());
    assert_eq!(e.far_banks, 0);
}

/// Under the lake's source water with stone over it and cobblestone held: no seal is laid (main
/// 47090131067 jungle rs-l00-b00 sealed itself under a lake). Falling water there, as down a shaft
/// cut into an aquifer (blaze wall 11), is still sealed.
#[test]
fn a_source_over_the_head_is_not_sealed_falling_water_is() {
    let at = |level: u32| {
        let mut w = lake();
        let pos = [8.5, 61.0, 8.5];
        w.body = w.body.map(|b| physics::Body {
            pos,
            eye_in_water: true,
            ..b
        });
        w.player.pos = Some(pos);
        w.inventory
            .slots
            .insert(36, (data::ItemKind::Cobblestone, 8));
        w.held = 0;
        w.step(&Event::Packet(S2c::BlockUpdate {
            pos: (8, 64, 8),
            state: state(BlockKind::Stone),
        }));
        let water = BlockKind::Water.info().map(|i| i.first_state).unwrap_or(0);
        w.step(&Event::Packet(S2c::BlockUpdate {
            pos: (8, 63, 8),
            state: water + level,
        }));
        let mut e = Escape::new(TrapKind::Water, &w, 100);
        let (_, act) = e.step(&w, 100);
        (e, act)
    };
    let (e, act) = at(0);
    assert!(
        !matches!(act, Some(world::Act::UseOn { .. })),
        "{act:?} {}",
        e.report()
    );
    assert_eq!(e.seals, 0);
    assert_eq!(e.lake_lids, 1);
    let (e, act) = at(8);
    assert!(
        matches!(act, Some(world::Act::UseOn { .. })),
        "{act:?} {}",
        e.report()
    );
    assert_eq!(e.seals, 1);
    assert_eq!(e.lake_lids, 0);
}
