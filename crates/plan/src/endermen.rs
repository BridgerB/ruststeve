//! Issue 17 (17c and 17e, `docs/problems/endermen-leave.md`): after the rods, on to an enderman.
//!
//! With 7 rods held the spawner task walks away from the spawner as it did in issue 16; then
//! `endermen_task` takes over (it no longer ends the race):
//! - a ticking enderman within 32 is the stage: the bot seals itself into a 2-high pocket (the
//!   cook's hut, `cover::hut_block`), eyes down, and only then is the aim met;
//! - hurt under `travel_health` with a ticking blaze or ghast seeing it, it rests in cover first;
//!   at or under the danger line with nothing to heal with it holds in a pocket (never a death as
//!   a plan);
//! - one provisions note before the first leg (pickaxe uses, filler, rods, food);
//! - a ticking enderman within 64 is walked to within 32, a frozen one seen within 128 walked
//!   toward (it ticks once in range), each given up after 3 walks or 6,000 ticks;
//! - in a warped forest with none near, the bot waits `forest_wait_ticks` for one to spawn;
//! - inside the fortress's brick footprint a plain walk out first (no stairs down over the lava
//!   sea's thin floors); then the heading.
//!
//! Endermen stay neutral: the defend row never takes one as its foe (`defend::foe`). A provoked
//! one (its creepy flag, or one hit the bot) is answered by sealing the pocket where the bot
//! stands (`Plan::ender_threat`): an enderman is 2.9 tall, a mob's strike needs a line of sight,
//! and a teleport needs three free cells. The look is kept off every enderman by `look`.

use data::{BlockKind, EntityKind, ItemKind};
use physics::Controls;
use protocol::metadata::MetaValue;
use world::World;

use crate::path::{self, Cell, Goal};
use crate::walk::{Arrive, Walk};
use crate::{Plan, Task, cover, craft, hold};

/// The stage's distance: the feet within this of a ticking enderman (the issue's done-condition).
pub const ENDERMAN_NEAR: f64 = world::stage::ENDERMAN_NEAR;
/// A ticking enderman within this is walked to (it is already in the simulated chunks).
pub const APPROACH_FROM: f64 = 64.0;
/// A frozen enderman seen within this is walked toward (clojurecraft's sighting chase, 32 to 128).
pub const SIGHTING_RANGE: f64 = 128.0;
/// The approach walk's goal, by the route's measure (octile plus height runs longer than the
/// straight line): inside `ENDERMAN_NEAR` with room.
pub const APPROACH_GOAL: f64 = 26.0;
/// Walks begun toward one enderman, and ticks since the first, before it is given up
/// (clojurecraft's 3 failures or 5 minutes, counted in server ticks).
pub const CHASE_TRIES: u32 = 3;
pub const CHASE_TICKS: u64 = 6000;
/// Blocks one pocket may take: ten round a body in one column, more where it spans two (the hut's
/// `HUT_MAX`).
pub const POCKET_MAX: u32 = 24;
/// Chunk columns round the feet whose nether bricks give the fortress's footprint.
pub const FORTRESS_CHUNKS: i32 = 8;
/// Blocks round the bricks' bounds that still count as the footprint (a bridge's edge).
pub const FORTRESS_PAD: i32 = 4;
/// Ticks between two notes of the same standing condition (a hold, a rest).
pub(crate) const NOTE_EVERY: u64 = 600;

/// fx-late (#272): ticks the hold in cover with nothing to heal with lasts at most: the heal
/// pocket had already rested 7,200 ticks (three of its 2,400) at 6.1 health and 17 food with no
/// food held and healed nothing (race 48588648577: eight of eight bots idle 24,000 ticks to the
/// no-progress end). A hold that heals nothing is no rest; 3,600 is two rests of the pocket.
pub const UNHEALED_HOLD_TICKS: u64 = 3600;

/// Whether a hold in cover begun at `since` with nothing to heal with is over at `tick`.
#[must_use]
pub fn unhealed_hold_over(since: u64, tick: u64) -> bool {
    tick >= since.saturating_add(UNHEALED_HOLD_TICKS)
}
/// Ticks between two "look kept off" notes (the count is in each).
const LOOK_NOTE_EVERY: u64 = 200;
/// Ticks after a fruitless search for a way to a known place before the next is made.
const GO_EVERY: u64 = 100;
/// Ticks a valley target search is kept before it is made again.
const VALLEY_EVERY: u64 = 100;
/// Ticks between two progress notes of the valley wait.
const VALLEY_NOTE_EVERY: u64 = 1200;
/// Ticks the fortress footprint is kept before it is read again from memory's brick index.
const FORTRESS_EVERY: u64 = 600;
/// Clicks on one pocket cell before it is given up (a block that never shows: the frontier race
/// 45542558792 clicked one cell 23 times).
pub const POCKET_CLICKS: u32 = 3;
/// The pitch the bot holds in its pocket: straight down at its own floor.
pub const EYES_DOWN: f32 = 90.0;
/// The enderman's creepy flag (`EnderMan.DATA_CREEPY`, metadata index 17, a boolean): set while
/// it has a target.
pub const CREEPY_INDEX: u8 = 17;
/// Its stared-at flag (`DATA_STARED_AT`, index 18): set at once by a held stare, before any
/// anger (probe 45472254333). Seen true, it is a near miss of the look filter, counted.
pub const STARED_INDEX: u8 = 18;
// >>> E7 (issue 20)
/// An enderman's full health (`EnderMan.createAttributes`: max health 40).
pub const ENDERMAN_HEALTH: f32 = 40.0;
// <<< E7
/// What counts as filler for the provisions note: the blocks a bridge, a seal or a pocket uses.
pub const FILLER: &[ItemKind] = &[
    ItemKind::Netherrack,
    ItemKind::Cobblestone,
    ItemKind::CobbledDeepslate,
    ItemKind::Granite,
    ItemKind::Diorite,
    ItemKind::Andesite,
    ItemKind::Dirt,
    ItemKind::Tuff,
    ItemKind::Blackstone,
    ItemKind::Basalt,
    ItemKind::NetherBricks,
];
/// Filler kept unspent (the plan's keep: issue 17d raises the bridge reserve to it).
pub const FILLER_KEEP: i32 = 32;

/// Where the race stands after the rods (issue 18, docs/problems/pearls.md): on the way to a
/// ticking enderman (issue 17's stage), on the way to a warped forest, or hunting in one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum EnderPhase {
    /// To a ticking enderman within 32 (issue 17).
    #[default]
    Reach,
    /// The endermen stage passed: to a warped forest (issue 18c, docs/problems/pearls-travel.md).
    Travel,
    /// The feet in a warped forest: the base, the burrow and the hunt (issue 18d to 18f).
    Hunt,
    /// Issue 19d (docs/problems/eyes-home.md): 12 pearls held under the race. The top-up, the
    /// eyes, the kit for the overworld, the trip back to the entry portal, the climb and the food
    /// (`crate::home`); over once fed on the overworld's surface.
    Home,
}

impl EnderPhase {
    /// Whether the bot is on a trip through the Nether (issue 18c's travel, issue 19d's way home):
    /// the far route's shunned mobs, the tunnel's spare uses and the fortress turn apply.
    pub fn travels(self) -> bool {
        match self {
            EnderPhase::Travel | EnderPhase::Home => true,
            EnderPhase::Reach | EnderPhase::Hunt => false,
        }
    }
}

/// Blocks a forest target may lie above or below the feet before a lower or higher one is
/// taken only for want of one at the bot's level: the valley's `VALLEY_DY` (issue 17's valley
/// lesson: a place is chosen by the cell stood on, not by its column).
pub const FOREST_DY: i32 = VALLEY_DY;
/// Known forest columns looked through for a target, nearest first.
pub const FOREST_COLUMNS: usize = 32;
/// Cells along a side of the pocket past its wall read for the way out (`OPEN_RUN`).
pub const EXIT_RUN: i32 = 6;
/// Digs the way out of the pocket may take before it is given up (two cells a side; a third
/// for a block that came back, a fourth for a second side).
pub const EXIT_DIGS: u32 = 4;
/// The kinds whose side of the pocket is not opened while another side is free of them: they
/// shoot or strike on sight a bot with no gold on (`cover::FAR_SHOOTERS`, `NEAR_SHOOTERS`,
/// `path::SHUN_KINDS`), within `cover::COVER_RANGE`.
pub const EXIT_THREATS: &[EntityKind] = &[
    EntityKind::Ghast,
    EntityKind::Blaze,
    EntityKind::Skeleton,
    EntityKind::WitherSkeleton,
    EntityKind::Piglin,
    EntityKind::PiglinBrute,
    EntityKind::Hoglin,
    EntityKind::MagmaCube,
];

/// The issue-17 planner state, kept in one field of `Plan` (`Plan::ender`).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct EnderState {
    /// Issue 18: where the race stands after the rods.
    #[serde(default)]
    pub phase: EnderPhase,
    /// The pocket's way out at the hand-over: the side and the cells (head first) to open, and
    /// the digs begun.
    #[serde(default)]
    pub exit: Option<((i32, i32), Vec<Cell>)>,
    #[serde(default)]
    pub exit_digs: u32,
    /// When the travel's progress was last noted (health, pickaxe uses, filler).
    #[serde(default)]
    pub travel_leg_at: Option<u64>,
    /// The last forest target found and when, and when nylium refused for no room was noted.
    #[serde(default)]
    pub forest_cache: Option<(u64, Option<Cell>)>,
    #[serde(default)]
    pub forest_refused_at: Option<u64>,
    /// The leave walk from the spawner is over: `endermen_task` from here on.
    #[serde(default)]
    pub left: bool,
    #[serde(default)]
    pub provisions_noted: bool,
    /// When a ticking enderman was first within `ENDERMAN_NEAR`.
    #[serde(default)]
    pub reached_at: Option<u64>,
    /// Endermen walked toward: id, the first walk's tick, walks begun.
    #[serde(default)]
    pub chases: Vec<(i32, u64, u32)>,
    #[serde(default)]
    pub given_up: Vec<i32>,
    /// The forest wait: when it began, and whether it is over.
    #[serde(default)]
    pub forest_since: Option<u64>,
    #[serde(default)]
    pub forest_over: bool,
    /// The soul sand valley wait: when it began, whether it is over, the walks toward the valley,
    /// the nook's open side, and when its progress was last noted.
    #[serde(default)]
    pub valley_since: Option<u64>,
    #[serde(default)]
    pub valley_over: bool,
    #[serde(default)]
    pub place_tries: Vec<(Cell, u32)>,
    #[serde(default)]
    pub nook_open: Option<(Cell, (i32, i32))>,
    #[serde(default)]
    pub valley_noted_at: Option<u64>,
    /// Soul sand columns refused as a fortress's wart rooms (no longer written; kept for old
    /// state), and when soul cells refused for bricks were last noted.
    #[serde(default)]
    pub valleys_refused: Vec<(i32, i32)>,
    #[serde(default)]
    pub valley_refused_at: Option<u64>,
    /// No search for a way to a known place before this tick (`GO_EVERY` after a fruitless one).
    #[serde(default)]
    pub go_next: u64,
    /// The last valley target found and when.
    #[serde(default)]
    pub valley_cache: Option<(u64, Option<Cell>)>,
    /// The pocket being sealed: where the feet were, blocks placed, when the next may go.
    #[serde(default)]
    pub pocket_cell: Option<Cell>,
    #[serde(default)]
    pub pocket_blocks: u32,
    #[serde(default)]
    pub pocket_at: u64,
    /// Clicks made for each pocket cell (P3: never more than `POCKET_CLICKS` on one).
    #[serde(default)]
    pub pocket_clicks: Vec<(Cell, u32)>,
    /// The provoked enderman answered now.
    #[serde(default)]
    pub threat: Option<i32>,
    /// Looks changed so as not to stare, and when the last was noted.
    #[serde(default)]
    pub looks_kept: u64,
    #[serde(default)]
    pub look_noted_at: Option<u64>,
    // >>> E7 (issue 20)
    /// Of `looks_kept`, those inside the guard only, not the jar's cone (`look::GUARD`).
    #[serde(default)]
    pub looks_guarded: u64,
    /// Clutch pours sent as asked though their look came near an enderman (`look::keep_off_act`).
    #[serde(default)]
    pub pours_unbent: u64,
    /// Endermen seen angry (creepy) before any stared-at flag, and the flags told as anger's.
    #[serde(default)]
    pub angry_first: Vec<i32>,
    #[serde(default)]
    pub anger_flags: u64,
    // <<< E7
    // >>> pumpkin (issue 80)
    /// With the carved pumpkin worn: per enderman, the looks the guard would have bent with the
    /// head bare (`look::spared`), and all of them in the run.
    #[serde(default)]
    pub spared: Vec<(u32, u64)>,
    #[serde(default)]
    pub looks_spared: u64,
    /// Angry endermen watched in the End: whose each is (`Plan::whom_watch`).
    #[serde(default)]
    pub whom: Vec<WhomTrack>,
    /// Answers skipped for an enderman on the dragon, by row (`Skip::name`), in the run.
    #[serde(default)]
    pub dragon_skips: std::collections::BTreeMap<String, u64>,
    /// Times the danger guard took an enderman as the bot's.
    #[serde(default)]
    pub danger_guards: u64,
    // <<< pumpkin
    /// Endermen seen with the stared-at flag set: near misses, each noted once.
    #[serde(default)]
    pub near_misses: Vec<i32>,
    /// When a standing condition was last noted.
    #[serde(default)]
    pub held_noted_at: Option<u64>,
    /// fx-late (#272): when the hold in cover with nothing to heal with began.
    #[serde(default)]
    pub unhealed_hold_since: Option<u64>,
    #[serde(default)]
    pub recover_noted_at: Option<u64>,
    #[serde(default)]
    pub travel_noted_at: Option<u64>,
    /// The fortress's footprint (min x, min z, max x, max z) and when it was read.
    #[serde(default)]
    pub fortress: Option<(i32, i32, i32, i32)>,
    #[serde(default)]
    pub fortress_at: Option<u64>,
    // >>> home (Q2, issue 19d)
    /// The way home's state (`crate::home`).
    #[serde(default)]
    pub home: crate::home::HomeState,
    // <<< home
}

