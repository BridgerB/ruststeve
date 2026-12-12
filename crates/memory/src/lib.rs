//! Memory as facts with time (brain/ruststeve/design/memory-sightings.md): sightings of watched
//! blocks, appended when what is at a position changes, never retracted, indexed by position and
//! by chunk column. A port of clojurecraft's `memory.clj` sightings.
//!
//! **No X-ray, by construction.** A `Sighting` can only come from a `Seen`, and a `Seen` can only
//! be made by `Seen::check`, which needs an exposed face (a loaded neighbour whose collision is not
//! a full cube) and, since gen-xray, the `sight::Source` that saw it: a ray from the eye, the
//! eye's flood, or the bot's trail (`sight`). A block buried in rock, or facing only a pocket
//! sealed in rock, can be in a chunk the server sent and still never enter memory
//! (brain/history/hist-no-xray.md, brain/ruststeve/decisions/strict-no-xray.md).

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

// >>> structures (84): structure markers seen exposed (brain/ruststeve/design/structures.md).
pub mod structures;
// <<< structures (84)

use std::collections::{BTreeMap, BTreeSet};

// >>> seen (gen)
pub mod sight;
// <<< seen (gen)

use data::generated::shapes::collision;
use data::generated::tags::block_tag;
use data::types::Collision;
use data::{BlockKind, ItemKind};

/// A block position.
pub type Cell = (i32, i32, i32);

/// The kinds that start a record, besides the `logs` tag: what the plan looks for (tables,
/// furnaces, a fortress's bricks, a spawner, a portal's obsidian, a stronghold's frames and
/// bricks). A position on record is then followed through every change. Water and lava are not
/// cells here: clojurecraft found one fact per fluid cell froze a forest run (600,000 water
/// cells); fluids become per-chunk pools later.
const WATCHED: [BlockKind; 22] = [
    BlockKind::CraftingTable,
    BlockKind::Furnace,
    // A chest (issue 77, brain/ruststeve/design/chests.md): one the bot placed (the server's
    // block update after the place) or one seen with an exposed face. Its contents are known
    // only as its window showed them (`Memory::chest_contents`).
    BlockKind::Chest,
    BlockKind::NetherBricks,
    BlockKind::Spawner,
    BlockKind::Obsidian,
    // A lit portal, walked back to and stepped into (issue 15c).
    BlockKind::NetherPortal,
    // The stronghold (issue 19b): the portal room's frames face its air, so they are seen from
    // chunk data within the view distance (the rule that found nether bricks); the End portal
    // once lit (issue 20).
    BlockKind::EndPortalFrame,
    BlockKind::EndPortal,
    // A stronghold's walls: the sign of its corridors when the dig is near (issue 19f).
    BlockKind::StoneBricks,
    BlockKind::MossyStoneBricks,
    BlockKind::CrackedStoneBricks,
    BlockKind::ChiseledStoneBricks,
    // Infested blocks: never dug (a silverfish comes out of each and wakes others; issue 19f).
    // Their kind is the server's own state, so a bot knows them from the chunk data it sees.
    BlockKind::InfestedStone,
    BlockKind::InfestedCobblestone,
    BlockKind::InfestedStoneBricks,
    BlockKind::InfestedMossyStoneBricks,
    BlockKind::InfestedCrackedStoneBricks,
    BlockKind::InfestedChiseledStoneBricks,
    BlockKind::InfestedDeepslate,
    // >>> pumpkin (issue 80): a pumpkin seen exposed, sheared in place for the carved pumpkin the
    // End's leg wears (its carving then followed as a change at the position).
    BlockKind::Pumpkin,
    // <<< pumpkin
    // >>> potions (issue 85): the brewing stand the bot placed, opened again for each brew.
    BlockKind::BrewingStand,
    // <<< potions
];

// >>> barter (82)
/// Gold for the piglins' barter (issue 82, brain/ruststeve/design/barter.md), watched like
/// `WATCHED` (only a block seen with an exposed face is remembered, `Seen::check`): nether gold
/// ore (2 to 6 nuggets), a gold block (9 ingots; a bastion's treasure) and gilded blackstone (a
/// bastion's walls, a chance of nuggets). Kept apart from `WATCHED`'s fixed-length list so the
/// lists other issues grow do not meet in one line.
const BARTER_WATCHED: [BlockKind; 3] = [
    BlockKind::NetherGoldOre,
    BlockKind::GoldBlock,
    BlockKind::GildedBlackstone,
];
// <<< barter

/// The End's kinds (issue 20b), watched in the End only: end stone is the island's ground and
/// the dragon-immune pillar block (#dragon_immune, the 26.1.2 jar); iron bars cage two spikes;
/// bedrock is each spike's top and the exit portal's (probe 45863427332: 10 bedrock tops, 146
/// bars on this seed). Elsewhere bedrock floors every chunk (and roofs the Nether's): watched
/// there, every column would be "seen" and the heading's seen-columns count would mean nothing
/// (`a_way_only_back_over_the_cut_is_refused_and_said`, CI 45868182237).
const END_WATCHED: [BlockKind; 3] = [BlockKind::EndStone, BlockKind::IronBars, BlockKind::Bedrock];

/// The End's dimension name.
pub const THE_END: &str = "minecraft:the_end";

/// The infested kinds (issue 19b): a block of one of these breaks into a silverfish.
pub const INFESTED: [BlockKind; 7] = [
    BlockKind::InfestedStone,
    BlockKind::InfestedCobblestone,
    BlockKind::InfestedStoneBricks,
    BlockKind::InfestedMossyStoneBricks,
    BlockKind::InfestedCrackedStoneBricks,
    BlockKind::InfestedChiseledStoneBricks,
    BlockKind::InfestedDeepslate,
];

/// The stronghold's brick kinds (issue 19b), infested ones not among them.
pub const STONE_BRICKS: [BlockKind; 4] = [
    BlockKind::StoneBricks,
    BlockKind::MossyStoneBricks,
    BlockKind::CrackedStoneBricks,
    BlockKind::ChiseledStoneBricks,
];

/// Whether a block state is a kind memory watches.
pub fn watched(state: u32) -> bool {
    let Some(kind) = data::block_of_state(state) else {
        return false;
    };
    WATCHED.contains(&kind)
        || BARTER_WATCHED.contains(&kind) // barter (82)
        || block_tag("logs").is_some_and(|logs| logs.contains(&kind))
}

/// Whether a block state is a kind memory watches in `dimension`: `watched`, and in the End
/// its own kinds (`END_WATCHED`).
pub fn watched_in(dimension: &str, state: u32) -> bool {
    watched(state)
        || (dimension == THE_END
            && data::block_of_state(state).is_some_and(|k| END_WATCHED.contains(&k)))
}

/// Whether an `end_portal_frame` state holds an eye (issue 20b): its `eye` property, read from
/// the generated table (the state ids count the last property fastest). Not a frame: false.
/// Probe 45863427332: memory's states of the frontier's 12 frames match RCON's `eye=` exactly
/// (9469, eye=true facing=north; 9473 to 9476 empty).
pub fn frame_has_eye(state: u32) -> bool {
    let Some(info) = data::block_of_state(state)
        .filter(|k| *k == BlockKind::EndPortalFrame)
        .and_then(|k| k.info())
    else {
        return false;
    };
    let Some(at) = info.properties.iter().position(|p| p.name == "eye") else {
        return false;
    };
    let stride: u32 = info
        .properties
        .get(at + 1..)
        .unwrap_or(&[])
        .iter()
        .map(|p| p.values.len() as u32)
        .product();
    let Some(eye) = info.properties.get(at) else {
        return false;
    };
    let n = eye.values.len() as u32;
    let value = state.saturating_sub(info.first_state) / stride.max(1) % n.max(1);
    eye.values.get(value as usize) == Some(&"true")
}

