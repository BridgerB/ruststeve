//! Structure markers (issue 84, brain/ruststeve/design/structures.md): blocks that only a
//! generated structure puts in its world (a ruined portal's crying obsidian, a village's bell, a
//! shipwreck's planks in the sea, a desert temple's terracotta), kept when seen with an exposed
//! face. Memory keeps the facts (which marker, where, first seen when); what they add up to (a
//! structure, its kind, its confidence) is the planner's reading (`plan::structures`), from the
//! rules in `config/structures.toml`.
//!
//! **No X-ray.** A marker is recorded only from a `Seen`, the shared seen path every sighting
//! takes; never from unseen chunk data, heightmaps, structure starts or anything the server says
//! about its structures. A marker buried in rock never enters memory.

use std::collections::BTreeMap;

use data::BlockKind;
use data::generated::tags::block_tag;

use crate::{Cell, Memory, NETHER, Seen};

/// The overworld's dimension name.
pub const OVERWORLD: &str = "minecraft:overworld";

/// Kinds that mark a structure in the overworld when seen exposed, besides the `beds` tag and
/// the `planks` tag (planks only with water beside: `PLANKS_NEED_WATER`). Each is placed by a
/// structure's own template or piece and by no overworld feature (the 26.1.2 jar's worldgen;
/// the weight each lends a structure is data, `config/structures.toml`).
pub const OVERWORLD_MARKERS: [BlockKind; 23] = [
    // Ruined portals (`RuinedPortalPiece`, its templates): the frame's crying obsidian, the
    // netherrack and magma it spreads, its gold block. Netherrack and crying obsidian grow in no
    // overworld feature; magma also floors ocean ravines (a weak marker there).
    BlockKind::CryingObsidian,
    BlockKind::Netherrack,
    BlockKind::MagmaBlock,
    BlockKind::GoldBlock,
    // Obsidian is a watched sighting already; kept here too so a portal's frame counts.
    BlockKind::Obsidian,
    // Villages (their house templates): the meeting point's bell, the paths, the job blocks.
    BlockKind::Bell,
    BlockKind::DirtPath,
    BlockKind::Composter,
    BlockKind::SmithingTable,
    BlockKind::FletchingTable,
    BlockKind::CartographyTable,
    BlockKind::Lectern,
    BlockKind::Barrel,
    BlockKind::Smoker,
    BlockKind::BlastFurnace,
    BlockKind::Grindstone,
    BlockKind::Stonecutter,
    BlockKind::Loom,
    BlockKind::HayBlock,
    // Desert temples (`DesertPyramidPiece`): the orange terracotta of its walls and floor, the
    // blue terracotta at the floor's centre over the hidden room, its cut and chiseled sandstone.
    // Badlands grow orange terracotta in bands, never blue, never beside cut sandstone.
    BlockKind::OrangeTerracotta,
    BlockKind::BlueTerracotta,
    BlockKind::CutSandstone,
    BlockKind::ChiseledSandstone,
];

/// Kinds that mark a structure in the Nether when seen exposed: a bastion's gilded blackstone
/// and polished bricks (`BastionPieces`' templates; basalt deltas grow plain blackstone, never
/// these). A fortress is known from nether bricks already (the watched sightings).
pub const NETHER_MARKERS: [BlockKind; 3] = [
    BlockKind::GildedBlackstone,
    BlockKind::PolishedBlackstoneBricks,
    BlockKind::ChiseledPolishedBlackstone,
];

/// Trap kinds kept as markers wherever they are seen: a desert temple's stone pressure plate
/// over its TNT, and tripwire (a jungle temple's). Never stepped on (`plan::path::classify`).
pub const TRAP_MARKERS: [BlockKind; 3] = [
    BlockKind::StonePressurePlate,
    BlockKind::Tripwire,
    BlockKind::TripwireHook,
];

/// Planks count as a marker only with water on a face (a shipwreck's hull in the sea): a
/// village's houses are planks in the open air, and those mark nothing alone.
pub const PLANKS_NEED_WATER: bool = true;

/// Markers kept per chunk column and kind, the first seen: a village's paths run to hundreds of
/// cells, and a count past this adds nothing to what the column is (the biome signs' rule,
/// `SIGNS_KEPT`, halved: a structure marks with a few cells, a biome with thousands).
pub const MARKERS_KEPT: usize = 32;

/// One marker seen: its kind, cell and the server tick it was first recorded.
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Marker {
    pub kind: BlockKind,
    pub pos: Cell,
    pub first_tick: u64,
}

/// One column's markers: each cell's kind and the tick it was first recorded.
type Column = BTreeMap<Cell, (BlockKind, u64)>;

/// The markers seen, by dimension and chunk column, each cell with its kind and first tick.
/// Added in issue 84; older stores read it as empty.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct Markers {
    by_column: BTreeMap<(String, i32, i32), Column>,
    /// Marker faces a column's load left to the look round, the load's rays kept for ores
    /// (`MARKER_RAYS_LEFT`): counted for the ledger.
    #[serde(default)]
    deferred: u64,
}

