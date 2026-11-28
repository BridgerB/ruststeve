//! gen-xray, "exposed" means seen (brain/ruststeve/decisions/strict-no-xray.md): `plan::seen` on
//! hand-built worlds. An ore whose only open face is a sealed pocket's air is not exposed and is
//! refused by `exposed_near_seen`; opened to the bot's tunnel it is; a sealed pocket's air is not
//! seen by `cast::seen`; a face round a corner of the bot's own tunnel is seen; a sealed cave
//! bigger than the search's budget is still unseen (a cost cut sees less, never more); ground open
//! to the sky is seen from a sealed pocket, a side pocket off a shaft open to the sky is not.

use std::sync::Arc;

use data::BlockKind;
use plan::seen;
use protocol::S2c;
use protocol::chunk::{Column, Paletted, Section};
use world::{Event, World};

fn state(k: BlockKind) -> u32 {
    k.info().map(|i| i.default_state).unwrap_or(0)
}

fn section(k: BlockKind) -> Section {
    Section {
        block_count: if k == BlockKind::Air { 0 } else { 4096 },
        fluid_count: 0,
        blocks: Paletted::Single(state(k)),
        biomes: Paletted::Single(0),
    }
}

/// Stone from y 0 to 63, air over it, 5 by 5 chunk columns round the origin; the feet at
/// (0, 20, 0) in a carved cell two high.
fn world() -> World {
    let mut w = World::new();
    w.step(&Event::Packet(S2c::Login {
        entity_id: 1,
        view_distance: 8,
        simulation_distance: 3,
        dimension_type: 0,
        dimension: "minecraft:overworld".to_owned(),
        game_type: 0,
    }));
    let mut sections = vec![section(BlockKind::Stone); 4];
    sections.extend(std::iter::repeat_n(section(BlockKind::Air), 12));
    let col = Arc::new(Column { min_y: 0, sections });
    for x in -2..=2 {
        for z in -2..=2 {
            w.step(&Event::Packet(S2c::LevelChunkWithLight {
                x,
                z,
                column: Arc::clone(&col),
            }));
        }
    }
    let pos = [0.5, 20.0, 0.5];
    w.body = Some(physics::Body {
        pos,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(pos);
    set(&mut w, (0, 20, 0), BlockKind::Air);
    set(&mut w, (0, 21, 0), BlockKind::Air);
    w
}

fn set(w: &mut World, c: (i32, i32, i32), k: BlockKind) {
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos: c,
        state: state(k),
    }));
}

/// Iron ore at (5, 20, 0) with a sealed pocket of air east of it, (6..=7, 20..=21, 0).
fn sealed_ore(w: &mut World) {
    set(w, (5, 20, 0), BlockKind::IronOre);
    for x in 6..=7 {
        for y in 20..=21 {
            set(w, (x, y, 0), BlockKind::Air);
        }
    }
}

#[test]
fn ore_facing_only_a_sealed_pocket_is_not_exposed() {
    let mut w = world();
    sealed_ore(&mut w);
    assert!(!seen::exposed(&w, (5, 20, 0)));
    assert_eq!(plan::cast::seen(&w, (5, 20, 0)), None);
    let (near, refused) = plan::exposed_near_seen(&w, &[BlockKind::IronOre]);
    assert!(near.is_empty(), "{near:?}");
    assert_eq!(refused, vec![(5, 20, 0)]);
    assert!(plan::exposed_near(&w, &[BlockKind::IronOre]).is_empty());
}

#[test]
fn ore_opened_to_the_bots_tunnel_is_exposed() {
    let mut w = world();
    sealed_ore(&mut w);
    for x in 1..=4 {
        set(&mut w, (x, 20, 0), BlockKind::Air);
        set(&mut w, (x, 21, 0), BlockKind::Air);
    }
    assert!(seen::exposed(&w, (5, 20, 0)));
    assert_eq!(plan::cast::seen(&w, (5, 20, 0)), Some(BlockKind::IronOre));
    let (near, refused) = plan::exposed_near_seen(&w, &[BlockKind::IronOre]);
    assert_eq!(near, vec![(5, 20, 0)]);
    assert!(refused.is_empty());
}

#[test]
fn a_sealed_pockets_air_is_not_seen() {
    let mut w = world();
    sealed_ore(&mut w);
    assert_eq!(plan::cast::seen(&w, (6, 20, 0)), None);
    // The bot's own cell and the rock round it are seen.
    assert_eq!(plan::cast::seen(&w, (0, 21, 0)), Some(BlockKind::Air));
    assert_eq!(plan::cast::seen(&w, (1, 20, 0)), Some(BlockKind::Stone));
}

#[test]
fn a_face_round_a_corner_of_the_tunnel_is_seen() {
    let mut w = world();
    // East four, then south four: the ore at the end faces the tunnel round the corner.
    for x in 1..=4 {
        set(&mut w, (x, 20, 0), BlockKind::Air);
        set(&mut w, (x, 21, 0), BlockKind::Air);
    }
    for z in 1..=4 {
        set(&mut w, (4, 20, z), BlockKind::Air);
        set(&mut w, (4, 21, z), BlockKind::Air);
    }
    set(&mut w, (4, 20, 5), BlockKind::IronOre);
    assert!(seen::exposed(&w, (4, 20, 5)));
}

#[test]
fn a_sealed_cave_past_the_budget_is_still_unseen() {
    let mut w = world();
    // 12 by 12 by 5 = 720 cells of sealed air, more than the budget; ore in its wall.
    for x in 10..22 {
        for z in 10..22 {
            for y in 20..25 {
                set(&mut w, (x, y, z), BlockKind::Air);
            }
        }
    }
    set(&mut w, (9, 20, 10), BlockKind::IronOre);
    const { assert!(720 > seen::BUDGET) };
    assert!(!seen::exposed(&w, (9, 20, 10)));
}

/// The bot shut in rock (CI 46173188753: a bot sealed in its bunker under the End's floor lost
/// every approach): the ground open to the sky is still seen, a pocket under it is not.
#[test]
fn ground_open_to_the_sky_is_seen_from_a_sealed_pocket() {
    let mut w = world();
    assert!(!seen::to_eye(&w, &[(20, 64, 0)]));
    assert!(seen::sky(&w, (20, 64, 0)));
    assert_eq!(plan::cast::seen(&w, (20, 63, 0)), Some(BlockKind::Stone));
    set(&mut w, (20, 60, 0), BlockKind::Air);
    assert!(!seen::sky(&w, (20, 60, 0)));
    assert_eq!(plan::cast::seen(&w, (20, 60, 0)), None);
    assert_eq!(plan::cast::seen(&w, (20, 59, 0)), None);
}

/// A shaft open to the sky shows its floor; a side pocket off it, under rock, stays unseen until
/// it is joined to the eye (only the face's own open cell is asked for the sky).
#[test]
fn a_shaft_open_to_the_sky_shows_its_floor_not_its_side_pocket() {
    let mut w = world();
    for y in 40..=63 {
        set(&mut w, (10, y, 10), BlockKind::Air);
    }
    set(&mut w, (10, 39, 10), BlockKind::IronOre);
    set(&mut w, (11, 45, 10), BlockKind::Air);
    set(&mut w, (12, 45, 10), BlockKind::IronOre);
    assert!(seen::exposed(&w, (10, 39, 10)));
    assert!(!seen::sky(&w, (11, 45, 10)));
    assert!(!seen::exposed(&w, (12, 45, 10)));
}
