//! The barter (issue 82, `docs/problems/barter.md`, brain/ruststeve/design/barter.md): ender
//! pearls traded from piglins for gold ingots, a top-up to the hunt (`pearls`), as a small rule
//! table read whole like the hunt's. The rows are tried in order each tick; the first that holds
//! acts, and its id is the reason written to the ledger when it changes.
//!
//! | # | Row id | When | Act |
//! |---|---|---|---|
//! | 1 | `off` | no barter on (out of the Nether, the pearls at the goal, none to trade with, too little gold) | the boots rule only: golden on with a piglin near, the best boots back once none is |
//! | 2 | `danger` | health at or under `danger_health`, a hit from a piglin or a brute, a brute or an angry piglin within `anger_radius` | `barter end`; never a fight |
//! | 3 | `done` | `pearls_wanted` pearls held | `barter end` |
//! | 4 | `stall` | no throw, pick-up, gold mined or craft in `stall_ticks`, or past `cap_ticks` | `barter end` |
//! | 5 | `out` | no ingot held or makeable and no cheap gold seen | `barter end` |
//! | 6 | `craft` | a gold block held (2x2), nine nuggets and a table (3x3), golden boots wanted and their ingots held | the craft, a held table placed first |
//! | 7 | `boots` | golden boots held, not worn | on, the feet slot only (`barter boots on`) |
//! | 8 | `gold` | fewer ingots than the trade needs and seen-exposed gold within `gold_radius` at no more than `max_ticks_per_ingot`, no piglin in sight of the dig | walk to it, dig it (`barter gold mined`) |
//! | 9 | `stand` | no stand built, or the bot out of it | find, walk to, build, mend (`barter stand`) |
//! | 10 | `throw` | in B, the stand built, golden boots worn, a calm adult piglin within `give_reach` of O in sight | one ingot (`Give`; its task writes `barter gold thrown`) |
//! | 11 | `wait` | none of the above | in B, looking out of the window; pick-ups noted (`barter got`) |
//!
//! The stand (`Stand`) is the burrow's line (B, M, O) with a window for a mouth:
//!
//! ```text
//!    side view (x along the stand)
//!    roof:   ###
//!            # B  W   O      W: the window, M's head cell, the one open cell of the mouth
//!            # B  S   O      S: the sill, a full block at M's feet
//!    floor:  ######_____
//! ```
//!
//! A piglin is 1.95 tall: it cannot stand on the sill under the roof (one cell high), so it stays
//! at O and beyond. The ingot dropped from B's eye at a level look clears the sill and lands past
//! it; what a piglin throws back flies toward the bot's body and falls in B or on the sill, both
//! within the pick-up box.
//!
//! Progress invariants (each writes a note when it fires): a give whose ingot does not leave the
//! inventory in `give_wait` is retried `give_tries` times, then the barter ends; the stall clock
//! above; pearls per ingot in the end note; the gold walk's cost per ingot is checked against
//! `max_ticks_per_ingot` before it starts, so the barter never turns into a long gold hunt.
//!
//! No X-ray: gold is chosen only from blocks with an exposed face (`exposed_near`, the shared
//! helper), and a block `#guarded_by_piglins` is never dug with a piglin within `anger_radius` that
//! can see the bot (`PiglinAi.angerNearbyPiglins`).

use std::collections::BTreeMap;

use data::{BlockKind, EntityKind, ItemKind};
use physics::Controls;
use protocol::metadata::MetaValue;
use world::{Entity, World};

use crate::path::{self, Cell, Goal};
use crate::walk::{Arrive, Walk};
use crate::{Plan, Task, craft, hold};

/// `[barter]` in `config/goals.toml`: the barter's numbers, each with its source there.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct BarterRules {
    pub enabled: bool,
    pub start_near: f64,
    pub piglin_near: f64,
    pub piglin_clear: f64,
    pub anger_radius: f64,
    pub gold_radius: f64,
    pub max_ticks_per_ingot: u64,
    pub walk_blocks_per_tick: f64,
    pub ore_nuggets: f64,
    pub dig_reach: f64,
    pub stand_radius: i32,
    pub stand_dy: i32,
    pub stand_choices: usize,
    pub stand_blocks_max: u32,
    pub lava_near: i32,
    pub repellent_xz: i32,
    pub repellent_y: i32,
    pub give_reach: f64,
    pub hand_reach: f64,
    pub give_wait: u64,
    pub give_tries: u32,
    pub admire_ticks: u64,
    pub loot_ticks: u64,
    pub throw_pitch: f32,
    pub stall_ticks: u64,
    pub cap_ticks: u64,
    pub again_ticks: u64,
    pub starts_max: u32,
    pub baby_index: u8,
    pub flags_index: u8,
    pub aggressive_bit: u8,
    pub build_every: u64,
    pub note_every: u64,
}

impl Default for BarterRules {
    fn default() -> Self {
        Self {
            enabled: true,
            start_near: 24.0,
            piglin_near: 16.0,
            piglin_clear: 24.0,
            anger_radius: 16.0,
            gold_radius: 24.0,
            max_ticks_per_ingot: 240,
            walk_blocks_per_tick: 0.216,
            ore_nuggets: 4.0,
            dig_reach: 4.0,
            stand_radius: 12,
            stand_dy: 4,
            stand_choices: 12,
            stand_blocks_max: 16,
            lava_near: 3,
            repellent_xz: 8,
            repellent_y: 4,
            give_reach: 6.0,
            hand_reach: 3.0,
            give_wait: 40,
            give_tries: 3,
            admire_ticks: 119,
            loot_ticks: 40,
            throw_pitch: -10.0,
            stall_ticks: 2400,
            cap_ticks: 12000,
            again_ticks: 2400,
            starts_max: 3,
            baby_index: 17,
            flags_index: 15,
            aggressive_bit: 4,
            build_every: 10,
            note_every: 600,
        }
    }
}

/// The rows, in the order they are tried (the module's table).
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum Row {
    Off,
    Danger,
    Done,
    Stall,
    Out,
    Craft,
    Boots,
    Gold,
    Stand,
    Throw,
    Wait,
}

impl Row {
    pub fn name(self) -> &'static str {
        match self {
            Row::Off => "off",
            Row::Danger => "danger",
            Row::Done => "done",
            Row::Stall => "stall",
            Row::Out => "out",
            Row::Craft => "craft",
            Row::Boots => "boots",
            Row::Gold => "gold",
            Row::Stand => "stand",
            Row::Throw => "throw",
            Row::Wait => "wait",
        }
    }
}

/// The stand: the bot's cell B, the mouth cell M (a full block at its feet, the window over it),
/// and O outside where a piglin stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Stand {
    pub b: [i32; 3],
    pub m: [i32; 3],
    pub o: [i32; 3],
    /// From B toward the mouth on the plane: a unit step on x or z.
    pub dir: [i32; 2],
}

fn add(c: [i32; 3], dx: i32, dy: i32, dz: i32) -> [i32; 3] {
    [c[0] + dx, c[1] + dy, c[2] + dz]
}

fn cell(c: [i32; 3]) -> Cell {
    (c[0], c[1], c[2])
}

fn arr(c: Cell) -> [i32; 3] {
    [c.0, c.1, c.2]
}

impl Stand {
    /// The stand with B at `b`, its mouth toward `dir`.
    pub fn at(b: [i32; 3], dir: [i32; 2]) -> Self {
        let m = add(b, dir[0], 0, dir[1]);
        let o = add(m, dir[0], 0, dir[1]);
        Self { b, m, o, dir }
    }

    fn side(&self) -> [i32; 2] {
        [-self.dir[1], self.dir[0]]
    }

    /// The sill: M's feet cell, a full block.
    pub fn sill(&self) -> [i32; 3] {
        self.m
    }