/// One enderman as the planner sees it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sighting {
    pub id: i32,
    pub pos: [f64; 3],
    /// Feet to feet.
    pub dist: f64,
    pub ticking: bool,
}

fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt()
}

/// Whether an entity at `pos` ticks: its chunk within the server's simulation distance of the
/// player's chunk on both axes (`world::ticks`).
pub fn ticking(w: &World, pos: [f64; 3]) -> bool {
    world::ticks(w, pos)
}

/// The live endermen the world holds, the nearest first.
pub fn endermen(w: &World) -> Vec<Sighting> {
    let Some(body) = w.body else {
        return Vec::new();
    };
    let mut v: Vec<Sighting> = w
        .entities
        .iter()
        .filter(|(_, e)| e.kind == EntityKind::Enderman && !e.dead)
        .map(|(id, e)| Sighting {
            id: *id,
            pos: e.pos,
            dist: distance(body.pos, e.pos),
            ticking: ticking(w, e.pos),
        })
        .collect();
    v.sort_by(|a, b| a.dist.total_cmp(&b.dist).then(a.id.cmp(&b.id)));
    v
}

/// The stage's test: a ticking enderman within `ENDERMAN_NEAR` of the feet
/// (`world::stage::enderman_near`, which `Stage::Endermen` reads with the rods).
pub fn near_ticking(w: &World) -> Option<Sighting> {
    let (id, dist) = world::stage::enderman_near(w)?;
    let pos = w.entities.get(&id)?.pos;
    Some(Sighting {
        id,
        pos,
        dist,
        ticking: true,
    })
}

/// The held pickaxes' uses left, summed (a stack that does not report wear counts its item's
/// full durability).
pub fn pickaxe_uses_left(w: &World) -> i32 {
    let picks = data::generated::tags::item_tag("pickaxes").unwrap_or(&[]);
    w.inventory
        .slots
        .iter()
        .filter(|(slot, (k, _))| **slot >= 1 && picks.contains(k))
        .filter_map(|(slot, _)| w.inventory.uses_left(*slot))
        .sum()
}

/// Filler blocks held (`FILLER`).
pub fn filler_held(w: &World) -> i32 {
    FILLER.iter().map(|k| craft::count(w, *k)).sum()
}

/// A provoked enderman: one whose creepy flag is set (it has a target, and its only target can
/// be the player), or, when one hit the bot within `defend::PROVOKED_TICKS`, the nearest. Within
/// `APPROACH_FROM`, live.
pub fn angry(w: &World) -> Option<i32> {
    let near = endermen(w);
    let creepy = near.iter().find(|s| {
        s.dist <= APPROACH_FROM
            && w.entities.get(&s.id).is_some_and(|e| {
                matches!(e.metadata.get(&CREEPY_INDEX), Some(MetaValue::Bool(true)))
            })
    });
    if let Some(s) = creepy {
        return Some(s.id);
    }
    crate::defend::provoked(w, EntityKind::Enderman)
        .then(|| near.iter().find(|s| s.dist <= APPROACH_FROM).map(|s| s.id))
        .flatten()
}

/// The bounds (min x, min z, max x, max z) of the nether bricks on record within
/// `FORTRESS_CHUNKS` of the feet: the fortress's footprint. `None` with none.
pub fn fortress_bounds(w: &World) -> Option<(i32, i32, i32, i32)> {
    let bricks = world::stage::bricks_near(w, FORTRESS_CHUNKS);
    let first = bricks.first()?;
    Some(bricks.iter().fold(
        (first.0, first.2, first.0, first.2),
        |(ax, az, bx, bz), c| (ax.min(c.0), az.min(c.2), bx.max(c.0), bz.max(c.2)),
    ))
}

/// Whether a cell is inside a footprint, with `FORTRESS_PAD` round it.
pub fn in_footprint((ax, az, bx, bz): (i32, i32, i32, i32), c: Cell) -> bool {
    c.0 >= ax - FORTRESS_PAD
        && c.0 <= bx + FORTRESS_PAD
        && c.2 >= az - FORTRESS_PAD
        && c.2 <= bz + FORTRESS_PAD
}

/// Whether the bot stands in a warped forest: the biome at its feet, or warped nylium under them.
pub fn in_forest(w: &World) -> bool {
    w.feet_biome() == Some("warped_forest")
        || w.block_under_player() == Some(BlockKind::WarpedNylium)
}

/// The signs a forest and a valley are known by, walked to (memory's sign record: cells seen
/// exposed).
pub const FOREST_KINDS: &[BlockKind] = &[BlockKind::WarpedNylium];
pub const VALLEY_KINDS: &[BlockKind] = &[BlockKind::SoulSand, BlockKind::SoulSoil];

/// Where to walk for a known column: over the seen sign of `kinds` in it nearest the feet (the
/// cell above it, where a body stands); with none on record, the column's centre at the feet's
/// height.
pub fn column_target(w: &World, (cx, cz): (i32, i32), kinds: &[BlockKind]) -> Option<Cell> {
    let body = w.body?;
    let feet = path::feet_cell(body.pos);
    let dim = w.dimension.as_ref().map(|d| d.name.clone())?;
    let near = kinds
        .iter()
        .flat_map(|k| {
            w.memory
                .indexed_in_column(&dim, cx, cz, *k)
                .unwrap_or_default()
        })
        .map(|c| (c.0, c.1 + 1, c.2))
        .min_by_key(|c| {
            (
                (c.0 - feet.0).pow(2) + (c.1 - feet.1).pow(2) + (c.2 - feet.2).pow(2),
                *c,
            )
        });
    Some(near.unwrap_or((cx * 16 + 8, feet.1, cz * 16 + 8)))
}

/// Whether the bot stands in a soul sand valley: the biome at its feet, soul sand or soul soil
/// under them, or a known valley's column; never inside a fortress's footprint.
pub fn in_valley(w: &World) -> bool {
    let Some(body) = w.body else {
        return false;
    };
    let f = path::stand_cell(w, body.pos);
    let column = (f.0 >> 4, f.2 >> 4);
    let valley = w.feet_biome() == Some("soul_sand_valley")
        || matches!(
            w.block_under_player(),
            Some(BlockKind::SoulSand | BlockKind::SoulSoil)
        )
        || w.memory.soul_valleys().contains(&column);
    valley && !bricks_beside(w, (f.0, f.1 - 1, f.2))
}

/// Blocks round a soul cell within which a nether brick seen makes it a fortress's (a nether-wart
/// room's floor, a bridge over the valley), not the valley's.
pub const BRICK_NEAR: i32 = 4;
/// Blocks a valley target may lie above or below the feet: the valley's floor at the bot's level,
/// not soul sand seen down at the lava sea under the fortress (race 45481633896: three bots walked
/// at soul cells at y 23 from y 61, NoProgress and NoPath, into wither skeletons).
pub const VALLEY_DY: i32 = 12;
/// Known valley columns looked through for a target, nearest first.
pub const VALLEY_COLUMNS: usize = 32;

/// Whether a nether brick on record lies within `BRICK_NEAR` of `c` (memory's brick index for
/// the columns round it).
pub fn bricks_beside(w: &World, c: Cell) -> bool {
    let Some(dim) = w.dimension.as_ref() else {
        return false;
    };
    let (x0, x1) = ((c.0 - BRICK_NEAR) >> 4, (c.0 + BRICK_NEAR) >> 4);
    let (z0, z1) = ((c.2 - BRICK_NEAR) >> 4, (c.2 + BRICK_NEAR) >> 4);
    (x0..=x1).any(|cx| {
        (z0..=z1).any(|cz| {
            // An old store has no index (`None`): its sightings are scanned, as `kind_near` does.
            w.memory
                .indexed_in_column(&dim.name, cx, cz, BlockKind::NetherBricks)
                .unwrap_or_else(|| {
                    w.memory
                        .in_column(&dim.name, cx, cz)
                        .into_iter()
                        .filter(|s| data::block_of_state(s.state) == Some(BlockKind::NetherBricks))
                        .map(|s| s.pos)
                        .collect()
                })
                .iter()
                .any(|b| {
                    (b.0 - c.0).abs() <= BRICK_NEAR
                        && (b.1 - c.1).abs() <= BRICK_NEAR
                        && (b.2 - c.2).abs() <= BRICK_NEAR
                })
        })
    })
}

/// The valley cell to walk to: over the seen soul sand or soul soil, in a known valley column,
/// within `VALLEY_DY` of the feet's height, with no nether brick seen within `BRICK_NEAR`, not
/// in `skip`'s reach, nearest the feet. With how many seen soul cells were refused for bricks.
pub fn valley_target(w: &World, skip: &[Cell]) -> (Option<Cell>, usize) {
    let (Some(body), Some(dim)) = (w.body, w.dimension.as_ref()) else {
        return (None, 0);
    };
    let feet = path::stand_cell(w, body.pos);
    let d2 = |c: Cell| (c.0 - feet.0).pow(2) + (c.1 - feet.1).pow(2) + (c.2 - feet.2).pow(2);
    let mut columns = w.memory.soul_valleys().to_vec();
    columns.sort_by_key(|k| {
        (
            (k.0 * 16 + 8 - feet.0).pow(2) + (k.1 * 16 + 8 - feet.2).pow(2),
            *k,
        )
    });
    let mut walled = 0;
    let mut best: Option<Cell> = None;
    for k in columns.into_iter().take(VALLEY_COLUMNS) {
        for kind in VALLEY_KINDS {
            for c in w
                .memory
                .indexed_in_column(&dim.name, k.0, k.1, *kind)
                .unwrap_or_default()
            {
                let at = (c.0, c.1 + 1, c.2);
                if (at.1 - feet.1).abs() > VALLEY_DY
                    || skip
                        .iter()
                        .any(|s| path::flat_distance(*s, at) <= PLACE_SAME)
                    || best.is_some_and(|b| (d2(b), b) <= (d2(at), at))
                {
                    continue;
                }
                if bricks_beside(w, c) {
                    walled += 1;
                    continue;
                }
                best = Some(at);
            }
        }
    }
    (best, walled)
}

