//! #312 (race 48608062956 lane 1): a Nether tunnel never steps down under `LAVA_FLOOR_Y`, the
//! lava sea's depth: the stairs cut there come out in a lava lake the bot has not seen.

use std::collections::BTreeSet;
use std::sync::Arc;

use data::BlockKind;
use plan::tunnel::{self, LAVA_FLOOR_Y};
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

/// Netherrack to y 63, a carved two-high cell at (0, 50, 0), the feet there.
fn nether_rock(dimension: &str) -> World {
    let mut w = World::new();
    w.step(&Event::Packet(S2c::Login {
        entity_id: 1,
        view_distance: 8,
        simulation_distance: 3,
        dimension_type: 0,
        dimension: dimension.to_owned(),
        game_type: 0,
    }));
    let mut sections = vec![section(BlockKind::Netherrack); 4];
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
    // A staircase of open cells down from (0, 50, 0) to y 28, two wide, three high.
    for k in 0..=22 {
        for dx in 0..=1 {
            for y in (50 - k)..=(52 - k) {
                w.step(&Event::Packet(S2c::BlockUpdate {
                    pos: (k + dx, y, 0),
                    state: state(BlockKind::Air),
                }));
            }
        }
    }
    let pos = [0.5, 50.0, 0.5];
    w.body = Some(physics::Body {
        pos,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(pos);
    w
}

#[test]
fn a_nether_tunnel_stops_over_the_lava_sea_and_counts_its_refusals() {
    let goal = (22, 28, 0);
    let w = nether_rock("minecraft:the_nether");
    let r = tunnel::route(&w, (0, 50, 0), &[goal], &BTreeSet::new(), false, 20_000)
        .expect("a route down");
    assert!(
        r.cells.iter().all(|c| c.1 >= LAVA_FLOOR_Y),
        "a cell under the floor: {:?}",
        r.cells
    );
    assert!(r.lava_refused > 0, "{}", r.lava_refused);
    // The same rock in the overworld has no such floor.
    let w = nether_rock("minecraft:overworld");
    let r = tunnel::route(&w, (0, 50, 0), &[goal], &BTreeSet::new(), false, 20_000)
        .expect("a route down");
    assert_eq!(r.lava_refused, 0);
}