    /// The window: M's head cell, kept open.
    pub fn window(&self) -> [i32; 3] {
        add(self.m, 0, 1, 0)
    }

    /// The full blocks the stand is made of, in build order: the floor under B, the sill, B's
    /// sides and back at the feet and the head, the window's sides, the roofs over B and over the
    /// window (12 at most).
    pub fn shell(&self) -> Vec<[i32; 3]> {
        let s = self.side();
        let d = self.dir;
        let mut v = vec![add(self.b, 0, -1, 0), self.sill()];
        for y in 0..2 {
            v.push(add(self.b, s[0], y, s[1]));
            v.push(add(self.b, -s[0], y, -s[1]));
            v.push(add(self.b, -d[0], y, -d[1]));
        }
        v.push(add(self.m, s[0], 1, s[1]));
        v.push(add(self.m, -s[0], 1, -s[1]));
        v.push(add(self.b, 0, 2, 0));
        v.push(add(self.m, 0, 2, 0));
        v
    }

    /// The cells that stay open: B two high, the window, O two high.
    pub fn open(&self) -> [[i32; 3]; 5] {
        [
            self.b,
            add(self.b, 0, 1, 0),
            self.window(),
            self.o,
            add(self.o, 0, 1, 0),
        ]
    }

    /// The point at the middle of a cell's floor.
    pub fn centre(c: [i32; 3]) -> [f64; 3] {
        [
            f64::from(c[0]) + 0.5,
            f64::from(c[1]),
            f64::from(c[2]) + 0.5,
        ]
    }

    /// The yaw that looks out of the window (Notchian: south 0, west +90).
    pub fn out_yaw(&self) -> f64 {
        (-f64::from(self.dir[0]))
            .atan2(f64::from(self.dir[1]))
            .to_degrees()
    }
}

fn kind(w: &World, c: [i32; 3]) -> Option<BlockKind> {
    w.block_at(world::BlockPos::new(c[0], c[1], c[2]))
}

fn full(k: Option<BlockKind>) -> bool {
    k.and_then(data::generated::shapes::collision) == Some(data::types::Collision::Full)
}

/// A shell cell that is a full block, or one a held block can be put into (`#replaceable`).
fn wall_ok(w: &World, c: [i32; 3]) -> bool {
    match kind(w, c) {
        None => false,
        Some(k) if full(Some(k)) => true,
        Some(k) => data::generated::tags::block_tag("replaceable").is_some_and(|t| t.contains(&k)),
    }
}

/// The shell's cells that are not full blocks yet, in build order. Read from the world each time.
pub fn missing(w: &World, s: &Stand) -> Vec<[i32; 3]> {
    s.shell()
        .into_iter()
        .filter(|c| !full(kind(w, *c)))
        .collect()
}

/// Why a stand at B toward `dir` is refused, or `None` when it is a site.
pub fn refuse(
    w: &World,
    cells: &mut path::Cells<'_>,
    s: &Stand,
    r: &BarterRules,
) -> Option<&'static str> {
    let lava_near = r.lava_near;
    if !cells.standable(cell(s.b)) {
        return Some("no standing at B");
    }
    if !cells.clear(cell(s.window())) {
        return Some("the window is not open");
    }
    // A piglin stands at O: a floor and two clear cells.
    if !cells.standable(cell(s.o)) {
        return Some("no standing at O");
    }
    if !s.shell().iter().all(|c| wall_ok(w, *c)) {
        return Some("a shell cell holds a block that cannot be built on");
    }
    for dx in -lava_near..=lava_near {
        for dy in -lava_near..=lava_near {
            for dz in -lava_near..=lava_near {
                if matches!(kind(w, add(s.b, dx, dy, dz)), Some(BlockKind::Lava)) {
                    return Some("lava near B");
                }
            }
        }
    }
    if repellent_near(w, s.o, r) {
        return Some("a piglin repellent near O");
    }
    None
}

/// A block `#piglin_repellents` (soul fire, soul torches, lanterns, campfires) within
/// `repellent_xz` on the plane and `repellent_y` up or down of `c`: piglins avoid the spot
/// (`PiglinAi`'s nearest repellent, the jar), so a stand there gets none.
pub fn repellent_near(w: &World, c: [i32; 3], r: &BarterRules) -> bool {
    let Some(tag) = data::generated::tags::block_tag("piglin_repellents") else {
        return false;
    };
    (-r.repellent_xz..=r.repellent_xz).any(|dx| {
        (-r.repellent_y..=r.repellent_y).any(|dy| {
            (-r.repellent_xz..=r.repellent_xz)
                .any(|dz| kind(w, add(c, dx, dy, dz)).is_some_and(|k| tag.contains(&k)))
        })
    })
}

/// The four directions on the plane, in the order they are tried (east, west, south, north).
const DIRS: [[i32; 2]; 4] = [[1, 0], [-1, 0], [0, 1], [0, -1]];

/// The cheapest stand (blocks to place plus half the distance) among the nearest
/// `stand_choices` sites within `stand_radius` of the feet, its mouth toward `toward` when
/// given (the piglin to trade with), never B within 1 of a refused site.
pub fn site(
    w: &World,
    feet: [i32; 3],
    toward: Option<[f64; 3]>,
    refused: &[[i32; 3]],
    r: &BarterRules,
) -> Option<Stand> {
    let mut cand: Vec<(i32, [i32; 3])> = Vec::new();
    let rad = r.stand_radius;
    for dx in -rad..=rad {
        for dz in -rad..=rad {
            if dx * dx + dz * dz > rad * rad {
                continue;
            }
            for dy in -r.stand_dy..=r.stand_dy {
                let c = add(feet, dx, dy, dz);
                let skip = refused.iter().any(|a| {
                    (a[0] - c[0]).abs() <= 1 && (a[1] - c[1]).abs() <= 1 && (a[2] - c[2]).abs() <= 1
                });
                if !skip {
                    cand.push((dx * dx + dy * dy + dz * dz, c));
                }
            }
        }
    }
    cand.sort();
    let mut cells = path::Cells::new(w);
    let mut found: Vec<(i32, Stand)> = Vec::new();
    for (d2, c) in cand {
        if found.len() >= r.stand_choices {
            break;
        }
        if !cells.standable(cell(c)) {
            continue;
        }
        let mut dirs = DIRS;
        // The mouth toward the piglin: the direction with the largest dot first.
        if let Some(t) = toward {
            let mid = Stand::centre(c);
            let dot = |d: &[i32; 2]| {
                (t[0] - mid[0]) * f64::from(d[0]) + (t[2] - mid[2]) * f64::from(d[1])
            };
            dirs.sort_by(|a, b| dot(b).total_cmp(&dot(a)));
        }
        for dir in dirs {
            let s = Stand::at(c, dir);
            if refuse(w, &mut cells, &s, r).is_none() {
                #[allow(clippy::cast_possible_truncation)]
                let d = f64::from(d2).sqrt() as i32;
                let cost = i32::try_from(missing(w, &s).len()).unwrap_or(i32::MAX) + d / 2;
                found.push((cost, s));
                break;
            }
        }
    }
    found.iter().min_by_key(|(cost, _)| *cost).map(|(_, s)| *s)
}

/// Gold held, by form.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Gold {
    pub ingots: i32,
    pub nuggets: i32,
    pub blocks: i32,
}

/// The recipe of an id in the generated table.
pub fn recipe(id: &str) -> Option<&'static data::types::Recipe> {
    data::generated::recipes::RECIPES
        .iter()
        .find(|r| r.id == id)
}

/// The ingredients a recipe's grid takes (a shaped recipe's filled cells).
fn inputs(id: &str) -> i32 {
    recipe(id).map_or(i32::MAX, |r| {
        i32::try_from(craft::layout(r, 3).len()).unwrap_or(i32::MAX)
    })
}