/// The warped forest cell to walk to (issue 18c): over a seen warped nylium cell in a known forest
/// column, its standing cell and the one over it not solid (a body fits; roots and fungi are
/// walked through), not in `skip`'s reach; one within `FOREST_DY` of the feet's height first
/// (chosen by the cell stood on, issue 17's valley lesson), then the nearest. With how many seen
/// nylium cells were refused for no room over them.
pub fn forest_target(w: &World, skip: &[Cell]) -> (Option<Cell>, usize) {
    let (Some(body), Some(dim)) = (w.body, w.dimension.as_ref()) else {
        return (None, 0);
    };
    let feet = path::stand_cell(w, body.pos);
    let rank = |c: Cell| {
        (
            (c.1 - feet.1).abs() > FOREST_DY,
            (c.0 - feet.0).pow(2) + (c.1 - feet.1).pow(2) + (c.2 - feet.2).pow(2),
            c,
        )
    };
    let mut columns = w.memory.forests().to_vec();
    columns.sort_by_key(|k| {
        (
            (k.0 * 16 + 8 - feet.0).pow(2) + (k.1 * 16 + 8 - feet.2).pow(2),
            *k,
        )
    });
    let room = |c: Cell| {
        path::classify(w.state_at(world::BlockPos::new(c.0, c.1, c.2))) != path::Class::Solid
    };
    let mut shut = 0;
    let mut best: Option<Cell> = None;
    for k in columns.into_iter().take(FOREST_COLUMNS) {
        for kind in FOREST_KINDS {
            for c in w
                .memory
                .indexed_in_column(&dim.name, k.0, k.1, *kind)
                .unwrap_or_default()
            {
                let at = (c.0, c.1 + 1, c.2);
                if skip
                    .iter()
                    .any(|s| path::flat_distance(*s, at) <= PLACE_SAME)
                    || best.is_some_and(|b| rank(b) <= rank(at))
                {
                    continue;
                }
                if !room(at) || !room((at.0, at.1 + 1, at.2)) {
                    shut += 1;
                    continue;
                }
                best = Some(at);
            }
        }
    }
    (best, shut)
}