/// Whether a neighbouring cell lets a face be seen: loaded, and not a full cube (air, water,
/// glass, a slab). An unloaded neighbour does not count.
fn see_through(neighbour: Option<u32>) -> bool {
    neighbour
        .and_then(data::block_of_state)
        .and_then(collision)
        .is_some_and(|c| c != Collision::Full)
}

/// A fluid memory keeps as pools (issue 14b).
#[derive(
    serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord,
)]
pub enum Fluid {
    Water,
    Lava,
}

/// Exposed sources kept per chunk column per fluid: one fact per fluid cell froze clojurecraft's
/// forest run (600,000 water cells), so a pool keeps at most this many, the first seen.
pub const POOL_CELLS: usize = 32;

fn source_of(state: u32) -> Option<Fluid> {
    let kind = data::block_of_state(state)?;
    let fluid = match kind {
        BlockKind::Water => Fluid::Water,
        BlockKind::Lava => Fluid::Lava,
        _ => return None,
    };
    // Level 0 is a source; the fluid's states run level 0 to 15 from its default.
    (kind.info().map(|i| i.default_state) == Some(state)).then_some(fluid)
}

/// Whether a cell may hold a fluid source memory keeps: water or lava, level 0.
pub fn fluid_source(state: u32) -> bool {
    source_of(state).is_some()
}

fn air(state: Option<u32>) -> bool {
    state
        .and_then(data::block_of_state)
        .is_some_and(|k| matches!(k, BlockKind::Air | BlockKind::CaveAir | BlockKind::VoidAir))
}

/// A fluid source seen exposed (issue 14b): water with air straight over it (a surface a bucket
/// reaches; cave water under a ceiling is the aquifer trap), lava with an air neighbour. Only
/// `SeenSource::check` makes one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeenSource {
    dimension: String,
    pos: Cell,
    fluid: Fluid,
    by: sight::Source,
}

impl SeenSource {
    /// `neighbours` in `neighbours`'s order: down, up, north, south, west, east; `by` the source
    /// that saw it (gen-xray: `None`, unseen, makes none).
    pub fn check(
        dimension: &str,
        pos: Cell,
        state: u32,
        neighbours: [Option<u32>; 6],
        by: Option<sight::Source>,
    ) -> Option<Self> {
        let by = by?;
        let fluid = source_of(state)?;
        let exposed = match fluid {
            Fluid::Water => air(neighbours[1]),
            Fluid::Lava => neighbours.iter().any(|n| air(*n)),
        };
        exposed.then(|| Self {
            dimension: dimension.to_owned(),
            pos,
            fluid,
            by,
        })
    }
}

/// A block seen with an exposed face. Only `Seen::check` makes one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seen {
    dimension: String,
    pos: Cell,
    state: u32,
    by: sight::Source,
}

impl Seen {
    /// The block at `pos` is seen if any of its six neighbours (their states; `None` where not
    /// loaded) is see-through and a source saw it (`by`, gen-xray: `None` makes none; the
    /// world judges it with `sight::admit`, a fixture names what it stands for).
    pub fn check(
        dimension: &str,
        pos: Cell,
        state: u32,
        neighbours: [Option<u32>; 6],
        by: Option<sight::Source>,
    ) -> Option<Self> {
        let by = by?;
        neighbours.iter().any(|n| see_through(*n)).then(|| Self {
            dimension: dimension.to_owned(),
            pos,
            state,
            by,
        })
    }

    /// The source that saw it.
    pub fn by(&self) -> sight::Source {
        self.by
    }

    pub fn pos(&self) -> Cell {
        self.pos
    }
}

/// One fact: what was at a position, in a dimension, from a server tick on.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Sighting {
    pub dimension: String,
    pub pos: Cell,
    pub state: u32,
    pub at_tick: u64,
}

/// The six face neighbours of a cell, in a fixed order.
pub fn neighbours(pos: Cell) -> [Cell; 6] {
    let (x, y, z) = pos;
    [
        (x, y - 1, z),
        (x, y + 1, z),
        (x, y, z - 1),
        (x, y, z + 1),
        (x - 1, y, z),
        (x + 1, y, z),
    ]
}

/// The sightings and their indexes.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct Memory {
    /// Every sighting, in the order it was made. Never edited or shortened.
    log: Vec<Sighting>,
    /// The latest sighting at each position: an index into `log`.
    latest: BTreeMap<(String, Cell), usize>,
    /// Positions on record, by dimension and chunk column.
    by_column: BTreeMap<(String, i32, i32), BTreeSet<Cell>>,
    /// Every block kind ever sighted, in any dimension: answers "seen nether bricks?" without a
    /// scan of the log (the stage ladder asks every tick). Added in issue 07; older
    /// checkpoints read it as empty.
    #[serde(default)]
    kinds: BTreeSet<BlockKind>,
    /// Exposed fluid sources by dimension, chunk column and fluid, at most `POOL_CELLS` each
    /// (issue 14b). A source gone (scooped, turned to obsidian) is dropped when its cell is seen
    /// again.
    #[serde(default)]
    pools: BTreeMap<(String, i32, i32, Fluid), BTreeSet<Cell>>,
    /// The positions whose latest sighting is one of `INDEXED`, by dimension, chunk column and
    /// kind: the stage ladder and the planner look for spawners, nether bricks and portals in 25
    /// to 289 columns, and a scan of every sighting there took about 130 ms a look inside a
    /// fortress (a real bot fell behind the server and was dropped: race 45350933958 lane 1).
    #[serde(default)]
    by_kind: BTreeMap<(String, i32, i32, BlockKind), BTreeSet<Cell>>,
    /// Set on a store read from before `by_kind` (its index is empty): `indexed_in_column` then
    /// answers `None` and the caller scans, as before.
    #[serde(default = "unindexed")]
    unindexed: bool,
    /// Biome signs seen exposed (issue 17b), by dimension, chunk column and block kind: at most
    /// `SIGNS_KEPT` cells each, so a soul sand valley's thousands of faces stay a small record.
    /// A cell leaves when it is seen to hold something else (`forget_sign`); the columns known
    /// as a forest or a valley stay known. `indexed_in_column` answers sign kinds from here.
    #[serde(default)]
    signs: BTreeMap<(String, i32, i32, BlockKind), BTreeSet<Cell>>,
    /// Nether columns with `FOREST_SIGNS` warped signs seen, in the order each became known.
    #[serde(default)]
    forests: Vec<(i32, i32)>,
    /// Nether columns with `SOUL_SIGNS` soul sand or soul soil seen, in the order each became known.
    #[serde(default)]
    soul_valleys: Vec<(i32, i32)>,
    /// The End's spikes (centre columns, `world::stage::SPIKES`) whose crystal was seen
    /// destroyed: its explosion seen at its spot as it went (issue 20 part 2). Kept here so a
    /// snapshot's resume knows them; an untracked crystal is never one.
    #[serde(default)]
    crystals_destroyed: BTreeSet<(i32, i32)>,
    /// Chests known (issue 77), by dimension and cell: made when a chest's cell is recorded
    /// (placed by the bot or seen exposed), gone when that cell is seen to hold something else.
    #[serde(default)]
    chests: BTreeMap<(String, Cell), ChestSeen>,
    // >>> seen (gen)
    /// The bot's trail (gen-xray): cells it stood in or beside and cells its rays reached, the
    /// "walked" source of what it has seen (`sight::Trail`). Older stores read it as empty.
    #[serde(default)]
    trail: sight::Trail,
    /// Sightings and pool cells admitted, by the source that saw them (`sight::Admitted`).
    #[serde(default)]
    admitted: sight::Admitted,
    // <<< seen (gen)
    // >>> structures (84): markers of generated structures seen exposed (`structures::Markers`):
    // the facts the planner reads a village, a ruined portal or a temple from. Older stores read
    // it as empty.
    #[serde(default)]
    structures: structures::Markers,
    // <<< structures (84)
    // >>> seeded (gen)
    /// What a snapshot seeded that no source of this run has admitted (gen-seeded,
    /// `distrust_seeded`): out of every index, so no planner acts on it until it is seen.
    #[serde(default)]
    untrusted: Untrusted,
    /// Seeded cells admitted this run, oldest first, for the planner's notes. Append-only.
    #[serde(default)]
    admitted_seeded: Vec<SeededCell>,
    // <<< seeded (gen)
}

