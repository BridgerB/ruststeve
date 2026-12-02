//! A snapshot's seeded memory is distrusted until seen (gen-seeded): `Memory::distrust_seeded`.

use data::BlockKind;
use memory::sight::Source;
use memory::{Cell, Memory, Seen, SeenSource};

const OVER: &str = "minecraft:overworld";

fn state(kind: BlockKind) -> u32 {
    kind.info().map(|i| i.default_state).unwrap_or(0)
}

fn seen(pos: Cell, kind: BlockKind) -> Seen {
    let air = Some(state(BlockKind::Air));
    Seen::check(OVER, pos, state(kind), [air; 6], Some(Source::Ray)).unwrap()
}

/// A lit portal's six inside cells, x 0 and 1, y 64 to 66, at z `z`.
fn portal(m: &mut Memory, x: i32, z: i32) -> Vec<Cell> {
    let cells: Vec<Cell> = (0..2)
        .flat_map(|dx| (64..67).map(move |y| (x + dx, y, z)))
        .collect();
    for c in &cells {
        m.record(seen(*c, BlockKind::NetherPortal), 1);
    }
    m.record(seen((x - 1, 64, z), BlockKind::Obsidian), 1);
    cells
}

/// The memory an old snapshot held: a spawner sealed in rock (recorded under the old rule), a
/// lava source, an unopened chest and an opened one, the bot's own portal (its
/// trail through the frame) and another bot's portal 60 off with no trail near it.
fn old_snapshot() -> Memory {
    let mut m = Memory::new();
    m.record(seen((40, 20, 40), BlockKind::Spawner), 1);
    let lava = SeenSource::check(
        OVER,
        (10, 30, 10),
        state(BlockKind::Lava),
        [Some(state(BlockKind::Air)); 6],
        Some(Source::Ray),
    )
    .unwrap();
    m.record_source(lava);
    m.record(seen((20, 64, 20), BlockKind::Chest), 1);
    m.record(seen((22, 64, 20), BlockKind::Chest), 1);
    m.chest_contents(OVER, (22, 64, 20), &[], 5);
    portal(&mut m, 0, 0);
    portal(&mut m, 60, 0);
    m.trail_mut().walk(OVER, (0, 64, 0));
    m
}

#[test]
fn seeded_sightings_leave_every_index_but_the_bots_own_acts() {
    let mut m = old_snapshot();
    let counts = m.distrust_seeded();
    // The spawner, the unopened chest and the other bot's portal (six cells and its obsidian).
    assert_eq!(counts.sightings, 1 + 1 + 6 + 1, "{counts:?}");
    assert_eq!(counts.sources, 1);
    assert_eq!(counts.portals_trusted, 1);
    assert_eq!(counts.portals_untrusted, 1);
    assert_eq!(counts.chests_trusted, 1);
    // Out of every index: no planner can find them.
    assert!(m.latest(OVER, (40, 20, 40)).is_none());
    assert!(!m.has_seen(BlockKind::Spawner));
    assert_eq!(
        m.indexed_in_column(OVER, 2, 2, BlockKind::Spawner),
        Some(vec![])
    );
    assert!(
        m.sources_near(OVER, memory::Fluid::Lava, 0, 0, 1)
            .is_empty()
    );
    assert!(m.chest(OVER, (20, 64, 20)).is_none());
    assert!(m.latest(OVER, (60, 64, 0)).is_none());
    // The bot's own acts stay: its portal (trail through the frame), the frame, the opened chest.
    assert!(
        m.latest(OVER, (0, 65, 0))
            .is_some_and(|s| s.state == state(BlockKind::NetherPortal))
    );
    assert!(m.latest(OVER, (-1, 64, 0)).is_some());
    assert!(m.chest(OVER, (22, 64, 20)).is_some());
    assert_eq!(m.latest_index(), &m.refold_latest());
    assert_eq!(m.untrusted_len(), 1 + 1 + 6 + 1 + 1);
}

#[test]
fn a_seeded_sighting_a_source_sees_again_is_admitted_and_used() {
    let mut m = old_snapshot();
    m.distrust_seeded();
    assert!(m.admitted_seeded().is_empty());
    assert!(m.record(seen((40, 20, 40), BlockKind::Spawner), 9));
    assert!(m.has_seen(BlockKind::Spawner));
    assert_eq!(
        m.indexed_in_column(OVER, 2, 2, BlockKind::Spawner),
        Some(vec![(40, 20, 40)])
    );
    let admitted = m.admitted_seeded();
    assert_eq!(admitted.len(), 1);
    assert_eq!(admitted[0].pos, (40, 20, 40));
    assert_eq!(admitted[0].kind, Some(BlockKind::Spawner));
}

#[test]
fn a_fresh_memory_is_not_distrusted_by_running() {
    let mut m = Memory::new();
    m.record(seen((1, 64, 1), BlockKind::Spawner), 1);
    assert!(m.seed_counts().is_none());
    assert!(m.has_seen(BlockKind::Spawner));
}