/// The side of the pocket round `feet` to open for the way on, and its cells to dig (the head's
/// first, then the feet's; only those not open already): never one with lava beside a cell it
/// opens; a side not facing (within 60 degrees) a threat (`EXIT_THREATS`, live, within
/// `cover::COVER_RANGE`) first, then the one with the longest run of standing cells past the
/// wall (up to `EXIT_RUN`), then the one nearest `toward`, then east, west, south, north. `None`
/// when every side has lava beside it.
pub fn exit_side(
    w: &World,
    feet: Cell,
    toward: Option<(i32, i32)>,
) -> Option<((i32, i32), Vec<Cell>)> {
    let kind = |c: Cell| w.block_at(world::BlockPos::new(c.0, c.1, c.2));
    let clear = |c: Cell| path::classify(w.state_at(world::BlockPos::new(c.0, c.1, c.2)));
    let centre = [
        f64::from(feet.0) + 0.5,
        f64::from(feet.1),
        f64::from(feet.2) + 0.5,
    ];
    let threats: Vec<[f64; 3]> = w
        .entities
        .values()
        .filter(|e| !e.dead && EXIT_THREATS.contains(&e.kind))
        .filter(|e| distance(centre, e.pos) <= cover::COVER_RANGE)
        .map(|e| e.pos)
        .collect();
    let faces = |(dx, dz): (i32, i32)| {
        threats
            .iter()
            .filter(|p| {
                let (vx, vz) = (p[0] - centre[0], p[2] - centre[2]);
                let len = (vx * vx + vz * vz).sqrt();
                len > 0.0 && (f64::from(dx) * vx + f64::from(dz) * vz) / len > 0.5
            })
            .count()
    };
    let run = |(dx, dz): (i32, i32)| {
        (2..=EXIT_RUN)
            .take_while(|k| {
                let c = (feet.0 + dx * k, feet.1, feet.2 + dz * k);
                clear(c) == path::Class::Clear
                    && clear((c.0, c.1 + 1, c.2)) == path::Class::Clear
                    && clear((c.0, c.1 - 1, c.2)) == path::Class::Solid
            })
            .count()
    };
    let lava_by = |c: Cell| {
        memory::neighbours(c)
            .iter()
            .any(|n| kind(*n) == Some(BlockKind::Lava))
    };
    let along = |(dx, dz): (i32, i32)| {
        toward.map_or(0, |(tx, tz)| {
            let (vx, vz) = (tx - feet.0, tz - feet.2);
            -(dx * vx + dz * vz)
        })
    };
    [(1, 0), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .enumerate()
        .filter_map(|(i, d)| {
            let cells: Vec<Cell> = [1, 0]
                .iter()
                .map(|dy| (feet.0 + d.0, feet.1 + dy, feet.2 + d.1))
                .filter(|c| clear(*c) != path::Class::Clear)
                .collect();
            (!cells
                .iter()
                .any(|c| lava_by(*c) || kind(*c) == Some(BlockKind::Lava)))
            .then(|| {
                (
                    (faces(d), std::cmp::Reverse(run(d)), along(d), i),
                    (d, cells),
                )
            })
        })
        .min_by_key(|(k, _)| *k)
        .map(|(_, v)| v)
}

/// A known place's walk ends within this of its cell (issue 17's valley and forest walks).
pub const PLACE_GOAL: f64 = 4.0;
/// The travel's forest walk ends on the nylium cell itself, or beside it: the feet's biome is
/// the stage (`Stage::Forest`), and a walk stopped 4 short of a forest's edge stands outside it.
pub const FOREST_GOAL: f64 = 1.0;

/// Ticks between two notes of the trip's state (a minute of game time; a heading leg of 48
/// blocks is about one at a walk).
pub const TRAVEL_NOTE_EVERY: u64 = 1200;

/// What the trip has left, for its notes: health, food, pickaxe uses, filler, rods.
pub fn travel_state(w: &World, rules: Option<&crate::make::SurvivalRules>) -> String {
    format!(
        "health {:?} (danger {}), food {:?}, pickaxe uses {}, filler {}, rods {}",
        w.player.health,
        rules.map_or(0.0, |r| r.danger_health),
        w.player.food,
        pickaxe_uses_left(w),
        filler_held(w),
        craft::count(w, ItemKind::BlazeRod)
    )
}

/// Targets of `go_toward` within this (by the route's measure) are one place: its tries add up.
pub const PLACE_SAME: f64 = 8.0;

/// The kinds a nook's open side must not face at build time while another side is open.
pub const NOOK_SHOOTERS: &[EntityKind] = &[EntityKind::Ghast, EntityKind::Skeleton];

/// The side a nook at `feet` is left open on: the longest open run (`cover::open_runs`), but not
/// one facing (within 60 degrees) a ticking ghast or skeleton within `cover::COVER_RANGE` while a
/// side with any open run does not. With its run.
pub fn nook_side(w: &World, feet: Cell) -> ((i32, i32), usize) {
    let shooters: Vec<[f64; 3]> = w
        .entities
        .values()
        .filter(|e| !e.dead && NOOK_SHOOTERS.contains(&e.kind) && ticking(w, e.pos))
        .filter(|e| {
            let c = [
                f64::from(feet.0) + 0.5,
                f64::from(feet.1),
                f64::from(feet.2) + 0.5,
            ];
            distance(c, e.pos) <= cover::COVER_RANGE
        })
        .map(|e| e.pos)
        .collect();
    let faces = |(dx, dz): (i32, i32)| {
        shooters.iter().any(|p| {
            let (vx, vz) = (
                p[0] - f64::from(feet.0) - 0.5,
                p[2] - f64::from(feet.2) - 0.5,
            );
            let len = (vx * vx + vz * vz).sqrt();
            len > 0.0 && (f64::from(dx) * vx + f64::from(dz) * vz) / len > 0.5
        })
    };
    let runs = cover::open_runs(w, feet);
    let best = |safe: bool| {
        runs.iter()
            .rev()
            .filter(|r| !safe || (r.1 > 0 && !faces(r.0)))
            .max_by_key(|(_, n)| *n)
            .copied()
    };
    best(true).or_else(|| best(false)).unwrap_or(((1, 0), 0))
}

/// Whether a ticking blaze or ghast within `cover::COVER_RANGE` has a line to the body.
pub fn seen_by_far_shooter(w: &World) -> bool {
    let Some(body) = w.body else {
        return false;
    };
    let eyes: Vec<[f64; 3]> = w
        .entities
        .values()
        .filter(|e| !e.dead && cover::FAR_SHOOTERS.contains(&e.kind))
        .filter(|e| distance(e.pos, body.pos) <= cover::COVER_RANGE && ticking(w, e.pos))
        .map(|e| [e.pos[0], e.pos[1] + 1.2, e.pos[2]])
        .collect();
    !eyes.is_empty() && cover::seen_body(w, &eyes, body.pos)
}

/// What a step of the pocket did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pocket {
    /// A block placed or waited on.
    Building,
    /// No open cell round the body: sealed.
    Closed,
    /// It cannot be sealed: why.
    Cannot(&'static str),
}

impl Plan {
    /// Every tick's controls, their look kept off every enderman (`look::keep_off`); in the
    /// pocket at the stage, eyes down. The one place a look leaves the planner.
    pub(crate) fn keep_look(&mut self, w: &World, c: Controls) -> Controls {
        // >>> pearls (P3): in the hunt the eyes are the hunt's rows' (issue 18f).
        let c = if self.met && self.ender.reached_at.is_some() && !self.pearls.started {
            // <<< pearls
            Controls {
                pitch: Some(EYES_DOWN),
                ..c
            }
        } else {
            c
        };
        self.count_near_misses(w);
        // >>> pearls (P3): the provoke row's one target is exempt while that row runs.
        // >>> E7 (issue 20): a clutch's pour is sent as asked, noted each time it comes near.
        let pour = crate::look::pouring(w, &self.acts);
        let (kept, why, unbent) = crate::look::keep_off_act(w, c, self.pearls.provoking, pour);
        // <<< E7
        // <<< pearls
        // >>> E7 (issue 20)
        if let Some((id, why)) = why.filter(|_| unbent) {
            self.ender.pours_unbent += 1;
            let d = w
                .body
                .zip(w.entities.get(&i32::try_from(id).unwrap_or(i32::MAX)))
                .map_or(-1.0, |(b, e)| distance(b.pos, e.pos));
            self.note(
                w.ticks,
                format!("clutch pour sent unbent near enderman {id}"),
                format!(
                    "pitch {:.0} would {} it {d:.1} off; the water must land under the feet and the fall is the bigger danger; {} in the run",
                    c.pitch.unwrap_or(w.player.pitch),
                    match why {
                        crate::look::Kept::Stare => "stare at",
                        crate::look::Kept::Guard => "come within the guard of",
                    },
                    self.ender.pours_unbent
                ),
            );
            return kept;
        }
        // <<< E7
        // >>> pumpkin (issue 80): the guard as a backstop, counted, never bending.
        if why.is_none()
            && let Some((id, why)) = crate::look::spared(w, &c, self.pearls.provoking)
        {
            self.ender.looks_spared += 1;
            if let Some(n) = crate::look::count_spared(&mut self.ender.spared, id) {
                let at = w
                    .entities
                    .get(&i32::try_from(id).unwrap_or(i32::MAX))
                    .map(|e| path::feet_cell(e.pos));
                self.note(
                    w.ticks,
                    format!("stare spared by the pumpkin: enderman {id} at {at:?}"),
                    format!(
                        "pitch {:.0} would {} it bare-headed; {n} looks at it, {} in the run; sent unbent",
                        c.pitch.unwrap_or(w.player.pitch),
                        match why {
                            crate::look::Kept::Stare => "stare at",
                            crate::look::Kept::Guard => "come within the guard of",
                        },
                        self.ender.looks_spared
                    ),
                );
            }
        }
        // <<< pumpkin
        if let Some((id, why)) = why {
            self.ender.looks_kept += 1;
            // >>> E7 (issue 20, docs/problems/end-gaze.md): a look kept only by the guard.
            if why == crate::look::Kept::Guard {
                self.ender.looks_guarded += 1;
            }
            // <<< E7
            let tick = w.ticks;
            if self
                .ender
                .look_noted_at
                .is_none_or(|t| tick >= t + LOOK_NOTE_EVERY)
            {
                self.ender.look_noted_at = Some(tick);
                let d = w
                    .body
                    .zip(w.entities.get(&i32::try_from(id).unwrap_or(i32::MAX)))
                    .map_or(-1.0, |(b, e)| distance(b.pos, e.pos));
                self.note(
                    tick,
                    format!("look kept off enderman {id}"),
                    format!(
                        "pitch {:.0} would {} it {d:.1} off; sent {:.0}; {} looks kept in the run, {} by the guard",
                        c.pitch.unwrap_or(w.player.pitch),
                        match why {
                            crate::look::Kept::Stare => "stare at",
                            crate::look::Kept::Guard => "come within the guard of",
                        },
                        kept.pitch.unwrap_or(w.player.pitch),
                        self.ender.looks_kept,
                        self.ender.looks_guarded
                    ),
                );
            }
        }
        kept
    }

    /// An enderman whose stared-at flag is set: noted once each (the filter should leave none).
    fn count_near_misses(&mut self, w: &World) {
        let stared: Vec<i32> = w
            .entities
            .iter()
            .filter(|(id, e)| {
                e.kind == EntityKind::Enderman
                    && matches!(e.metadata.get(&STARED_INDEX), Some(MetaValue::Bool(true)))
                    && !self.ender.near_misses.contains(id)
                    // >>> pearls (P3): the provoke row's target is stared at on purpose.
                    && !self.pearls.provoked.contains(id)
                // <<< pearls
            })
            .map(|(id, _)| *id)
            .collect();
        // >>> E7 (issue 20, docs/problems/end-gaze.md): the jar's look-for-player goal takes a
        // player it is already angry at as if stared at (`isAngerInducing` is
        // `isBeingStaredBy || isAngryAt`, probe 45472254333), so the flag also rises on an
        // enderman angry from a blow or from before (race 46071506005 lane 5: enderman 93 angry
        // since tick 40, at 17 of 40 health, flagged at 400 in the fight). Such a flag is told
        // apart, not counted as a near miss: it was angry before (creepy seen without the flag)
        // or hurt (under its full health).
        for (id, e) in w
            .entities
            .iter()
            .filter(|(_, e)| e.kind == EntityKind::Enderman)
        {
            let creepy = matches!(e.metadata.get(&CREEPY_INDEX), Some(MetaValue::Bool(true)));
            let flag = matches!(e.metadata.get(&STARED_INDEX), Some(MetaValue::Bool(true)));
            if creepy && !flag && !self.ender.angry_first.contains(id) {
                self.ender.angry_first.push(*id);
            }
        }
        let (anger, stared): (Vec<i32>, Vec<i32>) = stared.into_iter().partition(|id| {
            self.ender.angry_first.contains(id)
                || w.entities
                    .get(id)
                    .and_then(world::Entity::health)
                    .is_some_and(|h| h < ENDERMAN_HEALTH)
        });
        for id in anger {
            self.ender.near_misses.push(id);
            self.ender.anger_flags += 1;
            self.note(
                w.ticks,
                format!("stared-at flag of angry enderman {id}"),
                format!(
                    "set by its anger, not a look (angry before, or hurt); {} in the run; pitch {:.0}",
                    self.ender.anger_flags, w.player.pitch
                ),
            );
        }
        // <<< E7
        for id in stared {
            self.ender.near_misses.push(id);
            let n = u64::try_from(self.ender.near_misses.len())
                .unwrap_or(u64::MAX)
                .saturating_sub(self.ender.anger_flags);
            self.note(
                w.ticks,
                format!("near miss: enderman {id} stared at"),
                format!(
                    "its stared-at flag is set; {n} in the run; pitch {:.0}",
                    w.player.pitch
                ),
            );
        }
    }

    /// A provoked enderman: the bot seals a pocket where it stands and holds in it, eyes down,
    /// until the enderman is calm, gone or farther than `APPROACH_FROM`. Never a swing. Ahead of
    /// every task but the always-rows (an escape from lava still comes first).
    pub(crate) fn ender_threat(&mut self, w: &World, tick: u64) -> Option<Controls> {
        // >>> pearls (P3, issue 18f): in the hunt the hunt's rows answer a provoked enderman
        // (from the burrow, or a capped pocket with none built: P4's closed loop held this
        // pocket to the cap).
        if self.pearls.started && !self.home_hunt_over() {
            return None;
        }
        // <<< pearls
        // >>> E3 (issue 20e): in the End a roofed 2-high cell no enderman can enter (the bunker,
        // its tunnels) is the pocket already: the work goes on (race 45869900923: both bots held
        // pockets in their stock tunnels from tick 3,480 to the cap at 20 health).
        if self.end_covered(w, tick) {
            return None;
        }
        // <<< E3
        // >>> E4 (issue 20f): up a pillar or a spike the crystals' work goes on (the strike, or the
        // way down): no enderman reaches a one-wide column's top, and a pocket sealed there held
        // the bot still for the charging dragon (race 45890149072 lane 0: struck off at y 80).
        if self.spikes_up_high(w) {
            if let Some(id) = angry(w) {
                self.spikes_note(
                    tick,
                    "spikes: up high, no enderman pocket".to_owned(),
                    format!("enderman {id} provoked; the crystals' work goes on"),
                );
            }
            return None;
        }
        // <<< E4
        // >>> Q8 (issue 19): on the way home a provoked enderman's hold is capped at
        // `home::ENDER_HOLD_MAX`, then that enderman is left (Q9's race 45764756002 lane 2: the
        // top-up ended on its clock in the tick one was provoked, and the bot held a 0-block pocket
        // in the forest from 6,040 past 23,440 at 19.8 health, the trip never begun).
        let home = self.ender.phase == EnderPhase::Home && self.ender.home.top_up_over;
        if home
            && let Some(id) = angry(w)
            && !self.ender.home.enders_left.contains(&id)
        {
            let since = match self.ender.home.ender_hold {
                Some((held, t)) if held == id => t,
                Some(_) | None => {
                    self.ender.home.ender_hold = Some((id, tick));
                    tick
                }
            };
            let near = w
                .entities
                .get(&id)
                .zip(w.body)
                .map_or(f64::MAX, |(e, b)| crate::home::dist(e.pos, b.pos));
            // At the cap with it still within `ENDER_RELEASE`: never walked out of the pocket (Q9's
            // race 45776886803 lane 0: released with it 2 off, four hits in 60 ticks, dead). On it
            // (`ENDER_FIGHT`) over the danger line it is fought from the pocket; else the hold goes on.
            let capped = tick.saturating_sub(since) >= crate::home::ENDER_HOLD_MAX;
            if capped && near <= crate::home::ENDER_RELEASE {
                let danger = self
                    .table
                    .as_ref()
                    .map_or(8.0, |t| t.survival.danger_health);
                if near <= crate::home::ENDER_FIGHT
                    && w.player.health.is_some_and(|h| h > danger)
                    && !matches!(self.task, crate::Task::Defend(_))
                    && let Some(rules) = self.table.as_ref().map(|t| t.survival.clone())
                {
                    self.ender.home.ender_fights += 1;
                    self.note(
                        tick,
                        format!("home: fight enderman {id} from the pocket"),
                        format!(
                            "{near:.1} off at the hold's cap; health {:?}; fight {}",
                            w.player.health, self.ender.home.ender_fights
                        ),
                    );
                    self.task = crate::Task::Defend(Box::new(crate::defend::Defend::new(
                        w,
                        id,
                        EntityKind::Enderman,
                        &rules,
                        tick,
                    )));
                    return Some(Controls::default());
                }
                if self.ender.home.ender_near_noted != Some(id) {
                    self.ender.home.ender_near_noted = Some(id);
                    self.note(
                        tick,
                        format!("home: enderman {id} still near at the hold's cap"),
                        format!(
                            "{near:.1} off, within {}; the hold goes on",
                            crate::home::ENDER_RELEASE
                        ),
                    );
                }
            }
            if capped && near > crate::home::ENDER_RELEASE {
                self.ender.home.enders_left.push(id);
                self.ender.home.ender_hold = None;
                self.ender.threat = None;
                self.note(
                    tick,
                    format!("home: left the pocket from enderman {id}"),
                    format!(
                        "held {} ticks; health {:?}; on with the trip, never a swing; left {}",
                        crate::home::ENDER_HOLD_MAX,
                        w.player.health,
                        self.ender.home.enders_left.len()
                    ),
                );
                return None;
            }
        }
        if home && angry(w).is_some_and(|id| self.ender.home.enders_left.contains(&id)) {
            return None;
        }
        // <<< Q8
        let Some(id) = angry(w) else {
            if let Some(old) = self.ender.threat.take() {
                self.note(
                    tick,
                    format!("enderman {old} calm or gone"),
                    "out of the pocket, on with the task".to_owned(),
                );
            }
            return None;
        };
        if self.ender.threat != Some(id) {
            self.ender.threat = Some(id);
            let creepy = w.entities.get(&id).is_some_and(|e| {
                matches!(e.metadata.get(&CREEPY_INDEX), Some(MetaValue::Bool(true)))
            });
            self.note(
                tick,
                format!("provoked enderman {id}: into a sealed pocket"),
                format!(
                    "{}; health {:?}; never a swing at an enderman (issue 17)",
                    if creepy {
                        "its creepy flag is set"
                    } else {
                        "an enderman hit the bot"
                    },
                    w.player.health
                ),
            );
        }
        let state = self.pocket_step(w, tick);
        if matches!(state, Pocket::Closed | Pocket::Cannot(_))
            && self
                .ender
                .held_noted_at
                .is_none_or(|t| tick >= t + NOTE_EVERY)
        {
            self.ender.held_noted_at = Some(tick);
            self.note(
                tick,
                format!("held from enderman {id}"),
                match state {
                    Pocket::Cannot(why) => format!("pocket not sealed: {why}; eyes down"),
                    Pocket::Closed | Pocket::Building => {
                        format!(
                            "in a sealed pocket of {} blocks, eyes down",
                            self.ender.pocket_blocks
                        )
                    }
                },
            );
        }
        Some(Controls {
            pitch: Some(EYES_DOWN),
            ..Controls::default()
        })
    }

    /// The next block of a pocket round the body (the cook's hut: the cells beside the feet and
    /// the head, then the roof), one a `SHELTER_EVERY_TICKS`.
    pub(crate) fn pocket_step(&mut self, w: &World, tick: u64) -> Pocket {
        self.shell_step(w, tick, None)
    }

    /// The pocket, or with `open` a nook (`cover::nook_block`): the same blocks, one side left.
    fn shell_step(&mut self, w: &World, tick: u64, open: Option<(i32, i32)>) -> Pocket {
        let Some(body) = w.body else {
            return Pocket::Building;
        };
        // On soul sand the feet sink into its cell: the body is counted from the cell over it.
        let feet = path::stand_cell(w, body.pos);
        let pos = [body.pos[0], f64::from(feet.1), body.pos[2]];
        if self.ender.pocket_cell != Some(feet) {
            self.ender.pocket_cell = Some(feet);
            self.ender.pocket_blocks = 0;
            self.ender.pocket_clicks.clear();
        }
        let threat = self
            .ender
            .threat
            .and_then(|id| w.entities.get(&id))
            .map(|e| e.pos);
        let next = match open {
            Some(side) => cover::nook_block(w, pos, side),
            None => cover::pocket_block(w, pos, threat),
        };
        let Some((cell, click, face)) = next else {
            return Pocket::Closed;
        };
        // >>> pearls (P3): a cell clicked 3 times and still open is given up (the frontier race
        // 45542558792 clicked (475, 41, 152) 23 times).
        if self
            .ender
            .pocket_clicks
            .iter()
            .any(|(c, n)| *c == cell && *n >= POCKET_CLICKS)
        {
            return Pocket::Cannot("a pocket cell clicked 3 times stays open");
        }
        // <<< pearls
        if !body.on_ground {
            return Pocket::Building;
        }
        if self.ender.pocket_blocks >= POCKET_MAX {
            return Pocket::Cannot("pocket given up");
        }
        let Some(item) = crate::SHELTER_BLOCKS
            .iter()
            .copied()
            .find(|k| craft::count(w, *k) > 0)
        else {
            return Pocket::Cannot("no block held for a pocket");
        };
        if w.window.is_some() && w.click.is_none() && self.acts.is_empty() {
            self.acts.push(world::Act::CloseWindow);
            return Pocket::Building;
        }
        if w.window.is_some()
            || w.click.is_some()
            || !self.acts.is_empty()
            || tick < self.ender.pocket_at
        {
            return Pocket::Building;
        }
        match hold::toward(w, item) {
            hold::Hold::Held => {
                self.ender.pocket_at = tick + crate::SHELTER_EVERY_TICKS;
                self.ender.pocket_blocks += 1;
                // >>> pearls (P3)
                match self
                    .ender
                    .pocket_clicks
                    .iter_mut()
                    .find(|(c, _)| *c == cell)
                {
                    Some(e) => e.1 += 1,
                    None => self.ender.pocket_clicks.push((cell, 1)),
                }
                // <<< pearls
                self.acts.push(world::Act::UseOn {
                    pos: world::BlockPos::new(click.0, click.1, click.2),
                    face,
                });
                self.note(
                    tick,
                    format!("pocket block {} at {cell:?}", self.ender.pocket_blocks),
                    format!("a 2-high pocket round the feet {feet:?}; on {click:?} face {face}"),
                );
                Pocket::Building
            }
            hold::Hold::Act(a) => {
                self.acts.push(a);
                Pocket::Building
            }
            hold::Hold::Wait => Pocket::Building,
            hold::Hold::Missing => Pocket::Cannot("no block held for a pocket"),
        }
    }

    /// Issue 17's task, after the leave walk: the stage and its safe hold, recovery, the
    /// provisions note, the approach, the forest wait, out of the fortress, then the heading.
    pub(crate) fn endermen_task(&mut self, w: &World, tick: u64) -> Task {
        let Some(body) = w.body else {
            return Task::Idle;
        };
        let feet = path::feet_cell(body.pos);
        // >>> pearls (P3, the orchestrator 2026-11-24): a bot resumed in the warped forest with its
        // rods goes straight to the hunt, no issue-17 pocket first (the frontier race 45542558792:
        // all 8 bots walled themselves in at tick 40 in Reach, and the base found no way out).
        // In Reach only: from Travel, P2's hand-over below notes the forest reached.
        if self.ender.phase == EnderPhase::Reach
            && craft::count(w, ItemKind::BlazeRod) >= crate::RODS_WANTED
            && (w.feet_biome() == Some("warped_forest")
                || w.stage_reached
                    .is_some_and(|s| s >= world::stage::Stage::Forest))
        {
            self.ender.phase = EnderPhase::Hunt;
            self.note(
                tick,
                "resumed in the forest: on to the hunt".to_owned(),
                format!(
                    "{} rods held, the feet's biome {:?}, the stage {:?}",
                    craft::count(w, ItemKind::BlazeRod),
                    w.feet_biome(),
                    w.stage_reached
                ),
            );
        }
        // <<< pearls
        // >>> travel (P2, issue 18c, docs/problems/pearls-travel.md): the forest at the feet ends
        // the travel; the hunt is the next phase's.
        if self.ender.phase == EnderPhase::Travel && w.feet_biome() == Some("warped_forest") {
            self.ender.phase = EnderPhase::Hunt;
            self.note(
                tick,
                "warped forest reached: on to the hunt".to_owned(),
                format!(
                    "the feet's biome at {feet:?}; {}",
                    travel_state(w, self.table.as_ref().map(|t| &t.survival))
                ),
            );
        }
        // >>> home (Q2, issue 19d): 12 pearls held under the race and the way home begins.
        if self.ender.phase == EnderPhase::Hunt {
            self.home_begin(w, tick);
        }
        if self.ender.phase == EnderPhase::Home {
            return self.home_task(w, tick).unwrap_or(Task::Idle);
        }
        // <<< home
        if self.ender.phase == EnderPhase::Hunt {
            return self.pearls_task(w, tick).unwrap_or(Task::Idle);
        }
        if self.ender.phase == EnderPhase::Travel
            && let Some(t) = self.exit_step(w, tick)
        {
            return t;
        }
        // The stage seen by the world's ladder (a resumed bot's first look may come after it).
        if self.ender.reached_at.is_none()
            && self.ender.phase == EnderPhase::Reach
            && w.stage_reached
                .is_some_and(|s| s >= world::stage::Stage::Endermen)
        {
            self.ender.reached_at = Some(tick);
            self.note(
                tick,
                "endermen reached".to_owned(),
                format!(
                    "the stage is held ({:?}); a sealed pocket and eyes down before the hand-over",
                    w.stage_reached
                ),
            );
        }
        // <<< travel
        // The stage: a ticking enderman within 32. Sealed in, eyes down, then the aim is met.
        if self.ender.reached_at.is_none()
            && let Some(s) = near_ticking(w)
        {
            self.ender.reached_at = Some(tick);
            self.note(
                tick,
                "endermen reached".to_owned(),
                format!(
                    "enderman {} ticking {:.1} off; a sealed pocket and eyes down before the aim is met",
                    s.id, s.dist
                ),
            );
        }
        if self.ender.reached_at.is_some() && self.ender.phase == EnderPhase::Reach {
            return match self.pocket_step(w, tick) {
                Pocket::Building => {
                    self.retry_at = tick + 1;
                    Task::Idle
                }
                // >>> travel (P2, issue 18c): the race goes on from the sealed pocket to a warped
                // forest; `met` waits for the pearls.
                Pocket::Closed if self.aim == crate::Aim::Race => {
                    self.hand_over(w, tick, feet, "sealed");
                    self.retry_at = tick + 1;
                    Task::Idle
                }
                Pocket::Cannot(why) if self.aim == crate::Aim::Race => {
                    self.hand_over(w, tick, feet, why);
                    self.retry_at = tick + 1;
                    Task::Idle
                }
                // <<< travel
                Pocket::Closed => {
                    self.met = true;
                    self.note(
                        tick,
                        "endermen met".to_owned(),
                        format!(
                            "held in a sealed pocket of {} blocks at {feet:?}, eyes down",
                            self.ender.pocket_blocks
                        ),
                    );
                    Task::Idle
                }
                Pocket::Cannot(why) => {
                    self.met = true;
                    self.note(
                        tick,
                        "endermen met unsealed".to_owned(),
                        format!("{why}; eyes down at {feet:?}"),
                    );
                    Task::Idle
                }
            };
        }
        let rules = self.table.as_ref().map(|t| t.survival.clone());
        if !self.ender.provisions_noted {
            self.ender.provisions_noted = true;
            let reserve = rules.as_ref().map_or(0, |r| r.pickaxe_reserve);
            let food = rules.as_ref().map_or(0, |r| crate::eat::food_points(w, r));
            self.note(
                tick,
                "provisions".to_owned(),
                format!(
                    "pickaxe uses left {} (reserve {reserve}); filler {} (keep {FILLER_KEEP}); blaze rods {} (never spent); food {food} points held, bar {:?}; health {:?}",
                    pickaxe_uses_left(w),
                    filler_held(w),
                    craft::count(w, ItemKind::BlazeRod),
                    w.player.food,
                    w.player.health
                ),
            );
        }
        // Recover before travel.
        if let Some(r) = &rules {
            let health = w.player.health;
            let heal = crate::can_heal(w.player.food, crate::eat::best_food(w, r).is_some());
            let stuck = health.is_some_and(|h| h <= r.danger_health) && !heal;
            if !stuck {
                self.ender.unhealed_hold_since = None;
            }
            let since = if stuck {
                *self.ender.unhealed_hold_since.get_or_insert(tick)
            } else {
                tick
            };
            if stuck && unhealed_hold_over(since, tick) {
                if tick == since.saturating_add(UNHEALED_HOLD_TICKS) {
                    self.note(
                        tick,
                        "hold in cover over: nothing to heal with".to_owned(),
                        format!(
                            "health {health:?}, food {:?} and no safe food held after {UNHEALED_HOLD_TICKS} ticks; the stage goes on with what it has",
                            w.player.food
                        ),
                    );
                }
            } else if stuck {
                if self
                    .ender
                    .held_noted_at
                    .is_none_or(|t| tick >= t + NOTE_EVERY)
                {
                    self.ender.held_noted_at = Some(tick);
                    self.note(
                        tick,
                        "hold in cover: nothing to heal with".to_owned(),
                        format!(
                            "health {health:?} at or under the danger line {}, food {:?} and no safe food held; a pocket, never a death as a plan",
                            r.danger_health, w.player.food
                        ),
                    );
                }
                self.pocket_step(w, tick);
                self.retry_at = tick + 1;
                return Task::Idle;
            }
            if health.is_some_and(|h| h < r.travel_health) && seen_by_far_shooter(w) {
                if let Some(t) = self.take_cover(w, tick) {
                    if self
                        .ender
                        .recover_noted_at
                        .is_none_or(|t| tick >= t + NOTE_EVERY)
                    {
                        self.ender.recover_noted_at = Some(tick);
                        self.note(
                            tick,
                            "recover before travel".to_owned(),
                            format!(
                                "health {health:?} under {} with a ticking blaze or ghast in sight; food {:?}",
                                r.travel_health, w.player.food
                            ),
                        );
                    }
                    return t;
                }
                if self
                    .ender
                    .travel_noted_at
                    .is_none_or(|t| tick >= t + NOTE_EVERY)
                {
                    self.ender.travel_noted_at = Some(tick);
                    self.note(
                        tick,
                        "travel hurt".to_owned(),
                        format!(
                            "health {health:?} under {} and no rest to take (food {:?}, safe food held {heal}); on with the danger rules",
                            r.travel_health, w.player.food
                        ),
                    );
                }
            }
        }
        let travel = self.ender.phase == EnderPhase::Travel;
        // In travel the stage is passed: no enderman is walked to (the hunt waits for the forest).
        if !travel && let Some(t) = self.approach(w, tick) {
            return t;
        }
        // >>> travel (P2, issue 18c): a warped forest known from blocks seen is walked to by the
        // cell stood on; a note of the trip's state every `TRAVEL_NOTE_EVERY`.
        if travel {
            self.travel_note(w, tick);
            if let Some(c) = self.forest_cell(w, tick)
                && let Some(t) = self.go_toward(w, tick, c, FOREST_GOAL, "the warped forest")
            {
                return t;
            }
        }
        // <<< travel
        if self
            .ender
            .fortress_at
            .is_none_or(|t| tick >= t + FORTRESS_EVERY)
        {
            self.ender.fortress_at = Some(tick);
            self.ender.fortress = fortress_bounds(w);
        }
        let bounds = self.ender.fortress;
        // A warped forest known from blocks seen comes first (the enderman is its only monster).
        if !travel
            && !in_forest(w)
            && let Some(c) = w
                .memory
                .forest_known()
                .and_then(|k| column_target(w, k, FOREST_KINDS))
            && let Some(t) = self.go_toward(w, tick, c, PLACE_GOAL, "the warped forest")
        {
            return t;
        }
        // In a warped forest with none near: wait for one to spawn.
        if !travel && in_forest(w) && !self.ender.forest_over {
            let wait = rules.as_ref().map_or(0, |r| r.forest_wait_ticks);
            let since = *self.ender.forest_since.get_or_insert(tick);
            if since == tick {
                self.note(
                    tick,
                    "wait in the warped forest".to_owned(),
                    format!("on warped nylium at {feet:?}, no ticking enderman within {ENDERMAN_NEAR}; up to {wait} ticks"),
                );
            }
            if tick.saturating_sub(since) < wait {
                self.retry_at = tick + crate::RETRY_TICKS;
                return Task::Idle;
            }
            self.ender.forest_over = true;
            self.note(
                tick,
                "forest wait over".to_owned(),
                format!("no enderman came within {ENDERMAN_NEAR} in {wait} ticks; on"),
            );
        }
        // A soul sand valley known (seen soul sand and soul soil), or stood in: there, in a nook,
        // wait for an enderman (docs/problems/endermen.md, the decision of 2026-11-24).
        if !travel && !self.ender.valley_over {
            if in_valley(w) {
                let wait = rules.as_ref().map_or(0, |r| r.valley_wait_ticks);
                if let Some(t) = self.valley_wait(w, tick, wait) {
                    return t;
                }
            } else if let Some(c) = self.valley_cell(w, tick)
                && let Some(t) = self.go_toward(w, tick, c, PLACE_GOAL, "the soul sand valley")
            {
                return t;
            }
        }
        // Out of the fortress's footprint on a plain walk first: no stairs down inside it, where
        // the floors are thin over the lava sea (clojurecraft #715).
        // Not in travel: the heading turns from a fortress seen ahead, and its tunnel takes no stair
        // down in a footprint (race 45531575517 lane 3: this walk led it along a second fortress).
        if let Some(b) = bounds.filter(|b| !travel && in_footprint(*b, feet)) {
            let centre = ((b.0 + b.2) / 2, feet.1, (b.1 + b.3) / 2);
            let half = (b.2 - b.0).max(b.3 - b.1) / 2;
            let range = f64::from(half + FORTRESS_PAD + 2);
            let goal = Goal::Afar { pos: centre, range };
            if !self.refused_now(centre, tick) {
                let mut walk = Walk::new(centre, goal, Arrive::Goal, tick);
                if walk.route_now(w, tick) {
                    self.walks += 1;
                    self.refuse(centre, tick);
                    self.note(
                        tick,
                        "out of the fortress footprint".to_owned(),
                        format!(
                            "bricks from ({}, {}) to ({}, {}); a plain walk to {range:.0} from {centre:?}, no stairs down inside",
                            b.0, b.1, b.2, b.3
                        ),
                    );
                    return Task::Explore(walk);
                }
                self.refuse(centre, tick);
            }
        }
        self.travel_on(w, tick, rules.as_ref().map_or(0, |r| r.pickaxe_reserve))
    }

    /// The approach (17e.1): an enderman seen within `SIGHTING_RANGE`, ticking ones first,
    /// walked to within `APPROACH_GOAL` by a plain route, else the far
    /// walk; never tunnelled. Each given up after `CHASE_TRIES` walks or `CHASE_TICKS`.
    fn approach(&mut self, w: &World, tick: u64) -> Option<Task> {
        // >>> sight (issue 76): endermen in range the approach may not choose, noted.
        self.note_unseen(w, tick, SIGHTING_RANGE, "an enderman to approach", &|e| {
            e.kind == EntityKind::Enderman
        });
        // <<< sight
        let candidates: Vec<Sighting> = endermen(w)
            .into_iter()
            .filter(|s| !self.ender.given_up.contains(&s.id))
            // >>> sight (issue 76): an enderman walked to only when seen.
            .filter(|s| crate::seen::entity_id_seen(w, s.id))
            // <<< sight
            .filter(|s| {
                // Ticking or frozen, any seen within `SIGHTING_RANGE` (ticking ones first): a
                // ticking enderman 64.9 off was left alone for 2,000 ticks by a bot waiting in
                // its nook, the rule then being 64 for a ticking one (race 45487204794 lane 1).
                s.dist <= SIGHTING_RANGE
            })
            .collect();
        // Ticking ones first, each nearest first.
        let mut order = candidates.clone();
        order.sort_by(|a, b| {
            b.ticking
                .cmp(&a.ticking)
                .then(a.dist.total_cmp(&b.dist))
                .then(a.id.cmp(&b.id))
        });
        for s in order {
            let chase = match self.ender.chases.iter().position(|c| c.0 == s.id) {
                Some(i) => i,
                None => {
                    self.ender.chases.push((s.id, tick, 0));
                    self.ender.chases.len() - 1
                }
            };
            let (_, first, tries) = self.ender.chases[chase];
            if tries >= CHASE_TRIES || tick.saturating_sub(first) >= CHASE_TICKS {
                self.ender.given_up.push(s.id);
                self.note(
                    tick,
                    format!("enderman {} given up", s.id),
                    format!(
                        "{tries} walks toward it in {} ticks; {:.1} off, ticking {}",
                        tick.saturating_sub(first),
                        s.dist,
                        s.ticking
                    ),
                );
                continue;
            }
            self.ender.chases[chase].2 += 1;
            let c = path::feet_cell(s.pos);
            let goal = Goal::Near {
                pos: c,
                range: APPROACH_GOAL,
            };
            let mut walk = Walk::new(c, goal, Arrive::Goal, tick);
            let mut how = "a plain route";
            if !walk.route_now(w, tick) {
                walk = Walk::far_to(c, goal, tick);
                how = "the far walk";
                if !walk.route_now(w, tick) {
                    self.note(
                        tick,
                        format!("no way to enderman {}", s.id),
                        format!(
                            "{:.1} off, ticking {}; walk {} of {CHASE_TRIES}",
                            s.dist,
                            s.ticking,
                            tries + 1
                        ),
                    );
                    continue;
                }
            }
            self.walks += 1;
            self.note(
                tick,
                format!("approach enderman {} at {c:?}", s.id),
                format!(
                    "{} {:.1} off; to {APPROACH_GOAL} by {how}, walk {} of {CHASE_TRIES}",
                    if s.ticking { "ticking" } else { "frozen" },
                    s.dist,
                    tries + 1
                ),
            );
            return Some(Task::Explore(walk));
        }
        None
    }

    /// The soul sand valley cell to go to (`valley_target`), skipping places given up; the soul
    /// cells refused for bricks beside them noted at most once a `NOTE_EVERY`.
    fn valley_cell(&mut self, w: &World, tick: u64) -> Option<Cell> {
        let skip: Vec<Cell> = self
            .ender
            .place_tries
            .iter()
            .filter(|p| p.1 >= CHASE_TRIES)
            .map(|p| p.0)
            .collect();
        // The search reads memory's sign and brick records for up to 32 columns: once a
        // `VALLEY_EVERY`, the answer kept between.
        if let Some((at, cell)) = self.ender.valley_cache
            && tick < at + VALLEY_EVERY
        {
            return cell;
        }
        let (cell, walled) = valley_target(w, &skip);
        self.ender.valley_cache = Some((tick, cell));
        if walled > 0
            && self
                .ender
                .valley_refused_at
                .is_none_or(|t| tick >= t + NOTE_EVERY)
        {
            self.ender.valley_refused_at = Some(tick);
            self.note(
                tick,
                format!("{walled} soul cells refused"),
                format!(
                    "nether bricks seen within {BRICK_NEAR}: a fortress's wart rooms or bridges, no valley; the target {cell:?}"
                ),
            );
        }
        cell
    }

    /// A walk toward a known place: a plain route, else the far walk, else (above the pickaxe
    /// reserve) the travel tunnel; at most `CHASE_TRIES` begun for one place, then it is noted
    /// given up and `None` from then on.
    fn go_toward(&mut self, w: &World, tick: u64, c: Cell, range: f64, what: &str) -> Option<Task> {
        let i = match self
            .ender
            .place_tries
            .iter()
            .position(|p| path::flat_distance(p.0, c) <= PLACE_SAME)
        {
            Some(i) => i,
            None => {
                self.ender.place_tries.push((c, 0));
                self.ender.place_tries.len() - 1
            }
        };
        let tries = self.ender.place_tries[i].1;
        if tries >= CHASE_TRIES {
            return None;
        }
        // One search a look, and none sooner than `GO_EVERY` after a fruitless one: a far
        // search on the frontier recording took about 516 ms (E2's replan probe 45483359193), and
        // a plain search, a far one and a tunnel's in one step stalls the bot's loop. The bot
        // holds where it is between tries.
        if tick < self.ender.go_next {
            self.retry_at = self.ender.go_next;
            return Some(Task::Idle);
        }
        self.ender.place_tries[i].1 += 1;
        let goal = Goal::Near { pos: c, range };
        let reserve = self
            .table
            .as_ref()
            .map_or(0, |t| t.survival.pickaxe_reserve);
        // The first try a plain route, the second the far walk (bridging), the third the travel
        // tunnel above the pickaxe reserve.
        let found = match tries {
            0 => {
                let mut walk = Walk::new(c, goal, Arrive::Goal, tick);
                walk.more.shun = self.ender.phase.travels();
                walk.route_now(w, tick).then_some((walk, "a plain route"))
            }
            1 => {
                let mut walk = Walk::far_to(c, goal, tick);
                walk.route_now(w, tick).then_some((walk, "the far walk"))
            }
            _ => None,
        };
        if let Some((walk, how)) = found {
            self.walks += 1;
            self.note(
                tick,
                format!("to {what} at {c:?}"),
                format!("by {how}, try {} of {CHASE_TRIES}", tries + 1),
            );
            return Some(Task::Explore(walk));
        }
        if tries >= 2
            && pickaxe_uses_left(w) > reserve
            && let Some(t) = self.tunnel_toward(w, c, (what, "no walk to it"), tick)
        {
            return Some(t);
        }
        self.note(
            tick,
            format!("no way to {what} at {c:?}"),
            format!("try {} of {CHASE_TRIES}", tries + 1),
        );
        if tries + 1 >= CHASE_TRIES {
            self.note(
                tick,
                format!("{what} given up"),
                format!("{CHASE_TRIES} tries with no way"),
            );
            return None;
        }
        self.ender.go_next = tick + GO_EVERY;
        self.retry_at = self.ender.go_next;
        Some(Task::Idle)
    }

    /// The wait in a soul sand valley: a nook built round the feet (its open side toward the most
    /// open floor, never toward a ticking ghast or skeleton while another side is open), then
    /// stood in until an enderman comes (the approach and the stage take it from there) or
    /// `wait` ticks pass. `None` once the wait is over.
    fn valley_wait(&mut self, w: &World, tick: u64, wait: u64) -> Option<Task> {
        let body = w.body?;
        let feet = path::stand_cell(w, body.pos);
        let since = *self.ender.valley_since.get_or_insert(tick);
        let spent = tick.saturating_sub(since);
        if spent >= wait {
            self.ender.valley_over = true;
            self.note(
                tick,
                "valley wait over".to_owned(),
                format!("no ticking enderman came within {ENDERMAN_NEAR} in {spent} ticks; on"),
            );
            return None;
        }
        // Falling (a ghast's fireball knocked a bot off its ledge, race 45487204794 lane 2: a
        // nook chosen at every cell of the fall): the nook waits for the ground.
        if !body.on_ground {
            self.retry_at = tick + 1;
            return Some(Task::Idle);
        }
        let side = match self.ender.nook_open {
            Some((at, side)) if at == feet => side,
            _ => {
                let (side, run) = nook_side(w, feet);
                self.ender.nook_open = Some((feet, side));
                self.note(
                    tick,
                    format!("nook at {feet:?}, open to {side:?}"),
                    format!(
                        "in a soul sand valley; open floor {run} cells that way; up to {wait} ticks for an enderman"
                    ),
                );
                side
            }
        };
        if self.shell_step(w, tick, Some(side)) == Pocket::Building {
            self.retry_at = tick + 1;
            return Some(Task::Idle);
        }
        if self
            .ender
            .valley_noted_at
            .is_none_or(|t| tick >= t + VALLEY_NOTE_EVERY)
        {
            self.ender.valley_noted_at = Some(tick);
            let near = endermen(w).into_iter().next();
            self.note(
                tick,
                "waiting in the soul sand valley".to_owned(),
                format!(
                    "{spent} of {wait} ticks in the nook at {feet:?} ({} blocks); nearest enderman {}; health {:?}",
                    self.ender.pocket_blocks,
                    near.map_or("none".to_owned(), |s| format!(
                        "{} at {:.1}, ticking {}",
                        s.id, s.dist, s.ticking
                    )),
                    w.player.health
                ),
            );
        }
        self.retry_at = tick + crate::RETRY_TICKS;
        Some(Task::Idle)
    }

    // >>> travel (P2, issue 18c, docs/problems/pearls-travel.md): the hand-over, the pocket's way
    // out, the forest by cell, the trip's notes.
    /// The endermen stage held in a pocket (sealed, or `why` not): on to a warped forest. The
    /// pocket's way out is chosen now (`exit_side`) and dug by `exit_step`.
    fn hand_over(&mut self, w: &World, tick: u64, feet: Cell, why: &str) {
        self.ender.phase = EnderPhase::Travel;
        let stand = w.body.map_or(feet, |b| path::stand_cell(w, b.pos));
        let toward = w
            .memory
            .forest_known()
            .map(|(cx, cz)| (cx * 16 + 8, cz * 16 + 8));
        self.ender.exit = exit_side(w, stand, toward);
        self.ender.exit_digs = 0;
        self.note(
            tick,
            "endermen reached: on to the forest".to_owned(),
            format!(
                "the pocket at {stand:?} {why} ({} blocks); the way out {}; {}",
                self.ender.pocket_blocks,
                match &self.ender.exit {
                    Some((d, cells)) => format!("to {d:?}, {} cells to open", cells.len()),
                    None => "none: lava beside every side".to_owned(),
                },
                travel_state(w, self.table.as_ref().map(|t| &t.survival))
            ),
        );
    }

    /// The pocket's way out: its cells dug one at a time (the dig picks the pickaxe), at most
    /// `EXIT_DIGS`; `None` once open or given up.
    fn exit_step(&mut self, w: &World, tick: u64) -> Option<Task> {
        let (side, cells) = self.ender.exit.clone()?;
        let shut: Vec<Cell> = cells
            .iter()
            .filter(|c| {
                path::classify(w.state_at(world::BlockPos::new(c.0, c.1, c.2)))
                    != path::Class::Clear
            })
            .copied()
            .collect();
        let Some(next) = shut.first().copied() else {
            self.ender.exit = None;
            self.note(
                tick,
                format!("out of the pocket to {side:?}"),
                format!(
                    "{} cells opened in {} digs; {}",
                    cells.len(),
                    self.ender.exit_digs,
                    travel_state(w, self.table.as_ref().map(|t| &t.survival))
                ),
            );
            return None;
        };
        if self.ender.exit_digs >= EXIT_DIGS {
            self.ender.exit = None;
            self.note(
                tick,
                "pocket exit given up".to_owned(),
                format!(
                    "{EXIT_DIGS} digs and {next:?} still shut; the travel's own ways from here"
                ),
            );
            return None;
        }
        self.ender.exit_digs += 1;
        self.note(
            tick,
            format!("pocket opened at {next:?}"),
            format!(
                "dig {} of the way out to {side:?}; pickaxe uses left {}",
                self.ender.exit_digs,
                pickaxe_uses_left(w)
            ),
        );
        Some(Task::Dig(crate::dig::Dig::new(w, next, tick)))
    }

    /// The warped forest cell to go to (`forest_target`), skipping places given up; nylium
    /// refused for no room noted at most once a `NOTE_EVERY`; the search once a `VALLEY_EVERY`.
    fn forest_cell(&mut self, w: &World, tick: u64) -> Option<Cell> {
        if w.memory.forests().is_empty() {
            return None;
        }
        if let Some((at, cell)) = self.ender.forest_cache
            && tick < at + VALLEY_EVERY
        {
            return cell;
        }
        let skip: Vec<Cell> = self
            .ender
            .place_tries
            .iter()
            .filter(|p| p.1 >= CHASE_TRIES)
            .map(|p| p.0)
            .collect();
        let (cell, shut) = forest_target(w, &skip);
        self.ender.forest_cache = Some((tick, cell));
        if shut > 0
            && self
                .ender
                .forest_refused_at
                .is_none_or(|t| tick >= t + NOTE_EVERY)
        {
            self.ender.forest_refused_at = Some(tick);
            self.note(
                tick,
                format!("{shut} nylium cells refused"),
                format!("no room over them for a body; the target {cell:?}"),
            );
        }
        cell
    }

    /// The trip's state, once a `TRAVEL_NOTE_EVERY`.
    fn travel_note(&mut self, w: &World, tick: u64) {
        if self
            .ender
            .travel_leg_at
            .is_some_and(|t| tick < t + TRAVEL_NOTE_EVERY)
        {
            return;
        }
        self.ender.travel_leg_at = Some(tick);
        let biome = w.feet_biome().unwrap_or("unknown");
        self.note(
            tick,
            "to the forest".to_owned(),
            format!(
                "at {:?} in {biome}; {} forest columns known; {}",
                w.body.map(|b| path::feet_cell(b.pos)),
                w.memory.forests().len(),
                travel_state(w, self.table.as_ref().map(|t| &t.survival))
            ),
        );
    }

    // <<< travel

    /// The way on with no enderman to go to: the heading (issue 17d).
    fn travel_on(&mut self, w: &World, tick: u64, reserve: i32) -> Task {
        // >>> heading (E2): the held heading (issue 17d, docs/problems/heading.md): a forest known,
        // else a soul sand valley, else the axis, leg by leg. `None` when it is over (a warped
        // forest at the feet, or turned out): the explore walk below.
        if let Some(t) = self.heading_task(w, tick) {
            return t;
        }
        let uses = pickaxe_uses_left(w);
        if uses <= reserve
            && self
                .ender
                .travel_noted_at
                .is_none_or(|t| tick >= t + NOTE_EVERY)
        {
            self.ender.travel_noted_at = Some(tick);
            self.note(
                tick,
                "no tunnel: the pickaxe reserve".to_owned(),
                format!("{uses} pickaxe uses left, reserve {reserve}; walks only"),
            );
        }
        // <<< heading
        if let Some(t) = self.explore_walk(w, tick, "no enderman in view") {
            return t;
        }
        self.retry_at = tick + crate::RETRY_TICKS;
        self.note(
            tick,
            "no way on toward endermen".to_owned(),
            "no tunnel leg and no explore walk".to_owned(),
        );
        Task::Idle
    }
}

// >>> pumpkin (issue 80, docs/problems/pumpkin.md): endermen angry at whom, in the End.
//
// The jar (probes 46160185304, 46160754145; brain/game/mc-pumpkin.md): an enderman picks a player
// itself only by a stare (`EndermanLookForPlayerGoal`); otherwise its target is its latest
// hurter with an entity (`HurtByTargetGoal`, no alert of others), and every hurt of the
// dragon's (wings, head, breath) is the dragon's. Its creepy flag is set for any target, so
// creepy is "angry", never "at the bot". One on the dragon turns on the bot only by a stare
// (the pumpkin and the guard prevent it) or a new hurt from the bot.

/// Why an angry enderman is taken as the bot's. Any of these, or doubt, makes it the bot's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum BotsWhy {
    /// Its latest hurt with an entity was the bot's (a strike, an arrow, a sweep).
    StruckByBot,
    /// An enderman hit the bot lately and this is the nearest angry one in reach of a blow.
    HitTheBot,
    /// Its stared-at flag is set: its look goal has the bot.
    StaredAt,
    /// The pearl hunt's provoke row stared at it on purpose.
    Provoked,
    /// Angry with no hurt with an entity seen: in doubt, the bot's.
    NoHurtSeen,
    /// The bot's health at or under the danger line with it within the water's reach: the
    /// structural guard, whatever its target (never a fight under danger health).
    DangerHealth,
    /// It came at the bot: closer by `whom_close` within `whom_close_ticks`.
    Closing,
    /// A teleport landed it within `whom_land_near` of the bot.
    LandedNear,
}