// >>> seeded (gen)
/// A snapshot's seeded cells no source of this run has admitted, by dimension and cell, and
/// the counts `distrust_seeded` made.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default, PartialEq, Eq)]
struct Untrusted {
    #[serde(default)]
    sightings: BTreeMap<(String, Cell), u32>,
    #[serde(default)]
    sources: BTreeMap<(String, Cell), Fluid>,
    #[serde(default)]
    signs: BTreeMap<(String, Cell), BlockKind>,
    #[serde(default)]
    counts: Option<SeedCounts>,
}

/// A seeded cell: where, and the kind it held.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct SeededCell {
    pub dimension: String,
    pub pos: Cell,
    pub kind: Option<BlockKind>,
}

/// What `distrust_seeded` did at seed: cells made untrusted, and the bot's own acts kept.
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SeedCounts {
    pub sightings: usize,
    pub sources: usize,
    pub signs: usize,
    pub portals_trusted: usize,
    pub portals_untrusted: usize,
    pub chests_trusted: usize,
}

/// How near (Chebyshev, to a portal cell) the bot's own walked trail must pass for a seeded lit
/// portal to be its own (director, 2026-11-28: "within 2 blocks of its frame"; the frame is one
/// block outside the portal cells, and a body crossing stands in them).
pub const PORTAL_TRAIL_NEAR: i32 = 3;

/// The block of a fluid's source.
fn fluid_block(f: Fluid) -> BlockKind {
    match f {
        Fluid::Water => BlockKind::Water,
        Fluid::Lava => BlockKind::Lava,
    }
}
// <<< seeded (gen)

/// A chest the bot knows of (issue 77, brain/ruststeve/design/chests.md). Its contents are only
/// what its window showed, never guessed: `None` until it is opened.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct ChestSeen {
    /// The server tick the chest was first recorded.
    pub seen_tick: u64,
    /// Each kind and its count, as the chest's window last showed them (a kind at 0 is absent).
    pub contents: Option<BTreeMap<ItemKind, i32>>,
    /// The server tick its window last showed them.
    #[serde(default)]
    pub opened_tick: Option<u64>,
}

impl ChestSeen {
    /// How many of a kind the window last showed; `None` for a chest never opened.
    pub fn count(&self, kind: ItemKind) -> Option<i32> {
        self.contents
            .as_ref()
            .map(|c| c.get(&kind).copied().unwrap_or(0))
    }
}

/// Kinds kept in `Memory::by_kind`.
pub const INDEXED: &[BlockKind] = &[
    BlockKind::Spawner,
    BlockKind::NetherBricks,
    BlockKind::NetherPortal,
    // Issue 19b: the stage ladder looks for frames within 8 columns every second.
    BlockKind::EndPortalFrame,
    BlockKind::EndPortal,
    BlockKind::StoneBricks,
    BlockKind::InfestedStone,
    BlockKind::InfestedCobblestone,
    BlockKind::InfestedStoneBricks,
    BlockKind::InfestedMossyStoneBricks,
    BlockKind::InfestedCrackedStoneBricks,
    BlockKind::InfestedChiseledStoneBricks,
    BlockKind::InfestedDeepslate,
    // Issue 20b: the spikes' tops and cages, few cells each (end stone is not indexed: the
    // island's whole surface).
    BlockKind::IronBars,
    BlockKind::Bedrock,
];

fn unindexed() -> bool {
    true
}
/// The Nether, where biome signs are read.
const NETHER: &str = "minecraft:the_nether";

/// A biome a block is a sign of (issue 17b; Bridger 2026-11-24: the bot may know biomes
/// evidenced by blocks it has seen exposed, never the biome of an unseen column). Each kind
/// grows naturally only in its biome's surface and features (the 26.1.2 biome JSONs'
/// `features`: `warped_forest_vegetation`, `crimson_forest_vegetation`; the surface rules'
/// nylium, soul sand and soil, basalt and blackstone).
#[derive(
    serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord,
)]
pub enum Sign {
    /// Warped forest: warped nylium, warped wart block, warped stem and hyphae.
    Warped,
    /// Crimson forest: crimson nylium, nether wart block.
    Crimson,
    /// Soul sand valley: soul sand, soul soil.
    Soul,
    /// Basalt deltas: basalt, blackstone.
    Basalt,
}

/// The biome sign a block kind is, if any.
/// Every sign kind (`sign_of` is `Some` for exactly these).
pub const SIGN_KINDS: [BlockKind; 10] = [
    BlockKind::WarpedNylium,
    BlockKind::WarpedWartBlock,
    BlockKind::WarpedStem,
    BlockKind::WarpedHyphae,
    BlockKind::CrimsonNylium,
    BlockKind::NetherWartBlock,
    BlockKind::SoulSand,
    BlockKind::SoulSoil,
    BlockKind::Basalt,
    BlockKind::Blackstone,
];

pub fn sign_of(kind: BlockKind) -> Option<Sign> {
    match kind {
        BlockKind::WarpedNylium
        | BlockKind::WarpedWartBlock
        | BlockKind::WarpedStem
        | BlockKind::WarpedHyphae => Some(Sign::Warped),
        BlockKind::CrimsonNylium | BlockKind::NetherWartBlock => Some(Sign::Crimson),
        BlockKind::SoulSand | BlockKind::SoulSoil => Some(Sign::Soul),
        BlockKind::Basalt | BlockKind::Blackstone => Some(Sign::Basalt),
        _ => None,
    }
}

/// Whether a state is a biome sign (the cheap palette test before a section scan).
pub fn is_sign(state: u32) -> bool {
    data::block_of_state(state).and_then(sign_of).is_some()
}

/// Warped signs seen in one chunk column that make it a known forest: clojurecraft's threshold
/// (12 `warped_nylium` seen in a chunk, `pearls-rules.edn` `:forest-min-nylium`), kept until a
/// race says otherwise.
pub const FOREST_SIGNS: usize = 12;
/// Cells kept per column and sign: more than `FOREST_SIGNS`, few enough that a column of
/// soul soil costs at most 64 cells.
pub const SIGNS_KEPT: usize = 64;
/// Soul signs seen in one Nether column that make it a known soul sand valley: the forest's
/// threshold, by analogy (soul soil and soul sand also lie under fortresses and in nether wastes
/// patches; 12 exposed in one column is a floor, not a stray block), kept until a race says
/// otherwise.
pub const SOUL_SIGNS: usize = 12;

/// The signs seen in one column, counted (capped at `SIGNS_KEPT` each).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BiomeSigns {
    pub warped: usize,
    pub crimson: usize,
    pub soul: usize,
    pub basalt: usize,
}

impl Memory {
    pub fn new() -> Self {
        Self::default()
    }