/// Nuggets to an ingot (`gold_ingot_from_nuggets`, 9).
pub fn nuggets_per_ingot() -> i32 {
    inputs("gold_ingot_from_nuggets")
}

/// Ingots from a gold block (`gold_ingot_from_gold_block`'s count, 9).
pub fn ingots_per_block() -> i32 {
    recipe("gold_ingot_from_gold_block").map_or(0, |r| i32::from(r.count))
}

/// Ingots a pair of golden boots takes (`golden_boots`, 4).
pub fn boots_ingots() -> i32 {
    inputs("golden_boots")
}

impl Gold {
    pub fn held(w: &World) -> Self {
        Self {
            ingots: craft::count(w, ItemKind::GoldIngot),
            nuggets: craft::count(w, ItemKind::GoldNugget),
            blocks: craft::count(w, ItemKind::GoldBlock),
        }
    }

    /// Ingots this gold makes: blocks by nine, nuggets by nine (whole ingots only).
    pub fn worth(&self) -> i32 {
        self.ingots + self.blocks * ingots_per_block() + self.nuggets / nuggets_per_ingot().max(1)
    }
}

/// A gold source seen exposed.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Source {
    pub cell: [i32; 3],
    pub kind: BlockKind,
    /// The estimated ticks it costs per ingot it yields: the walk and the dig, over its yield.
    pub ticks_per_ingot: u64,
}

/// The blocks the barter digs for gold: nether gold ore (2 to 6 nuggets) and gold blocks (nine
/// ingots, an iron pickaxe or better).
pub const GOLD_BLOCKS: &[BlockKind] = &[BlockKind::NetherGoldOre, BlockKind::GoldBlock];

/// The pickaxes held, from the inventory.
fn tools(w: &World) -> Vec<ItemKind> {
    w.inventory.slots.values().map(|(k, _)| *k).collect()
}

/// Whether `c` is a block `#guarded_by_piglins` (gold ores, gold blocks, gilded blackstone).
pub fn guarded(w: &World, c: [i32; 3]) -> bool {
    kind(w, c).is_some_and(|k| {
        data::generated::tags::block_tag("guarded_by_piglins").is_some_and(|t| t.contains(&k))
    })
}

/// The piglin a guarded dig would anger, with its distance, the bot's feet at `feet`: breaking a
/// block `#guarded_by_piglins` angers every idle piglin whose box meets the bot's box grown
/// `anger_radius` on every axis, a cube, sight or none, walls or none (`PiglinAi.angerNearbyPiglins`,
/// probe 46182032410). One admiring is busy, not idle; a baby counts (it is a piglin all the same).
pub fn dig_guard(w: &World, c: [i32; 3], feet: [f64; 3], r: &BarterRules) -> Option<(i32, f64)> {
    if !guarded(w, c) {
        return None;
    }
    let (hw, h) = (physics::HALF_WIDTH, physics::HEIGHT);
    // The piglin's own box: 0.6 wide, 1.95 tall (`EntityType.PIGLIN`).
    let (pw, ph) = (0.3, 1.95);
    w.entities
        .iter()
        .filter(|(_, e)| !e.dead && e.kind == EntityKind::Piglin && !admiring(e))
        .filter(|(_, e)| {
            let grow = r.anger_radius;
            (e.pos[0] - feet[0]).abs() <= hw + grow + pw
                && (e.pos[2] - feet[2]).abs() <= hw + grow + pw
                && e.pos[1] + ph >= feet[1] - grow
                && e.pos[1] <= feet[1] + h + grow
        })
        .map(|(id, e)| (*id, dist(e.pos, feet)))
        .min_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)))
}

/// A cell next to `c` open to the air: where the bot's eye sees the block from (its exposed
/// face), as the sight test's stand-in before the walk.
fn open_face(w: &World, c: [i32; 3]) -> Option<[i32; 3]> {
    [
        [1, 0, 0],
        [-1, 0, 0],
        [0, 1, 0],
        [0, -1, 0],
        [0, 0, 1],
        [0, 0, -1],
    ]
    .into_iter()
    .map(|d| add(c, d[0], d[1], d[2]))
    .find(|n| matches!(kind(w, *n), Some(BlockKind::Air | BlockKind::CaveAir)))
}

/// The cheapest gold source within `gold_radius` seen exposed (`exposed_near`: a block with an
/// air face, never a hidden one), diggable with a held tool, no piglin in sight of its open face,
/// at no more than `max_ticks_per_ingot`, and not refused.
pub fn source(w: &World, r: &BarterRules, refused: &[[i32; 3]]) -> Option<Source> {
    pick(w, r, refused, true).map(|(s, _)| s)
}

/// The cheapest source by `source`'s rules but the anger box, with the piglin that holds it back
/// if any: what `barter dig held` names when the box is all that stops a dig.
pub fn held_back(w: &World, r: &BarterRules, refused: &[[i32; 3]]) -> Option<(Source, i32, f64)> {
    match pick(w, r, refused, false) {
        Some((s, Some((id, d)))) => Some((s, id, d)),
        Some((_, None)) | None => None,
    }
}

fn pick(
    w: &World,
    r: &BarterRules,
    refused: &[[i32; 3]],
    guard: bool,
) -> Option<(Source, Option<(i32, f64)>)> {
    let body = w.body?;
    let held = tools(w);
    let mut best: Option<(Source, Option<(i32, f64)>)> = None;
    for c in crate::exposed_near(w, GOLD_BLOCKS) {
        let c = arr(c);
        if refused.contains(&c) {
            continue;
        }
        let Some(k) = kind(w, c) else { continue };
        let mid = [
            f64::from(c[0]) + 0.5,
            f64::from(c[1]) + 0.5,
            f64::from(c[2]) + 0.5,
        ];
        let d = (0..3)
            .map(|i| (mid[i] - body.pos[i]).powi(2))
            .sum::<f64>()
            .sqrt();
        if d > r.gold_radius {
            continue;
        }
        let Some(tool) = data::dig::best_tool(k, held.iter().copied()) else {
            continue;
        };
        if !data::dig::harvests(k, Some(tool)) {
            continue;
        }
        let Some(face) = open_face(w, c) else {
            continue;
        };
        let stand = [
            f64::from(face[0]) + 0.5,
            f64::from(face[1]),
            f64::from(face[2]) + 0.5,
        ];
        let by = dig_guard(w, c, stand, r);
        if guard && by.is_some() {
            continue;
        }
        let dig = crate::dig::break_ticks(k, Some(tool), false, true).unwrap_or(u64::MAX / 4);
        let walk = d / r.walk_blocks_per_tick.max(0.01);
        let ingots = match k {
            BlockKind::GoldBlock => f64::from(ingots_per_block()),
            _ => r.ore_nuggets / f64::from(nuggets_per_ingot().max(1)),
        };
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss
        )]
        let per = ((walk + dig as f64) / ingots.max(0.01)) as u64;
        if per > r.max_ticks_per_ingot {
            continue;
        }
        if best.is_none_or(|(b, _)| per < b.ticks_per_ingot) {
            let s = Source {
                cell: c,
                kind: k,
                ticks_per_ingot: per,
            };
            best = Some((s, by));
        }
    }
    best
}

/// A piglin's eye: its feet plus its eye height (`EntityType.PIGLIN`, 1.79 of 1.95).
fn eye_of(e: &Entity) -> [f64; 3] {
    [e.pos[0], e.pos[1] + 1.79, e.pos[2]]
}

/// A baby piglin (its own flag, `Piglin.DATA_BABY_ID`): babies take gold and never trade.
pub fn baby(e: &Entity, r: &BarterRules) -> bool {
    matches!(e.metadata.get(&r.baby_index), Some(MetaValue::Bool(true)))
}