impl BotsWhy {
    pub fn name(self) -> &'static str {
        match self {
            BotsWhy::StruckByBot => "struck by the bot",
            BotsWhy::HitTheBot => "hit the bot",
            BotsWhy::StaredAt => "stared at",
            BotsWhy::Provoked => "provoked",
            BotsWhy::NoHurtSeen => "no hurt seen",
            BotsWhy::DangerHealth => "health at or under danger",
            BotsWhy::Closing => "closing in",
            BotsWhy::LandedNear => "landed near",
        }
    }

    /// Kept for the rest of its anger once seen (its behaviour said so). The jar's own rule is
    /// "the latest hurter wins" (`HurtByTargetGoal` takes each new hurter with an entity, so a
    /// dragon hurt after the bot's strike takes the target back); keeping a strike or a blow
    /// sticky is the chosen safe side (lead-80, 2026-11-28: in doubt, the bot's). Following the
    /// jar exactly is making `StruckByBot` and `HitTheBot` not sticky here.
    fn sticky(self) -> bool {
        match self {
            BotsWhy::Closing | BotsWhy::LandedNear | BotsWhy::StruckByBot | BotsWhy::HitTheBot => {
                true
            }
            BotsWhy::StaredAt | BotsWhy::Provoked | BotsWhy::NoHurtSeen | BotsWhy::DangerHealth => {
                false
            }
        }
    }
}