    /// Record a seen block. Appended only when it differs from the latest sighting there;
    /// returns whether it was.
    pub fn record(&mut self, seen: Seen, at_tick: u64) -> bool {
        let key = (seen.dimension.clone(), seen.pos);
        // >>> seeded (gen): a seeded cell a source of this run saw is admitted (it is out of
        // `latest`, so the sighting below is appended and used).
        if self.untrusted.sightings.remove(&key).is_some() {
            self.admitted_seeded.push(SeededCell {
                dimension: seen.dimension.clone(),
                pos: seen.pos,
                kind: data::block_of_state(seen.state),
            });
        }
        // <<< seeded (gen)
        if let Some(i) = self.latest.get(&key)
            && self.log.get(*i).is_some_and(|s| s.state == seen.state)
        {
            return false;
        }
        let (x, _, z) = seen.pos;
        self.by_column
            .entry((seen.dimension.clone(), x >> 4, z >> 4))
            .or_default()
            .insert(seen.pos);
        if let Some(kind) = data::block_of_state(seen.state) {
            self.kinds.insert(kind);
        }
        let was = self
            .latest
            .get(&key)
            .and_then(|i| self.log.get(*i))
            .and_then(|s| data::block_of_state(s.state));
        let now = data::block_of_state(seen.state);
        if was != now {
            let chest_key = (seen.dimension.clone(), seen.pos);
            if now == Some(BlockKind::Chest) {
                self.chests.entry(chest_key).or_insert(ChestSeen {
                    seen_tick: at_tick,
                    contents: None,
                    opened_tick: None,
                });
            } else if was == Some(BlockKind::Chest) {
                self.chests.remove(&chest_key);
            }
            if let Some(k) = was.filter(|k| INDEXED.contains(k))
                && let Some(set) =
                    self.by_kind
                        .get_mut(&(seen.dimension.clone(), x >> 4, z >> 4, k))
            {
                set.remove(&seen.pos);
            }
            if let Some(k) = now.filter(|k| INDEXED.contains(k)) {
                self.by_kind
                    .entry((seen.dimension.clone(), x >> 4, z >> 4, k))
                    .or_default()
                    .insert(seen.pos);
            }
        }
        // >>> seen (gen)
        self.admitted.add(seen.by);
        // <<< seen (gen)
        self.latest.insert(key, self.log.len());
        self.log.push(Sighting {
            dimension: seen.dimension,
            pos: seen.pos,
            state: seen.state,
            at_tick,
        });
        true
    }

    /// Keep an exposed source in its pool (issue 14b); returns whether it was added.
    pub fn record_source(&mut self, seen: SeenSource) -> bool {
        // >>> seeded (gen)
        if self
            .untrusted
            .sources
            .remove(&(seen.dimension.clone(), seen.pos))
            .is_some()
        {
            self.admitted_seeded.push(SeededCell {
                dimension: seen.dimension.clone(),
                pos: seen.pos,
                kind: Some(fluid_block(seen.fluid)),
            });
        }
        // <<< seeded (gen)
        let (x, _, z) = seen.pos;
        let pool = self
            .pools
            .entry((seen.dimension, x >> 4, z >> 4, seen.fluid))
            .or_default();
        if pool.len() >= POOL_CELLS {
            return false;
        }
        // >>> seen (gen)
        let new = pool.insert(seen.pos);
        if new {
            self.admitted.add(seen.by);
        }
        new
        // <<< seen (gen)
    }

    /// Whether a column's pool of a fluid is full.
    pub fn pool_full(&self, dimension: &str, cx: i32, cz: i32, fluid: Fluid) -> bool {
        self.pools
            .get(&(dimension.to_owned(), cx, cz, fluid))
            .is_some_and(|p| p.len() >= POOL_CELLS)
    }

    /// The fluid of a source state, if it is one.
    pub fn source_fluid(state: u32) -> Option<Fluid> {
        source_of(state)
    }

    /// A cell no longer holds the source it was kept for: out of every pool.
    pub fn forget_source(&mut self, dimension: &str, pos: Cell) {
        let (x, _, z) = pos;
        for fluid in [Fluid::Water, Fluid::Lava] {
            if let Some(pool) = self
                .pools
                .get_mut(&(dimension.to_owned(), x >> 4, z >> 4, fluid))
            {
                pool.remove(&pos);
            }
        }
    }

    /// Whether a kept (seen) source of a fluid is at `pos`.
    pub fn holds_source(&self, dimension: &str, fluid: Fluid, pos: Cell) -> bool {
        let (x, _, z) = pos;
        self.pools
            .get(&(dimension.to_owned(), x >> 4, z >> 4, fluid))
            .is_some_and(|p| p.contains(&pos))
    }

    /// The kept sources of a fluid in the chunk columns within `radius` columns of `(cx, cz)`.
    pub fn sources_near(
        &self,
        dimension: &str,
        fluid: Fluid,
        cx: i32,
        cz: i32,
        radius: i32,
    ) -> Vec<Cell> {
        let mut out = Vec::new();
        for x in cx - radius..=cx + radius {
            for z in cz - radius..=cz + radius {
                if let Some(pool) = self.pools.get(&(dimension.to_owned(), x, z, fluid)) {
                    out.extend(pool.iter().copied());
                }
            }
        }
        out
    }

    /// Every kept source of a fluid in a dimension, at any distance (fx-gear, the Nether entry:
    /// a lava pool seen while caving for iron is gone back to however far the caving led).
    pub fn sources_all(&self, dimension: &str, fluid: Fluid) -> Vec<Cell> {
        self.pools
            .iter()
            .filter(|((d, _, _, f), _)| d == dimension && *f == fluid)
            .flat_map(|(_, pool)| pool.iter().copied())
            .collect()
    }

    /// Whether a position is on record (so every later change there is followed).
    pub fn on_record(&self, dimension: &str, pos: Cell) -> bool {
        self.latest.contains_key(&(dimension.to_owned(), pos))
    }

    /// The latest sighting at a position.
    pub fn latest(&self, dimension: &str, pos: Cell) -> Option<&Sighting> {
        let i = self.latest.get(&(dimension.to_owned(), pos))?;
        self.log.get(*i)
    }

    /// Whether a block of this kind was ever sighted.
    pub fn has_seen(&self, kind: BlockKind) -> bool {
        self.kinds.contains(&kind)
    }

    /// Every sighting, oldest first.
    pub fn log(&self) -> &[Sighting] {
        &self.log
    }

    /// The latest sighting of every position on record in one chunk column.
    ///
    /// One key is made and reused for every lookup: `latest` makes a `String` a call, and a
    /// fortress column holds thousands of sightings; the spawner and fortress scans of 25 columns
    /// cost about 100 ms (callgrind of a replay of race 45350933958 lane 1, 90% in
    /// `Memory::latest`), and a real bot fell behind the server and was dropped.
    pub fn in_column(&self, dimension: &str, cx: i32, cz: i32) -> Vec<&Sighting> {
        let mut key = (dimension.to_owned(), (0, 0, 0));
        self.by_column
            .get(&(dimension.to_owned(), cx, cz))
            .into_iter()
            .flatten()
            .filter_map(|p| {
                key.1 = *p;
                self.latest.get(&key).and_then(|i| self.log.get(*i))
            })
            .collect()
    }

    /// Build the kind index from the latest sightings, for a store read from before it (a replay
    /// of an old recording asked about the planner's speed today).
    pub fn reindex(&mut self) {
        let mut by_kind: BTreeMap<(String, i32, i32, BlockKind), BTreeSet<Cell>> = BTreeMap::new();
        for ((dim, pos), i) in &self.latest {
            if let Some(k) = self
                .log
                .get(*i)
                .and_then(|s| data::block_of_state(s.state))
                .filter(|k| INDEXED.contains(k))
            {
                by_kind
                    .entry((dim.clone(), pos.0 >> 4, pos.2 >> 4, k))
                    .or_default()
                    .insert(*pos);
            }
        }
        self.by_kind = by_kind;
        self.unindexed = false;
    }