/// A column's markers are judged by ray at its load only while more than this many of the
/// tick's load rays are left (`sight::LOAD_RAYS`, 4,096): half, so the ores of every column
/// loaded later in the tick keep at least 256 judgements (`RAYS` 8 each). Past it a marker face
/// waits for the look round (every `LOOK_EVERY` 20 ticks). Judge race 46226835620's cold lane
/// mined half main's raw iron (86 against 172) with markers judged before the ores at each load.
pub const MARKER_RAYS_LEFT: usize = crate::sight::LOAD_RAYS / 2;

fn in_tag(tag: &str, kind: BlockKind) -> bool {
    block_tag(tag).is_some_and(|t| t.contains(&kind))
}

/// Whether a kind is a marker in `dimension` (planks before their water check).
pub fn marker_kind(dimension: &str, kind: BlockKind) -> bool {
    if TRAP_MARKERS.contains(&kind) {
        return true;
    }
    if dimension == OVERWORLD {
        return OVERWORLD_MARKERS.contains(&kind) || in_tag("beds", kind) || in_tag("planks", kind);
    }
    dimension == NETHER && NETHER_MARKERS.contains(&kind)
}

/// Whether a block state may be a marker in `dimension`: the world's palette test before a
/// column's scan.
pub fn is_marker(dimension: &str, state: u32) -> bool {
    data::block_of_state(state).is_some_and(|k| marker_kind(dimension, k))
}

fn water(state: Option<u32>) -> bool {
    state.and_then(data::block_of_state) == Some(BlockKind::Water)
}

/// Whether the world should judge this cell as a marker: a marker kind in `dimension`, and
/// planks only with water on a face. Asked before the seen rule spends a ray on it (a village's
/// dry planks are never one).
pub fn wants(dimension: &str, state: u32, neighbours: &[Option<u32>; 6]) -> bool {
    let Some(kind) = data::block_of_state(state) else {
        return false;
    };
    marker_kind(dimension, kind)
        && (!PLANKS_NEED_WATER || !in_tag("planks", kind) || neighbours.iter().any(|n| water(*n)))
}

impl Memory {
    /// Record a marker seen exposed (only a `Seen` can be one: no X-ray). `neighbours` are the
    /// six states `Seen::check` was given, in `neighbours`'s order: planks count only with water
    /// on a face. Returns whether the cell was new.
    pub fn record_marker(
        &mut self,
        seen: &Seen,
        neighbours: [Option<u32>; 6],
        at_tick: u64,
    ) -> bool {
        let Some(kind) = data::block_of_state(seen.state) else {
            return false;
        };
        if !marker_kind(&seen.dimension, kind) {
            return false;
        }
        if PLANKS_NEED_WATER && in_tag("planks", kind) && !neighbours.iter().any(|n| water(*n)) {
            return false;
        }
        let (x, _, z) = seen.pos;
        let column = self
            .structures
            .by_column
            .entry((seen.dimension.clone(), x >> 4, z >> 4))
            .or_default();
        if column.get(&seen.pos).is_some_and(|(k, _)| *k == kind) {
            return false;
        }
        if column.values().filter(|(k, _)| *k == kind).count() >= MARKERS_KEPT {
            return false;
        }
        column.insert(seen.pos, (kind, at_tick));
        true
    }

    /// A marker face left to the look round at a column's load (`MARKER_RAYS_LEFT`).
    pub fn marker_deferred(&mut self) {
        self.structures.deferred += 1;
    }

    /// Marker faces left to the look round so far.
    pub fn markers_deferred(&self) -> u64 {
        self.structures.deferred
    }

    /// A cell seen to hold something other than its marker (dug, burned, replaced): out of the
    /// record. One lookup, so the world may ask it of every cell it looks at again.
    pub fn forget_marker(&mut self, dimension: &str, pos: Cell, now: Option<BlockKind>) {
        let (x, _, z) = pos;
        if let Some(column) =
            self.structures
                .by_column
                .get_mut(&(dimension.to_owned(), x >> 4, z >> 4))
            && column.get(&pos).is_some_and(|(k, _)| Some(*k) != now)
        {
            column.remove(&pos);
        }
    }

    /// Whether a column's record of a marker kind is full (a scan may skip that kind there).
    pub fn markers_full(&self, dimension: &str, cx: i32, cz: i32, kind: BlockKind) -> bool {
        self.structures
            .by_column
            .get(&(dimension.to_owned(), cx, cz))
            .is_some_and(|c| c.values().filter(|(k, _)| *k == kind).count() >= MARKERS_KEPT)
    }

    /// The markers on record in the chunk columns within `radius` columns of `(cx, cz)`, in
    /// column then cell order.
    pub fn markers_near(&self, dimension: &str, cx: i32, cz: i32, radius: i32) -> Vec<Marker> {
        let lo = (dimension.to_owned(), cx - radius, i32::MIN);
        let hi = (dimension.to_owned(), cx + radius, i32::MAX);
        self.structures
            .by_column
            .range(lo..=hi)
            .filter(|((_, _, z), _)| (cz - radius..=cz + radius).contains(z))
            .flat_map(|(_, cells)| {
                cells.iter().map(|(pos, (kind, first_tick))| Marker {
                    kind: *kind,
                    pos: *pos,
                    first_tick: *first_tick,
                })
            })
            .collect()
    }