/// Whose an angry enderman is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Whose {
    Bots(BotsWhy),
    /// On the dragon: its latest hurt with an entity at `at` by `by`, none of it the bot's.
    Dragons {
        at: u64,
        by: Option<i32>,
    },
}

/// The answer an enderman on the dragon is left out of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Skip {
    /// The water against endermen (`ender_water_step`).
    Pour,
    /// The hold, the notch and the strike (`end_enderman_step`).
    Hold,
    /// "covered from an angry enderman" (`end_covered`).
    Cover,
}

impl Skip {
    pub fn name(self) -> &'static str {
        match self {
            Skip::Pour => "pour",
            Skip::Hold => "hold",
            Skip::Cover => "cover",
        }
    }
}

/// One angry enderman watched: its last places and distances from the bot (server ticks), what
/// made it the bot's once its behaviour said so, and its skip notes.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WhomTrack {
    pub id: i32,
    pub seen: Vec<WhomSeen>,
    pub bots: Option<BotsWhy>,
    pub skips: u64,
    pub noted_at: Option<u64>,
    /// The danger guard holds it now (noted when it begins).
    #[serde(default)]
    pub guarded: bool,
}

/// One sample of an angry enderman: the server tick, its distance from the bot, its feet, the
/// bot's feet and the dragon's body (when one is shown).
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WhomSeen {
    pub tick: u64,
    pub dist: f64,
    pub pos: [f64; 3],
    pub bot: [f64; 3],
    pub dragon: Option<[f64; 3]>,
}

