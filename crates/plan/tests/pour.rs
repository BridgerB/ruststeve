//! Issue 85c (docs/problems/potions.md wall 5): glass bottles filled from the held water bucket,
//! poured into a hole dug beside the feet, on a hand-built stone field.

use std::sync::Arc;

use data::{BlockKind, ItemKind};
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

/// Stone up to y 64, air over it, chunks -4 to 4 of the overworld at noon; the bot at
/// (0.5, 64, 0.5), fed, holding an iron pickaxe, three glass bottles and a water bucket.
fn field() -> World {
    let mut sections: Vec<Section> = (0..4).map(|_| section(BlockKind::Stone)).collect();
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
    for x in -4..=4 {
        for z in -4..=4 {
            w.step(&Event::Packet(S2c::LevelChunkWithLight {
                x,
                z,
                column: Arc::clone(&col),
            }));
        }
    }
    let pos = [0.5, 64.0, 0.5];
    w.body = Some(physics::Body {
        pos,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(pos);
    w.player.health = Some(20.0);
    w.player.food = Some(20);
    w.player.saturation = Some(5.0);
    w.inventory.slots.insert(36, (ItemKind::IronPickaxe, 1));
    w.inventory.slots.insert(37, (ItemKind::GlassBottle, 3));
    w.inventory.slots.insert(38, (ItemKind::WaterBucket, 1));
    for _ in 0..64 {
        w.look_round();
    }
    w
}

fn set(w: &mut World, c: (i32, i32, i32), k: BlockKind) {
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos: c,
        state: state(k),
    }));
}

/// The hole is a straight neighbour one under the floor, stone under it and air over it; with
/// water beside that cell, the next neighbour; with no full block, none.
#[test]
fn the_hole_is_beside_the_feet_under_the_floor() {
    let mut w = field();
    assert_eq!(plan::brew::pour_hole(&w), Some((1, 63, 0)));
    set(&mut w, (2, 63, 0), BlockKind::Water);
    assert_eq!(plan::brew::pour_hole(&w), Some((-1, 63, 0)));
    for c in [(-1, 63, 0), (0, 63, 1), (0, 63, -1)] {
        set(&mut w, c, BlockKind::Obsidian);
    }
    assert_eq!(plan::brew::pour_hole(&w), None);
}

/// A race bot in the overworld with glass bottles and a water bucket digs the hole first, noted.
#[test]
fn bottles_and_a_bucket_begin_with_the_hole() {
    let mut w = field();
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let goals: plan::make::Goals = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let mut p = plan::Plan::with_table(
        plan::Aim::Race,
        Arc::new(plan::make::Table::new(&goals).unwrap()),
    );
    p.stocked = true;
    p.potions.rules.off = false; // brewing is parked off on main (issue 85o); these test it on
    for t in 0..3 {
        w.ticks = t;
        w.session.server_ticks = t;
        p.step(&w);
    }
    let all: Vec<String> = p
        .events_since(0)
        .iter()
        .map(|e| format!("{}: {} ({})", e.tick, e.what, e.why))
        .collect();
    assert!(
        all.iter()
            .any(|n| n.contains("bottle water: dig a hole at (1, 63, 0)")),
        "{all:#?}"
    );
    assert_eq!(p.potions.pour, Some((1, 63, 0)));
}

/// Issue 85h: the body standing in the dug hole leaves no room for the water: the hole is given
/// up, noted, and no pour sent (race 47423559885's b00 poured NoRoom to the detour's cap).
#[test]
fn a_hole_the_body_stands_in_is_given_up() {
    let mut w = field();
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let goals: plan::make::Goals = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let mut p = plan::Plan::with_table(
        plan::Aim::Race,
        Arc::new(plan::make::Table::new(&goals).unwrap()),
    );
    p.stocked = true;
    p.potions.rules.off = false; // brewing is parked off on main (issue 85o); these test it on
    set(&mut w, (1, 63, 0), BlockKind::Air);
    let pos = [1.5, 63.0, 0.5];
    w.body = Some(physics::Body {
        pos,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(pos);
    p.potions.pour = Some((1, 63, 0));
    p.potions.pours = 1;
    w.ticks = 0;
    w.session.server_ticks = 0;
    p.step(&w);
    let all: Vec<String> = p
        .events_since(0)
        .iter()
        .map(|e| format!("{}: {} ({})", e.tick, e.what, e.why))
        .collect();
    assert!(
        all.iter()
            .any(|n| n
                .contains("bottle water: the hole (1, 63, 0) given up (the body stands in it)")),
        "{all:#?}"
    );
    assert!(
        !all.iter()
            .any(|n| n.contains("pour the bucket into (1, 63, 0)")),
        "{all:#?}"
    );
}

/// The pour into the dug hole is a use of the bucket along the look (a bucket has no use on a
/// block), the look down at the hole's floor (race 47285061796: 14 pours sent as uses on a block,
/// none poured).
#[test]
fn the_pour_is_a_use_along_the_look_into_the_hole() {
    let mut w = field();
    w.inventory.slots.insert(36, (ItemKind::WaterBucket, 1));
    w.inventory.slots.remove(&38);
    set(&mut w, (1, 63, 0), BlockKind::Air);
    let mut p =
        plan::place::Place::into_cell(BlockKind::Water, ItemKind::WaterBucket, (1, 63, 0), 0);
    let (yaw, pitch) = p.bucket_look(&w).unwrap();
    assert!(pitch > 45.0, "{pitch}");
    // Facing +x: Minecraft's yaw for east is -90.
    assert!((yaw + 90.0).abs() < 1.0, "{yaw}");
    let (act, _) = p.step(&w, 0);
    assert_eq!(act, Some(world::Act::UseItem));
}