    /// Every marker on record in a dimension (a test's or a summary's question; the planner asks
    /// `markers_near`).
    pub fn markers(&self, dimension: &str) -> Vec<Marker> {
        self.structures
            .by_column
            .iter()
            .filter(|((d, _, _), _)| d == dimension)
            .flat_map(|(_, cells)| {
                cells.iter().map(|(pos, (kind, first_tick))| Marker {
                    kind: *kind,
                    pos: *pos,
                    first_tick: *first_tick,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Seen by a ray from the eye (the shared seen path's source, gen-xray).
    const RAY: Option<crate::sight::Source> = Some(crate::sight::Source::Ray);

    fn state(kind: BlockKind) -> u32 {
        kind.info().map(|i| i.default_state).unwrap()
    }

    fn open() -> [Option<u32>; 6] {
        let air = Some(state(BlockKind::Air));
        let stone = Some(state(BlockKind::Stone));
        [stone, air, stone, stone, stone, stone]
    }

    fn buried() -> [Option<u32>; 6] {
        [Some(state(BlockKind::Stone)); 6]
    }

    #[test]
    fn a_marker_is_kept_only_when_seen_and_only_where_it_counts() {
        let mut m = Memory::new();
        let crying = state(BlockKind::CryingObsidian);
        // Buried in rock: no `Seen`, so no marker can be made at all.
        assert!(Seen::check(OVERWORLD, (0, 60, 0), crying, buried(), RAY).is_none());
        let seen = Seen::check(OVERWORLD, (0, 60, 0), crying, open(), RAY).unwrap();
        assert!(m.record_marker(&seen, open(), 100));
        assert!(
            !m.record_marker(&seen, open(), 120),
            "the same cell is kept once"
        );
        let near = m.markers_near(OVERWORLD, 0, 0, 1);
        assert_eq!(near.len(), 1);
        assert_eq!(near[0].kind, BlockKind::CryingObsidian);
        assert_eq!(near[0].first_tick, 100);
        // Netherrack marks a ruined portal only in the overworld.
        let rack = state(BlockKind::Netherrack);
        let in_nether = Seen::check(NETHER, (5, 60, 5), rack, open(), RAY).unwrap();
        assert!(!m.record_marker(&in_nether, open(), 130));
        assert!(m.markers(NETHER).is_empty());
    }

    #[test]
    fn planks_mark_only_with_water_beside() {
        let mut m = Memory::new();
        let planks = state(BlockKind::OakPlanks);
        let dry = Seen::check(OVERWORLD, (3, 70, 3), planks, open(), RAY).unwrap();
        assert!(
            !m.record_marker(&dry, open(), 1),
            "a house's planks mark nothing alone"
        );
        let wet = {
            let mut n = buried();
            n[1] = Some(state(BlockKind::Water));
            n
        };
        let sea = Seen::check(OVERWORLD, (3, 50, 3), planks, wet, RAY).unwrap();
        assert!(m.record_marker(&sea, wet, 2));
        assert_eq!(m.markers(OVERWORLD).len(), 1);
    }

    #[test]
    fn a_marker_changed_is_forgotten_and_a_column_keeps_at_most_its_cap() {
        let mut m = Memory::new();
        let path = state(BlockKind::DirtPath);
        for i in 0..(MARKERS_KEPT as i32 + 5) {
            let pos = (i % 16, 64, i / 16);
            if let Some(seen) = Seen::check(OVERWORLD, pos, path, open(), RAY) {
                m.record_marker(&seen, open(), 10);
            }
        }
        assert_eq!(m.markers(OVERWORLD).len(), MARKERS_KEPT);
        assert!(m.markers_full(OVERWORLD, 0, 0, BlockKind::DirtPath));
        m.forget_marker(OVERWORLD, (0, 64, 0), Some(BlockKind::DirtPath));
        assert_eq!(
            m.markers(OVERWORLD).len(),
            MARKERS_KEPT,
            "the same kind stays"
        );
        m.forget_marker(OVERWORLD, (0, 64, 0), Some(BlockKind::Dirt));
        assert_eq!(m.markers(OVERWORLD).len(), MARKERS_KEPT - 1);
    }

    #[test]
    fn a_store_from_before_markers_reads_them_as_empty() {
        let m = Memory::new();
        assert!(m.markers(OVERWORLD).is_empty());
        assert!(is_marker(OVERWORLD, state(BlockKind::Bell)));
        assert!(!is_marker(OVERWORLD, state(BlockKind::Stone)));
        assert!(is_marker(NETHER, state(BlockKind::GildedBlackstone)));
        assert!(is_marker(NETHER, state(BlockKind::StonePressurePlate)));
    }
}