/// A piglin admiring: gold in its off hand (`PiglinAi.holdInOffHand`, equipment slot 1).
pub fn admiring(e: &Entity) -> bool {
    e.equipment.get(&1).is_some_and(|k| {
        data::generated::tags::item_tag("piglin_loved").is_some_and(|t| t.contains(k))
    })
}

/// A mob's aggressive flag (`Mob.DATA_MOB_FLAGS_ID`'s bit, set while it has a target).
pub fn aggressive(e: &Entity, r: &BarterRules) -> bool {
    matches!(e.metadata.get(&r.flags_index), Some(MetaValue::Byte(b)) if b & r.aggressive_bit != 0)
}

/// A piglin the barter trades with: an adult, not a brute (a brute never barters), not angry,
/// not admiring already.
pub fn calm(e: &Entity, r: &BarterRules) -> bool {
    !e.dead && e.kind == EntityKind::Piglin && !baby(e, r) && !aggressive(e, r) && !admiring(e)
}

/// A worn piece `#piglin_safe_armor` (head to feet, window 0 slots 5 to 8).
pub fn safe_armour(w: &World) -> bool {
    (5..=8).any(|s| {
        w.inventory.slots.get(&s).is_some_and(|(k, _)| {
            data::generated::tags::item_tag("piglin_safe_armor").is_some_and(|t| t.contains(k))
        })
    })
}

/// The feet slot of window 0.
pub const FEET: i16 = 8;

/// Boots, best first: what the feet go back to after a barter (iron over golden: the golden
/// pair is the barter's, iron the fight's).
pub const BOOTS_BEST: &[ItemKind] = &[
    ItemKind::NetheriteBoots,
    ItemKind::DiamondBoots,
    ItemKind::IronBoots,
    ItemKind::ChainmailBoots,
];

/// One step of putting `want` on the feet: a click, wait, done, or not held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Feet {
    Done,
    Click { slot: i16, button: i8, mode: i32 },
    Wait,
    Missing,
}

/// The next click that puts `want` in the feet slot, never any other armour slot: a quick move
/// when the feet are bare, else a pick-up, the swap on the feet, and what came off put down.
pub fn feet_step(w: &World, want: ItemKind) -> Feet {
    let worn = w.inventory.slots.get(&FEET).map(|(k, _)| *k);
    if w.click.is_some() || w.window.is_some() {
        return Feet::Wait;
    }
    match w.inventory.carried {
        Some((k, _)) if k == want => {
            return Feet::Click {
                slot: FEET,
                button: 0,
                mode: 0,
            };
        }
        Some(_) => {
            return match hold::put_down_slot(w) {
                Some(slot) => Feet::Click {
                    slot,
                    button: 0,
                    mode: 0,
                },
                None => Feet::Missing,
            };
        }
        None => {}
    }
    if worn == Some(want) {
        return Feet::Done;
    }
    let Some(from) = (9..=44).find(|s| w.inventory.slots.get(s).is_some_and(|(k, _)| *k == want))
    else {
        return Feet::Missing;
    };
    if worn.is_none() {
        Feet::Click {
            slot: from,
            button: 0,
            mode: 1,
        }
    } else {
        Feet::Click {
            slot: from,
            button: 0,
            mode: 0,
        }
    }
}

/// The give for the plan's hook: the piglin, window 0's slot of the ingot, and whether it is
/// handed (a right-click, the piglin within `hand_reach` of the eye) or dropped toward it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Offer {
    pub entity: i32,
    pub slot: i16,
    pub hand: bool,
}

/// A give in flight: the piglin, when it went, the ingots held before it, and its tries.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Given {
    pub piglin: i32,
    pub at: u64,
    pub before: i32,
    pub tries: u32,
    /// When the ingot left the inventory.
    pub left_at: Option<u64>,
}

/// The barter's state, kept in the plan (`Plan::barter`).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BarterState {
    /// A barter is on (started, not ended).
    pub on: bool,
    pub started: Option<u64>,
    pub starts: u32,
    /// The last end, its tick and reason.
    pub ended: Option<(u64, String)>,
    pub stand: Option<Stand>,
    pub built: bool,
    pub stand_blocks: u32,
    pub place_at: u64,
    pub refused: Vec<[i32; 3]>,
    /// The give for the plan's hook to start as `Task::Give` (82-machine's), taken by it.
    pub give: Option<Offer>,
    pub given: Option<Given>,
    pub thrown: u32,
    /// Items picked up in barters, by name.
    pub got: BTreeMap<String, i32>,
    pub pearls_got: i32,
    pub progress_at: u64,
    pub pickup_seen: u64,
    /// Item entities seen near the stand, for the pick-up's kind.
    pub items: BTreeMap<i32, (ItemKind, i32)>,
    /// The golden boots went on in a barter: they come off for the best boots after it.
    pub boots_ours: bool,
    /// The boots a feet swap in hand puts on, until it is done.
    pub swap: Option<ItemKind>,
    /// The gold dig in hand, and its kind.
    pub dig: Option<([i32; 3], BlockKind)>,
    pub mined: u32,
    pub source_refused: Vec<[i32; 3]>,
    /// The serial of the last task the barter began (`Plan::task_serial`).
    pub task_serial: Option<u64>,
    pub row: Option<Row>,
    pub noted: BTreeMap<String, u64>,
}

/// The barter's controls while it stands: a look.
fn look(yaw: f64, pitch: f32) -> Controls {
    Controls {
        yaw,
        pitch: Some(pitch),
        ..Controls::default()
    }
}

/// Blocks a stand is built of: held filler, full, the stone nothing else wants first (the hunt's
/// burrow blocks; a piglin takes no block).
pub fn filler(w: &World) -> Option<ItemKind> {
    crate::pearls::BURROW_BLOCKS
        .iter()
        .copied()
        .find(|k| craft::count(w, *k) > 0)
}

fn in_nether(w: &World) -> bool {
    w.dimension
        .as_ref()
        .is_some_and(|d| d.name == "minecraft:the_nether")
}

fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt()
}

impl Plan {
    /// The barter's numbers: the goal table's `[barter]`, else the defaults.
    pub fn barter_rules(&self) -> BarterRules {
        self.table
            .as_ref()
            .map_or_else(BarterRules::default, |t| t.barter.clone())
    }

    fn pearls_wanted(&self) -> i32 {
        self.table.as_ref().map_or(12, |t| t.pearls.pearls_wanted)
    }

    /// Whether a barter is on: the plan's hook skips the hunt's rows while it is (the task the
    /// barter began runs).
    pub fn barter_on(&self) -> bool {
        self.barter.on
    }

    /// A note once a `note_every` for a standing condition `key`.
    fn barter_note(&mut self, tick: u64, every: u64, key: &str, what: String, why: String) {
        if self.barter.noted.get(key).is_some_and(|t| tick < t + every) {
            return;
        }
        self.barter.noted.insert(key.to_owned(), tick);
        self.note(tick, what, why);
    }

    /// The row acting this tick, noted when it changes.
    fn barter_row(&mut self, tick: u64, row: Row, why: impl FnOnce() -> String) {
        if self.barter.row == Some(row) {
            return;
        }
        self.barter.row = Some(row);
        let why = why();
        self.note(tick, format!("barter row {}", row.name()), why);
    }

    /// A task begun by the barter: the one in hand cut first, saying so.
    fn barter_begin(&mut self, tick: u64, task: Task, why: String) {
        if !matches!(self.task, Task::Idle) {
            let name = self.task.name();
            self.note(
                tick,
                format!("{name} cut by barter"),
                "the barter's row comes first".to_owned(),
            );
        }
        let name = task.name();
        self.begin(task);
        self.barter.task_serial = Some(self.task_serial);
        self.note(tick, format!("barter task {name}"), why);
    }

