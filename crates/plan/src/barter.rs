//! The barter (issue 82, `docs/problems/barter.md`, brain/ruststeve/design/barter.md): ender
//! pearls traded from piglins for gold ingots, a top-up to the hunt (`pearls`), as a small rule
//! table read whole like the hunt's. The rows are tried in order each tick; the first that holds
//! acts, and its id is the reason written to the ledger when it changes.
//!
//! | # | Row id | When | Act |
//! |---|---|---|---|
//! | 1 | `off` | no barter on (out of the Nether, the pearls at the goal, none to trade with, too little gold) | the supply between tasks (`barter_supply`: the boots made early, a cheap seen ore gathered), then the boots rule: golden on with a piglin near, the best boots back once none is |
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
use world::{Entity, World};

use crate::give::{Give, How};
use crate::path::{self, Cell, Goal};
use crate::walk::{Arrive, Walk};
use crate::{Plan, Task, craft, hold};

/// `[barter]` in `config/goals.toml`: the barter's numbers, each with its source there.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct BarterRules {
    pub enabled: bool,
    pub dig_gold: bool,
    pub start_near: f64,
    pub piglin_near: f64,
    pub piglin_clear: f64,
    pub anger_radius: f64,
    pub gold_radius: f64,
    pub gold_dy: i32,
    pub gold_wanted: usize,
    pub gold_blocks: bool,
    pub gold_every: u64,
    pub gold_tries: u32,
    pub clump_radius: i32,
    pub pick_reserve: i32,
    pub trades_min: i32,
    pub partner_wait: u64,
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
    pub build_every: u64,
    pub note_every: u64,
    pub gather: bool,
    pub gather_ticks_per_ingot: u64,
    pub gather_ingots: i32,
    pub quiet_ticks: u64,
    pub pick_tasks: u32,
    pub partner_near: f64,
    pub partner_walks: u32,
    pub craft_settle_ticks: u64,
    pub craft_fails_max: u32,
    pub stand: bool,
    pub open_reach: f64,
    pub open_walks: u32,
    pub parallel: bool,
    pub bastion: bool,
    pub bastion_walks: u32,
    pub bastion_near: f64,
    pub bastion_every: u64,
    /// Wall 24: a chest fetch is held within this of the chest while a piglin is in the anger
    /// box (the jar angers the piglins within 16 when a guarded chest is opened), at most
    /// `chest_wait` ticks, then given up.
    pub chest_hold_reach: f64,
    pub chest_wait: u64,
    /// Wall 22: the most an ingot may cost (gather and survey alike) while a bot past the rods
    /// has no piglin-safe piece and no golden boots to put on: the boots open the bastion.
    pub boots_ticks_per_ingot: u64,
    /// Wall 20: a barter-ready bot with no bastion seen searches for one by sight.
    pub bastion_search: bool,
    /// Search legs begun in a run at most.
    pub search_legs: u32,
    /// The first leg's length in blocks; the spiral grows a leg every second turn.
    pub search_leg: i32,
    /// Chunk columns round the feet read for a bastion's markers by the search.
    pub search_columns: i32,
    /// Wall 29: hunger points of safe food held (`eat::food_points`) below which no search leg
    /// is begun: the search is a long walk away from any food.
    pub search_food: i32,
    /// Wall 33: hunger points the search carries (the director, 2026-12-05: "carry it"). Short of
    /// them, a seen adult hoglin in reach of a route is hunted for its pork before a leg; with
    /// none seen the legs go on down to `search_food`. 0 is off.
    pub search_carry: i32,
    /// Wall 30: gold with no walk to it within this many blocks on the plane is cut toward
    /// (`Plan::dig_toward`); 0 is off.
    pub gather_cut_reach: i32,
    /// Cuts toward one gold cell at most.
    pub gather_cuts: u32,
}