    // >>> seeded (gen)
    /// Distrust what a snapshot seeded (gen-seeded, [[strict-no-xray]]): its sightings may
    /// predate the seen rule (an old snapshot held six spawners 74 to 135 blocks off deep in
    /// rock, never seen: probe 46229738153 on race 46220689423), so every seeded sighting, fluid
    /// source and biome sign leaves the indexes for `untrusted` until a source of this run
    /// admits it (`record`, `record_source`, `record_sign`). Kept, as the bot's own acts: a
    /// chest it opened (it stood at it) and its sighting; a lit portal its own walked trail passes
    /// within `PORTAL_TRAIL_NEAR` of (one it lit or crossed; another bot's on the same server is
    /// not), with that frame's obsidian; the trail and the crystals it saw destroyed. Called once,
    /// at seed, before the run's first checkpoint, so the log stays append-only within a run.
    pub fn distrust_seeded(&mut self) -> SeedCounts {
        let mut counts = SeedCounts::default();
        let log = std::mem::take(&mut self.log);
        let latest = std::mem::take(&mut self.latest);
        let kind_at = |i: usize| log.get(i).and_then(|s| data::block_of_state(s.state));
        let portal_cells: BTreeSet<(String, Cell)> = latest
            .iter()
            .filter(|(_, i)| kind_at(**i) == Some(BlockKind::NetherPortal))
            .map(|(k, _)| k.clone())
            .collect();
        // Each lit portal, its face-joined portal cells: trusted whole or not at all.
        let mut own_portal: BTreeSet<(String, Cell)> = BTreeSet::new();
        let mut grouped: BTreeSet<(String, Cell)> = BTreeSet::new();
        for start in &portal_cells {
            if !grouped.insert(start.clone()) {
                continue;
            }
            let mut group = vec![start.clone()];
            let mut stack = vec![start.clone()];
            while let Some((d, c)) = stack.pop() {
                for n in neighbours(c) {
                    let k = (d.clone(), n);
                    if portal_cells.contains(&k) && grouped.insert(k.clone()) {
                        group.push(k.clone());
                        stack.push(k);
                    }
                }
            }
            if group
                .iter()
                .any(|(d, c)| self.walked_near(d, *c, PORTAL_TRAIL_NEAR))
            {
                counts.portals_trusted += 1;
                own_portal.extend(group);
            } else {
                counts.portals_untrusted += 1;
            }
        }
        let mut keep: BTreeSet<(String, Cell)> = BTreeSet::new();
        for (k, i) in &latest {
            let kind = kind_at(*i);
            let frame = kind == Some(BlockKind::Obsidian)
                && neighbours(k.1)
                    .iter()
                    .any(|n| own_portal.contains(&(k.0.clone(), *n)));
            let opened = kind == Some(BlockKind::Chest)
                && self.chests.get(k).is_some_and(|c| c.opened_tick.is_some());
            if own_portal.contains(k) || frame || opened {
                keep.insert(k.clone());
            } else if let Some(s) = log.get(*i) {
                self.untrusted.sightings.insert(k.clone(), s.state);
                counts.sightings += 1;
            }
        }
        self.log = log
            .into_iter()
            .filter(|s| keep.contains(&(s.dimension.clone(), s.pos)))
            .collect();
        self.latest = self.refold_latest();
        self.by_column = BTreeMap::new();
        self.kinds = BTreeSet::new();
        for ((d, pos), i) in &self.latest {
            self.by_column
                .entry((d.clone(), pos.0 >> 4, pos.2 >> 4))
                .or_default()
                .insert(*pos);
            if let Some(k) = self.log.get(*i).and_then(|s| data::block_of_state(s.state)) {
                self.kinds.insert(k);
            }
        }
        self.reindex();
        self.chests.retain(|_, c| c.opened_tick.is_some());
        counts.chests_trusted = self.chests.len();
        for ((d, _, _, fluid), cells) in std::mem::take(&mut self.pools) {
            for c in cells {
                self.untrusted.sources.insert((d.clone(), c), fluid);
                counts.sources += 1;
            }
        }
        for ((d, _, _, kind), cells) in std::mem::take(&mut self.signs) {
            for c in cells {
                self.untrusted.signs.insert((d.clone(), c), kind);
                counts.signs += 1;
            }
        }
        // Known forests and valleys were counted from the signs: known again as they are seen.
        self.forests.clear();
        self.soul_valleys.clear();
        self.untrusted.counts = Some(counts);
        counts
    }

    /// Whether the walked trail holds a cell within `r` (Chebyshev) of `c`.
    fn walked_near(&self, dimension: &str, c: Cell, r: i32) -> bool {
        (-r..=r).any(|dx| {
            (-r..=r).any(|dy| {
                (-r..=r).any(|dz| self.trail.walked(dimension, (c.0 + dx, c.1 + dy, c.2 + dz)))
            })
        })
    }

    /// The counts `distrust_seeded` made at seed, if it ran.
    pub fn seed_counts(&self) -> Option<SeedCounts> {
        self.untrusted.counts
    }

    /// Seeded cells admitted this run, oldest first (append-only: a reader keeps its own place).
    pub fn admitted_seeded(&self) -> &[SeededCell] {
        &self.admitted_seeded
    }

    /// Seeded cells no source of this run has admitted yet.
    pub fn untrusted_cells(&self) -> Vec<SeededCell> {
        let sightings = self
            .untrusted
            .sightings
            .iter()
            .map(|((d, c), s)| SeededCell {
                dimension: d.clone(),
                pos: *c,
                kind: data::block_of_state(*s),
            });
        let sources = self.untrusted.sources.iter().map(|((d, c), f)| SeededCell {
            dimension: d.clone(),
            pos: *c,
            kind: Some(fluid_block(*f)),
        });
        let signs = self.untrusted.signs.iter().map(|((d, c), k)| SeededCell {
            dimension: d.clone(),
            pos: *c,
            kind: Some(*k),
        });
        sightings.chain(sources).chain(signs).collect()
    }

    /// How many seeded cells are still untrusted.
    pub fn untrusted_len(&self) -> usize {
        self.untrusted.sightings.len() + self.untrusted.sources.len() + self.untrusted.signs.len()
    }
    // <<< seeded (gen)

    // >>> gen-g4 (docs/problems/seeds.md wall 4)
    /// Every position in `dimension` whose latest sighting is `kind`, from the index, in key
    /// order; empty when `kind` is not one of `INDEXED` or the store predates the index.
    pub fn indexed_in_dimension(&self, dimension: &str, kind: BlockKind) -> Vec<Cell> {
        if self.unindexed || !INDEXED.contains(&kind) {
            return Vec::new();
        }
        self.by_kind
            .iter()
            .filter(|((d, _, _, k), _)| d == dimension && *k == kind)
            .flat_map(|(_, set)| set.iter().copied())
            .collect()
    }
    // <<< gen-g4

    /// The positions in one chunk column whose latest sighting is `kind`, from the index: `None`
    /// when `kind` is not one of `INDEXED` or the store predates the index (scan `in_column`).
    pub fn indexed_in_column(
        &self,
        dimension: &str,
        cx: i32,
        cz: i32,
        kind: BlockKind,
    ) -> Option<Vec<Cell>> {
        // Sign kinds (soul sand, soul soil, warped nylium ...) from the sign record: exposed
        // cells, at most `SIGNS_KEPT` a kind (issue 17: the walk to a valley).
        if sign_of(kind).is_some() {
            return Some(
                self.signs
                    .get(&(dimension.to_owned(), cx, cz, kind))
                    .map(|set| set.iter().copied().collect())
                    .unwrap_or_default(),
            );
        }
        if self.unindexed || !INDEXED.contains(&kind) {
            return None;
        }
        Some(
            self.by_kind
                .get(&(dimension.to_owned(), cx, cz, kind))
                .map(|set| set.iter().copied().collect())
                .unwrap_or_default(),
        )
    }

    /// The latest index rebuilt by folding the log: equal to `latest` when the store is sound.
    pub fn refold_latest(&self) -> BTreeMap<(String, Cell), usize> {
        self.log
            .iter()
            .enumerate()
            .map(|(i, s)| ((s.dimension.clone(), s.pos), i))
            .collect()
    }