    /// Whether the task in hand is one the barter began.
    fn barter_task_in_hand(&self) -> bool {
        !matches!(self.task, Task::Idle) && self.barter.task_serial == Some(self.task_serial)
    }

    /// Ingots the trade needs before it can start: one to throw, and the boots' four when no
    /// piglin-safe piece is worn or golden boots held.
    fn ingots_needed(w: &World) -> i32 {
        let boots = safe_armour(w) || craft::count(w, ItemKind::GoldenBoots) > 0;
        1 + if boots { 0 } else { boots_ingots() }
    }

    /// Whether the gold makes ingots: the ingots and blocks always, the nuggets only with a table
    /// near or held (a 3x3 recipe).
    fn ingots_reachable(&self, w: &World, tick: u64) -> i32 {
        let g = Gold::held(w);
        if self.table_at_hand(w, tick) {
            g.worth()
        } else {
            g.ingots + g.blocks * ingots_per_block()
        }
    }

    fn table_at_hand(&self, w: &World, tick: u64) -> bool {
        self.near_block(w, BlockKind::CraftingTable, tick).is_some()
            || craft::count(w, ItemKind::CraftingTable) > 0
    }

    /// The nearest calm piglin within `range` of `from`.
    fn calm_piglin(
        w: &World,
        from: [f64; 3],
        range: f64,
        r: &BarterRules,
    ) -> Option<(i32, [f64; 3])> {
        w.entities
            .iter()
            .filter(|(_, e)| calm(e, r))
            .map(|(id, e)| (*id, e.pos, dist(e.pos, from)))
            .filter(|(_, _, d)| *d <= range)
            .min_by(|a, b| a.2.total_cmp(&b.2).then(a.0.cmp(&b.0)))
            .map(|(id, p, _)| (id, p))
    }

    /// The barter's call site (the lead's one fenced call in `step_inner`, ahead of the hunt's):
    /// rows 2 to 11 as controls while a barter is on, its tasks begun with `begin` (`None` then
    /// lets that task run); row 1, the boots rule, out of it. `None` lets everything else run.
    pub fn barter_step(&mut self, w: &World, tick: u64) -> Option<Controls> {
        let r = self.barter_rules();
        if !r.enabled {
            return None;
        }
        let body = w.body?;
        self.barter_pickups(w, tick);
        if !self.barter.on && !self.barter_start(w, tick, &r) {
            // 1. off: the boots rule only.
            return self.boots_rule(w, tick, &r);
        }
        let feet = arr(path::stand_cell(w, body.pos));
        let eye = [body.pos[0], body.pos[1] + physics::EYE_HEIGHT, body.pos[2]];
        // 2. danger.
        if let Some(why) = self.barter_danger(w, &r, eye) {
            return self.barter_end(w, tick, Row::Danger, why);
        }
        // 3. done.
        let pearls = craft::count(w, ItemKind::EnderPearl);
        if pearls >= self.pearls_wanted() {
            return self.barter_end(w, tick, Row::Done, format!("{pearls} pearls held"));
        }
        // 4. stall, and the cap.
        let started = self.barter.started.unwrap_or(tick);
        if tick.saturating_sub(self.barter.progress_at) > r.stall_ticks {
            let why = format!(
                "no throw, pick-up, gold or craft in {} ticks",
                tick.saturating_sub(self.barter.progress_at)
            );
            return self.barter_end(w, tick, Row::Stall, why);
        }
        if tick.saturating_sub(started) > r.cap_ticks {
            let why = format!("{} ticks, the cap", tick.saturating_sub(started));
            return self.barter_end(w, tick, Row::Stall, why);
        }
        // The give in flight: its ingot gone, or retried, or given up.
        if let Some(c) = self.barter_given(w, tick, &r) {
            return c;
        }
        // A gold dig in hand: cut when a piglin comes in sight of it; noted when it is done.
        self.barter_dig_watch(w, tick, &r, body.pos);
        if self.barter_task_in_hand() {
            return None;
        }
        // 5. out.
        let reach = self.ingots_reachable(w, tick);
        let src = source(w, &r, &self.barter.source_refused);
        if reach < 1 && src.is_none() && self.barter.given.is_none() {
            let why = format!("{:?} held, no cheap gold seen", Gold::held(w));
            return self.barter_end(w, tick, Row::Out, why);
        }
        // 6. craft.
        if let Some(c) = self.barter_craft(w, tick) {
            return c;
        }
        // 7. boots (the swap's last click first: what came off the feet put down).
        if self.boots_cursor(w, tick) {
            return Some(Controls::default());
        }
        if !safe_armour(w) && craft::count(w, ItemKind::GoldenBoots) > 0 {
            return Some(self.boots_on(w, tick));
        }
        // 8. gold: fewer ingots than the trade needs, and a cheap source.
        let ingots = craft::count(w, ItemKind::GoldIngot);
        let need = Self::ingots_needed(w);
        if self.ingots_reachable(w, tick) < need {
            if let Some(s) = src {
                return self.barter_gold(w, tick, &r, s, eye);
            }
            if let Some((s, id, d)) = held_back(w, &r, &self.barter.source_refused) {
                self.barter_row(tick, Row::Gold, || {
                    format!("{:?} at {:?} held back", s.kind, s.cell)
                });
                self.barter_note(
                    tick,
                    r.note_every,
                    "dig held",
                    format!("barter dig held at {:?}", s.cell),
                    format!(
                        "piglin {id} {d:.1} off, inside the box grown {}: {:?} is guarded; waited for",
                        r.anger_radius, s.kind
                    ),
                );
                return Some(Controls::default());
            }
            if !safe_armour(w) && craft::count(w, ItemKind::GoldenBoots) == 0 {
                let why = format!(
                    "{:?} held, {need} ingots needed with the boots, no cheap gold seen",
                    Gold::held(w)
                );
                return self.barter_end(w, tick, Row::Out, why);
            }
        }
        if ingots < 1 && self.barter.given.is_none() {
            let why = format!(
                "{:?} held: no ingot to throw and none near enough to make",
                Gold::held(w)
            );
            return self.barter_end(w, tick, Row::Out, why);
        }
        // 9. stand.
        if let Some(c) = self.barter_stand(w, tick, &r, feet) {
            return Some(c);
        }
        let stand = self.barter.stand?;
        // 10. throw.
        if self.barter.given.is_none()
            && safe_armour(w)
            && w.inventory.carried.is_none()
            && ingots > 0
            && let Some((id, at)) = Self::calm_piglin(w, Stand::centre(stand.o), r.give_reach, &r)
            && crate::pearls::line_open(w, eye, [at[0], at[1] + 1.79, at[2]])
            && let Some(slot) = (9..=44).find(|s| {
                w.inventory
                    .slots
                    .get(s)
                    .is_some_and(|(k, _)| *k == ItemKind::GoldIngot)
            })
        {
            self.barter_row(tick, Row::Throw, || {
                format!("a calm piglin {id} by O, {ingots} ingots")
            });
            self.barter.give = Some(Offer {
                entity: id,
                slot,
                hand: dist(eye, [at[0], at[1] + 1.79, at[2]]) <= r.hand_reach,
            });
            self.barter.given = Some(Given {
                piglin: id,
                at: tick,
                before: ingots,
                tries: 0,
                left_at: None,
            });
            return Some(look(stand.out_yaw(), r.throw_pitch));
        }
        // 11. wait.
        self.barter_row(tick, Row::Wait, || "in B, the window watched".to_owned());
        Some(look(stand.out_yaw(), r.throw_pitch))
    }