impl Default for BarterRules {
    fn default() -> Self {
        Self {
            enabled: true,
            dig_gold: false,
            start_near: 32.0,
            piglin_near: 16.0,
            piglin_clear: 24.0,
            anger_radius: 16.0,
            gold_radius: 64.0,
            gold_dy: 8,
            gold_wanted: 32,
            gold_blocks: false,
            gold_every: 100,
            gold_tries: 3,
            clump_radius: 2,
            pick_reserve: 100,
            trades_min: 1,
            partner_wait: 1800,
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
            build_every: 10,
            note_every: 600,
            gather: false,
            gather_ticks_per_ingot: 160,
            gather_ingots: 20,
            quiet_ticks: 120,
            pick_tasks: 6,
            partner_near: 9.0,
            partner_walks: 3,
            craft_settle_ticks: 40,
            craft_fails_max: 6,
            stand: true,
            open_reach: 2.5,
            open_walks: 12,
            parallel: false,
            bastion: false,
            bastion_walks: 6,
            bastion_near: 12.0,
            bastion_every: 200,
            chest_hold_reach: 6.0,
            chest_wait: 600,
            boots_ticks_per_ingot: 0,
            bastion_search: false,
            search_legs: 24,
            search_leg: 48,
            search_columns: 8,
            search_food: 0,
            search_carry: 0,
            gather_cut_reach: 0,
            gather_cuts: 8,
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

/// Whether the held items lay the recipe in the 2x2 grid: it fits, and each of its ingredient
/// sets has a held item with as many as the cells that take it.
pub fn makeable(w: &World, r: &data::types::Recipe) -> bool {
    crate::make::fits_grid(r) && lays(w, r, 2)
}

/// Whether the held items lay the recipe in a grid `side` wide (a table's is 3).
fn lays(w: &World, r: &data::types::Recipe, side: usize) -> bool {
    let mut need: Vec<(&'static [ItemKind], i32)> = Vec::new();
    for (_, set) in craft::layout(r, side) {
        match need.iter_mut().find(|(s, _)| *s == set) {
            Some(e) => e.1 += 1,
            None => need.push((set, 1)),
        }
    }
    need.iter()
        .all(|(set, n)| set.iter().any(|k| craft::count(w, *k) >= *n))
}

/// The next craft toward a crafting table from what is held: the table from planks, else planks
/// from a log (`#planks`); `None` when neither is held (rods_7's bots: no wood).
pub fn table_recipe(w: &World) -> Option<&'static data::types::Recipe> {
    if let Some(t) = recipe("crafting_table").filter(|t| makeable(w, t)) {
        return Some(t);
    }
    let planks = data::generated::tags::item_tag("planks")?;
    data::generated::recipes::RECIPES
        .iter()
        .find(|r| planks.contains(&r.result) && makeable(w, r))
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

/// The blocks the barter digs for gold: nether gold ore (2 to 6 nuggets, any pickaxe), and gold
/// blocks (nine ingots, an iron pickaxe) only with `gold_blocks` (the census: they stand in
/// bastions, by brutes).
pub fn gold_kinds(r: &BarterRules) -> &'static [BlockKind] {
    if r.gold_blocks {
        &[BlockKind::NetherGoldOre, BlockKind::GoldBlock]
    } else {
        &[BlockKind::NetherGoldOre]
    }
}

/// Gold seen: blocks of `gold_kinds` within `gold_radius` on the plane (Chebyshev) and `gold_dy`
/// up or down of the feet, nearest first, from the shared sight rules only: memory's sightings
/// (`BARTER_WATCHED`, recorded only with an exposed face) still standing in the world, and
/// `exposed_near` for what is in view. No exposure test of its own: what "seen" means is
/// memory's and `exposed_near`'s (gen-xray tightens it there for every kind, gold too).
pub fn seen_gold(w: &World, r: &BarterRules) -> Vec<[i32; 3]> {
    let (Some(body), Some(dim)) = (w.body, w.dimension.as_ref()) else {
        return Vec::new();
    };
    let kinds = gold_kinds(r);
    let (fx, fy, fz) = path::feet_cell(body.pos);
    #[allow(clippy::cast_possible_truncation)]
    let rad = r.gold_radius as i32;
    let near = |c: [i32; 3]| {
        (c[0] - fx).abs().max((c[2] - fz).abs()) <= rad && (c[1] - fy).abs() <= r.gold_dy
    };
    // By distance then cell: a set, so a cell memory and the view both hold is kept once (a
    // far-fortress bot remembers 3,900 to 7,100 ores by a run's end, probe 46184708796).
    let mut found: std::collections::BTreeSet<(i32, [i32; 3])> = std::collections::BTreeSet::new();
    let mut push = |c: [i32; 3]| {
        let d2 = (c[0] - fx).pow(2) + (c[1] - fy).pow(2) + (c[2] - fz).pow(2);
        if near(c) && kind(w, c).is_some_and(|k| kinds.contains(&k)) {
            found.insert((d2, c));
        }
    };
    let (cx0, cx1) = ((fx - rad) >> 4, (fx + rad) >> 4);
    let (cz0, cz1) = ((fz - rad) >> 4, (fz + rad) >> 4);
    for cx in cx0..=cx1 {
        for cz in cz0..=cz1 {
            for seen in w.memory.in_column(&dim.name, cx, cz) {
                if data::block_of_state(seen.state).is_some_and(|k| kinds.contains(&k)) {
                    push(arr(seen.pos));
                }
            }
        }
    }
    for c in crate::exposed_near(w, kinds) {
        push(arr(c));
    }
    found
        .into_iter()
        .take(r.gold_wanted.max(1))
        .map(|(_, c)| c)
        .collect()
}

/// Walks off a nether portal before a table goes down (wall 18), in a run.
pub const OFF_PORTAL_WALKS: u32 = 3;

/// The nearest cell within 4 of `feet` on the plane and 1 up or down that a bot stands in, with no
/// nether portal block within 2 of it (so a table beside it is clear of the portal too).
pub fn off_portal(w: &World, feet: [i32; 3]) -> Option<[i32; 3]> {
    let mut cells = path::Cells::new(w);
    let mut best: Option<(i32, [i32; 3])> = None;
    for dx in -4..=4 {
        for dz in -4..=4 {
            for dy in -1..=1 {
                let c = add(feet, dx, dy, dz);
                let far = (-1..=1).all(|ax| {
                    (-1..=1).all(|az| !crate::place::by_portal(w, (c[0] + ax, c[1], c[2] + az)))
                });
                if !far || !cells.standable(cell(c)) {
                    continue;
                }
                let d = dx * dx + dz * dz + dy * dy;
                if best.is_none_or(|(b, bc)| (d, c) < (b, bc)) {
                    best = Some((d, c));
                }
            }
        }
    }
    best.map(|(_, c)| c)
}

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
        .filter(|(_, e)| !e.dead && e.kind == EntityKind::Piglin && !e.admiring())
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

/// What the gold seen offers: the cheapest source no piglin's anger box holds back, the cheapest
/// one held back and by which piglin, and the ores within `max_ticks_per_ingot` (held back or
/// not: the gold in sight, which gates the boots).
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Survey {
    pub best: Option<Source>,
    pub held: Option<(Source, i32, f64)>,
    pub cheap: u32,
}

impl Survey {
    /// The ingots the cheap gold in sight makes (`ore_nuggets` a block over nine, whole ingots).
    pub fn ingots(&self, r: &BarterRules) -> i32 {
        #[allow(clippy::cast_possible_truncation)]
        let n = (f64::from(self.cheap) * r.ore_nuggets / f64::from(nuggets_per_ingot().max(1)))
            .floor() as i32;
        n
    }
}

/// The cheapest gold source seen exposed (`seen_gold`), within `gold_radius`, diggable with a
/// held tool, no piglin in its anger box, at no more than `max_ticks_per_ingot`, not refused.
pub fn source(w: &World, r: &BarterRules, refused: &[[i32; 3]]) -> Option<Source> {
    survey(w, r, &seen_gold(w, r), refused).best
}

/// The cheapest source by `source`'s rules but the anger box, with the piglin that holds it back:
/// what `barter dig held` names when the box is all that stops a dig.
pub fn held_back(w: &World, r: &BarterRules, refused: &[[i32; 3]]) -> Option<(Source, i32, f64)> {
    survey(w, r, &seen_gold(w, r), refused).held
}

/// `source` and `held_back` over the cells `cells` (gold seen), in one pass. A source's price is
/// the walk to it shared by the clump it is in (the exposed gold within `clump_radius` of it: the
/// census's median gap between ores is 1, so one walk mines a clump), plus its own dig, over its
/// yield.
pub fn survey(w: &World, r: &BarterRules, cells: &[[i32; 3]], refused: &[[i32; 3]]) -> Survey {
    let mut out = Survey::default();
    let Some(body) = w.body else {
        return out;
    };
    let held = tools(w);
    for c in cells {
        let c = *c;
        if refused.contains(&c) {
            continue;
        }
        let Some(k) = kind(w, c) else { continue };
        if !gold_kinds(r).contains(&k) {
            continue;
        }
        let mid = [
            f64::from(c[0]) + 0.5,
            f64::from(c[1]) + 0.5,
            f64::from(c[2]) + 0.5,
        ];
        let d = dist(mid, body.pos);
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
        let clump = cells
            .iter()
            .filter(|o| (0..3).all(|i| (o[i] - c[i]).abs() <= r.clump_radius))
            .count()
            .max(1);
        let dig = crate::dig::break_ticks(k, Some(tool), false, true).unwrap_or(u64::MAX / 4);
        #[allow(clippy::cast_precision_loss)]
        let walk = d / r.walk_blocks_per_tick.max(0.01) / clump as f64;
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
        out.cheap += 1;
        let s = Source {
            cell: c,
            kind: k,
            ticks_per_ingot: per,
        };
        match dig_guard(w, c, stand, r) {
            None => {
                if out.best.is_none_or(|b| per < b.ticks_per_ingot) {
                    out.best = Some(s);
                }
            }
            Some((id, dd)) => {
                if out.held.is_none_or(|(b, _, _)| per < b.ticks_per_ingot) {
                    out.held = Some((s, id, dd));
                }
            }
        }
    }
    out
}

/// Whether lava (source or flowing) is in any of the 26 cells round `c`: breaking `c` could
/// open it onto the bot.
pub fn lava_by(w: &World, c: [i32; 3]) -> bool {
    (-1..=1).any(|dx| {
        (-1..=1).any(|dy| (-1..=1).any(|dz| kind(w, add(c, dx, dy, dz)) == Some(BlockKind::Lava)))
    })
}

/// The first move of `walk`'s route that cannot be walked back: a fall of more than one block
/// (a jump climbs one), as the cell it lands in and how far; `None` when every move reverses.
pub fn no_way_back(walk: &Walk) -> Option<(Cell, i32)> {
    let cells: Vec<Cell> = walk
        .more
        .from
        .into_iter()
        .chain(walk.waypoints.iter().flatten().copied())
        .collect();
    cells.windows(2).find_map(|p| match p {
        [a, b] if a.1 - b.1 > 1 => Some((*b, a.1 - b.1)),
        _ => None,
    })
}

/// Whether `feet` is the B of a whole stand, every block of its shell there: a partner comes to
/// its window, so none is walked to.
fn in_stand(w: &World, feet: [i32; 3], r: &BarterRules) -> bool {
    let mut cells = path::Cells::new(w);
    DIRS.iter().any(|d| {
        let s = Stand::at(feet, *d);
        missing(w, &s).is_empty() && refuse(w, &mut cells, &s, r).is_none()
    })
}

/// A piglin's eye: its feet plus its eye height (`EntityType.PIGLIN`, 1.79 of 1.95).
fn eye_of(e: &Entity) -> [f64; 3] {
    [e.pos[0], e.pos[1] + 1.79, e.pos[2]]
}

/// A piglin the barter trades with (the world's piglin state, 82-machine): a piglin, not a brute
/// (a brute never barters), an adult (a baby takes gold and never trades), not aggressive, not
/// admiring already (its off hand empty).
pub fn calm(e: &Entity) -> bool {
    !e.dead
        && e.piglin()
        && e.kind == EntityKind::Piglin
        && !e.baby()
        && !e.aggressive()
        && !e.admiring()
}

/// A piglin the defend leaves alone (`defend::foe_except`'s barter block): a `Piglin`, never a
/// brute (gold never keeps one neutral), not aggressive, with a `#piglin_safe_armor` piece worn.
pub fn calm_with_gold(w: &World, e: &Entity) -> bool {
    e.kind == EntityKind::Piglin && !e.dead && !e.aggressive() && safe_armour(w)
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
    /// Piglins given an ingot and the tick it left, while their admire and loot last
    /// (`parallel`: none of them is given another).
    #[serde(default)]
    pub busy: Vec<(i32, u64)>,
    /// Walks begun off a nether portal before a table (`OFF_PORTAL_WALKS` at most, wall 18).
    #[serde(default)]
    pub off_portal: u32,
    /// Walks begun toward a seen bastion (`bastion_walks` at most) and the last look for one.
    #[serde(default)]
    pub bastion_walks: u32,
    #[serde(default)]
    pub bastion_looked: Option<u64>,
    /// Wall 20's search: legs begun, the last leg's target (the spiral's corner) and the tick
    /// the search last looked.
    #[serde(default)]
    pub search_legs: u32,
    #[serde(default)]
    pub search_at: Option<[i32; 3]>,
    #[serde(default)]
    pub search_looked: Option<u64>,
    /// Wall 24: the chest a fetch is held at, and since when.
    #[serde(default)]
    pub chest_held: Option<([i32; 3], u64)>,
    /// Wall 20: the spiral's first direction, kept from the search's first look.
    #[serde(default)]
    pub search_dir: Option<(i32, i32)>,
    /// Wall 25: where the pickaxe tasks were first spent, and the renewals made.
    #[serde(default)]
    pub pick_spent_at: Option<[i32; 3]>,
    #[serde(default)]
    pub pick_renewals: u32,
    pub started: Option<u64>,
    pub starts: u32,
    /// The last end, its tick and reason.
    pub ended: Option<(u64, String)>,
    pub stand: Option<Stand>,
    pub built: bool,
    pub stand_blocks: u32,
    pub place_at: u64,
    pub refused: Vec<[i32; 3]>,
    pub given: Option<Given>,
    pub thrown: u32,
    /// Items picked up in barters, by name.
    pub got: BTreeMap<String, i32>,
    pub pearls_got: i32,
    pub progress_at: u64,
    /// Item entities whose take is read (`World::item_takes`), while they are in it.
    pub takes_noted: std::collections::BTreeSet<i32>,
    /// Loot a piglin took back, by name.
    pub taken_back: BTreeMap<String, i32>,
    /// Item entities seen near the stand, for the pick-up's kind.
    pub items: BTreeMap<i32, (ItemKind, i32)>,
    /// The golden boots went on in a barter: they come off for the best boots after it.
    pub boots_ours: bool,
    /// The boots a feet swap in hand puts on, until it is done.
    pub swap: Option<ItemKind>,
    /// The gold dig in hand, and its kind.
    pub dig: Option<([i32; 3], BlockKind)>,
    pub mined: u32,
    /// The gold seen at the last read (`seen_gold`), and when.
    pub gold_cells: Vec<[i32; 3]>,
    pub gold_at: Option<u64>,
    /// When a calm piglin was last by O in sight (the partner wait's clock).
    pub partner_at: u64,
    pub source_refused: Vec<[i32; 3]>,
    /// Piglins the defend left alone, noted once each.
    pub calm_noted: std::collections::BTreeSet<i32>,
    /// Walks begun to each gold cell (`gold_tries`).
    pub approaches: BTreeMap<[i32; 3], u32>,
    /// Wall 31: where the barter's craft was first held for failures in a row.
    #[serde(default)]
    pub craft_failed_at: Option<[i32; 3]>,
    /// Wall 30: cuts begun toward each gold cell with no walk to it (`gather_cuts`).
    #[serde(default)]
    pub cuts: BTreeMap<[i32; 3], u32>,
    /// The serial of the last task the barter began (`Plan::task_serial`).
    pub task_serial: Option<u64>,
    pub row: Option<Row>,
    pub noted: BTreeMap<String, u64>,
    /// Tasks begun for the gather's pickaxes, a table's place or a craft (`pick_tasks` at most).
    #[serde(default)]
    pub pick_tasks: u32,
    /// The barter placed the table it crafts at, and has not taken it along yet.
    #[serde(default)]
    pub table_out: bool,
    /// Walks begun to a partner in this barter (`partner_walks` at most).
    #[serde(default)]
    pub partner_walks: u32,
    /// The serial of the last travel leg the supply looked at (`barter supply between legs`).
    #[serde(default)]
    pub leg_seen: u64,
    /// The tick a craft held after failures may be tried again (`craft_settle_ticks`, wall 11).
    #[serde(default)]
    pub craft_settle: Option<u64>,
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

/// Wall 25: blocks (on any axis) from where the pickaxe tasks were spent before they renew, and
/// renewals a run: a table that would not go down in one fortress corridor may in the next.
pub const PICK_RENEW_BLOCKS: i32 = 16;
pub const PICK_RENEWALS: u32 = 3;

/// More than `blocks` apart on some axis (wall 25's and wall 31's "moved on").
fn far_from(a: [i32; 3], b: [i32; 3], blocks: i32) -> bool {
    (0..3).map(|i| (a[i] - b[i]).abs()).max().unwrap_or(0) > blocks
}

fn in_nether(w: &World) -> bool {
    w.dimension
        .as_ref()
        .is_some_and(|d| d.name == "minecraft:the_nether")
}

fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt()
}

/// A bastion's centre cell as a point (the cell's middle on the plane).
fn bastion_centre(s: &crate::structures::Seen) -> [f64; 3] {
    [
        f64::from(s.centre.0) + 0.5,
        f64::from(s.centre.1),
        f64::from(s.centre.2) + 0.5,
    ]
}

/// A baby hoglin (`AgeableMob`'s baby flag, index 16): it drops nothing.
fn hoglin_baby(e: &Entity) -> bool {
    matches!(
        e.metadata.get(&16),
        Some(protocol::metadata::MetaValue::Bool(true))
    )
}

/// Wall 20's spiral: leg `n`'s direction on the plane, `start` turned a quarter for each leg
/// before it ((dx, dz) to (-dz, dx)).
pub fn spiral_dir(start: (i32, i32), n: u32) -> (i32, i32) {
    (0..n % 4).fold(start, |(dx, dz), _| (-dz, dx))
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

    /// Wall 22: past the rods, with no piglin-safe piece worn and no golden boots held, the
    /// gold's price caps (`max_ticks_per_ingot`, `gather_ticks_per_ingot`) rise to
    /// `boots_ticks_per_ingot` until the boots are made: they open the bastion (walls 20, 21).
    /// Noted once a `note_every` while it holds (`barter boots priced up`).
    fn boots_priced(&mut self, w: &World, tick: u64, mut r: BarterRules) -> BarterRules {
        if r.boots_ticks_per_ingot <= r.max_ticks_per_ingot.max(r.gather_ticks_per_ingot)
            || safe_armour(w)
            || craft::count(w, ItemKind::GoldenBoots) > 0
            || w.stage_reached < Some(world::stage::Stage::Rods7)
        {
            return r;
        }
        self.barter_note(
            tick,
            r.note_every,
            "boots priced",
            "barter boots priced up".to_owned(),
            format!(
                "no piglin-safe piece past the rods: gold up to {} ticks an ingot (from {}, {})",
                r.boots_ticks_per_ingot, r.max_ticks_per_ingot, r.gather_ticks_per_ingot
            ),
        );
        r.max_ticks_per_ingot = r.boots_ticks_per_ingot;
        r.gather_ticks_per_ingot = r.boots_ticks_per_ingot;
        r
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

    /// Ingots the trade needs: one to throw with a piglin-safe piece worn or golden boots held;
    /// without, the boots' four and `trades_min` throws (the census: 4 of about 7.6 ingots went to
    /// the boots at typecraft, so boots alone are no trade).
    fn ingots_needed(w: &World, r: &BarterRules) -> i32 {
        let boots = safe_armour(w) || craft::count(w, ItemKind::GoldenBoots) > 0;
        if boots {
            1
        } else {
            boots_ingots() + r.trades_min
        }
    }

    /// Ingots the gold held makes: the ingots and blocks always, the nuggets only with a table
    /// possible (a 3x3 recipe).
    fn ingots_reachable(&self, w: &World, tick: u64) -> i32 {
        let g = Gold::held(w);
        if self.table_possible(w, tick) {
            g.worth()
        } else {
            g.ingots + g.blocks * ingots_per_block()
        }
    }

    fn table_at_hand(&self, w: &World, tick: u64) -> bool {
        self.near_block(w, BlockKind::CraftingTable, tick).is_some()
            || craft::count(w, ItemKind::CraftingTable) > 0
    }

    /// A table near, held, or makeable from held planks or logs (`table_recipe`).
    fn table_possible(&self, w: &World, tick: u64) -> bool {
        self.table_at_hand(w, tick) || table_recipe(w).is_some()
    }

    /// Whether the gold row may dig: the pickaxes' uses left above `pick_reserve` (the census:
    /// pickaxe uses are the scarce resource), noted once a `note_every` when they are not.
    fn mining_allowed(&mut self, w: &World, tick: u64, r: &BarterRules) -> bool {
        let left = crate::endermen::pickaxe_uses_left(w);
        if left > r.pick_reserve {
            return true;
        }
        self.barter_note(
            tick,
            r.note_every,
            "pick reserve",
            "barter dig held: pickaxe reserve".to_owned(),
            format!("{left} pickaxe uses left, {} kept", r.pick_reserve),
        );
        false
    }

    /// The gold seen (`seen_gold`), read again once a `gold_every`, and what it offers. Nothing
    /// with `dig_gold` off (gold in hand only). On, memory's gold is seen gold only: gen-xray's
    /// source rule for new sightings, gen-seeded's distrust for a snapshot's (barter.md's gate).
    fn barter_survey(&mut self, w: &World, tick: u64, r: &BarterRules) -> Survey {
        if !r.dig_gold {
            return Survey::default();
        }
        let stale = self
            .barter
            .gold_at
            .is_none_or(|at| tick < at || tick >= at + r.gold_every);
        if stale {
            self.barter.gold_cells = seen_gold(w, r);
            self.barter.gold_at = Some(tick);
        }
        survey(w, r, &self.barter.gold_cells, &self.barter.source_refused)
    }

    /// The nearest calm piglin within `range` of `from` the bot sees (`seen::entity_seen`,
    /// the sight rule of #102: a piglin behind rock is never a partner).
    fn calm_piglin(w: &World, from: [f64; 3], range: f64) -> Option<(i32, [f64; 3])> {
        Self::calm_free(w, from, range, &[])
    }

    /// `calm_piglin` but none of `busy` (given an ingot whose admire is not over).
    fn calm_free(w: &World, from: [f64; 3], range: f64, busy: &[i32]) -> Option<(i32, [f64; 3])> {
        // The sight test last: it casts rays, so only for a calm piglin within range.
        w.entities
            .iter()
            .filter(|(id, e)| calm(e) && !busy.contains(id))
            .map(|(id, e)| (*id, e, dist(e.pos, from)))
            .filter(|(_, e, d)| *d <= range && crate::seen::entity_seen(w, e))
            .map(|(id, e, d)| (id, e.pos, d))
            .min_by(|a, b| a.2.total_cmp(&b.2).then(a.0.cmp(&b.0)))
            .map(|(id, p, _)| (id, p))
    }

    /// The barter's call site (the lead's one fenced call in `step_inner`, ahead of the hunt's):
    /// rows 2 to 11 as controls while a barter is on, its tasks begun with `begin` (`None` then
    /// lets that task run); row 1, the boots rule, out of it. `None` lets everything else run.
    pub fn barter_step(&mut self, w: &World, tick: u64) -> Option<Controls> {
        let r = self.barter_rules();
        let r = if r.enabled && in_nether(w) {
            self.boots_priced(w, tick, r)
        } else {
            r
        };
        let body = w.body?;
        // Before the switch: the defend leaves a calm piglin alone for any bot in gold.
        self.calm_piglin_notes(w, tick, body.pos);
        if !r.enabled {
            return None;
        }
        self.barter_pickups(w, tick);
        if let Some(c) = self.barter_chest_watch(w, tick, &r) {
            return Some(c);
        }
        if !self.barter.on && !self.barter_start(w, tick, &r) {
            // 1. off: the gold supply (`barter_supply`), then the boots rule.
            if let Some(c) = self.barter_supply(w, tick, &r) {
                return c;
            }
            if let Some(c) = self.barter_bastion(w, tick, &r) {
                return Some(c);
            }
            if let Some(c) = self.barter_bastion_search(w, tick, &r) {
                return Some(c);
            }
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
        let sv = self.barter_survey(w, tick, &r);
        let src = sv.best.filter(|_| self.mining_allowed(w, tick, &r));
        if reach < 1 && src.is_none() && self.barter.given.is_none() {
            let why = if r.dig_gold {
                format!("{:?} held, no cheap gold seen", Gold::held(w))
            } else {
                format!("no gold in hand, dig off: {:?} held", Gold::held(w))
            };
            return self.barter_end(w, tick, Row::Out, why);
        }
        // 6. craft.
        if let Some(c) = self.barter_craft(w, tick, Self::ingots_needed(w, &r)) {
            return c;
        }
        let g = Gold::held(w);
        let need = Self::ingots_needed(w, &r);
        if !self.table_possible(w, tick) && g.ingots + g.blocks * ingots_per_block() < need {
            let why = format!(
                "no table held, near or makeable: {} nuggets make no ingot, {} ingots of {need} held",
                g.nuggets, g.ingots
            );
            return self.barter_end(w, tick, Row::Out, why);
        }
        // The table it crafted at taken along: in a tunnel it stands in the only way out (wall 8).
        if let Some(c) = self.barter_table_along(w, tick) {
            return c;
        }
        // 7. boots (the swap's last click first: what came off the feet put down).
        if self.boots_cursor(w, tick) {
            return Some(Controls::default());
        }
        if !safe_armour(w) && craft::count(w, ItemKind::GoldenBoots) > 0 {
            return Some(self.boots_on(w, tick));
        }
        // 8. gold: fewer ingots than the trade needs (the boots and `trades_min` throws), and a
        // cheap source.
        let ingots = craft::count(w, ItemKind::GoldIngot);
        if reach < need {
            if let Some(s) = src {
                return self.barter_gold(w, tick, &r, s, eye);
            }
            if let Some((s, id, d)) = sv.held.filter(|_| self.mining_allowed(w, tick, &r)) {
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
                    "{g:?} held, {need} ingots needed for the boots and {} throws, no cheap gold left",
                    r.trades_min
                );
                return self.barter_end(w, tick, Row::Out, why);
            }
        }
        if ingots < 1 && self.barter.given.is_none() {
            let why = format!("{g:?} held: no ingot to throw and none near enough to make");
            return self.barter_end(w, tick, Row::Out, why);
        }
        // 9. stand; open (`stand` off, wall 16), none: the bot gives where it stands, by its
        // partner.
        let stand = if r.stand {
            if let Some(c) = self.barter_stand(w, tick, &r, feet) {
                return Some(c);
            }
            Some(self.barter.stand?)
        } else {
            None
        };
        let o = stand.map_or(body.pos, |s| Stand::centre(s.o));
        // 10. throw.
        let span = r.admire_ticks + r.loot_ticks;
        self.barter.busy.retain(|(_, at)| tick < at + span);
        let busy: Vec<i32> = self.barter.busy.iter().map(|(id, _)| *id).collect();
        let partner = Self::calm_free(w, o, r.give_reach, &busy)
            .filter(|(_, at)| crate::pearls::line_open(w, eye, [at[0], at[1] + 1.79, at[2]]));
        if partner.is_some() {
            self.barter.partner_at = tick;
        }
        if self.barter.given.is_none()
            && safe_armour(w)
            && w.inventory.carried.is_none()
            && ingots > 0
            && let Some((id, at)) = partner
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
            // A right-click within `hand_reach` of the eye, else a drop toward it.
            let how = if dist(eye, [at[0], at[1] + 1.79, at[2]]) <= r.hand_reach {
                How::Hand
            } else {
                How::Drop
            };
            self.barter.given = Some(Given {
                piglin: id,
                at: tick,
                before: ingots,
                tries: 0,
                left_at: None,
            });
            let give = Give::new(w, id, slot, how, tick);
            self.barter_begin(
                tick,
                Task::Give(give),
                format!("one ingot from slot {slot} to piglin {id} ({how:?})"),
            );
            return None;
        }
        // 11. open: no partner by the bot, the nearest calm one within `start_near` walked to.
        if stand.is_none()
            && partner.is_none()
            && self.barter.given.is_none()
            && let Some(c) = self.barter_open_walk(w, tick, &r)
        {
            return Some(c);
        }
        // 12. wait, for a partner at most `partner_wait`.
        let since = tick.saturating_sub(self.barter.partner_at.max(started));
        if (self.barter.built || stand.is_none())
            && self.barter.given.is_none()
            && since > r.partner_wait
        {
            let why = format!(
                "no calm adult piglin within {} of O in sight for {since} ticks",
                r.give_reach
            );
            return self.barter_end(w, tick, Row::Wait, why);
        }
        let Some(stand) = stand else {
            self.barter_row(tick, Row::Wait, || "open, a partner waited for".to_owned());
            return Some(Controls::default());
        };
        self.barter_row(tick, Row::Wait, || "in B, the window watched".to_owned());
        Some(look(stand.out_yaw(), r.throw_pitch))
    }

    /// The bastion (the director's ruling on #82, 2026-12-04: gold from bastions): a bot ready to
    /// barter there (a piglin-safe piece worn, a pickaxe held, short of its pearls, quiet) walks
    /// toward the nearest bastion seen (`structures::read` over memory's markers, at the detour's
    /// confidence bar) until within `bastion_near` of its centre, where the supply's gold (its
    /// gold blocks, `gold_blocks`) and the trades take over. A brute in sight within
    /// `anger_radius` refuses the walk (a brute is never neutral). Looked at once a
    /// `bastion_every`, `bastion_walks` walks a run (`barter bastion walk`, `... refused`).
    fn barter_bastion(&mut self, w: &World, tick: u64, r: &BarterRules) -> Option<Controls> {
        if !r.bastion
            || !in_nether(w)
            || self.barter.bastion_walks >= r.bastion_walks
            || self
                .barter
                .bastion_looked
                .is_some_and(|at| tick < at + r.bastion_every)
        {
            return None;
        }
        self.barter.bastion_looked = Some(tick);
        if !safe_armour(w)
            || craft::count(w, ItemKind::EnderPearl) >= self.pearls_wanted()
            || crate::endermen::pickaxe_uses_left(w) <= 0
            || !self.barter_quiet(w, tick, r)
        {
            return None;
        }
        let rules = self.structures.rules.clone()?;
        let body = w.body?;
        let best = self.bastion_seen(w, rules.detour.look_columns)?;
        let c = bastion_centre(&best);
        let d = dist(c, body.pos);
        if d <= r.bastion_near {
            return None;
        }
        let eye = [body.pos[0], body.pos[1] + physics::EYE_HEIGHT, body.pos[2]];
        if let Some((id, bd)) = w
            .entities
            .iter()
            .filter(|(_, e)| !e.dead && e.kind == EntityKind::PiglinBrute)
            .map(|(id, e)| (*id, dist(e.pos, eye)))
            .find(|(id, bd)| {
                *bd <= r.anger_radius
                    && w.entities
                        .get(id)
                        .is_some_and(|e| crate::pearls::line_open(w, eye_of(e), eye))
            })
        {
            self.barter_note(
                tick,
                r.note_every,
                "bastion brute",
                "barter bastion walk refused: a brute in sight".to_owned(),
                format!("brute {id} {bd:.1} off; the bastion at {:?}", best.centre),
            );
            return None;
        }
        self.barter.bastion_walks += 1;
        match self.partner_walk(w, tick, r.bastion_near, c) {
            Ok(walk) => {
                self.walks += 1;
                self.note(
                    tick,
                    format!("barter bastion walk to {:?}", best.centre),
                    format!(
                        "{d:.1} off, confidence {:.2}, walk {} of {}, {} moves, every one reversible",
                        best.confidence,
                        self.barter.bastion_walks,
                        r.bastion_walks,
                        walk.waypoints.as_ref().map_or(0, Vec::len)
                    ),
                );
                self.barter_begin(tick, Task::Explore(walk), "barter bastion walk".to_owned());
                Some(Controls::default())
            }
            Err(why) => {
                self.note(
                    tick,
                    format!(
                        "barter bastion walk refused: the bastion at {:?}",
                        best.centre
                    ),
                    format!("{d:.1} off: {why}"),
                );
                None
            }
        }
    }

    /// Wall 33: the nearest seen adult hoglin a route reaches, hunted for its pork when the
    /// search is short of `search_carry`, at engage health or over (never a fight under danger
    /// health). A hoglin is the Nether's only meat; its drops are the hunt's (`hunt::meat`).
    fn barter_hoglin_hunt(
        &mut self,
        w: &World,
        tick: u64,
        r: &BarterRules,
        food: i32,
    ) -> Option<Controls> {
        let survival = self.table.as_ref()?.survival.clone();
        if w.player.health.unwrap_or(0.0) < survival.engage_health {
            return None;
        }
        let body = w.body?;
        // Pork lying near first: the defend row comes before the hunt's, so a hoglin that turns
        // on the bot is killed by the defend and its drops are left for this walk.
        let pork = [ItemKind::Porkchop, ItemKind::CookedPorkchop];
        if let Some(c) = w
            .entities
            .values()
            .filter(|e| e.item().is_some_and(|(k, _)| pork.contains(&k)))
            .filter(|e| dist(e.pos, body.pos) <= crate::ROD_REACH)
            .map(|e| path::feet_cell(e.pos))
            .find(|c| !self.refused_now(*c, tick))
        {
            self.refuse(c, tick);
            let mut walk = Walk::new(c, Goal::Near { pos: c, range: 1.0 }, Arrive::Goal, tick);
            if walk.route_now(w, tick) && walk.route == Some(path::Status::Found) {
                self.walks += 1;
                self.barter_begin(
                    tick,
                    Task::Explore(walk),
                    format!("barter search food: pick up pork at {c:?} ({food} food points held)"),
                );
                return Some(Controls::default());
            }
        }
        // Wall 34: with no food for a leg, the starving radius (judge race 47584311812 lane 1
        // held 0 food points by hoglins 24 to 34 off, past the hunt radius of 24, 11 holds).
        let radius = if food < r.search_food {
            survival.starving_radius
        } else {
            survival.hunt_radius
        };
        let mut hogs: Vec<(f64, i32)> = w
            .entities
            .iter()
            .filter(|(id, e)| {
                e.kind == EntityKind::Hoglin
                    && !e.dead
                    && !hoglin_baby(e)
                    && !self.refused_prey.contains(id)
            })
            .map(|(id, e)| (dist(e.pos, body.pos), *id))
            .filter(|(_, id)| crate::seen::entity_id_seen(w, *id))
            .collect();
        hogs.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        // A seen hoglin past the radius is noted, so a hold beside one is never silent.
        if let Some((d, id)) = hogs.first().copied()
            && d > radius
        {
            self.barter_note(
                tick,
                r.note_every,
                "hoglin far",
                format!("barter search food: hoglin {id} past the radius"),
                format!("{d:.0} off, radius {radius:.0}; {food} food points held"),
            );
        }
        hogs.retain(|(d, _)| *d <= radius);
        for (d, id) in hogs.into_iter().take(crate::hunt::CANDIDATES) {
            let mut h = crate::hunt::Hunt::new(w, id, EntityKind::Hoglin, tick);
            if h.reachable(w, tick) {
                self.barter_begin(
                    tick,
                    Task::Hunt(Box::new(h)),
                    format!(
                        "barter search food: hunt hoglin {id} ({d:.0} off; {food} food points held, {} carried)",
                        r.search_carry
                    ),
                );
                return Some(Controls::default());
            }
            self.barter_note(
                tick,
                r.note_every,
                "hoglin no route",
                format!("barter search food: hoglin {id} has no route"),
                format!("{d:.0} off; {food} food points held"),
            );
            self.refused_prey.push(id);
        }
        None
    }

    /// The nearest bastion memory's markers make at the detour's confidence bar, within
    /// `columns` chunk columns of the feet (`structures::read`, the shared seen path: markers
    /// seen with an exposed face only).
    fn bastion_seen(&self, w: &World, columns: i32) -> Option<crate::structures::Seen> {
        let rules = self.structures.rules.clone()?;
        let body = w.body?;
        let dim = w.dimension.as_ref()?.name.clone();
        let at = path::feet_cell(body.pos);
        let markers = w.memory.markers_near(&dim, at.0 >> 4, at.2 >> 4, columns);
        crate::structures::read(&rules, &dim, &markers)
            .into_iter()
            .filter(|s| {
                s.kind == crate::structures::StructureKind::Bastion
                    && s.confidence >= rules.detour.bar
            })
            .min_by(|a, b| {
                dist(bastion_centre(a), body.pos)
                    .total_cmp(&dist(bastion_centre(b), body.pos))
                    .then(a.anchor.cmp(&b.anchor))
            })
    }

    /// Wall 20, the bastion search by sight: a bot ready to barter at a bastion (a piglin-safe
    /// piece worn, a pickaxe held, the race's rods held, short of its pearls, quiet) with no
    /// bastion's markers seen within `search_columns` walks a square spiral of legs out from
    /// where the search began, the first along the lane's heading, `search_leg` blocks and one
    /// leg longer every second turn, so each leg opens new ground to the eye (a look's rays
    /// reach 128 in open air). A leg is a plain route over open ground, else a far walk with
    /// the fortress search's bridges (`fortress_search::rules`), at the band's height; a leg
    /// with neither is skipped to the next corner. Looked at once a `bastion_every`, between
    /// tasks or at a travel leg's first step, `search_legs` legs a run. Notes: `barter bastion
    /// search leg`, `... no way`, `... found`.
    fn barter_bastion_search(&mut self, w: &World, tick: u64, r: &BarterRules) -> Option<Controls> {
        if !r.bastion_search
            || !in_nether(w)
            || self.barter.search_legs >= r.search_legs
            || self.barter_task_in_hand()
            || !matches!(self.task, Task::Idle | Task::Explore(_) | Task::Stairs(_))
            || self
                .barter
                .search_looked
                .is_some_and(|at| tick < at + r.bastion_every)
        {
            return None;
        }
        self.barter.search_looked = Some(tick);
        if !safe_armour(w)
            || craft::count(w, ItemKind::EnderPearl) >= self.pearls_wanted()
            || craft::count(w, ItemKind::BlazeRod) < crate::RODS_WANTED
            || crate::endermen::pickaxe_uses_left(w) <= 0
            || !self.barter_quiet(w, tick, r)
        {
            return None;
        }
        // Wall 29: no leg begun without food for it (dev race 47522600438 lane 1 ate its last
        // mutton on the search and held in cover at health 7.9, food 17, for 20,000 ticks).
        let food = self
            .table
            .as_ref()
            .map_or(0, |t| crate::eat::food_points(w, &t.survival));
        // Wall 33: short of the carry, a seen hoglin first (the Nether's only meat).
        if food < r.search_carry
            && let Some(c) = self.barter_hoglin_hunt(w, tick, r, food)
        {
            return Some(c);
        }
        if food < r.search_food {
            self.barter_note(
                tick,
                r.note_every,
                "search food",
                "barter bastion search held: food".to_owned(),
                format!(
                    "{food} food points held, {} wanted for a leg",
                    r.search_food
                ),
            );
            return None;
        }
        if let Some(s) = self.bastion_seen(w, r.search_columns) {
            if self.barter.search_legs > 0 {
                self.barter_note(
                    tick,
                    r.note_every,
                    "bastion search found",
                    format!("barter bastion search found a bastion at {:?}", s.centre),
                    format!(
                        "confidence {:.2} after {} legs",
                        s.confidence, self.barter.search_legs
                    ),
                );
            }
            return None;
        }
        let body = w.body?;
        let feet = path::feet_cell(body.pos);
        let fr = crate::fortress_search::rules(self);
        let y = crate::fortress_search::band_y(feet.1, fr.band);
        // The spiral's first direction is the lane's heading when the search begins, kept: the
        // explorer turns the heading as it goes (dev race 47513080636: legs 1 and 2 both west
        // and east, the spiral lost).
        let start = *self
            .barter
            .search_dir
            .get_or_insert_with(|| crate::explore::quarter(self.heading));
        let filler = path::bridge_blocks(w);
        let mut refused: Vec<String> = Vec::new();
        // One corner a look: a leg with no way is skipped to the next corner at the next look
        // (dev race 47500423523: four corners a look spent all 24 in 1,800 ticks).
        {
            let n = self.barter.search_legs;
            let dir = spiral_dir(start, n);
            let len = r.search_leg * (1 + i32::try_from(n / 2).unwrap_or(i32::MAX / 2));
            let here = [feet.0, y, feet.2];
            let mut corner = self.barter.search_at.unwrap_or(here);
            // Wall 28: a leg that ended short leaves the corner where the bot stands, not where
            // the leg aimed (dev race 47522600438 lane 1: corners out to 960 blocks while its
            // senses never put it 200 from its start; each leg ended early and the next was
            // laid from the last one's unreached end).
            let off = f64::from(corner[0] - here[0]).hypot(f64::from(corner[2] - here[2]));
            if off > f64::from(r.search_leg) / 2.0 {
                self.note(
                    tick,
                    format!("barter bastion search corner moved to the feet at {here:?}"),
                    format!("{off:.0} short of the corner {corner:?}"),
                );
                corner = here;
            }
            self.barter.search_legs += 1;
            // A leg with no route at its length is tried at half (dev race 47508571244: legs of
            // 96 and more found no route at all from cliffs); with neither, the corner stays and
            // the next look turns from it, so a skip does not carry the spiral away.
            self.barter.search_at = Some(corner);
            // Last, ground gained along the leg's direction by any route (the explorer's own
            // leg goal): from a cliff no route reached a point 48 off at all (dev race
            // 47513080636, `Some(None)` 22 times), where the explorer's legs still walk.
            let tries = [
                (len, false, false),
                (len, true, false),
                (len / 2, false, false),
                (len / 2, true, false),
                (len / 2, false, true),
            ];
            for (len, far, ahead) in tries {
                let target = [corner[0] + dir.0 * len, y, corner[2] + dir.1 * len];
                let to = cell(target);
                let goal = if ahead {
                    Goal::Ahead {
                        from: feet,
                        dir,
                        gain: len - 4,
                    }
                } else {
                    Goal::Plane {
                        pos: to,
                        range: f64::from(fr.reach - 1),
                    }
                };
                {
                    let mut walk = if far {
                        let mut walk = Walk::far_to(to, goal, tick);
                        walk.more.keep = Some(fr.keep);
                        walk
                    } else {
                        Walk::new(to, goal, Arrive::Goal, tick)
                    };
                    walk.more.shun = true;
                    // A partial route is a way: it ends nearer (dev race 47500423523: every far leg
                    // of 48 or more found only a partial route), as the structure detour's does.
                    let routed = walk.route_now(w, tick);
                    let found = routed
                        && matches!(
                            walk.route,
                            Some(path::Status::Found | path::Status::Partial)
                        );
                    self.expanded += walk.expanded;
                    let bridges = i64::try_from(walk.bridges_ahead()).unwrap_or(i64::MAX);
                    let low = crate::fortress_search::route_lowest(&walk)
                        .is_some_and(|lo| lo < fr.walk_floor.min(feet.1));
                    let ok = found
                        && !low
                        && if far {
                            bridges <= fr.far_bridges && bridges <= filler - fr.keep
                        } else {
                            bridges == 0
                        };
                    if ok {
                        self.barter.search_at = Some(target);
                        self.walks += 1;
                        self.note(
                        tick,
                        format!("barter bastion search leg toward {target:?}"),
                        format!(
                            "leg {} of {}, {len} blocks on {dir:?}, {} by {}, {bridges} to bridge",
                            self.barter.search_legs,
                            r.search_legs,
                            walk.waypoints.as_ref().map_or(0, Vec::len),
                    if ahead {
                                "walk ahead"
                            } else if far {
                                "far walk"
                            } else {
                                "walk"
                            }
                        ),
                    );
                        self.barter_begin(
                            tick,
                            Task::Explore(walk),
                            "barter bastion search".to_owned(),
                        );
                        return Some(Controls::default());
                    }
                    refused.push(format!(
                        "{target:?} {}: {}",
                        if ahead {
                            "ahead"
                        } else if far {
                            "far"
                        } else {
                            "open"
                        },
                        if low {
                            "dips under the floor".to_owned()
                        } else if found {
                            format!("{bridges} to bridge ({filler} filler)")
                        } else {
                            format!("{:?}", walk.route)
                        }
                    ));
                }
            }
        }
        self.note(
            tick,
            "barter bastion search leg: no way".to_owned(),
            refused.join("; "),
        );
        None
    }

    /// Row 11, open: the nearest calm piglin within `start_near` but past `give_reach` walked to
    /// within `open_reach` (a right-click's reach), by a route whose every move reverses,
    /// `open_walks` a barter at most (`barter open walk`, or `barter open walk refused`).
    fn barter_open_walk(&mut self, w: &World, tick: u64, r: &BarterRules) -> Option<Controls> {
        let body = w.body?;
        let (id, p) = Self::calm_piglin(w, body.pos, r.start_near)?;
        if self.barter.partner_walks >= r.open_walks {
            return None;
        }
        self.barter.partner_walks += 1;
        match self.partner_walk(w, tick, r.open_reach, p) {
            Ok(walk) => {
                self.walks += 1;
                self.note(
                    tick,
                    "barter open walk".to_owned(),
                    format!(
                        "to piglin {id} {:.1} off, walk {} of {}, {} moves, every one reversible",
                        dist(p, body.pos),
                        self.barter.partner_walks,
                        r.open_walks,
                        walk.waypoints.as_ref().map_or(0, Vec::len)
                    ),
                );
                self.barter_begin(tick, Task::Explore(walk), "barter open walk".to_owned());
            }
            Err(why) => self.note(
                tick,
                "barter open walk refused".to_owned(),
                format!("piglin {id} {:.1} off: {why}", dist(p, body.pos)),
            ),
        }
        Some(Controls::default())
    }

    /// Whether a barter starts now (and starts it): in the Nether, under the pearls' goal, a calm
    /// adult piglin within `start_near`, and the ingots held plus the cheap gold in sight enough
    /// for the boots and `trades_min` throws (one throw with boots); starts left and the last end
    /// `again_ticks` back. With gold and a partner but no table, a note says why not.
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
        // A calm piglin in range but out of sight is noted once (`not in sight, never a
        // target: Piglin <id>`, "a barter partner"), never started on.
        self.note_unseen(w, tick, r.start_near, "a barter partner", &calm);
        let Some((id, p)) = Self::calm_piglin(w, body.pos, r.start_near) else {
            return false;
        };
        let reach = self.ingots_reachable(w, tick);
        let need = Self::ingots_needed(w, r);
        let sv = self.barter_survey(w, tick, r);
        let table = self.table_possible(w, tick);
        // With the supply on (`gather`), a start counts gold in hand only: race 46834522024's 3
        // starts each counted ore in sight that other bots dug or no route reached, ended `out`
        // in 59 to 659 ticks with no ingot thrown, and spent a start of `starts_max`.
        let sight = if !r.gather && table && self.mining_allowed(w, tick, r) {
            sv.ingots(r)
        } else {
            0
        };
        if reach + sight < need {
            if !table && (sv.cheap > 0 || Gold::held(w).nuggets > 0) {
                self.barter_note(
                    tick,
                    r.note_every,
                    "no table",
                    "barter end: no table".to_owned(),
                    format!(
                        "not started: no table held, near or makeable; {:?} held, {} gold ores in sight",
                        Gold::held(w),
                        sv.cheap
                    ),
                );
            } else {
                // A seen partner but too little gold: why the barter never starts, counted.
                self.barter_note(
                    tick,
                    r.note_every,
                    "gold short",
                    "barter not started: gold short".to_owned(),
                    format!(
                        "a calm piglin {id} {:.1} off; {:?} held, {reach} ingots reachable and {sight} in sight of {need} needed",
                        dist(p, body.pos),
                        Gold::held(w)
                    ),
                );
            }
            return false;
        }
        if !self.barter_quiet(w, tick, r) {
            return false;
        }
        // A partner the bot cannot walk to and back is none (wall 8), asked once a `note_every`.
        let asked = self.barter.noted.get("no partner route").copied();
        if asked.is_some_and(|at| tick < at + r.note_every) {
            return false;
        }
        if dist(p, body.pos) > r.partner_near
            && !in_stand(w, arr(path::stand_cell(w, body.pos)), r)
            && let Err(why) = self.partner_walk(w, tick, r.partner_near, p)
        {
            self.barter_note(
                tick,
                r.note_every,
                "no partner route",
                "barter not started: no route to the partner".to_owned(),
                format!("a calm piglin {id} {:.1} off: {why}", dist(p, body.pos)),
            );
            return false;
        }
        self.barter.partner_walks = 0;
        // Wall 14: a stand is this barter's, by this partner. Race 47042650138 lane 1: the
        // second and third barters walked 900 ticks back to the first's stand, 120 blocks off
        // their partner, and ended `wait`.
        if let Some(old) = self.barter.stand.take() {
            self.note(
                tick,
                "barter stand of the last barter dropped".to_owned(),
                format!("{old:?}, built {}", self.barter.built),
            );
        }
        self.barter.built = false;
        self.barter.stand_blocks = 0;
        self.barter.on = true;
        self.barter.started = Some(tick);
        self.barter.starts += 1;
        self.barter.progress_at = tick;
        self.barter.partner_at = tick;
        self.barter.row = None;
        self.barter.given = None;
        self.barter.busy.clear();
        self.note(
            tick,
            "barter start".to_owned(),
            format!(
                "a calm piglin {id} {:.1} off; {:?} held, {reach} ingots reachable and {sight} in sight of {need} needed; cheapest gold {}",
                dist(p, body.pos),
                Gold::held(w),
                sv.best.map_or_else(|| "none".to_owned(), |s| format!("{:?} at {:?}, {} ticks an ingot", s.kind, s.cell, s.ticks_per_ingot))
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
                        || (e.kind == EntityKind::Piglin && e.aggressive()))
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
        let back: Vec<String> = self
            .barter
            .taken_back
            .iter()
            .map(|(k, n)| format!("{k} {n}"))
            .collect();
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
                "{why}; {} thrown, {} pearls got ({per:.3} an ingot), {} gold mined; got {}; taken back {}; {} ticks; the hunt goes on",
                self.barter.thrown,
                self.barter.pearls_got,
                self.barter.mined,
                if got.is_empty() { "nothing".to_owned() } else { got.join(", ") },
                if back.is_empty() { "nothing".to_owned() } else { back.join(", ") },
                tick.saturating_sub(self.barter.started.unwrap_or(tick))
            ),
        );
        let r = self.barter_rules();
        self.boots_rule(w, tick, &r)
    }

    /// `defend: piglin calm, gold worn`, once a piglin: one within `defend_radius` the defend's
    /// barter block leaves alone (`calm_with_gold`).
    fn calm_piglin_notes(&mut self, w: &World, tick: u64, pos: [f64; 3]) {
        let radius = self
            .table
            .as_ref()
            .map_or(4.0, |t| t.survival.defend_radius);
        let new: Vec<(i32, f64)> = w
            .entities
            .iter()
            .filter(|(id, e)| {
                !self.barter.calm_noted.contains(id)
                    && dist(e.pos, pos) <= radius
                    && calm_with_gold(w, e)
            })
            .map(|(id, e)| (*id, dist(e.pos, pos)))
            .collect();
        for (id, d) in new {
            self.barter.calm_noted.insert(id);
            self.note(
                tick,
                "defend: piglin calm, gold worn".to_owned(),
                format!("piglin {id} {d:.1} off is no foe: a piglin-safe piece worn, it is not aggressive"),
            );
        }
    }

    /// Every pick-up the barter brought (`barter got`): an item entity seen near the stand, or
    /// any after the first throw; pearls counted for the end's pearls per ingot.
    fn barter_pickups(&mut self, w: &World, tick: u64) {
        // Every take of an item entity near the bot, by anyone (`World::item_takes`, 82-machine):
        // the bot's own is `barter got`, a piglin's of the loot `barter loot taken back`.
        if !self.barter.on {
            self.barter.takes_noted = w.item_takes.iter().map(|(_, item, _)| *item).collect();
            self.barter.items.clear();
            return;
        }
        for (id, e) in &w.entities {
            if let Some(it) = e.item() {
                self.barter.items.insert(*id, it);
            }
        }
        let me = w.player.entity_id;
        let new: Vec<(i32, i32)> = w
            .item_takes
            .iter()
            .filter(|(_, item, _)| !self.barter.takes_noted.contains(item))
            .map(|(_, item, collector)| (*item, *collector))
            .collect();
        for (item, collector) in new {
            self.barter.takes_noted.insert(item);
            let Some((k, n)) = self.barter.items.get(&item).copied() else {
                continue;
            };
            // The barter's gold dig drops its own nuggets: those are `barter gold mined`'s.
            if self.barter.thrown == 0 {
                continue;
            }
            if Some(collector) == me {
                let amount = w
                    .pickups
                    .iter()
                    .rev()
                    .find(|p| p.item_entity == item)
                    .map_or(n, |p| p.amount);
                self.barter.progress_at = tick;
                *self.barter.got.entry(format!("{k:?}")).or_default() += amount;
                if k == ItemKind::EnderPearl {
                    self.barter.pearls_got += amount;
                }
                self.note(
                    tick,
                    format!("barter got {k:?} x{amount}"),
                    format!(
                        "{} thrown, {} pearls got, {} held",
                        self.barter.thrown,
                        self.barter.pearls_got,
                        craft::count(w, ItemKind::EnderPearl)
                    ),
                );
            } else if w.entities.get(&collector).is_some_and(Entity::piglin) {
                // The ingot a drop gave, taken by the piglin it went to, is the trade itself.
                let trade = k == ItemKind::GoldIngot
                    && self.barter.given.is_some_and(|g| g.piglin == collector);
                if trade {
                    continue;
                }
                *self.barter.taken_back.entry(format!("{k:?}")).or_default() += n;
                self.note(
                    tick,
                    format!("barter loot taken back {k:?} x{n}"),
                    format!(
                        "by piglin {collector}; {} thrown, {} pearls got",
                        self.barter.thrown, self.barter.pearls_got
                    ),
                );
            }
        }
        self.barter
            .takes_noted
            .retain(|i| w.item_takes.iter().any(|(_, it, _)| it == i));
        self.barter.items.retain(|id, _| {
            w.entities.contains_key(id) || w.item_takes.iter().any(|(_, it, _)| it == id)
        });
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
                let Some(slot) = slot else {
                    return Some(Some(out));
                };
                let give = Give::new(w, g.piglin, slot, How::Drop, tick);
                self.barter_begin(
                    tick,
                    Task::Give(give),
                    format!("the ingot again, dropped toward piglin {}", g.piglin),
                );
                Some(None)
            }
            // The give task in hand runs; a give that failed waits out `give_wait` in B.
            None if self.barter_task_in_hand() => Some(None),
            None => Some(Some(out)),
            Some(left) => {
                // `parallel`: another calm piglin by the bot is given the next ingot now, while
                // this one admires (the jar: each piglin admires its own ingot at once).
                if r.parallel && craft::count(w, ItemKind::GoldIngot) > 0 {
                    let o = stand.map_or_else(
                        || w.body.map_or([0.0; 3], |b| b.pos),
                        |s| Stand::centre(s.o),
                    );
                    let mut busy: Vec<i32> = self.barter.busy.iter().map(|(id, _)| *id).collect();
                    busy.push(g.piglin);
                    if let Some((next, _)) = Self::calm_free(w, o, r.give_reach, &busy) {
                        self.barter.busy.push((g.piglin, left));
                        self.barter.given = None;
                        self.note(
                            tick,
                            "barter give parallel".to_owned(),
                            format!(
                                "piglin {} admiring, piglin {next} calm by the bot; {} busy",
                                g.piglin,
                                self.barter.busy.len()
                            ),
                        );
                        return None;
                    }
                }
                let admired = w.entities.get(&g.piglin).is_some_and(Entity::admiring);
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

    /// Whether the planner's own safety rows have nothing to answer, so the barter may begin
    /// work (a gather, a start): health over `danger_health` (wall 10: race 47018092939 lane 0
    /// sat at 8.9 health with food 14 for 26,000 ticks, no regeneration under food 18, and the
    /// old `engage_health` line of 18 held every gather), no shooter
    /// in range (`cover::shooters`' kinds and ranges, a calm piglin not one), and no hit in
    /// `quiet_ticks`. Race 46874463690 lane 1: a
    /// skeleton shooting every 60 ticks, the gather dug seven ores between its arrows ahead of
    /// the cover row, from 17.5 health to 7.9 before the bot took cover, and it died. Noted once
    /// a `note_every` when it holds the barter back: `barter held: not quiet`.
    fn barter_quiet(&mut self, w: &World, tick: u64, r: &BarterRules) -> bool {
        let danger = self
            .table
            .as_ref()
            .map_or(8.0, |t| t.survival.danger_health);
        let health = w.player.health.unwrap_or(0.0);
        // `cover::shooters`'s kinds and ranges, but a calm piglin (an adult, not aggressive) is
        // the barter's partner, not a shooter: counted, it would hold every start.
        let body_pos = w.body.map_or([0.0; 3], |b| b.pos);
        let shooters = w
            .entities
            .values()
            .filter(|e| !e.dead && !calm(e))
            .filter(|e| {
                let d = dist(e.pos, body_pos);
                (crate::cover::FAR_SHOOTERS.contains(&e.kind) && d <= crate::cover::COVER_RANGE)
                    || (crate::cover::NEAR_SHOOTERS.contains(&e.kind)
                        && d <= crate::cover::NEAR_RANGE)
            })
            .count();
        let hit = w
            .hits
            .iter()
            .filter(|h| h.at_tick <= tick && tick - h.at_tick < r.quiet_ticks)
            .map(|h| h.at_tick)
            .max();
        if health > danger && shooters == 0 && hit.is_none() {
            let engage = self
                .table
                .as_ref()
                .map_or(18.0, |t| t.survival.engage_health);
            if health < engage {
                // Wall 10's path, counted: quiet under the old line.
                self.barter_note(
                    tick,
                    r.note_every,
                    "quiet low",
                    "barter quiet under engage health".to_owned(),
                    format!(
                        "health {health:.1} (danger {danger}, engage {engage}), no shooter, no hit"
                    ),
                );
            }
            return true;
        }
        self.barter_note(
            tick,
            r.note_every,
            "not quiet",
            "barter held: not quiet".to_owned(),
            format!(
                "health {health:.1} (danger {danger}), {shooters} shooters in range, last hit {}",
                hit.map_or_else(|| "none".to_owned(), |t| format!("at {t}"))
            ),
        );
        false
    }

    /// Row 1's supply, out of a barter (docs/problems/barter.md wall 3: the barter never started
    /// because no bot gathered gold; the census's 17 to 24 seen ores a run were passed by). With
    /// `gather` on, in the Nether, under the pearls' goal, no barter danger, and the task in hand
    /// done (between tasks only, so no task is cut):
    /// - **boots early**: no piglin-safe piece worn or golden boots held, and the gold held makes
    ///   the boots' ingots: the nuggets to ingots and the boots crafted (`barter_craft` with the
    ///   boots' need), so a piglin met later stays neutral (race 46818611742: a bot with no gold
    ///   died to two piglins);
    /// - **gather**: under `gather_ingots` held, a seen gold source within `dig_reach` of the
    ///   eye at no more than `gather_ticks_per_ingot` (`survey`'s price, the anger box kept) dug
    ///   from where the bot stands, never walked to (wall 4) (`barter gather`, then
    ///   `barter gold mined`);
    /// - **pickaxe**: seen gold held back only by `pick_reserve`, and a stone pickaxe's makings
    ///   and a table held: one made, by `pick_tasks` tasks at most in a run (`barter pickaxe`, wall 7),
    ///   and the table placed for a craft taken along after (`barter table along`).
    ///
    /// The dig in hand is watched every tick (`barter_dig_watch`). `None` lets the planner run.
    fn barter_supply(&mut self, w: &World, tick: u64, r: &BarterRules) -> Option<Option<Controls>> {
        let body = w.body?;
        self.barter_dig_watch(w, tick, r, body.pos);
        // Between tasks, or at the first step of a new travel leg: a task's end and the next
        // one's start fall in one step, after this call, so `Idle` is never seen while the
        // search tunnels (race 46986280367: 9 gold ores in sight, a pickaxe made for them, then
        // 600 legs of stairs and no gold dug). A leg is cut only at its first step.
        let leg = matches!(self.task, Task::Stairs(_) | Task::Explore(_))
            && self.barter.leg_seen != self.task_serial;
        if leg {
            self.barter.leg_seen = self.task_serial;
        }
        if !r.gather
            || !r.dig_gold
            || !in_nether(w)
            || !(leg || matches!(self.task, Task::Idle))
            || craft::count(w, ItemKind::EnderPearl) >= self.pearls_wanted()
        {
            return None;
        }
        let serial = self.task_serial;
        let c = self.barter_supply_between(w, tick, r, body)?;
        // A task the supply begins is its own, never a leg to look at again: its gather walk,
        // looked at on its first step, gave its cluster up at once (race 47006859800: 5 walks,
        // each `cluster given up` in the step it began, no gold dug).
        self.barter.leg_seen = self.task_serial;
        if leg {
            self.note(
                tick,
                "barter supply between legs".to_owned(),
                format!(
                    "at the first step of travel task {serial}; {}",
                    if self.task_serial == serial {
                        "the leg kept"
                    } else {
                        "the leg cut for a barter task"
                    }
                ),
            );
        }
        Some(c)
    }

    /// `barter_supply`'s rows once it may act (see there).
    fn barter_supply_between(
        &mut self,
        w: &World,
        tick: u64,
        r: &BarterRules,
        body: physics::Body,
    ) -> Option<Option<Controls>> {
        let eye = [body.pos[0], body.pos[1] + physics::EYE_HEIGHT, body.pos[2]];
        if self.barter_danger(w, r, eye).is_some() || !self.barter_quiet(w, tick, r) {
            return None;
        }
        let g = Gold::held(w);
        let boots = safe_armour(w) || craft::count(w, ItemKind::GoldenBoots) > 0;
        if !boots && g.worth() >= boots_ingots() && self.table_at_hand(w, tick) {
            self.barter_note(
                tick,
                r.note_every,
                "boots early",
                "barter boots early".to_owned(),
                format!("{g:?} held: golden boots made before any barter, so piglins stay neutral"),
            );
            if let Some(c) = self.barter_craft(w, tick, boots_ingots()) {
                return Some(c);
            }
        }
        if let Some(c) = self.barter_iron_pickaxe(w, tick, r) {
            return Some(c);
        }
        if g.worth() >= r.gather_ingots {
            return None;
        }
        // Gold within `dig_reach` of the eye first, dug from where the bot stands; a walk only
        // when none is, and only a safe one (`gather_walk`, wall 4).
        let _ = self.barter_survey(w, tick, r);
        // Never down, never by lava (wall 6): the sim's real Nether exit (nether_exit.rs) had the
        // gather dig ores two under the feet beside a lava pocket (CI 46907520517), and the bot
        // ended trapped in lava; main passes it.
        let feet = arr(path::stand_cell(w, body.pos));
        let (safe, unsafe_): (Vec<[i32; 3]>, Vec<[i32; 3]>) =
            self.barter.gold_cells.iter().copied().partition(|c| {
                // At most one under the feet's level, and never the column under the feet.
                c[1] >= feet[1] - 1 && !(c[0] == feet[0] && c[2] == feet[2]) && !lava_by(w, *c)
            });
        if !unsafe_.is_empty() {
            self.barter_note(
                tick,
                r.note_every,
                "gather unsafe",
                "barter gather refused: under the feet or by lava".to_owned(),
                format!(
                    "{} of {} seen gold cells, first {:?}",
                    unsafe_.len(),
                    unsafe_.len() + safe.len(),
                    unsafe_.first()
                ),
            );
        }
        let near: Vec<[i32; 3]> = safe
            .iter()
            .copied()
            .filter(|c| {
                let mid = [
                    f64::from(c[0]) + 0.5,
                    f64::from(c[1]) + 0.5,
                    f64::from(c[2]) + 0.5,
                ];
                dist(eye, mid) <= r.dig_reach
            })
            .collect();
        let reach = survey(w, r, &near, &self.barter.source_refused)
            .best
            .filter(|s| s.ticks_per_ingot <= r.gather_ticks_per_ingot);
        let far = survey(w, r, &safe, &self.barter.source_refused)
            .best
            .filter(|s| s.ticks_per_ingot <= r.gather_ticks_per_ingot);
        // The pickaxe reserve asked (and noted) only with gold to dig.
        if reach.is_none() && far.is_none() {
            // Why safe gold seen is passed by: race 47010843340 lane 0 dug 11 ores by tick
            // 2,960, then none in 21,000 ticks with 2 to 9 safe cells seen, and wrote nothing.
            if !safe.is_empty() {
                let refused = safe
                    .iter()
                    .filter(|c| self.barter.source_refused.contains(c))
                    .count();
                let sv = survey(w, r, &safe, &self.barter.source_refused);
                let best = sv.best;
                // A cell with no `best` is either held by a piglin's anger box (`held`) or past
                // the barter's own `max_ticks_per_ingot`, or has no tool, face or gold left.
                let held = sv.held.map_or_else(
                    || "none held by a piglin".to_owned(),
                    |(s, id, d)| format!("{:?} held by piglin {id} {d:.1} off", s.cell),
                );
                self.barter_note(
                    tick,
                    r.note_every,
                    "gather none",
                    "barter gold passed: priced out or refused".to_owned(),
                    format!(
                        "{} safe gold cells seen, {refused} given up, {} under the barter's price; {held}; the cheapest free {}, {} the most",
                        safe.len(),
                        sv.cheap,
                        best.map_or_else(
                            || "none".to_owned(),
                            |s| format!(
                                "{:?} at {:?}, {} ticks an ingot",
                                s.kind, s.cell, s.ticks_per_ingot
                            )
                        ),
                        r.gather_ticks_per_ingot
                    ),
                );
            }
            return self.barter_table_along(w, tick);
        }
        if !self.mining_allowed(w, tick, r) {
            // Wall 25: the tasks spent where a table would not go (race 47496051765 lane 1: a
            // craft `Unopened` and four places `NoRoom` in 160 ticks, then the reserve held
            // every dig for 28,000 ticks) are renewed once the bot stands `PICK_RENEW_BLOCKS`
            // from there, `PICK_RENEWALS` times a run.
            let feet = arr(path::stand_cell(w, body.pos));
            if self.barter.pick_tasks >= r.pick_tasks
                && self.barter.pick_renewals < PICK_RENEWALS
                && let Some(at) = self.barter.pick_spent_at
                && (0..3).map(|i| (at[i] - feet[i]).abs()).max().unwrap_or(0) > PICK_RENEW_BLOCKS
            {
                self.barter.pick_tasks = 0;
                self.barter.pick_spent_at = None;
                self.barter.pick_renewals += 1;
                self.note(
                    tick,
                    "barter pickaxe tasks renewed".to_owned(),
                    format!(
                        "{at:?} to {feet:?}, more than {PICK_RENEW_BLOCKS} off; renewal {} of {PICK_RENEWALS}",
                        self.barter.pick_renewals
                    ),
                );
            }
            // Seen gold held back only by the reserve: a stone pickaxe from what is held (wall 7).
            if self.barter.pick_tasks < r.pick_tasks
                && self.table_at_hand(w, tick)
                && recipe("stone_pickaxe").is_some_and(|rec| lays(w, rec, 3))
            {
                // The table's place and the craft each count, so a place that fails is bounded;
                // a craft held to settle (wall 11) is no task and spends none (wall 12: race
                // 47022808669 lane 0 spent 3 of its 6 on held crafts and made no pickaxe).
                let c = self.barter_make(w, tick, "stone_pickaxe", true);
                if c.is_none() {
                    // Settling: stand by the table, never dig it up to take it along.
                    if self.barter.craft_settle.is_some() {
                        return Some(Some(Controls::default()));
                    }
                    return self.barter_table_along(w, tick);
                }
                self.barter.pick_tasks += 1;
                self.barter.pick_spent_at.get_or_insert(feet);
                if self.near_block(w, BlockKind::CraftingTable, tick).is_some() {
                    self.note(
                        tick,
                        "barter pickaxe".to_owned(),
                        format!(
                            "{} pickaxe uses left, {} kept, gold seen: a stone pickaxe, task {} of {}",
                            crate::endermen::pickaxe_uses_left(w),
                            r.pick_reserve,
                            self.barter.pick_tasks,
                            r.pick_tasks
                        ),
                    );
                }
                return c;
            }
            return self.barter_table_along(w, tick);
        }
        // A table the barter placed is taken along before the bot goes on to the gold.
        if let Some(c) = self.barter_table_along(w, tick) {
            return Some(c);
        }
        if let Some(s) = reach {
            self.note(
                tick,
                format!("barter gather {:?} at {:?}", s.kind, s.cell),
                format!(
                    "within reach, {} ticks an ingot; {g:?} held, {} mined in the run",
                    s.ticks_per_ingot, self.barter.mined
                ),
            );
            return Some(self.barter_gold(w, tick, r, s, eye));
        }
        self.gather_walk(w, tick, r, far?)
    }

    /// The gather's walk to a seen source out of reach (wall 4: the first gather walked to any
    /// cheap source, and 8 of 14 bots of race 46834522024 ended in one cliff-ledge nook beside a
    /// piglin-guarded cluster, every route out refused, to the cap). Three rules, each noted
    /// when it refuses:
    /// - **one walk a cluster**: a source already walked to and still out of reach gives up its
    ///   clump (the cells within `clump_radius`; the walk's own progress invariant ended the
    ///   walk short of it): `barter gather cluster given up`;
    /// - **no piglin near the gold**: a live piglin or brute within `piglin_clear` of the cell
    ///   (its dig would anger it, gold worn or not; the dig guard would stop it there):
    ///   `barter gather walk refused: piglin near`;
    /// - **a way back**: a found route only, every move reversible (no drop of more than one
    ///   block: a jump climbs one), so the bot can always walk out the way it came:
    ///   `barter gather walk refused: no way back`.
    fn gather_walk(
        &mut self,
        w: &World,
        tick: u64,
        r: &BarterRules,
        s: Source,
    ) -> Option<Option<Controls>> {
        let clump = |c: [i32; 3], cells: &[[i32; 3]]| -> Vec<[i32; 3]> {
            cells
                .iter()
                .copied()
                .filter(|o| (0..3).all(|i| (o[i] - c[i]).abs() <= r.clump_radius))
                .collect()
        };
        if self.barter.approaches.get(&s.cell).copied().unwrap_or(0) >= 1 {
            let gone = clump(s.cell, &self.barter.gold_cells);
            self.barter.source_refused.extend(gone.iter().copied());
            self.note(
                tick,
                format!("barter gather cluster given up at {:?}", s.cell),
                format!(
                    "walked to once and still out of reach: {} cells of its clump refused",
                    gone.len()
                ),
            );
            return Some(Some(Controls::default()));
        }
        let mid = [
            f64::from(s.cell[0]) + 0.5,
            f64::from(s.cell[1]) + 0.5,
            f64::from(s.cell[2]) + 0.5,
        ];
        if let Some((id, d)) = w
            .entities
            .iter()
            .filter(|(_, e)| {
                !e.dead && matches!(e.kind, EntityKind::Piglin | EntityKind::PiglinBrute)
            })
            .map(|(id, e)| (*id, dist(e.pos, mid)))
            .filter(|(_, d)| *d <= r.piglin_clear)
            .min_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)))
        {
            self.barter_note(
                tick,
                r.note_every,
                "gather piglin",
                "barter gather walk refused: piglin near".to_owned(),
                format!(
                    "{:?} at {:?}: piglin {id} {d:.1} off the gold, within {}",
                    s.kind, s.cell, r.piglin_clear
                ),
            );
            return None;
        }
        let mut walk = Walk::to_dig(cell(s.cell), tick);
        let routed = walk.route_now(w, tick);
        // A whole route, or a partial one whose end has the gold within `dig_reach` of the eye
        // (an ore in the floor has no pickup stand at its height; the dig is from the route's end).
        let ends_in_reach = walk
            .waypoints
            .as_ref()
            .and_then(|p| p.last())
            .is_some_and(|c| {
                let eye = [
                    f64::from(c.0) + 0.5,
                    f64::from(c.1) + physics::EYE_HEIGHT,
                    f64::from(c.2) + 0.5,
                ];
                dist(eye, mid) <= r.dig_reach
            });
        let found = routed && (walk.route == Some(path::Status::Found) || ends_in_reach);
        let drop = if found { no_way_back(&walk) } else { None };
        self.expanded += walk.expanded;
        if !found && let Some(c) = self.gather_cut(w, tick, r, s) {
            return Some(c);
        }
        if !found || drop.is_some() {
            let gone = clump(s.cell, &self.barter.gold_cells);
            self.barter.source_refused.extend(gone.iter().copied());
            let why = match drop {
                Some((at, fall)) => format!("a drop of {fall} at {at:?}: no climb back"),
                None => "no route ending within reach of it".to_owned(),
            };
            self.note(
                tick,
                "barter gather walk refused: no way back".to_owned(),
                format!(
                    "{:?} at {:?}, {} cells of its clump refused: {why}",
                    s.kind,
                    s.cell,
                    gone.len()
                ),
            );
            return Some(Some(Controls::default()));
        }
        *self.barter.approaches.entry(s.cell).or_default() += 1;
        self.barter.dig = Some((s.cell, s.kind));
        self.walks += 1;
        self.note(
            tick,
            format!("barter gather {:?} at {:?}", s.kind, s.cell),
            format!(
                "a walk of {} moves, every one reversible; {} ticks an ingot",
                walk.waypoints.as_ref().map_or(0, Vec::len),
                s.ticks_per_ingot
            ),
        );
        self.barter_begin(
            tick,
            Task::Explore(walk),
            format!("barter walk to {:?} at {:?}", s.kind, s.cell),
        );
        Some(None)
    }

    /// Wall 30: gold with no route ending in reach of it, within `gather_cut_reach` on the
    /// plane, is cut toward (`Plan::dig_toward`: stairs down, a level tunnel, stairs up, its own
    /// three cuts with no gain refuse it), at most `gather_cuts` cuts a cell. Race 47527839035
    /// (b62ba25c, typecraft `rods_7`) gave up all 10 gold cells it saw as `no way back`, most
    /// with no route at all (ore in walls), made no boots, and sat 19,000 ticks in one basalt
    /// delta pocket. Note: `barter gather cut toward`.
    fn gather_cut(
        &mut self,
        w: &World,
        tick: u64,
        r: &BarterRules,
        s: Source,
    ) -> Option<Option<Controls>> {
        let body = w.body?;
        let feet = path::feet_cell(body.pos);
        let flat = (s.cell[0] - feet.0).abs().max((s.cell[2] - feet.2).abs());
        let n = self.barter.cuts.get(&s.cell).copied().unwrap_or(0);
        if r.gather_cut_reach <= 0 {
            return None;
        }
        // Wall 35: before the rods the fortress comes first; gold is taken only where it stands
        // or by a walk. With the cut on, the sim's real Nether exit (nether_exit.rs, probe
        // 47607101495) spent its 12,000 ticks on 11 cuts toward ore and never reached the bricks.
        if w.stage_reached < Some(world::stage::Stage::Rods7) {
            self.barter_note(
                tick,
                r.note_every,
                "cut before rods",
                "barter gather cut held: before the rods".to_owned(),
                format!(
                    "{:?} at {:?}, {flat} blocks off on the plane",
                    s.kind, s.cell
                ),
            );
            return None;
        }
        let why = if flat > r.gather_cut_reach {
            Some(format!(
                "{flat} blocks off on the plane, over {}",
                r.gather_cut_reach
            ))
        } else if n >= r.gather_cuts {
            Some(format!("{n} cuts spent of {}", r.gather_cuts))
        } else {
            None
        };
        let t = match why {
            Some(_) => None,
            None => self.dig_toward(
                w,
                cell(s.cell),
                true,
                ("barter gold", "gold with no walk to it"),
                tick,
            ),
        };
        let Some(t) = t else {
            let why = why.unwrap_or_else(|| "no stairs or tunnel toward it".to_owned());
            self.note(
                tick,
                format!("barter gather cut refused: {:?} at {:?}", s.kind, s.cell),
                why,
            );
            return None;
        };
        self.barter.cuts.insert(s.cell, n + 1);
        self.barter.dig = Some((s.cell, s.kind));
        self.barter.progress_at = tick;
        self.note(
            tick,
            format!("barter gather cut toward {:?} at {:?}", s.kind, s.cell),
            format!(
                "{flat} blocks off on the plane with no walk; cut {} of {}; {} ticks an ingot",
                n + 1,
                r.gather_cuts,
                s.ticks_per_ingot
            ),
        );
        self.barter_begin(tick, t, format!("barter cut toward {:?}", s.kind));
        Some(None)
    }

    /// Wall 24: a chest fetch in the Nether (a bastion's, a fortress's) is held near its chest
    /// while a piglin is in the anger box round it (`dig_guard`: a chest is
    /// `guarded_by_piglins`, and its opening angers every piglin within 16), standing still, at
    /// most `chest_wait` ticks a chest; then the fetch is given up (the trip has the chest as
    /// tried). Notes: `barter chest held`, `barter chest given up: watched`.
    fn barter_chest_watch(&mut self, w: &World, tick: u64, r: &BarterRules) -> Option<Controls> {
        let Task::Fetch(f) = &self.task else {
            self.barter.chest_held = None;
            return None;
        };
        let chest = arr(f.0.chest);
        let approach = matches!(f.0.stage, crate::stash::ChestStage::Approach);
        let body = w.body?;
        let mid = [
            f64::from(chest[0]) + 0.5,
            f64::from(chest[1]) + 0.5,
            f64::from(chest[2]) + 0.5,
        ];
        if !in_nether(w) || !approach || dist(mid, body.pos) > r.chest_hold_reach {
            return None;
        }
        let (id, d) = dig_guard(w, chest, body.pos, r)?;
        let since = match self.barter.chest_held {
            Some((c, at)) if c == chest => at,
            _ => {
                self.barter.chest_held = Some((chest, tick));
                tick
            }
        };
        if tick.saturating_sub(since) > r.chest_wait {
            self.barter.chest_held = None;
            self.note(
                tick,
                format!("barter chest given up: watched at {chest:?}"),
                format!("piglin {id} {d:.1} off after {} ticks", tick - since),
            );
            self.begin(Task::Idle);
            return Some(Controls::default());
        }
        self.barter_note(
            tick,
            r.note_every,
            "chest held",
            format!("barter chest held at {chest:?}"),
            format!("piglin {id} {d:.1} off, inside the anger box: the opening would anger it"),
        );
        Some(Controls::default())
    }

    /// Wall 23: the iron pickaxe a gold block needs (the jar's `needs_iron_tool`), from the iron a
    /// bastion's chests gave (wall 21): a barter-ready bot past the rods with no iron, diamond or
    /// netherite pickaxe breaks a held iron block into ingots (2x2), then makes the pickaxe at a
    /// table from three ingots and two sticks (`barter iron pickaxe`).
    fn barter_iron_pickaxe(
        &mut self,
        w: &World,
        tick: u64,
        r: &BarterRules,
    ) -> Option<Option<Controls>> {
        let better = [
            ItemKind::IronPickaxe,
            ItemKind::DiamondPickaxe,
            ItemKind::NetheritePickaxe,
        ]
        .iter()
        .any(|k| craft::count(w, *k) > 0);
        if better || !safe_armour(w) || w.stage_reached < Some(world::stage::Stage::Rods7) {
            return None;
        }
        let ingots = craft::count(w, ItemKind::IronIngot);
        let (id, table) = if ingots >= 3 {
            ("iron_pickaxe", true)
        } else if craft::count(w, ItemKind::IronBlock) > 0 {
            ("iron_ingot_from_iron_block", false)
        } else {
            return None;
        };
        if !recipe(id).is_some_and(|rec| lays(w, rec, if table { 3 } else { 2 })) {
            return None;
        }
        self.barter_note(
            tick,
            r.note_every,
            "iron pickaxe",
            "barter iron pickaxe".to_owned(),
            format!("{ingots} iron ingots held: {id}, for the gold blocks"),
        );
        self.barter_make(w, tick, id, table)
    }

    /// Row 6: a gold block to ingots (2x2), nine nuggets to an ingot at a table, golden boots at a
    /// table when no safe piece is worn or held and the ingots held cover the boots and
    /// `trades_min` throws; a held table placed first, else one made from planks or logs.
    fn barter_craft(&mut self, w: &World, tick: u64, need: i32) -> Option<Option<Controls>> {
        let g = Gold::held(w);
        let boots = safe_armour(w) || craft::count(w, ItemKind::GoldenBoots) > 0;
        let (id, table) = if g.blocks > 0 && g.ingots < need {
            ("gold_ingot_from_gold_block", false)
        } else if g.nuggets >= nuggets_per_ingot() {
            ("gold_ingot_from_nuggets", true)
        } else if !boots && g.ingots >= need {
            ("golden_boots", true)
        } else {
            return None;
        };
        self.barter_make(w, tick, id, table)
    }

    /// One craft of the barter's: `id` in the 2x2, or at a table near, else a held one placed
    /// first, else one made from planks or logs.
    fn barter_make(
        &mut self,
        w: &World,
        tick: u64,
        id: &'static str,
        table: bool,
    ) -> Option<Option<Controls>> {
        let g = Gold::held(w);
        let rec = recipe(id)?;
        if self.barter_craft_held(w, tick, id) {
            return None;
        }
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
        // Wall 18: by a nether portal no table is put down (its drop goes through when dug), so
        // none is begun there: race 47431643452 lane 0 spent its 6 pickaxe tasks on places that
        // failed `NoRoom` in its arrival portal, and made no pickaxe.
        let feet = w.body.map(|b| path::feet_cell(b.pos));
        if craft::count(w, ItemKind::CraftingTable) > 0
            && feet.is_some_and(|c| crate::place::by_portal(w, c))
        {
            // A few steps off the portal first, to a cell a table can go beside (the gold the bot
            // arrived by stays near), at most `OFF_PORTAL_WALKS` a run.
            if self.barter.off_portal < OFF_PORTAL_WALKS
                && let Some(c) = feet.and_then(|f| off_portal(w, arr(f)))
            {
                let mut walk = Walk::new(cell(c), Goal::Block { pos: cell(c) }, Arrive::Goal, tick);
                if walk.route_now(w, tick) && walk.route == Some(path::Status::Found) {
                    self.barter.off_portal += 1;
                    self.walks += 1;
                    self.note(
                        tick,
                        "barter step off the portal".to_owned(),
                        format!(
                            "to {c:?} for {id}, walk {} of {OFF_PORTAL_WALKS}",
                            self.barter.off_portal
                        ),
                    );
                    self.barter_begin(
                        tick,
                        Task::Explore(walk),
                        "barter step off the portal".to_owned(),
                    );
                    return Some(None);
                }
            }
            self.barter_note(
                tick,
                self.barter_rules().note_every,
                "table by portal",
                "barter table held: by a portal".to_owned(),
                format!("{id} waits: no table put down by a nether portal"),
            );
            return None;
        }
        if craft::count(w, ItemKind::CraftingTable) > 0
            && let Some(p) = crate::place::Place::new(BlockKind::CraftingTable, tick)
        {
            self.barter_row(tick, Row::Craft, || format!("{g:?} held: a table for {id}"));
            self.barter.table_out = true;
            self.barter_begin(
                tick,
                Task::Place(p),
                format!("barter: a table placed for {id}"),
            );
            return Some(None);
        }
        // No table near or held: one made (planks first, from a log when none).
        let make = table_recipe(w)?;
        self.barter_row(tick, Row::Craft, || {
            format!("{g:?} held: {} for {id}", make.id)
        });
        self.barter.progress_at = tick;
        self.barter_begin(
            tick,
            Task::Craft(craft::Craft::new(make, tick)),
            format!("barter craft {} toward a table for {id}", make.id),
        );
        Some(None)
    }

    /// Wall 11: after two failed tasks in a row a craft waits `craft_settle_ticks` for the
    /// inventory to settle, and at `craft_fails_max` none is begun (race 47018092939 lane 1:
    /// the nuggets' crafts began again in the step each failed, `Missing` while the slots
    /// were still landing, and the run ended stuck at 12 failures in a row).
    ///
    /// Wall 27: only crafts' and places' failures count (`crafts_failed_in_row`). Race
    /// 47522600438 lane 1 held 83 nuggets for 1,744 ticks with "6 tasks failed in a row": the
    /// bastion search's failed legs, not one craft, so no ingot was made and the barter ended.
    ///
    /// Wall 31: the failures belong to a place (a table with no room in a corridor): once the
    /// bot stands more than `PICK_RENEW_BLOCKS` from where they were first held, they are
    /// forgotten. Race 47531363636 failed 6 table places `NoRoom` by tick 1,360, and the
    /// guard then held its stone pickaxe to the end, every gold dig held by the reserve.
    fn barter_craft_held(&mut self, w: &World, tick: u64, id: &str) -> bool {
        let r = self.barter_rules();
        let feet = w.body.map(|b| arr(path::feet_cell(b.pos)));
        if self.crafts_failed_in_row < 2 {
            self.barter.craft_failed_at = None;
        } else if let Some(f) = feet {
            match self.barter.craft_failed_at {
                None => self.barter.craft_failed_at = Some(f),
                Some(at) if far_from(at, f, PICK_RENEW_BLOCKS) => {
                    self.note(
                        tick,
                        "barter craft failures forgotten: moved on".to_owned(),
                        format!(
                            "{} crafts or places failed by {at:?}, now at {f:?}, more than {PICK_RENEW_BLOCKS} off",
                            self.crafts_failed_in_row
                        ),
                    );
                    self.crafts_failed_in_row = 0;
                    self.barter.craft_failed_at = None;
                    self.barter.craft_settle = None;
                }
                Some(_) => {}
            }
        }
        let fails = self.crafts_failed_in_row;
        if self.failed_in_row >= r.craft_fails_max && fails < r.craft_fails_max {
            self.barter_note(
                tick,
                r.note_every,
                "craft not held",
                "barter craft let through: other tasks' failures".to_owned(),
                format!(
                    "{} tasks failed in a row, {fails} of them crafts or places; {id} begun",
                    self.failed_in_row
                ),
            );
        }
        if fails < 2 {
            self.barter.craft_settle = None;
            return false;
        }
        if fails >= r.craft_fails_max {
            self.barter.craft_settle = None;
            self.barter_note(
                tick,
                r.note_every,
                "craft fails",
                "barter craft given up: failures in a row".to_owned(),
                format!("{fails} crafts or places failed in a row; {id} not begun"),
            );
            return true;
        }
        let until = *self
            .barter
            .craft_settle
            .get_or_insert(tick + r.craft_settle_ticks);
        if tick < until {
            self.barter_note(
                tick,
                r.note_every,
                "craft settle",
                "barter craft held: settling".to_owned(),
                format!("{fails} crafts or places failed in a row; {id} waits to tick {until}"),
            );
            return true;
        }
        self.barter.craft_settle = None;
        false
    }

    /// The table the barter placed taken along, once (`carry_table`), so the next craft has one:
    /// the boots and every nine nuggets need a table, and the Nether has no wood for another.
    fn barter_table_along(&mut self, w: &World, tick: u64) -> Option<Option<Controls>> {
        if !self.barter.table_out {
            return None;
        }
        if craft::count(w, ItemKind::CraftingTable) > 0 {
            self.barter.table_out = false;
            return None;
        }
        // Wall 15: never dug while its window is open or a click is in flight. Race
        // 47042650138 lane 0 began the dig in the step its pickaxe craft ended, the drop read
        // `Taken`, and the bot held 66 nuggets and no table to the end; the three lanes that dug
        // a step later got the table back.
        if w.window.is_some() || w.click.is_some() {
            let r = self.barter_rules();
            self.barter_note(
                tick,
                r.note_every,
                "table wait",
                "barter table along held: window open".to_owned(),
                format!("window {}, click {}", w.window.is_some(), w.click.is_some()),
            );
            return Some(Some(Controls::default()));
        }
        let task = self.carry_table(w, tick)?;
        self.barter.table_out = false;
        self.note(
            tick,
            "barter table along".to_owned(),
            "the table it placed, for the next craft".to_owned(),
        );
        self.barter_begin(tick, task, "barter: the table taken along".to_owned());
        Some(None)
    }

    /// A gold cell given up (`barter gold dropped`): refused for the rest of the run.
    fn barter_drop_gold(&mut self, tick: u64, s: Source, why: String) -> Controls {
        self.barter.source_refused.push(s.cell);
        self.barter.dig = None;
        self.note(
            tick,
            format!("barter gold dropped at {:?}", s.cell),
            format!("{:?}: {why}", s.kind),
        );
        Controls::default()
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
        // Approaches counted: an ore whose only air face is a sealed pocket (wall 2) is never
        // reached, so after `gold_tries` walks to it the cell is dropped.
        let tries = self.barter.approaches.get(&s.cell).copied().unwrap_or(0);
        if tries >= r.gold_tries {
            return Some(self.barter_drop_gold(tick, s, format!("{tries} walks to it, never dug")));
        }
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
            return Some(self.barter_drop_gold(tick, s, "no route to it".to_owned()));
        }
        *self.barter.approaches.entry(s.cell).or_default() += 1;
        self.walks += 1;
        self.barter_begin(
            tick,
            Task::Explore(walk),
            format!("barter walk to {:?} at {:?}", s.kind, s.cell),
        );
        None
    }

    /// A walk to within `partner_near` of a partner at `at`: a found route whose every move
    /// reverses (`no_way_back`), else why not.
    fn partner_walk(&self, w: &World, tick: u64, range: f64, at: [f64; 3]) -> Result<Walk, String> {
        let to = cell(arr(path::feet_cell(at)));
        let goal = Goal::Near { pos: to, range };
        let mut walk = Walk::new(to, goal, Arrive::Goal, tick);
        if !walk.route_now(w, tick) || walk.route != Some(path::Status::Found) {
            return Err("no whole route".to_owned());
        }
        match no_way_back(&walk) {
            Some((c, fall)) => Err(format!("a drop of {fall} at {c:?}: no climb back")),
            None => Ok(walk),
        }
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
            let toward = Self::calm_piglin(w, body.pos, r.start_near).map(|(_, p)| p);
            // The stand goes up by the partner: one farther is walked to first, a few times (a
            // piglin walks only to gold within 9, so a stand 27 away trades with nobody, wall 8).
            if let Some(p) = toward
                && dist(p, body.pos) > r.partner_near
                && !in_stand(w, feet, r)
                && self.barter.partner_walks < r.partner_walks
            {
                self.barter.partner_walks += 1;
                match self.partner_walk(w, tick, r.partner_near, p) {
                    Ok(walk) => {
                        self.walks += 1;
                        self.note(
                            tick,
                            "barter walk to the partner".to_owned(),
                            format!(
                                "{:.1} off, a walk of {} moves, every one reversible",
                                dist(p, body.pos),
                                walk.waypoints.as_ref().map_or(0, Vec::len)
                            ),
                        );
                        self.barter_begin(
                            tick,
                            Task::Explore(walk),
                            "barter walk to the partner".to_owned(),
                        );
                    }
                    Err(why) => {
                        self.note(tick, "barter walk to the partner refused".to_owned(), why)
                    }
                }
                return Some(Controls::default());
            }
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
                    let why = format!("no stand site within {} of {feet:?}", r.stand_radius);
                    // An `out` end, never an idle to the stall clock (wall 8).
                    return self.barter_end(w, tick, Row::Out, why);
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
        // Wall 26: past the rods in the Nether, with the feet bare, golden boots held go on with
        // no piglin near too: they cost no better pair, and they make the bot barter-ready for
        // the bastion search (race 47522612678 made its boots at 14,920 and never wore them, so
        // the search never armed).
        //
        // Wall 32: never over an open window, a click in flight or a craft running: race
        // 47538893314 lane 0 made the boots at 39,580 by a craft at a table, and this row took
        // every step from the next tick, so the craft never closed its window, `feet_step` waited
        // on that window, and the bot stood 13,000 ticks with the boots in hand.
        if nether
            && worn.is_none()
            && w.window.is_none()
            && w.click.is_none()
            && !matches!(self.task, Task::Craft(_))
            && w.stage_reached >= Some(world::stage::Stage::Rods7)
            && craft::count(w, ItemKind::GoldenBoots) > 0
        {
            self.barter_row(tick, Row::Boots, || {
                "past the rods, the feet bare: golden boots on".to_owned()
            });
            self.barter_note(
                tick,
                r.note_every,
                "boots bare feet",
                "barter boots on: bare feet past the rods".to_owned(),
                "golden boots held, no boots worn".to_owned(),
            );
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