    /// The latest index as kept.
    pub fn latest_index(&self) -> &BTreeMap<(String, Cell), usize> {
        &self.latest
    }

    /// Whether a column's record of a sign kind is full (a scan of its sections can skip it).
    pub fn signs_full(&self, dimension: &str, cx: i32, cz: i32, kind: BlockKind) -> bool {
        self.signs
            .get(&(dimension.to_owned(), cx, cz, kind))
            .is_some_and(|s| s.len() >= SIGNS_KEPT)
    }

    /// The exposed cells of one sign kind on record in a column.
    fn sign_count(&self, dimension: &str, cx: i32, cz: i32, sign: Sign) -> usize {
        SIGN_KINDS
            .iter()
            .filter(|k| sign_of(**k) == Some(sign))
            .filter_map(|k| self.signs.get(&(dimension.to_owned(), cx, cz, *k)))
            .map(BTreeSet::len)
            .sum()
    }

    /// What a chest's window showed (issue 77): its slots' stacks, folded by kind. Only a chest on
    /// record takes them (one placed or seen exposed: no X-ray); returns whether it was one.
    pub fn chest_contents(
        &mut self,
        dimension: &str,
        pos: Cell,
        stacks: &[(ItemKind, i32)],
        at_tick: u64,
    ) -> bool {
        let Some(chest) = self.chests.get_mut(&(dimension.to_owned(), pos)) else {
            return false;
        };
        let mut contents = BTreeMap::new();
        for (k, n) in stacks.iter().filter(|(_, n)| *n > 0) {
            *contents.entry(*k).or_insert(0) += n;
        }
        chest.contents = Some(contents);
        chest.opened_tick = Some(at_tick);
        true
    }

    /// A chest on record at a cell.
    pub fn chest(&self, dimension: &str, pos: Cell) -> Option<&ChestSeen> {
        self.chests.get(&(dimension.to_owned(), pos))
    }

    // >>> seen (gen)
    /// The bot's trail (`sight::Trail`).
    pub fn trail(&self) -> &sight::Trail {
        &self.trail
    }

    pub fn trail_mut(&mut self) -> &mut sight::Trail {
        &mut self.trail
    }

    /// Sightings and pool cells admitted so far, by source.
    pub fn admitted(&self) -> sight::Admitted {
        self.admitted
    }
    // <<< seen (gen)

    /// Every chest on record in a dimension, in cell order.
    pub fn chests(&self, dimension: &str) -> Vec<(Cell, &ChestSeen)> {
        self.chests
            .iter()
            .filter(|((d, _), _)| d == dimension)
            .map(|((_, c), s)| (*c, s))
            .collect()
    }

    /// Record a spike's crystal destroyed; whether it was new.
    pub fn record_crystal_destroyed(&mut self, spike: (i32, i32)) -> bool {
        self.crystals_destroyed.insert(spike)
    }

    /// The spikes whose crystal was seen destroyed.
    pub fn crystals_destroyed(&self) -> &BTreeSet<(i32, i32)> {
        &self.crystals_destroyed
    }

    /// Record a biome sign. Only a `Seen` (an exposed face) can be one: no X-ray. Returns
    /// whether the cell was new; a Nether column reaching `FOREST_SIGNS` warped signs becomes a
    /// known forest, `SOUL_SIGNS` soul signs a known soul sand valley (both kept for good).
    pub fn record_sign(&mut self, seen: &Seen) -> bool {
        let Some(kind) = data::block_of_state(seen.state) else {
            return false;
        };
        let Some(sign) = sign_of(kind) else {
            return false;
        };
        // >>> seeded (gen)
        if self
            .untrusted
            .signs
            .remove(&(seen.dimension.clone(), seen.pos))
            .is_some()
        {
            self.admitted_seeded.push(SeededCell {
                dimension: seen.dimension.clone(),
                pos: seen.pos,
                kind: Some(kind),
            });
        }
        // <<< seeded (gen)
        let (x, _, z) = seen.pos;
        let (cx, cz) = (x >> 4, z >> 4);
        let cells = self
            .signs
            .entry((seen.dimension.clone(), cx, cz, kind))
            .or_default();
        if cells.len() >= SIGNS_KEPT || !cells.insert(seen.pos) {
            return false;
        }
        if seen.dimension != NETHER {
            return true;
        }
        let n = self.sign_count(NETHER, cx, cz, sign);
        let known = match sign {
            Sign::Warped if n >= FOREST_SIGNS => Some(&mut self.forests),
            Sign::Soul if n >= SOUL_SIGNS => Some(&mut self.soul_valleys),
            Sign::Warped | Sign::Soul | Sign::Crimson | Sign::Basalt => None,
        };
        if let Some(list) = known
            && !list.contains(&(cx, cz))
        {
            list.push((cx, cz));
        }
        true
    }

    /// A cell no longer holds the sign kind it was kept for (dug, or something placed): out of
    /// the record of every other kind. What a column became known as stays known.
    pub fn forget_sign(&mut self, dimension: &str, pos: Cell, now: Option<BlockKind>) {
        let (x, _, z) = pos;
        // One key, reused: this runs for every cell the world looks at again.
        let mut key = (dimension.to_owned(), x >> 4, z >> 4, BlockKind::Air);
        for k in SIGN_KINDS.iter().filter(|k| Some(**k) != now) {
            key.3 = *k;
            if let Some(cells) = self.signs.get_mut(&key) {
                cells.remove(&pos);
            }
        }
    }

    /// The signs seen in a Nether chunk column.
    pub fn biome_signs_in_column(&self, cx: i32, cz: i32) -> BiomeSigns {
        let n = |sign| self.sign_count(NETHER, cx, cz, sign);
        BiomeSigns {
            warped: n(Sign::Warped),
            crimson: n(Sign::Crimson),
            soul: n(Sign::Soul),
            basalt: n(Sign::Basalt),
        }
    }

    /// The first Nether column known as a warped forest from signs seen, kept after it unloads.
    pub fn forest_known(&self) -> Option<(i32, i32)> {
        self.forests.first().copied()
    }

    /// Every Nether column known as a warped forest, in the order each became known.
    pub fn forests(&self) -> &[(i32, i32)] {
        &self.forests
    }

    /// The first Nether column known as a soul sand valley from signs seen (issue 17: the valley
    /// 32 blocks from the frontier's spawner spawns endermen, 1 in 71 of its monster weight).
    pub fn soul_valley_known(&self) -> Option<(i32, i32)> {
        self.soul_valleys.first().copied()
    }

    /// Every Nether column known as a soul sand valley, in the order each became known.
    pub fn soul_valleys(&self) -> &[(i32, i32)] {
        &self.soul_valleys
    }

