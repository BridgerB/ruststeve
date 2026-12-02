//! A snapshot's seeded memory is untrusted until seen (gen-seeded,
//! brain/ruststeve/decisions/strict-no-xray.md): a seeded spawner sealed in rock is never found,
//! another bot's lit portal through rock is refused, and the bot's own portal (its trail through
//! the frame) stays the way home though out of sight; the planner notes it all.

use std::sync::Arc;

use data::BlockKind;
use memory::sight::Source;
use memory::{Memory, Seen};
use plan::{Aim, Plan};
use protocol::S2c;
use protocol::chunk::{Column, Paletted, Section};
use world::{Event, World};

const OVER: &str = "minecraft:overworld";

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

fn set(w: &mut World, c: (i32, i32, i32), k: BlockKind) {
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos: c,
        state: state(k),
    }));
}

/// Stone from y 0 to 63, air over it, 11 by 11 chunk columns round the origin; the feet at
/// (0, 20, 0) in a carved cell two high, shut in the rock: nothing on the surface is in sight.
fn world() -> World {
    let mut w = World::new();
    w.step(&Event::Packet(S2c::Login {
        entity_id: 1,
        view_distance: 8,
        simulation_distance: 3,
        dimension_type: 0,
        dimension: OVER.to_owned(),
        game_type: 0,
    }));
    let mut sections = vec![section(BlockKind::Stone); 4];
    sections.extend(std::iter::repeat_n(section(BlockKind::Air), 12));
    let col = Arc::new(Column { min_y: 0, sections });
    for x in -5..=5 {
        for z in -5..=5 {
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

fn seen(pos: (i32, i32, i32), kind: BlockKind) -> Seen {
    let air = Some(state(BlockKind::Air));
    Seen::check(OVER, pos, state(kind), [air; 6], Some(Source::Ray)).unwrap()
}

/// A lit portal's six inside cells, x and x + 1, y 64 to 66, at z.
fn portal(m: &mut Memory, x: i32, z: i32) {
    for dx in 0..2 {
        for y in 64..67 {
            m.record(seen((x + dx, y, z), BlockKind::NetherPortal), 1);
        }
    }
}

/// What an old snapshot's memory held: a spawner sealed in the rock 40 off (recorded under the
/// old rule), the bot's own lit portal on the surface 60 off with its trail through it, and
/// another bot's lit portal 60 off the other way with no trail near it. Seeded as a race seeds
/// a snapshot's (`bot::run`: `distrust_seeded`, then `reindex`).
fn seeded() -> World {
    let mut w = world();
    let mut m = Memory::new();
    m.record(seen((40, 30, 40), BlockKind::Spawner), 1);
    portal(&mut m, 60, 0);
    portal(&mut m, 0, 60);
    m.trail_mut().walk(OVER, (60, 64, 0));
    w.memory = m;
    w.memory.distrust_seeded();
    w.memory.reindex();
    w
}

#[test]
fn a_seeded_spawner_sealed_in_rock_is_never_found() {
    let w = seeded();
    assert!(world::stage::kind_near(&w, BlockKind::Spawner, 8).is_empty());
    assert!(!w.memory.has_seen(BlockKind::Spawner));
}

#[test]
fn another_bots_lit_portal_through_rock_is_refused_and_the_bots_own_is_the_way_home() {
    let w = seeded();
    let portals = world::stage::kind_near(&w, BlockKind::NetherPortal, 8);
    assert!(
        portals.iter().all(|c| c.0 >= 60 && c.2 == 0),
        "another bot's portal was kept: {portals:?}"
    );
    assert_eq!(portals.len(), 6, "{portals:?}");
    let counts = w.memory.seed_counts().unwrap();
    assert_eq!(counts.portals_trusted, 1);
    assert_eq!(counts.portals_untrusted, 1);
}

#[test]
fn the_planner_notes_the_seeded_memory() {
    let w = seeded();
    let mut p = Plan::new(Aim::Fortress);
    p.step(&w);
    let notes: Vec<String> = p
        .events_since(0)
        .iter()
        .map(|e| format!("{} ({})", e.what, e.why))
        .collect();
    let has = |s: &str| notes.iter().any(|n| n.contains(s));
    assert!(has("memory: seeded memory: 7 sightings"), "{notes:#?}");
    assert!(has("1 lit portals trusted"), "{notes:#?}");
    assert!(
        has("memory: seeded sighting untrusted (Spawner at (40, 30, 40)"),
        "{notes:#?}"
    );
    p.close(100, "test");
    let closing: Vec<String> = p.events_since(0).iter().map(|e| e.what.clone()).collect();
    assert!(
        closing
            .iter()
            .any(|n| n == "memory: seeded sightings untrusted at the end: 7"),
        "{closing:#?}"
    );
}