    /// Whether a barter starts now (and starts it): in the Nether, under the pearls' goal, a calm
    /// piglin within `start_near`, the gold for a trade held or cheap near, starts left and the
    /// last end `again_ticks` back.
    fn barter_start(&mut self, w: &World, tick: u64, r: &BarterRules) -> bool {
        if !in_nether(w)
            || self.barter.starts >= r.starts_max
            || craft::count(w, ItemKind::EnderPearl) >= self.pearls_wanted()
            || self
                .barter
                .ended
                .as_ref()
                .is_some_and(|(at, _)| tick < at + r.again_ticks)
        {
            return false;
        }
        let Some(body) = w.body else {
            return false;
        };
        let Some((id, p)) = Self::calm_piglin(w, body.pos, r.start_near, r) else {
            return false;
        };
        let reach = self.ingots_reachable(w, tick);
        let need = Self::ingots_needed(w);
        let src = source(w, r, &self.barter.source_refused);
        if reach < need && src.is_none() {
            return false;
        }
        self.barter.on = true;
        self.barter.started = Some(tick);
        self.barter.starts += 1;
        self.barter.progress_at = tick;
        self.barter.row = None;
        self.barter.given = None;
        self.barter.give = None;
        self.note(
            tick,
            "barter start".to_owned(),
            format!(
                "a calm piglin {id} {:.1} off; {:?} held, {reach} ingots reachable of {need} needed; cheapest gold {}",
                dist(p, body.pos),
                Gold::held(w),
                src.map_or_else(|| "none".to_owned(), |s| format!("{:?} at {:?}, {} ticks an ingot", s.kind, s.cell, s.ticks_per_ingot))
            ),
        );
        true
    }

    /// Why the barter ends for danger: never a fight, never at danger health.
    fn barter_danger(&self, w: &World, r: &BarterRules, eye: [f64; 3]) -> Option<String> {
        let danger = self
            .table
            .as_ref()
            .map_or(8.0, |t| t.survival.danger_health);
        if let Some(h) = w.player.health
            && h <= danger
        {
            return Some(format!("health {h} at or under {danger}"));
        }
        let since = self.barter.started.unwrap_or(0);
        if let Some(h) = w.hits.iter().find(|h| {
            h.at_tick >= since
                && matches!(h.cause, Some(EntityKind::Piglin | EntityKind::PiglinBrute))
        }) {
            return Some(format!("hit by a {:?} ({})", h.cause, h.damage_type));
        }
        w.entities
            .iter()
            .filter(|(_, e)| {
                !e.dead
                    && (e.kind == EntityKind::PiglinBrute
                        || (e.kind == EntityKind::Piglin && aggressive(e, r)))
                    && dist(e.pos, eye) <= r.anger_radius
                    && crate::pearls::line_open(w, eye_of(e), eye)
            })
            .map(|(id, e)| format!("{:?} {id} {:.1} off, in sight", e.kind, dist(e.pos, eye)))
            .next()
    }

    /// `barter end`: the reason, the counts, pearls per ingot; the hunt goes on. The boots rule
    /// runs on (`boots_rule`).
    fn barter_end(&mut self, w: &World, tick: u64, row: Row, why: String) -> Option<Controls> {
        self.barter.on = false;
        self.barter.given = None;
        self.barter.give = None;
        self.barter.dig = None;
        if self.barter_task_in_hand() {
            self.task = Task::Idle;
        }
        self.barter.task_serial = None;
        self.barter.row = Some(row);
        self.barter.ended = Some((tick, why.clone()));
        #[allow(clippy::cast_precision_loss)]
        let per = if self.barter.thrown > 0 {
            f64::from(self.barter.pearls_got) / f64::from(self.barter.thrown)
        } else {
            0.0
        };
        let got: Vec<String> = self
            .barter
            .got
            .iter()
            .map(|(k, n)| format!("{k} {n}"))
            .collect();
        self.note(
            tick,
            format!("barter end: {}", row.name()),
            format!(
                "{why}; {} thrown, {} pearls got ({per:.3} an ingot), {} gold mined; got {}; {} ticks; the hunt goes on",
                self.barter.thrown,
                self.barter.pearls_got,
                self.barter.mined,
                if got.is_empty() { "nothing".to_owned() } else { got.join(", ") },
                tick.saturating_sub(self.barter.started.unwrap_or(tick))
            ),
        );
        let r = self.barter_rules();
        self.boots_rule(w, tick, &r)
    }

    /// Every pick-up the barter brought (`barter got`): an item entity seen near the stand, or
    /// any after the first throw; pearls counted for the end's pearls per ingot.
    fn barter_pickups(&mut self, w: &World, tick: u64) {
        if !self.barter.on {
            self.barter.pickup_seen = w
                .pickups
                .last()
                .map_or(self.barter.pickup_seen, |p| p.at_tick);
            self.barter.items.clear();
            return;
        }
        for (id, e) in &w.entities {
            if let Some(it) = e.item() {
                self.barter.items.insert(*id, it);
            }
        }
        let new: Vec<world::Pickup> = w
            .pickups
            .iter()
            .filter(|p| p.at_tick > self.barter.pickup_seen)
            .copied()
            .collect();
        for p in new {
            self.barter.pickup_seen = p.at_tick;
            let Some((k, _)) = self.barter.items.get(&p.item_entity).copied() else {
                continue;
            };
            // The barter's gold dig drops its own nuggets: those are `barter gold mined`'s.
            if self.barter.thrown == 0 {
                continue;
            }
            self.barter.progress_at = tick;
            *self.barter.got.entry(format!("{k:?}")).or_default() += p.amount;
            if k == ItemKind::EnderPearl {
                self.barter.pearls_got += p.amount;
            }
            self.note(
                tick,
                format!("barter got {k:?} x{}", p.amount),
                format!(
                    "{} thrown, {} pearls got, {} held",
                    self.barter.thrown,
                    self.barter.pearls_got,
                    craft::count(w, ItemKind::EnderPearl)
                ),
            );
        }
        self.barter
            .items
            .retain(|id, _| w.entities.contains_key(id));
    }

    /// The give in flight: once its ingot leaves the inventory the throw counts and the admire
    /// and the loot are waited for; an ingot still held after `give_wait` is given again, and
    /// after `give_tries` the barter ends.
    fn barter_given(&mut self, w: &World, tick: u64, r: &BarterRules) -> Option<Option<Controls>> {
        let g = self.barter.given?;
        let stand = self.barter.stand;
        let ingots = craft::count(w, ItemKind::GoldIngot);
        let out = stand.map_or_else(Controls::default, |s| look(s.out_yaw(), r.throw_pitch));
        match g.left_at {
            None if ingots < g.before => {
                self.barter.thrown += 1;
                self.barter.progress_at = tick;
                self.note(
                    tick,
                    format!("barter gold thrown to piglin {}", g.piglin),
                    format!(
                        "{} thrown in the run, {ingots} ingots left, {} pearls got",
                        self.barter.thrown, self.barter.pearls_got
                    ),
                );
                self.barter.give = None;
                self.barter.given = Some(Given {
                    left_at: Some(tick),
                    ..g
                });
                Some(Some(out))
            }
            None if tick.saturating_sub(g.at) > r.give_wait => {
                if g.tries + 1 >= r.give_tries {
                    let why = format!(
                        "{} gives to piglin {} left the ingot held",
                        g.tries + 1,
                        g.piglin
                    );
                    return Some(self.barter_end(w, tick, Row::Throw, why));
                }
                self.barter_note(
                    tick,
                    0,
                    "give again",
                    format!("barter give again to piglin {}", g.piglin),
                    format!(
                        "the ingot still held {} ticks on; try {}",
                        r.give_wait,
                        g.tries + 2
                    ),
                );
                self.barter.give = None;
                self.barter.given = None;
                self.barter.given = Some(Given {
                    at: tick,
                    tries: g.tries + 1,
                    ..g
                });
                let slot = (9..=44).find(|s| {
                    w.inventory
                        .slots
                        .get(s)
                        .is_some_and(|(k, _)| *k == ItemKind::GoldIngot)
                });
                // A give again is a drop: a dropped ingot is walked to within 9 (the jar), where a
                // right-click needs the piglin within `hand_reach`.
                self.barter.give = slot.map(|s| Offer {
                    entity: g.piglin,
                    slot: s,
                    hand: false,
                });
                Some(Some(out))
            }
            // The give task in hand runs (`Task::Give`, begun by the plan's hook from `give`).
            None => Some(None),
            Some(left) => {
                let admired = w.entities.get(&g.piglin).is_some_and(admiring);
                let since = tick.saturating_sub(left);
                // Its admire and the loot's flight waited for; an admire seen past twice its time
                // (another gold item picked up) is not waited on.
                let done = since > r.admire_ticks + r.loot_ticks
                    && (!admired || since > 2 * r.admire_ticks + r.loot_ticks);
                if done {
                    self.barter.given = None;
                    return None;
                }
                self.barter_row(tick, Row::Wait, || {
                    format!(
                        "piglin {} admiring the ingot, the loot waited for",
                        g.piglin
                    )
                });
                Some(Some(out))
            }
        }
    }