    /// The chunk columns with any position on record in a dimension, in key order: a range of
    /// the column index, never a scan of the sightings (issue 17d's heading counts seen columns).
    pub fn seen_columns(&self, dimension: &str) -> Vec<(i32, i32)> {
        let lo = (dimension.to_owned(), i32::MIN, i32::MIN);
        let hi = (dimension.to_owned(), i32::MAX, i32::MAX);
        self.by_column
            .range(lo..=hi)
            .filter(|(_, cells)| !cells.is_empty())
            .map(|((_, cx, cz), _)| (*cx, *cz))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    /// Issue 20b: the frame decoder reads the frontier's states as RCON did (probe 45863427332).
    #[test]
    fn frame_has_eye_reads_the_eye_property() {
        assert!(super::frame_has_eye(9469));
        assert!(super::frame_has_eye(9472));
        for s in 9473..=9476 {
            assert!(!super::frame_has_eye(s));
        }
        let stone = BlockKind::Stone.info().map_or(0, |i| i.default_state);
        assert!(!super::frame_has_eye(stone));
    }

    /// Issue 20b: end stone, iron bars and bedrock are watched in the End only (bedrock floors
    /// every Overworld and Nether chunk); bars and bedrock indexed.
    #[test]
    fn the_end_blocks_are_watched_in_the_end_only() {
        for k in [BlockKind::EndStone, BlockKind::IronBars, BlockKind::Bedrock] {
            let s = k.info().map_or(0, |i| i.default_state);
            assert!(super::watched_in(super::THE_END, s), "{k:?}");
            assert!(!super::watched_in("minecraft:the_nether", s), "{k:?}");
            assert!(!super::watched_in("minecraft:overworld", s), "{k:?}");
            assert!(!super::watched(s), "{k:?}");
        }
        let log = BlockKind::OakLog.info().map_or(0, |i| i.default_state);
        assert!(super::watched_in("minecraft:overworld", log));
        assert!(super::watched_in(super::THE_END, log));
        assert!(super::INDEXED.contains(&BlockKind::Bedrock));
        assert!(!super::INDEXED.contains(&BlockKind::EndStone));
    }

    use super::*;

    fn state(kind: BlockKind) -> u32 {
        kind.info().map(|i| i.default_state).unwrap()
    }

    /// Issue 77: a chest is on record once its cell is seen exposed, with no contents until a
    /// window shows them; a cell never seen as a chest takes none; a chest dug is forgotten.
    #[test]
    fn a_chest_is_known_from_its_cell_and_its_contents_only_from_its_window() {
        let ow = "minecraft:overworld";
        let air = Some(state(BlockKind::Air));
        let stone = Some(state(BlockKind::Stone));
        let at = (10, 64, -3);
        let mut m = Memory::new();
        assert!(watched(state(BlockKind::Chest)));
        // Buried: no exposed face, so never seen and never a chest.
        assert!(
            Seen::check(
                ow,
                at,
                state(BlockKind::Chest),
                [stone; 6],
                Some(sight::Source::Walked)
            )
            .is_none()
        );
        assert!(!m.chest_contents(ow, at, &[(ItemKind::Cobblestone, 64)], 5));
        assert!(m.chest(ow, at).is_none());
        let seen = Seen::check(
            ow,
            at,
            state(BlockKind::Chest),
            [stone, air, stone, stone, stone, stone],
            Some(sight::Source::Walked),
        )
        .unwrap();
        assert!(m.record(seen, 7));
        let c = m.chest(ow, at).unwrap();
        assert_eq!((c.seen_tick, c.contents.clone()), (7, None));
        assert_eq!(c.count(ItemKind::Cobblestone), None);
        let shown = [
            (ItemKind::Cobblestone, 64),
            (ItemKind::Cobblestone, 10),
            (ItemKind::String, 3),
        ];
        assert!(m.chest_contents(ow, at, &shown, 9));
        let c = m.chest(ow, at).unwrap();
        assert_eq!(c.count(ItemKind::Cobblestone), Some(74));
        assert_eq!(c.count(ItemKind::Stick), Some(0));
        assert_eq!(c.opened_tick, Some(9));
        assert_eq!(m.chests(ow).len(), 1);
        assert!(m.chests("minecraft:the_nether").is_empty());
        let dug = Seen::check(
            ow,
            at,
            state(BlockKind::Air),
            [air; 6],
            Some(sight::Source::Walked),
        )
        .unwrap();
        assert!(m.record(dug, 11));
        assert!(m.chest(ow, at).is_none());
    }

    /// The kind index follows the latest sighting: a spawner seen is listed in its column, the
    /// same cell seen as air is not; a store from before the index answers `None`.
    #[test]
    fn the_kind_index_follows_the_latest_sighting() {
        let nether = "minecraft:the_nether";
        let seen = |pos: Cell, kind: BlockKind| Seen {
            dimension: nether.to_owned(),
            pos,
            state: state(kind),
            by: sight::Source::Walked,
        };
        let mut m = Memory::new();
        assert!(m.record(seen((129, 64, 159), BlockKind::Spawner), 1));
        assert!(m.record(seen((130, 64, 159), BlockKind::NetherBricks), 1));
        let col = |m: &Memory, k| m.indexed_in_column(nether, 8, 9, k);
        assert_eq!(col(&m, BlockKind::Spawner), Some(vec![(129, 64, 159)]));
        assert_eq!(col(&m, BlockKind::Stone), None, "not an indexed kind");
        assert!(m.record(seen((129, 64, 159), BlockKind::Air), 2));
        assert_eq!(col(&m, BlockKind::Spawner), Some(vec![]));
        assert_eq!(col(&m, BlockKind::NetherBricks), Some(vec![(130, 64, 159)]));
        let old = Memory {
            unindexed: true,
            ..m.clone()
        };
        assert_eq!(
            col(&old, BlockKind::NetherBricks),
            None,
            "scan the old store"
        );
    }

    /// Twelve warped signs seen exposed in one Nether column make it a known forest, kept with
    /// no column loaded; signs are capped per column and counted by biome; an overworld column
    /// never becomes one.
    #[test]
    fn warped_signs_seen_make_a_known_forest() {
        let nether = "minecraft:the_nether";
        let air = Some(state(BlockKind::Air));
        let seen = |dim: &str, pos: Cell, kind: BlockKind| {
            Seen::check(dim, pos, state(kind), [air; 6], Some(sight::Source::Walked)).unwrap()
        };
        let mut m = Memory::new();
        for x in 0..11 {
            assert!(m.record_sign(&seen(nether, (x, 40, 5), BlockKind::WarpedNylium)));
        }
        assert!(
            !m.record_sign(&seen(nether, (0, 40, 5), BlockKind::WarpedNylium)),
            "once a cell"
        );
        assert_eq!(m.forest_known(), None, "11 signs are not a forest");
        assert!(m.record_sign(&seen(nether, (3, 41, 5), BlockKind::WarpedWartBlock)));
        assert_eq!(m.forest_known(), Some((0, 0)));
        assert!(
            !m.record_sign(&seen(nether, (5, 40, 5), BlockKind::Netherrack)),
            "not a sign"
        );
        for z in 0..16 {
            for x in 0..16 {
                m.record_sign(&seen(nether, (x + 32, 30, z), BlockKind::SoulSoil));
            }
        }
        let signs = m.biome_signs_in_column(2, 0);
        assert_eq!(signs.soul, SIGNS_KEPT, "capped");
        assert_eq!(m.soul_valley_known(), Some((2, 0)));
        assert_eq!(m.soul_valleys(), &[(2, 0)]);
        // Exact exposed cells of a sign kind come from the index, no scan; a cell seen to hold
        // something else leaves it, and the valley stays known.
        let soil = m
            .indexed_in_column(nether, 2, 0, BlockKind::SoulSoil)
            .unwrap();
        assert_eq!(soil.len(), SIGNS_KEPT);
        assert_eq!(
            m.indexed_in_column(nether, 2, 0, BlockKind::SoulSand),
            Some(vec![])
        );
        m.forget_sign(nether, soil[0], Some(BlockKind::Air));
        assert_eq!(
            m.indexed_in_column(nether, 2, 0, BlockKind::SoulSoil)
                .map(|c| c.len()),
            Some(SIGNS_KEPT - 1)
        );
        m.forget_sign(nether, soil[1], Some(BlockKind::SoulSoil));
        assert_eq!(
            m.biome_signs_in_column(2, 0).soul,
            SIGNS_KEPT - 1,
            "still soul soil"
        );
        assert_eq!(m.soul_valley_known(), Some((2, 0)));
        assert_eq!(m.biome_signs_in_column(0, 0).warped, 12);
        for x in 0..16 {
            m.record_sign(&seen(
                "minecraft:overworld",
                (x, 70, 100),
                BlockKind::WarpedNylium,
            ));
        }
        assert_eq!(m.forests(), &[(0, 0)], "the overworld has no warped forest");
        let mut buried = [Some(state(BlockKind::Netherrack)); 6];
        assert_eq!(
            Seen::check(
                nether,
                (0, 0, 0),
                state(BlockKind::WarpedNylium),
                buried,
                Some(sight::Source::Walked)
            ),
            None
        );
        buried[1] = air;
        assert!(
            Seen::check(
                nether,
                (0, 0, 0),
                state(BlockKind::WarpedNylium),
                buried,
                Some(sight::Source::Walked)
            )
            .is_some()
        );
    }

    /// The columns on record in one dimension, from the column index's range only.
    /// gen-xray: an exposed face is not enough; with no source that saw it no `Seen` or
    /// `SeenSource` is made, and each one recorded counts under its source.
    #[test]
    fn a_face_no_source_saw_makes_no_sighting() {
        let ow = "minecraft:overworld";
        let air = Some(state(BlockKind::Air));
        let table = state(BlockKind::CraftingTable);
        assert!(Seen::check(ow, (0, 64, 0), table, [air; 6], None).is_none());
        let lava = state(BlockKind::Lava);
        assert!(SeenSource::check(ow, (0, 64, 0), lava, [air; 6], None).is_none());
        let mut m = Memory::new();
        let seen = Seen::check(ow, (0, 64, 0), table, [air; 6], Some(sight::Source::Ray));
        assert!(seen.is_some_and(|s| m.record(s, 1)));
        let src = SeenSource::check(ow, (1, 64, 0), lava, [air; 6], Some(sight::Source::Flood));
        assert!(src.is_some_and(|s| m.record_source(s)));
        assert_eq!(
            m.admitted(),
            sight::Admitted {
                flood: 1,
                ray: 1,
                walked: 0
            }
        );
    }

    #[test]
    fn seen_columns_are_one_dimensions() {
        let rec = |m: &mut Memory, dim: &str, pos: Cell| {
            m.record(
                Seen {
                    dimension: dim.to_owned(),
                    pos,
                    state: state(BlockKind::NetherBricks),
                    by: sight::Source::Walked,
                },
                1,
            )
        };
        let mut m = Memory::new();
        rec(&mut m, "minecraft:the_nether", (-1, 64, 0));
        rec(&mut m, "minecraft:the_nether", (40, 64, -20));
        rec(&mut m, "minecraft:the_nether", (41, 64, -21));
        rec(&mut m, "minecraft:overworld", (500, 64, 500));
        assert_eq!(
            m.seen_columns("minecraft:the_nether"),
            vec![(-1, 0), (2, -2)]
        );
        assert_eq!(m.seen_columns("minecraft:overworld"), vec![(31, 31)]);
        assert!(m.seen_columns("minecraft:the_end").is_empty());
    }

    #[test]
    fn a_buried_block_is_not_seen() {
        let stone = Some(state(BlockKind::Stone));
        assert_eq!(
            Seen::check(
                "minecraft:overworld",
                (0, 0, 0),
                state(BlockKind::OakLog),
                [stone; 6],
                Some(sight::Source::Walked)
            ),
            None
        );
        // An unloaded neighbour is not a face either.
        let mut n = [stone; 6];
        n[1] = None;
        assert_eq!(
            Seen::check(
                "minecraft:overworld",
                (0, 0, 0),
                state(BlockKind::OakLog),
                n,
                Some(sight::Source::Walked)
            ),
            None
        );
    }

    // >>> barter (82)
    /// Issue 82: gold is watched, and by the same rule: an ore sealed in netherrack never enters
    /// memory, one with an air face does once a source sees it, and none without one (gen-xray).
    #[test]
    fn gold_is_watched_and_remembered_only_when_exposed() {
        let nether = "minecraft:the_nether";
        for k in [
            BlockKind::NetherGoldOre,
            BlockKind::GoldBlock,
            BlockKind::GildedBlackstone,
        ] {
            assert!(super::watched(state(k)), "{k:?}");
        }
        let ore = state(BlockKind::NetherGoldOre);
        let rack = Some(state(BlockKind::Netherrack));
        let mut m = Memory::new();
        assert_eq!(
            Seen::check(nether, (5, 40, 5), ore, [rack; 6], Some(sight::Source::Ray)),
            None
        );
        assert!(m.latest(nether, (5, 40, 5)).is_none());
        let mut open = [rack; 6];
        open[4] = Some(state(BlockKind::Air));
        assert_eq!(Seen::check(nether, (6, 40, 5), ore, open, None), None);
        let seen = Seen::check(nether, (6, 40, 5), ore, open, Some(sight::Source::Ray));
        assert!(seen.is_some());
        if let Some(seen) = seen {
            assert!(m.record(seen, 7));
        }
        assert_eq!(m.latest(nether, (6, 40, 5)).map(|s| s.state), Some(ore));
        assert!(m.latest(nether, (5, 40, 5)).is_none());
    }
    // <<< barter

    #[test]
    fn one_air_face_is_enough() {
        let mut n = [Some(state(BlockKind::Stone)); 6];
        n[1] = Some(state(BlockKind::Air));
        assert!(
            Seen::check(
                "minecraft:overworld",
                (0, 0, 0),
                state(BlockKind::OakLog),
                n,
                Some(sight::Source::Walked)
            )
            .is_some()
        );
    }

    #[test]
    fn only_changes_are_appended() {
        let mut n = [Some(state(BlockKind::Stone)); 6];
        n[1] = Some(state(BlockKind::Air));
        let log = state(BlockKind::OakLog);
        let air = state(BlockKind::Air);
        let mut m = Memory::new();
        let seen = |s| {
            Seen::check(
                "minecraft:overworld",
                (1, 64, 1),
                s,
                n,
                Some(sight::Source::Walked),
            )
            .unwrap()
        };
        assert!(m.record(seen(log), 0));
        assert!(!m.record(seen(log), 20));
        assert!(m.record(seen(air), 40));
        assert_eq!(m.log().len(), 2);
        assert_eq!(
            m.latest("minecraft:overworld", (1, 64, 1)).map(|s| s.state),
            Some(air)
        );
        assert_eq!(m.refold_latest(), *m.latest_index());
        assert_eq!(m.in_column("minecraft:overworld", 0, 0).len(), 1);
    }

    #[test]
    fn logs_and_tables_are_watched_stone_is_not() {
        assert!(watched(state(BlockKind::OakLog)));
        assert!(watched(state(BlockKind::CraftingTable)));
        assert!(!watched(state(BlockKind::Stone)));
    }

    /// Issue 19b: a stronghold's frames, portal, bricks and infested blocks are watched, and the
    /// frames are indexed (the stage ladder reads them every second).
    #[test]
    fn the_strongholds_blocks_are_watched_and_frames_indexed() {
        for k in [
            BlockKind::EndPortalFrame,
            BlockKind::EndPortal,
            BlockKind::Spawner,
        ]
        .into_iter()
        .chain(INFESTED)
        .chain(STONE_BRICKS)
        {
            assert!(watched(state(k)), "{k:?}");
        }
        assert!(!watched(state(BlockKind::Deepslate)));
        let mut m = Memory::new();
        let air = state(BlockKind::Air);
        let frame = state(BlockKind::EndPortalFrame);
        let mut n = [None; 6];
        n[1] = Some(air);
        let seen = Seen::check(
            "minecraft:overworld",
            (1650, 30, -14),
            frame,
            n,
            Some(sight::Source::Walked),
        )
        .unwrap();
        assert!(m.record(seen, 5));
        assert_eq!(
            m.indexed_in_column("minecraft:overworld", 103, -1, BlockKind::EndPortalFrame),
            Some(vec![(1650, 30, -14)])
        );
    }
}