/// `[end_kit]`'s whom numbers, read where they are used.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WhomRules {
    pub close: f64,
    pub close_ticks: u64,
    pub land_near: f64,
    pub jump: f64,
    pub melee: f64,
    /// `came_at` is asked at all (`[end_kit] whom_behaviour`).
    pub behaviour: bool,
    /// The guard: at or under the danger line (`[survival] danger_health`) every angry enderman
    /// within `danger_reach` (the water's reach, `dragon::ENDER_WATER_NEAR`) is the bot's.
    pub danger: f32,
    pub danger_reach: f64,
}

/// Whether an enderman's creepy flag is set (it has a target).
pub fn creepy(e: &world::Entity) -> bool {
    matches!(e.metadata.get(&CREEPY_INDEX), Some(MetaValue::Bool(true)))
}

/// How far a move from `from` to `to` went toward `at` (the move projected on the line from
/// `from` to `at`).
fn toward(from: [f64; 3], to: [f64; 3], at: [f64; 3]) -> f64 {
    let d = [at[0] - from[0], at[1] - from[1], at[2] - from[2]];
    let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    if len <= f64::EPSILON {
        return 0.0;
    }
    (0..3).map(|i| (to[i] - from[i]) * d[i]).sum::<f64>() / len
}

/// The behaviour that makes an enderman the bot's, from its track. Closing: its own move (never
/// the bot's walk) took it `close` toward the bot within `close_ticks`, and more toward the bot
/// than toward the dragon (one on the dragon walks to the dragon, often near the bot: probe
/// 46165418994 called 707 of 782 the bot's by the distance alone). Landed near: a jump of over
/// `jump` in one sample (a teleport) to within `land_near` of the bot, nearer the bot than the
/// dragon. Pure.
pub fn came_at(track: &WhomTrack, r: &WhomRules) -> Option<BotsWhy> {
    let last = track.seen.last()?;
    let closing = track
        .seen
        .iter()
        .filter(|s| last.tick.saturating_sub(s.tick) <= r.close_ticks)
        .any(|s| {
            let to_bot = toward(s.pos, last.pos, last.bot);
            let to_dragon = last
                .dragon
                .map_or(f64::NEG_INFINITY, |d| toward(s.pos, last.pos, d));
            to_bot >= r.close && to_bot > to_dragon
        });
    if closing {
        return Some(BotsWhy::Closing);
    }
    let landed = track.seen.windows(2).last().is_some_and(|p| {
        let jump = distance(p[1].pos, p[0].pos);
        let nearer_bot = p[1]
            .dragon
            .is_none_or(|d| distance(p[1].pos, d) > p[1].dist);
        jump > r.jump && p[1].dist <= r.land_near && nearer_bot
    });
    landed.then_some(BotsWhy::LandedNear)
}