    /// The gold dig in hand: stopped when a piglin comes into the anger box (`dig_guard`, noted
    /// `barter dig held`), noted when its block is gone (`barter gold mined`).
    fn barter_dig_watch(&mut self, w: &World, tick: u64, r: &BarterRules, feet: [f64; 3]) {
        let Some((c, k)) = self.barter.dig else {
            return;
        };
        let gone = kind(w, c).is_none_or(|now| now != k);
        if gone {
            self.barter.dig = None;
            self.barter.mined += 1;
            self.barter.progress_at = tick;
            self.note(
                tick,
                format!("barter gold mined {k:?} at {c:?}"),
                format!(
                    "{:?} held; {} mined in the run",
                    Gold::held(w),
                    self.barter.mined
                ),
            );
            return;
        }
        // Checked every tick of the dig, so on its finishing tick too: a piglin come into the box
        // mid-dig stops it before the block breaks.
        if matches!(self.task, Task::Dig(_))
            && self.barter_task_in_hand()
            && let Some((id, d)) = dig_guard(w, c, feet, r)
        {
            self.task = Task::Idle;
            self.barter.dig = None;
            self.barter.source_refused.push(c);
            self.note(
                tick,
                format!("barter dig held at {c:?}"),
                format!(
                    "piglin {id} {d:.1} off, inside the box grown {}: {k:?} is guarded; the dig stopped",
                    r.anger_radius
                ),
            );
        }
    }

    /// Row 6: a gold block to ingots (2x2), nine nuggets to an ingot at a table, golden boots at a
    /// table when no safe piece is worn or held; a held table placed first.
    fn barter_craft(&mut self, w: &World, tick: u64) -> Option<Option<Controls>> {
        let g = Gold::held(w);
        let boots = safe_armour(w) || craft::count(w, ItemKind::GoldenBoots) > 0;
        let (id, table) = if g.blocks > 0 && g.ingots < Self::ingots_needed(w) {
            ("gold_ingot_from_gold_block", false)
        } else if g.nuggets >= nuggets_per_ingot() {
            ("gold_ingot_from_nuggets", true)
        } else if !boots && g.ingots >= boots_ingots() {
            ("golden_boots", true)
        } else {
            return None;
        };
        let rec = recipe(id)?;
        if !table {
            self.barter_row(tick, Row::Craft, || format!("{g:?} held: {id}"));
            self.barter.progress_at = tick;
            self.barter_begin(
                tick,
                Task::Craft(craft::Craft::new(rec, tick)),
                format!("barter craft {id}"),
            );
            return Some(None);
        }
        if let Some(t) = self.near_block(w, BlockKind::CraftingTable, tick) {
            self.barter_row(tick, Row::Craft, || format!("{g:?} held: {id} at {t:?}"));
            self.barter.progress_at = tick;
            self.barter_begin(
                tick,
                Task::Craft(craft::Craft::at_table(rec, t, tick)),
                format!("barter craft {id} at the table {t:?}"),
            );
            return Some(None);
        }
        if craft::count(w, ItemKind::CraftingTable) > 0
            && let Some(p) = crate::place::Place::new(BlockKind::CraftingTable, tick)
        {
            self.barter_row(tick, Row::Craft, || format!("{g:?} held: a table for {id}"));
            self.barter_begin(
                tick,
                Task::Place(p),
                format!("barter: a table placed for {id}"),
            );
            return Some(None);
        }
        None
    }

    /// Row 8: a walk to the source, then its dig with the best held tool.
    fn barter_gold(
        &mut self,
        w: &World,
        tick: u64,
        r: &BarterRules,
        s: Source,
        eye: [f64; 3],
    ) -> Option<Controls> {
        let mid = [
            f64::from(s.cell[0]) + 0.5,
            f64::from(s.cell[1]) + 0.5,
            f64::from(s.cell[2]) + 0.5,
        ];
        self.barter_row(tick, Row::Gold, || {
            format!(
                "{:?} at {:?} seen exposed, {} ticks an ingot",
                s.kind, s.cell, s.ticks_per_ingot
            )
        });
        self.barter.dig = Some((s.cell, s.kind));
        if dist(eye, mid) <= r.dig_reach {
            let tool = data::dig::best_tool(s.kind, tools(w));
            let dig = match tool {
                Some(t) => crate::dig::Dig::with_tool(w, cell(s.cell), tick, t),
                None => crate::dig::Dig::new(w, cell(s.cell), tick),
            };
            self.barter_begin(
                tick,
                Task::Dig(dig),
                format!("barter dig {:?} at {:?}", s.kind, s.cell),
            );
            return None;
        }
        let mut walk = Walk::to_dig(cell(s.cell), tick);
        if !walk.route_now(w, tick) {
            self.barter.source_refused.push(s.cell);
            self.barter.dig = None;
            self.note(
                tick,
                format!("barter gold at {:?} refused", s.cell),
                "no route to it".to_owned(),
            );
            return Some(Controls::default());
        }
        self.walks += 1;
        self.barter_begin(
            tick,
            Task::Explore(walk),
            format!("barter walk to {:?} at {:?}", s.kind, s.cell),
        );
        None
    }