/// Whose the angry enderman `id` is (see `BotsWhy`); in doubt, the bot's. `nearest_in_melee`
/// is the nearest angry one within `melee` of the bot. Pure.
pub fn whose(
    w: &World,
    id: i32,
    track: Option<&WhomTrack>,
    provoked: &[i32],
    nearest_in_melee: Option<i32>,
    r: &WhomRules,
) -> Whose {
    let Some(e) = w.entities.get(&id) else {
        return Whose::Bots(BotsWhy::NoHurtSeen);
    };
    if let Some(why) = track.and_then(|t| t.bots) {
        return Whose::Bots(why);
    }
    let low = w.player.health.is_some_and(|h| h <= r.danger);
    if low
        && w.body
            .is_some_and(|b| distance(e.pos, b.pos) <= r.danger_reach)
    {
        return Whose::Bots(BotsWhy::DangerHealth);
    }
    if matches!(e.metadata.get(&STARED_INDEX), Some(MetaValue::Bool(true))) {
        return Whose::Bots(BotsWhy::StaredAt);
    }
    if provoked.contains(&id) {
        return Whose::Bots(BotsWhy::Provoked);
    }
    if nearest_in_melee == Some(id) && crate::defend::provoked(w, EntityKind::Enderman) {
        return Whose::Bots(BotsWhy::HitTheBot);
    }
    // Its latest hurt with an entity: a hurt with none (our water, a fall) sets no target.
    let Some(h) = e.hurts.iter().rev().find(|h| h.by_bot || h.cause.is_some()) else {
        return Whose::Bots(BotsWhy::NoHurtSeen);
    };
    if h.by_bot {
        return Whose::Bots(BotsWhy::StruckByBot);
    }
    Whose::Dragons {
        at: h.at_tick,
        by: h.cause,
    }
}

impl WhomRules {
    /// The numbers from `[end_kit]`, and the danger line from `[survival]`.
    pub fn of(r: &crate::end_portal::EndKitRules, danger: f32) -> Self {
        WhomRules {
            danger,
            danger_reach: crate::dragon::ENDER_WATER_NEAR,
            close: r.whom_close,
            close_ticks: r.whom_close_ticks,
            land_near: r.whom_land_near,
            jump: r.whom_jump,
            melee: r.whom_melee,
            behaviour: r.whom_behaviour,
        }
    }
}

/// The angry endermen within `APPROACH_FROM` of the bot tracked, once a server tick: each one's
/// place and distance kept for `close_ticks`, its behaviour judged (`came_at`), and its track
/// dropped once it is calm or gone. The ones newly taken as the bot's, with why and how far.
/// Pure over the world and the tracks, so a replay folds it as the planner does.
pub fn whom_fold(
    tracks: &mut Vec<WhomTrack>,
    w: &World,
    r: &WhomRules,
) -> Vec<(i32, BotsWhy, f64)> {
    let Some(body) = w.body else {
        return Vec::new();
    };
    let now = w.session.server_ticks;
    let dragon = crate::dragon::dragon(w).map(|(_, e)| e.pos);
    let angry: Vec<(i32, f64, [f64; 3])> = w
        .entities
        .iter()
        .filter(|(_, e)| e.kind == EntityKind::Enderman && !e.dead && creepy(e))
        .map(|(id, e)| (*id, distance(e.pos, body.pos), e.pos))
        .filter(|x| x.1 <= APPROACH_FROM)
        .collect();
    tracks.retain(|t| angry.iter().any(|(id, _, _)| *id == t.id));
    let mut said = Vec::new();
    for (id, d, pos) in angry {
        let i = match tracks.iter().position(|t| t.id == id) {
            Some(i) => i,
            None => {
                tracks.push(WhomTrack {
                    id,
                    ..WhomTrack::default()
                });
                tracks.len() - 1
            }
        };
        let Some(t) = tracks.get_mut(i) else {
            continue;
        };
        if t.seen.last().is_some_and(|s| s.tick == now) {
            continue;
        }
        t.seen.push(WhomSeen {
            tick: now,
            dist: d,
            pos,
            bot: body.pos,
            dragon,
        });
        t.seen
            .retain(|s| now.saturating_sub(s.tick) <= r.close_ticks);
        if r.behaviour
            && t.bots.is_none()
            && let Some(why) = came_at(t, r)
        {
            t.bots = Some(why);
            said.push((id, why, d));
        }
    }
    said
}

/// The nearest angry enderman within `reach` of `feet`.
pub fn nearest_angry(w: &World, feet: [f64; 3], reach: f64) -> Option<i32> {
    w.entities
        .iter()
        .filter(|(_, e)| e.kind == EntityKind::Enderman && !e.dead && creepy(e))
        .map(|(id, e)| (distance(e.pos, feet), *id))
        .filter(|x| x.0 <= reach)
        .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
        .map(|x| x.1)
}

/// `whose` with the tracks: a sticky verdict of the bot's kept in its track. Pure.
pub fn judge(
    tracks: &mut [WhomTrack],
    w: &World,
    id: i32,
    provoked: &[i32],
    nearest_in_melee: Option<i32>,
    r: &WhomRules,
) -> Whose {
    let track = tracks.iter().find(|t| t.id == id);
    let v = whose(w, id, track, provoked, nearest_in_melee, r);
    if let Whose::Bots(why) = v
        && why.sticky()
        && let Some(t) = tracks.iter_mut().find(|t| t.id == id)
        && t.bots.is_none()
    {
        t.bots = Some(why);
    }
    v
}

impl Plan {
    fn whom_rules(&self) -> WhomRules {
        let danger = self
            .table
            .as_ref()
            .map_or(8.0, |t| t.survival.danger_health);
        WhomRules::of(&self.end_rules(), danger)
    }

    /// `whom_fold` on the plan's tracks, a judgement of the bot's noted once.
    pub(crate) fn whom_watch(&mut self, w: &World) {
        let r = self.whom_rules();
        let said = whom_fold(&mut self.ender.whom, w, &r);
        for (id, why, d) in said {
            self.note(
                w.ticks,
                format!("enderman {id} taken as the bot's: {}", why.name()),
                format!("{d:.1} off; every answer for it from now on"),
            );
        }
    }

    fn whose_now(&mut self, w: &World, id: i32, nearest_in_melee: Option<i32>) -> Whose {
        let r = self.whom_rules();
        let v = judge(
            &mut self.ender.whom,
            w,
            id,
            &self.pearls.provoked,
            nearest_in_melee,
            &r,
        );
        // The guard noted each time it fires: once each time it takes an enderman.
        let guard = v == Whose::Bots(BotsWhy::DangerHealth);
        if let Some(t) = self.ender.whom.iter_mut().find(|t| t.id == id)
            && t.guarded != guard
        {
            t.guarded = guard;
            if guard {
                self.ender.danger_guards += 1;
                let n = self.ender.danger_guards;
                self.note(
                    w.ticks,
                    format!(
                        "enderman {id} treated as at the bot: health {:.1} at or under danger",
                        w.player.health.unwrap_or(0.0)
                    ),
                    format!(
                        "the danger line {}, within {}; {n} in the run",
                        r.danger, r.danger_reach
                    ),
                );
            }
        }
        v
    }

    /// The angry endermen within `reach` of `feet` that are the bot's, nearest first; each on
    /// the dragon skips `row`, counted and noted (at the first and every `whom_note_every`
    /// for that enderman). With `row` `None` nothing is noted.
    pub(crate) fn angry_at_bot_near(
        &mut self,
        w: &World,
        feet: [f64; 3],
        reach: f64,
        row: Option<Skip>,
    ) -> Vec<i32> {
        self.whom_watch(w);
        let melee = self.whom_rules().melee;
        let every = self.end_rules().whom_note_every;
        let mut near: Vec<(f64, i32)> = w
            .entities
            .iter()
            .filter(|(_, e)| e.kind == EntityKind::Enderman && !e.dead && creepy(e))
            .map(|(id, e)| (distance(e.pos, feet), *id))
            .filter(|x| x.0 <= reach)
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let nearest_in_melee = near.first().filter(|x| x.0 <= melee).map(|x| x.1);
        let now = w.session.server_ticks;
        let mut out = Vec::new();
        for (d, id) in near {
            match self.whose_now(w, id, nearest_in_melee) {
                Whose::Bots(_) => out.push(id),
                Whose::Dragons { at, by } => {
                    let Some(row) = row else {
                        continue;
                    };
                    *self
                        .ender
                        .dragon_skips
                        .entry(row.name().to_owned())
                        .or_default() += 1;
                    let total = self
                        .ender
                        .dragon_skips
                        .get(row.name())
                        .copied()
                        .unwrap_or(0);
                    let Some(t) = self.ender.whom.iter_mut().find(|t| t.id == id) else {
                        continue;
                    };
                    t.skips += 1;
                    let due = t.noted_at.is_none_or(|n| now >= n + every);
                    if due {
                        t.noted_at = Some(now);
                        let n = t.skips;
                        self.note(
                            w.ticks,
                            format!("enderman on the dragon: {} skipped", row.name()),
                            format!(
                                "enderman {id} {d:.1} off, its last hurt at {at} by entity {by:?} with no strike of ours; {n} skips of it, {total} {} skips in the run",
                                row.name()
                            ),
                        );
                    }
                }
            }
        }
        out
    }

    /// `angry` for the End's rows: the nearest angry enderman within `APPROACH_FROM` that is the
    /// bot's (those on the dragon skip `row`, noted), else, as `angry`, the nearest one when an
    /// enderman hit the bot lately. Elsewhere `angry` itself.
    pub(crate) fn angry_at_bot(&mut self, w: &World, row: Option<Skip>) -> Option<i32> {
        // >>> end (80): with no whom rule, the nearest angry one as before issue 80.
        if !crate::end::in_end(w) || !self.end_rules().whom {
            // <<< end (80)
            return angry(w);
        }
        let feet = w.body?.pos;
        if let Some(id) = self
            .angry_at_bot_near(w, feet, APPROACH_FROM, row)
            .first()
            .copied()
        {
            return Some(id);
        }
        // An enderman hit the bot and none angry is judged the bot's: the nearest, as `angry`
        // (in doubt, the bot's).
        let near = endermen(w);
        crate::defend::provoked(w, EntityKind::Enderman)
            .then(|| near.iter().find(|s| s.dist <= APPROACH_FROM).map(|s| s.id))
            .flatten()
    }
}
// <<< pumpkin