    /// Row 9: the stand found, walked to, built and mended; `None` once the bot stands in its
    /// built B.
    fn barter_stand(
        &mut self,
        w: &World,
        tick: u64,
        r: &BarterRules,
        feet: [i32; 3],
    ) -> Option<Controls> {
        let body = w.body?;
        if self.barter.stand.is_none() {
            let toward = Self::calm_piglin(w, body.pos, r.start_near, r).map(|(_, p)| p);
            match site(w, feet, toward, &self.barter.refused, r) {
                Some(s) => {
                    self.barter.stand = Some(s);
                    self.barter.built = false;
                    self.barter.stand_blocks = 0;
                    self.note(
                        tick,
                        format!("barter stand site at {:?}", s.b),
                        format!(
                            "toward {:?}; {} blocks to place",
                            s.dir,
                            missing(w, &s).len()
                        ),
                    );
                }
                None => {
                    self.barter_note(
                        tick,
                        r.note_every,
                        "no stand",
                        "barter: no stand site".to_owned(),
                        format!("none within {} of {feet:?}", r.stand_radius),
                    );
                    return Some(Controls::default());
                }
            }
        }
        let s = self.barter.stand?;
        if feet != s.b {
            self.barter_row(tick, Row::Stand, || format!("to B at {:?}", s.b));
            let mut walk = Walk::new(
                cell(s.b),
                Goal::Block { pos: cell(s.b) },
                Arrive::Goal,
                tick,
            );
            if !walk.route_now(w, tick) {
                self.barter.refused.push(s.b);
                self.barter.stand = None;
                self.note(
                    tick,
                    format!("barter stand at {:?} refused", s.b),
                    "no route to B".to_owned(),
                );
                return Some(Controls::default());
            }
            self.walks += 1;
            self.barter_begin(
                tick,
                Task::Explore(walk),
                format!("barter walk to the stand at {:?}", s.b),
            );
            return Some(Controls::default());
        }
        let want = missing(w, &s);
        if want.is_empty() {
            if !self.barter.built {
                self.barter.built = true;
                self.barter.progress_at = tick;
                self.note(
                    tick,
                    format!("barter stand at {:?}", s.b),
                    format!(
                        "built toward {:?}, {} blocks placed",
                        s.dir, self.barter.stand_blocks
                    ),
                );
            }
            return None;
        }
        self.barter_row(tick, Row::Stand, || {
            format!("{} blocks to place at {:?}", want.len(), s.b)
        });
        if self.barter.built {
            self.barter.built = false;
            self.note(
                tick,
                format!("barter stand at {:?} to mend", s.b),
                format!("{want:?} missing"),
            );
        }
        match self.place_stand(w, tick, r, &s, &want) {
            Ok(c) => Some(c),
            Err(why) => {
                self.barter.refused.push(s.b);
                self.barter.stand = None;
                self.note(
                    tick,
                    format!("barter stand at {:?} given up", s.b),
                    why.to_owned(),
                );
                Some(Controls::default())
            }
        }
    }

    /// The next block of the stand's shell, one a `build_every`, of held filler.
    fn place_stand(
        &mut self,
        w: &World,
        tick: u64,
        r: &BarterRules,
        s: &Stand,
        want: &[[i32; 3]],
    ) -> Result<Controls, &'static str> {
        let still = look(s.out_yaw(), 0.0);
        let body = w.body.ok_or("no body")?;
        let keep: Vec<Cell> = s.open().iter().map(|c| cell(*c)).collect();
        let cells: Vec<Cell> = want.iter().map(|c| cell(*c)).collect();
        let (at, click, face) = crate::cover::fill_block(w, &cells, body.pos, &keep)
            .ok_or("nothing to click for a stand block")?;
        if self.barter.stand_blocks >= r.stand_blocks_max {
            return Err("stand blocks over the cap");
        }
        let item = filler(w).ok_or("no filler held")?;
        if w.window.is_some()
            || w.click.is_some()
            || !self.acts.is_empty()
            || tick < self.barter.place_at
            || !body.on_ground
        {
            return Ok(still);
        }
        match hold::toward(w, item) {
            hold::Hold::Held => {
                self.barter.place_at = tick + r.build_every;
                self.barter.stand_blocks += 1;
                self.acts.push(world::Act::UseOn {
                    pos: world::BlockPos::new(click.0, click.1, click.2),
                    face,
                });
                self.note(
                    tick,
                    format!("barter stand block at {at:?}"),
                    format!("{item:?} on {click:?} face {face}; {} left", want.len()),
                );
                Ok(still)
            }
            hold::Hold::Act(a) => {
                self.acts.push(a);
                Ok(still)
            }
            hold::Hold::Wait => Ok(still),
            hold::Hold::Missing => Err("no filler held"),
        }
    }

    /// A swap in hand finished first: boots on the cursor go on the feet when they are the swap's
    /// (`swap`), else down into a free slot (what came off the feet). Whether a click is to go.
    fn boots_cursor(&mut self, w: &World, tick: u64) -> bool {
        let boots = |k: ItemKind| k == ItemKind::GoldenBoots || BOOTS_BEST.contains(&k);
        let Some((c, _)) = w.inventory.carried else {
            return false;
        };
        if !boots(c) {
            return false;
        }
        let worn = w.inventory.slots.get(&FEET).map(|(k, _)| *k);
        let Some(want) = self.barter.swap.or(worn) else {
            return false;
        };
        self.feet_click(w, tick, want);
        true
    }

    /// Row 7: golden boots on, the feet slot only (`barter boots on`).
    fn boots_on(&mut self, w: &World, tick: u64) -> Controls {
        self.barter_row(tick, Row::Boots, || {
            "golden boots held, not worn".to_owned()
        });
        self.feet_click(w, tick, ItemKind::GoldenBoots);
        Controls::default()
    }

    /// One click toward `want` on the feet (`feet_step`, never another armour slot), noted on
    /// the click that lands it: `barter boots on` for the golden pair, `barter boots off` for the
    /// best back.
    fn feet_click(&mut self, w: &World, tick: u64, want: ItemKind) {
        if !self.acts.is_empty() {
            return;
        }
        let before = w.inventory.slots.get(&FEET).map(|(k, _)| *k);
        match feet_step(w, want) {
            Feet::Click { slot, button, mode } => {
                self.acts.push(world::Act::Click { slot, button, mode });
                self.barter.swap = Some(want);
                // The click that lands `want` on the feet: a quick move of it, or the cursor's.
                let lands = mode == 1
                    || (slot == FEET && w.inventory.carried.is_some_and(|(k, _)| k == want));
                if lands {
                    let which = if want == ItemKind::GoldenBoots {
                        self.barter.boots_ours = true;
                        "on"
                    } else {
                        self.barter.boots_ours = false;
                        "off"
                    };
                    self.note(
                        tick,
                        format!("barter boots {which}"),
                        format!("slot {FEET} {want:?}, off {before:?}"),
                    );
                }
            }
            Feet::Done | Feet::Missing => self.barter.swap = None,
            Feet::Wait => {}
        }
    }

    /// Row 1, out of a barter: golden boots on while a piglin is within `piglin_near` in the
    /// Nether; once none is within `piglin_clear` (or out of the Nether) the best boots held go
    /// back on (`barter boots off`). Controls only while a click is to go.
    fn boots_rule(&mut self, w: &World, tick: u64, r: &BarterRules) -> Option<Controls> {
        let body = w.body?;
        if self.boots_cursor(w, tick) {
            return Some(Controls::default());
        }
        let worn = w.inventory.slots.get(&FEET).map(|(k, _)| *k);
        let piglin_within = |d: f64| {
            w.entities.values().any(|e| {
                !e.dead
                    && matches!(e.kind, EntityKind::Piglin | EntityKind::PiglinBrute)
                    && dist(e.pos, body.pos) <= d
            })
        };
        let carried = w.inventory.carried.map(|(k, _)| k);
        let nether = in_nether(w);
        let best = BOOTS_BEST
            .iter()
            .copied()
            .find(|k| (9..=44).any(|s| w.inventory.slots.get(&s).is_some_and(|(h, _)| h == k)));
        // Golden on: a piglin near, golden held, no safe piece worn.
        if nether
            && piglin_within(r.piglin_near)
            && !safe_armour(w)
            && (craft::count(w, ItemKind::GoldenBoots) > 0
                || carried == Some(ItemKind::GoldenBoots))
        {
            self.barter_row(tick, Row::Boots, || {
                "a piglin near, golden boots held".to_owned()
            });
            self.feet_click(w, tick, ItemKind::GoldenBoots);
            return Some(Controls::default());
        }
        // The best back: the golden pair ours, none near (or out of the Nether), better held.
        let wants_back = self.barter.boots_ours
            && worn == Some(ItemKind::GoldenBoots)
            && (!nether || !piglin_within(r.piglin_clear));
        if let (true, Some(b)) = (wants_back, best) {
            self.barter_row(tick, Row::Off, || {
                format!("no piglin within {}: {b:?} back on", r.piglin_clear)
            });
            self.feet_click(w, tick, b);
            return Some(Controls::default());
        }
        None
    }
}
