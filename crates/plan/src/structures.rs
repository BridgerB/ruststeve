//! Structures (issue 84, brain/ruststeve/design/structures.md): a village, a ruined portal, a
//! shipwreck or a desert temple read from the markers memory has seen exposed
//! (`memory::structures`), what its chests are expected to hold (the jar's loot tables,
//! `config/structures.toml`), and the detour to it, taken only when that loot is worth more
//! ticks to the stages ahead than the walk there and back costs. Every reading and every
//! decision, taken or refused, writes a ledger note with its numbers.
//!
//! Traps: a pressure plate or a tripwire is never a cell a route enters (`trap`, read by
//! `path::classify`); a desert temple's detour is refused until its hidden room can be reached
//! without the drop onto its plate.
//!
//! **No X-ray.** Only markers memory holds (each seen with an exposed face) and chests memory
//! holds are read; nothing here looks at chunk data.

use std::collections::{BTreeMap, BTreeSet};

use data::{BlockKind, ItemKind};
use memory::structures::Marker;
use world::World;
use world::stage::Stage;

use crate::path::Cell;
use crate::stash::Fetch;
use crate::walk::Walk;
use crate::{Plan, Task};

/// The rules, compiled in (commit-pinned; an edit needs a rebuild).
pub const STRUCTURES_TOML: &str = include_str!("../../../config/structures.toml");

/// Whether a block is a trap a route never enters nor lands on: any pressure plate (a desert
/// temple's stone plate sits over 9 TNT, `DesertPyramidPiece`) and tripwire (a jungle
/// temple's arrows).
pub fn trap(kind: BlockKind) -> bool {
    kind == BlockKind::Tripwire
        || data::generated::tags::block_tag("pressure_plates").is_some_and(|t| t.contains(&kind))
}

/// The structures the planner reads. A closed set: each has its row in structures.toml.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum StructureKind {
    RuinedPortal,
    Village,
    Shipwreck,
    DesertTemple,
    Bastion,
}

impl StructureKind {
    pub fn name(self) -> &'static str {
        match self {
            StructureKind::RuinedPortal => "ruined portal",
            StructureKind::Village => "village",
            StructureKind::Shipwreck => "shipwreck",
            StructureKind::DesertTemple => "desert temple",
            StructureKind::Bastion => "bastion",
        }
    }
}

#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
pub struct Detour {
    pub every_ticks: u64,
    pub look_columns: i32,
    pub ticks_per_block: f64,
    pub legs: f64,
    pub open_ticks: f64,
    pub arrive_range: f64,
    pub bar: f64,
    pub walks: u32,
    pub note_from: f64,
    pub nearer: f64,
    pub overrun: f64,
    /// The paired arm's switch (issue 84's judge, LOOP section 2.5): `false` takes no detour and
    /// completes no ruin; structures are still seen and noted, so both arms read the same.
    #[serde(default = "on")]
    pub enabled: bool,
    /// Ticks a block of height between the feet and the structure costs, over a level block's:
    /// a trip there and back climbs it once (structures wall 15).
    #[serde(default)]
    pub ticks_per_rise: f64,
}

const fn on() -> bool {
    true
}

#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
pub struct StructureRule {
    pub kind: StructureKind,
    pub dimension: String,
    pub radius: i32,
    pub markers: Vec<(String, f64)>,
    pub band: (i32, i32),
    pub tables: Vec<(String, f64)>,
    /// A table counted only once its marker is seen in the structure: [table, marker] (wall 13:
    /// a village's weaponsmith chest stands by its grindstone; with none seen it is not there).
    #[serde(default)]
    pub table_needs: Vec<(String, String)>,
    #[serde(default)]
    pub refuse: Option<String>,
    /// Issue 82 wall 21: `refuse` lifts for a barter-ready bot (`Want::barter`): a bastion's
    /// piglins are neutral to a bot in gold, and its chests hold the barter's gold and the iron
    /// of the pickaxe its gold blocks need.
    #[serde(default)]
    pub barter: bool,
    /// Markers join within `radius` of any marker's span, not only of the first: a village is
    /// one structure however far its houses spread (wall 8).
    #[serde(default)]
    pub chain: bool,
    /// Stops of the survey once a trip has arrived: walks to the structure's own markers seen,
    /// the rarest kind first, so chests inside its rooms come into sight (wall 9). 0: none.
    #[serde(default)]
    pub survey: u32,
    /// Markers the survey visits before any other, in this order: a village's iron is in its
    /// smiths' chests, beside their job blocks (wall 11). Empty: the rarest kind first.
    #[serde(default)]
    pub survey_first: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
pub struct Trap {
    pub plate: (i32, i32, i32),
    pub tnt: [(i32, i32, i32); 2],
    pub shaft: [(i32, i32, i32); 2],
    pub chests: Vec<(i32, i32, i32)>,
}

#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
pub struct Worth {
    pub item: String,
    pub want: i64,
    pub until: String,
    pub ticks: f64,
    /// Counted only for a barter-ready bot (`Want::barter`, issue 82 wall 21).
    #[serde(default)]
    pub barter: bool,
}

#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
pub struct Food {
    pub want: i64,
    pub until: String,
    /// Food counts from this stage on (the ready stocking), or sooner only while hungry.
    pub from: String,
    /// Hungry: the server's food under this.
    pub hungry_below: i32,
    pub ticks_per_point: f64,
    pub items: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
pub struct CountsAs {
    pub item: String,
    #[serde(rename = "as")]
    pub counts: Vec<(String, i64)>,
    /// Items of this kind that make the counts once: nine iron nuggets craft one ingot
    /// (`iron_ingot_from_nuggets`). Held items count in whole sets only.
    #[serde(default = "one")]
    pub per: i64,
}

fn one() -> i64 {
    1
}

#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
pub struct Table {
    pub name: String,
    pub items: Vec<(String, f64)>,
}

/// config/structures.toml.
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
pub struct Rules {
    pub detour: Detour,
    pub structure: Vec<StructureRule>,
    pub trap: Trap,
    pub worth: Vec<Worth>,
    pub food: Food,
    pub counts_as: Vec<CountsAs>,
    pub table: Vec<Table>,
    pub portal: PortalRules,
}

/// `[portal]`: a ruined portal completed in place.
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
pub struct PortalRules {
    pub min_frame: usize,
    pub cell_ticks: f64,
    pub ticks_per_block: f64,
    pub lava_radius: f64,
    pub max_anchors: usize,
}

/// The rules from the compiled-in file.
pub fn rules() -> Result<Rules, String> {
    toml::from_str(STRUCTURES_TOML).map_err(|e| format!("config/structures.toml: {e}"))
}

fn item(name: &str) -> Option<ItemKind> {
    ItemKind::from_name(name)
}

/// Whether a marker kind answers a rule's marker name (`#tag` or a block name).
fn names(name: &str, kind: BlockKind) -> bool {
    match name.strip_prefix('#') {
        Some(tag) => data::generated::tags::block_tag(tag).is_some_and(|t| t.contains(&kind)),
        None => BlockKind::from_name(name) == Some(kind),
    }
}

/// A structure as read from its markers: its kind, its first marker (`anchor`, the oldest seen:
/// the structure's name in the ledger), the markers' centre, each marker name's count and the
/// confidence they give.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Seen {
    pub kind: StructureKind,
    pub anchor: Cell,
    pub centre: Cell,
    pub counts: BTreeMap<String, usize>,
    pub confidence: f64,
    pub first_tick: u64,
    /// The markers' least and greatest x and z.
    #[serde(default)]
    pub span: Span,
}

/// A structure's markers' extent: least x and z, greatest x and z.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Span {
    pub lo: (i32, i32),
    pub hi: (i32, i32),
}

impl Span {
    fn at(c: Cell) -> Self {
        Self {
            lo: (c.0, c.2),
            hi: (c.0, c.2),
        }
    }

    fn join(&mut self, o: Span) {
        self.lo = (self.lo.0.min(o.lo.0), self.lo.1.min(o.lo.1));
        self.hi = (self.hi.0.max(o.hi.0), self.hi.1.max(o.hi.1));
    }

    /// Blocks on the plane between two spans, 0 when they overlap.
    fn gap(&self, o: &Span) -> f64 {
        let one = |al: i32, ah: i32, bl: i32, bh: i32| f64::from((bl - ah).max(al - bh).max(0));
        one(self.lo.0, self.hi.0, o.lo.0, o.hi.0).hypot(one(self.lo.1, self.hi.1, o.lo.1, o.hi.1))
    }

    fn off(&self, c: Cell) -> f64 {
        self.gap(&Span::at(c))
    }
}

/// Blocks outside a structure's markers' span a place, or a chest, still counts as its own: a
/// house's wall and room past the path that marks it (an estimate; villages' houses are 7 to 13
/// blocks across).
const OWN_MARGIN: f64 = 16.0;

fn flat(a: Cell, b: Cell) -> f64 {
    let (dx, dz) = (f64::from(a.0 - b.0), f64::from(a.2 - b.2));
    (dx * dx + dz * dz).sqrt()
}

/// The structures of one dimension read from markers: for each rule, the markers it names in
/// its band, oldest first, each joined to the first structure of that kind whose anchor is
/// within `radius` (horizontal), else the anchor of a new one. Deterministic: the markers come
/// in memory's order and are sorted by tick, then cell.
pub fn read(rules: &Rules, dimension: &str, markers: &[Marker]) -> Vec<Seen> {
    let mut sorted: Vec<&Marker> = markers.iter().collect();
    sorted.sort_by_key(|m| (m.first_tick, m.pos));
    let mut all: Vec<(Seen, Vec<(String, Cell)>)> = Vec::new();
    for rule in rules.structure.iter().filter(|r| r.dimension == dimension) {
        let mut out: Vec<(Seen, Vec<(String, Cell)>)> = Vec::new();
        for m in &sorted {
            if m.pos.1 < rule.band.0 || m.pos.1 > rule.band.1 {
                continue;
            }
            let Some((name, _)) = rule.markers.iter().find(|(n, _)| names(n, m.kind)) else {
                continue;
            };
            let found = out.iter_mut().find(|(s, _)| {
                if rule.chain {
                    s.span.off(m.pos) <= f64::from(rule.radius)
                } else {
                    flat(s.anchor, m.pos) <= f64::from(rule.radius)
                }
            });
            match found {
                Some((s, cells)) => {
                    s.span.join(Span::at(m.pos));
                    cells.push((name.clone(), m.pos));
                }
                None => out.push((
                    Seen {
                        kind: rule.kind,
                        anchor: m.pos,
                        centre: m.pos,
                        counts: BTreeMap::new(),
                        confidence: 0.0,
                        first_tick: m.first_tick,
                        span: Span::at(m.pos),
                    },
                    vec![(name.clone(), m.pos)],
                )),
            }
        }
        // Two chains that grew to meet are one (a bridge of markers came last).
        if rule.chain {
            let mut i = 0;
            while i < out.len() {
                let near = (i + 1..out.len())
                    .find(|j| out[i].0.span.gap(&out[*j].0.span) <= f64::from(rule.radius));
                if let Some(j) = near {
                    let (s, cells) = out.remove(j);
                    out[i].0.span.join(s.span);
                    out[i].1.extend(cells);
                } else {
                    i += 1;
                }
            }
        }
        all.append(&mut out);
    }
    let mut seen: Vec<Seen> = all
        .into_iter()
        .map(|(mut s, cells)| {
            for (name, _) in &cells {
                *s.counts.entry(name.clone()).or_insert(0) += 1;
            }
            let n = cells.len().max(1) as i64;
            let sum = cells.iter().fold((0i64, 0i64, 0i64), |a, (_, c)| {
                (
                    a.0 + i64::from(c.0),
                    a.1 + i64::from(c.1),
                    a.2 + i64::from(c.2),
                )
            });
            let mean = |v: i64| i32::try_from(v.div_euclid(n)).unwrap_or(0);
            s.centre = (mean(sum.0), mean(sum.1), mean(sum.2));
            let rule = rules.structure.iter().find(|r| r.kind == s.kind);
            let miss: f64 = s
                .counts
                .keys()
                .filter_map(|name| {
                    rule.and_then(|r| r.markers.iter().find(|(n, _)| n == name))
                        .map(|(_, w)| 1.0 - w.clamp(0.0, 1.0))
                })
                .product();
            s.confidence = 1.0 - miss;
            s
        })
        .collect();
    // Planks in a village's pond or well are its own, never a wreck (wall 8: two "shipwrecks" at
    // y 62 in seed 100's village).
    let villages: Vec<Span> = seen
        .iter()
        .filter(|s| s.kind == StructureKind::Village && s.confidence >= rules.detour.bar)
        .map(|s| s.span)
        .collect();
    seen.retain(|s| {
        s.kind != StructureKind::Shipwreck || villages.iter().all(|v| v.gap(&s.span) > OWN_MARGIN)
    });
    seen
}

/// Whether a kept place (a kind and a cell) is this structure: its cell within the structure's
/// own margin of its span. A structure's first marker changes as the columns in view do, so a
/// place is never known by its anchor alone (wall 8).
fn same_place(s: &Seen, kind: StructureKind, at: Cell) -> bool {
    s.kind == kind && s.span.off(at) <= OWN_MARGIN
}

/// What the run still wants and holds, for the worth of a structure's loot.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Want {
    /// Each base item's count held, with what stands for it (`counts_as`).
    pub held: BTreeMap<ItemKind, i64>,
    /// Hunger points of safe food held (`world::stage::safe_food`).
    pub food: i64,
    /// The stage reached, if any.
    pub reached: Option<Stage>,
    /// The server's food under the food rule's `hungry_below` (director, Dec 4: a detour for
    /// food only when short of it).
    pub hungry: bool,
    /// Issue 82 wall 21: ready to barter at a bastion, a piglin-safe piece worn with the race's
    /// rods reached (the pearls stage's own gold).
    pub barter: bool,
}

impl Want {
    pub fn of(rules: &Rules, w: &World) -> Self {
        let mut held: BTreeMap<ItemKind, i64> = BTreeMap::new();
        for row in &rules.worth {
            if let Some(k) = item(&row.item) {
                *held.entry(k).or_insert(0) += w.inventory.count(k);
            }
        }
        for row in &rules.counts_as {
            let Some(k) = item(&row.item) else {
                continue;
            };
            let n = w.inventory.count(k);
            for (base, per) in &row.counts {
                if let Some(b) = item(base) {
                    *held.entry(b).or_insert(0) += n / row.per.max(1) * per;
                }
            }
        }
        Self {
            held,
            food: world::stage::safe_food(w),
            reached: w.stage_reached,
            hungry: w.player.food.is_some_and(|f| f < rules.food.hungry_below),
            barter: crate::barter::safe_armour(w) && w.stage_reached >= Some(Stage::Rods7),
        }
    }
}

/// A structure's expected loot against what the run wants: its worth in ticks (confidence
/// times the sum, over the items the stages ahead are short of, of the expected count capped at
/// the shortfall times each item's worth) and the kinds to take from its chests.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Value {
    pub ticks: f64,
    pub take: Vec<(ItemKind, i32)>,
    /// Each item's share of the worth, for the ledger: name and ticks.
    pub parts: Vec<(String, f64)>,
}

fn before(reached: Option<Stage>, until: &str) -> bool {
    match Stage::from_name(until) {
        Some(u) => reached.is_none_or(|r| r < u),
        None => false,
    }
}

/// The worth of one structure's expected loot.
pub fn value(rules: &Rules, s: &Seen, want: &Want) -> Value {
    let Some(rule) = rules.structure.iter().find(|r| r.kind == s.kind) else {
        return Value::default();
    };
    // Expected count of each item over the structure's chests.
    let mut expected: BTreeMap<String, f64> = BTreeMap::new();
    for (table, chests) in &rule.tables {
        let Some(t) = rules.table.iter().find(|t| &t.name == table) else {
            continue;
        };
        let unseen = rule
            .table_needs
            .iter()
            .any(|(n, m)| n == table && s.counts.get(m).copied().unwrap_or(0) == 0);
        if unseen {
            continue;
        }
        for (name, n) in &t.items {
            *expected.entry(name.clone()).or_insert(0.0) += n * chests;
        }
    }
    // Each base item's expected count, with what stands for it, and which loot items feed it.
    let mut base: BTreeMap<String, (f64, BTreeSet<String>)> = BTreeMap::new();
    for (name, n) in &expected {
        if rules.worth.iter().any(|w| &w.item == name) {
            let e = base.entry(name.clone()).or_default();
            e.0 += n;
            e.1.insert(name.clone());
        }
        if let Some(row) = rules.counts_as.iter().find(|c| &c.item == name) {
            for (b, per) in &row.counts {
                let e = base.entry(b.clone()).or_default();
                e.0 += n * *per as f64 / row.per.max(1) as f64;
                e.1.insert(name.clone());
            }
        }
    }
    let mut out = Value::default();
    let mut take: BTreeSet<String> = BTreeSet::new();
    for row in &rules.worth {
        let Some((n, from)) = base.get(&row.item) else {
            continue;
        };
        if row.ticks <= 0.0 || !before(want.reached, &row.until) || (row.barter && !want.barter) {
            continue;
        }
        let held = item(&row.item)
            .and_then(|k| want.held.get(&k).copied())
            .unwrap_or(0);
        let short = (row.want - held).max(0) as f64;
        let useful = n.min(short);
        if useful <= 0.0 {
            continue;
        }
        let t = useful * row.ticks * s.confidence;
        out.ticks += t;
        out.parts.push((row.item.clone(), t));
        take.extend(from.iter().cloned());
    }
    // Food is short only while hungry or once the ready stocking has begun (`from`): before
    // it, the plan eats and hunts only when hungry (structures wall 13: seed 100's village was
    // taken at spawn for its bread, on a full stomach, and the iron kit came later).
    let stocking = !before(want.reached, &rules.food.from);
    if before(want.reached, &rules.food.until) && (stocking || want.hungry) {
        let short = (rules.food.want - want.food).max(0) as f64;
        let mut points = 0.0;
        for name in &rules.food.items {
            let (Some(n), Some(k)) = (expected.get(name), item(name)) else {
                continue;
            };
            let Some(f) = data::generated::item_props::food_of(k) else {
                continue;
            };
            points += n * f64::from(f.nutrition);
            take.insert(name.clone());
        }
        let useful = points.min(short);
        if useful > 0.0 {
            let t = useful * rules.food.ticks_per_point * s.confidence;
            out.ticks += t;
            out.parts.push(("food".to_owned(), t));
        } else {
            for name in &rules.food.items {
                take.remove(name);
            }
        }
    }
    // A chest gives what it holds: every useful kind is taken, a stack at most.
    out.take = take
        .iter()
        .filter_map(|n| item(n))
        .map(|k| (k, 64))
        .collect();
    out
}

/// The detour's cost in ticks: the walk there and back from the feet, the climb between their
/// heights (once: up one way, down the other), each chest's opening, and
/// the survey's stops once arrived (each a walk of twice `SURVEY_COVER`, an estimate). The trip's
/// overrun cap is a multiple of it, so the survey has its own budget.
pub fn cost(rules: &Rules, s: &Seen, feet: Cell) -> f64 {
    let rule = rules.structure.iter().find(|r| r.kind == s.kind);
    let chests: f64 = rule.map_or(0.0, |r| r.tables.iter().map(|(_, n)| n).sum());
    let stops = f64::from(rule.map_or(0, |r| r.survey));
    let d = &rules.detour;
    let rise = f64::from((s.centre.1 - feet.1).abs());
    flat(feet, s.centre) * d.ticks_per_block * d.legs
        + rise * d.ticks_per_rise
        + chests.ceil() * d.open_ticks
        + stops * 2.0 * SURVEY_COVER * d.ticks_per_block
}

/// What the detour rule says of one structure.
#[derive(Clone, Debug, PartialEq)]
pub enum Decision {
    /// Worth more than its walk.
    Take { value: Value, cost: f64 },
    /// Worth less than (or as much as) its walk.
    Refuse { value: Value, cost: f64 },
    /// Never taken: its rule's reason.
    Barred(String),
}

/// The detour rule for one structure: refused by its rule's reason, else taken when its loot's
/// worth is more than its cost.
pub fn decide(rules: &Rules, s: &Seen, feet: Cell, want: &Want) -> Decision {
    if let Some(why) = rules
        .structure
        .iter()
        .find(|r| r.kind == s.kind)
        .filter(|r| !(r.barter && want.barter))
        .and_then(|r| r.refuse.clone())
    {
        return Decision::Barred(why);
    }
    let value = value(rules, s, want);
    let cost = cost(rules, s, feet);
    if value.ticks > cost && !value.take.is_empty() {
        Decision::Take { value, cost }
    } else {
        Decision::Refuse { value, cost }
    }
}

/// The cells of a desert temple's trap from its blue terracotta (structures.toml's `[trap]`):
/// the plate, the TNT and the room's air over the plate.
pub fn trap_cells(rules: &Rules, blue: Cell) -> (Cell, Vec<Cell>, Vec<Cell>) {
    let at = |(dx, dy, dz): (i32, i32, i32)| (blue.0 + dx, blue.1 + dy, blue.2 + dz);
    let boxed = |[a, b]: [(i32, i32, i32); 2]| {
        let mut v = Vec::new();
        for x in a.0..=b.0 {
            for y in a.1..=b.1 {
                for z in a.2..=b.2 {
                    v.push(at((x, y, z)));
                }
            }
        }
        v
    };
    let t = &rules.trap;
    (at(t.plate), boxed(t.tnt), boxed(t.shaft))
}

/// The cells a dig never opens at a desert temple seen (docs/problems/structures.md wall 5): the
/// 3 by 3 of the floor over its hidden room, the room's air down to the plate, and the TNT. A dig
/// of the floor's centre drops the digger 11 blocks onto the plate. Known only from a temple read
/// from markers seen (its blue terracotta), never from the room itself.
pub fn trap_zone(rules: &Rules, w: &World, near: Cell) -> Vec<Cell> {
    let Some(dim) = w.dimension.as_ref().map(|d| d.name.clone()) else {
        return Vec::new();
    };
    let markers = w.memory.markers_near(&dim, near.0 >> 4, near.2 >> 4, 2);
    if !markers.iter().any(|m| m.kind == BlockKind::BlueTerracotta) {
        return Vec::new();
    }
    let temples: Vec<Seen> = read(rules, &dim, &markers)
        .into_iter()
        .filter(|s| s.kind == StructureKind::DesertTemple && s.confidence >= rules.detour.bar)
        .collect();
    let mut out = Vec::new();
    for m in markers
        .iter()
        .filter(|m| m.kind == BlockKind::BlueTerracotta)
    {
        let rule_radius = rules
            .structure
            .iter()
            .find(|r| r.kind == StructureKind::DesertTemple)
            .map_or(16, |r| r.radius);
        if !temples
            .iter()
            .any(|t| flat(t.anchor, m.pos) <= f64::from(rule_radius))
        {
            continue;
        }
        let (_, tnt, shaft) = trap_cells(rules, m.pos);
        out.extend(tnt);
        out.extend(shaft);
        for dx in -1..=1 {
            for dz in -1..=1 {
                out.push((m.pos.0 + dx, m.pos.1, m.pos.2 + dz));
            }
        }
    }
    out
}

/// Why opening `cells` is refused at a desert temple's trap, if it is.
pub fn trap_refusal(w: &World, cells: &[Cell]) -> Option<String> {
    let first = *cells.first()?;
    // The cheap question first (a stair's refusal asks this for every cell it opens): no blue
    // terracotta on record near, no temple, and the rules are never read.
    let dim = w.dimension.as_ref()?.name.as_str();
    if !w
        .memory
        .markers_near(dim, first.0 >> 4, first.2 >> 4, 2)
        .iter()
        .any(|m| m.kind == BlockKind::BlueTerracotta)
    {
        return None;
    }
    let rules = rules().ok()?;
    let zone = trap_zone(&rules, w, first);
    cells
        .iter()
        .find(|c| zone.contains(c))
        .map(|c| format!("a desert temple's trap at {}", fmt_cell(*c)))
}

/// A detour in hand: the structure, its centre, the chests fetched from, the walks made, what
/// it takes, and the tick it began.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Trip {
    pub kind: StructureKind,
    pub anchor: Cell,
    pub centre: Cell,
    pub radius: i32,
    pub take: Vec<(ItemKind, i32)>,
    pub chests: BTreeSet<Cell>,
    pub walks: u32,
    pub began: u64,
    /// What was held of each kind taken when the trip began: the ledger's "got".
    pub held_before: BTreeMap<ItemKind, i64>,
    /// The trip waited under danger (said once).
    #[serde(default)]
    pub paused: bool,
    /// Walks that ended no nearer and searches that found no way: the trip ends at the rule's
    /// `walks` of them (the progress invariant).
    #[serde(default)]
    pub strikes: u32,
    /// The nearest the feet have been to the centre when a walk began, flat.
    #[serde(default)]
    pub best: Option<f64>,
    /// No search for a way before this tick (a search found none).
    #[serde(default)]
    pub retry_at: u64,
    /// A walk began and its end has not been judged yet.
    #[serde(default)]
    pub walked: bool,
    /// The detour's cost in ticks when it was taken: the trip ends past `overrun` times it.
    #[serde(default)]
    pub cost: f64,
    /// The structure's markers' span when it was taken (a trip read from an older snapshot has
    /// none: its radius alone).
    #[serde(default)]
    pub span: Option<Span>,
    /// The trip reached the centre once: from then on it surveys, and never walks back to it.
    #[serde(default)]
    pub arrived: bool,
    /// The survey's stops so far (markers walked to, or tried with no way).
    #[serde(default)]
    pub stops: Vec<Cell>,
}

/// The planner's structure state (a `Plan` field).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct StructuresState {
    /// Structures noted as seen, by kind and anchor, with the confidence last noted.
    pub noted: BTreeMap<(StructureKind, Cell), f64>,
    /// Detours weighed, by kind and anchor: the stage reached when weighed (weighed again once
    /// the run passes another stage, as what it wants changes).
    pub weighed: BTreeMap<(StructureKind, Cell), Option<Stage>>,
    /// Structures a detour went to: never again.
    pub visited: BTreeSet<(StructureKind, Cell)>,
    /// Chests a trip has gone to: never again, opened or not, save once after each leg of a dug
    /// way (`dug`).
    #[serde(default)]
    pub tried: BTreeSet<Cell>,
    /// Chests no walk reached, by the legs of a dug way begun toward each (at most
    /// `DIG_WAY_TRIES`).
    #[serde(default)]
    pub dug: BTreeMap<Cell, u32>,
    /// Chests under a sunk deck, by the holes begun in the deck over them (wall 12, at most
    /// `DECK_TRIES`).
    #[serde(default)]
    pub holed: BTreeMap<Cell, u32>,
    /// The deck block being opened and the chest under it: its dig and the fetch after it are
    /// in water on purpose (`in_deck_work`).
    #[serde(default)]
    pub deck: Option<(Cell, Cell)>,
    /// A water trap has waited for this deck's work (noted once a deck).
    #[serde(default)]
    pub deck_waited: bool,
    /// The detour in hand.
    pub trip: Option<Trip>,
    /// The tick of the last look at the markers.
    pub looked: u64,
    /// The rules could not be read: said once.
    pub unread: bool,
    /// Marker faces left to the look round when last said (`Memory::markers_deferred`): said
    /// again each time the count doubles.
    #[serde(default)]
    pub deferred_said: u64,
    /// `Want::barter` at the last look (issue 82 wall 21).
    #[serde(default)]
    pub barter_ready: bool,
    /// The rules, read once (not kept in a snapshot: read again after a resume).
    #[serde(skip)]
    pub rules: Option<std::sync::Arc<Rules>>,
}

/// A survey stop sees the rooms within this many blocks of it (flat): no other stop is made
/// that near it, nor that near the feet. An estimate: a village house is 7 to 13 blocks across
/// (`OWN_MARGIN`'s note), so a stop covers the house it is in and its door's neighbours.
const SURVEY_COVER: f64 = 8.0;
/// A survey walk ends this near its marker (flat): inside the room of a bed or a job site, whose
/// block itself is no place to stand.
const SURVEY_RANGE: f64 = 2.5;

/// The legs of a dug way toward one structure chest no walk reached: the travel tunnel ends each
/// leg nearer or within reach (`Plan::tunnel_toward`); three bound a chest 40 blocks up a peak
/// (an estimate; the "dig a way" notes count the legs taken).
pub const DIG_WAY_TRIES: u32 = 3;
/// Tries at a sunk deck over one chest: the walk to the deck, its dig, and one more dig (smoke
/// 47151088280: the walk took the first of two and a cut dig the second); the notes count them.
pub const DECK_TRIES: u32 = 3;
/// A body floating in a water cell has its eyes about this far over the cell's floor (the
/// player floats with its eyes at the surface: the cell's top, 1.0, plus a margin under
/// `physics::EYE_HEIGHT` for the bob; an estimate the fetch's own reach check confirms).
const FLOAT_EYE: f64 = 1.4;
/// The deck blocks a hand opens quickly: a wreck's wood (the shipwreck templates are planks,
/// slabs, stairs, fences, trapdoors and logs).
const DECK_TAGS: [&str; 6] = [
    "planks",
    "wooden_slabs",
    "wooden_stairs",
    "wooden_fences",
    "wooden_trapdoors",
    "logs",
];

impl StructuresState {
    /// Wall 12: the deck's dig or the fetch from the chest under it, which stand in water on
    /// purpose (smoke 47151088280: every deck dig was cut within 40 ticks, "trapped in water;
    /// cut dig", and the hole never opened). Only a water trap waits for them.
    pub fn in_deck_work(&self, task: &Task) -> bool {
        // Wall 12a: a fetch diving to its chest (or stepping into the water for it) is in the
        // water on purpose too; its own air check brings it up.
        if matches!(task, Task::Fetch(f) if f.0.dive.is_some() || f.0.plunge.is_some()) {
            return true;
        }
        let Some((deck, chest)) = self.deck else {
            return false;
        };
        if let Task::Dig(d) = task {
            return d.target == deck;
        }
        matches!(task, Task::Fetch(f) if f.0.chest == chest)
    }
}

/// Wall 12: a wreck's chest under its sunk deck. A water cell `W` at or over the chest's column
/// or beside it, with a wooden deck block `D` on it and air over `D` (the deck's top face
/// seen), from which a body floating at `W` would reach the chest once `D` is gone: `(W, D)`,
/// the nearest to the chest first. None when no such cell is known.
pub fn deck_over(w: &World, chest: Cell) -> Option<(Cell, Cell)> {
    let at = |c: Cell| w.block_at(world::BlockPos::new(c.0, c.1, c.2));
    let wood = |c: Cell| {
        at(c).is_some_and(|k| {
            DECK_TAGS
                .iter()
                .any(|t| data::generated::tags::block_tag(t).is_some_and(|s| s.contains(&k)))
        })
    };
    let centre = [
        f64::from(chest.0) + 0.5,
        f64::from(chest.1) + 0.5,
        f64::from(chest.2) + 0.5,
    ];
    let dist = |eye: [f64; 3]| {
        (0..3)
            .map(|i| (eye[i] - centre[i]).powi(2))
            .sum::<f64>()
            .sqrt()
    };
    let mut best: Option<(f64, Cell, Cell)> = None;
    // Wall 12a: the deck may lie deeper over the chest than a floating body reaches (wreck-
    // treasure's supply chest, 5 blocks under its deck): a dive down the hole's column reaches it,
    // so a deck up to `MAX_DIVE_DEPTH` over the chest counts when a cell of its column does.
    for dy in 0..=crate::stash::MAX_DIVE_DEPTH {
        for dx in -1..=1 {
            for dz in -1..=1 {
                let wc = (chest.0 + dx, chest.1 + dy, chest.2 + dz);
                if wc == chest || at(wc) != Some(BlockKind::Water) {
                    continue;
                }
                let d = (wc.0, wc.1 + 1, wc.2);
                if !wood(d) || at((d.0, d.1 + 1, d.2)) != Some(BlockKind::Air) {
                    continue;
                }
                let x = f64::from(wc.0) + 0.5;
                let z = f64::from(wc.2) + 0.5;
                let float = dist([x, f64::from(wc.1) + FLOAT_EYE, z]);
                // The column's cells under `wc`, water all the way, a body's height of water
                // at each: the nearest a diving body's eyes come to the chest.
                let mut dive = f64::INFINITY;
                let mut y = wc.1 - 1;
                while y >= chest.1 - 1
                    && at((wc.0, y, wc.2)) == Some(BlockKind::Water)
                    && at((wc.0, y + 1, wc.2)) == Some(BlockKind::Water)
                {
                    dive = dive.min(dist([x, f64::from(y) + physics::EYE_HEIGHT, z]));
                    y -= 1;
                }
                let r = if float <= crate::walk::REACH {
                    float
                } else if dive <= crate::walk::REACH - crate::stash::DIVE_REACH_MARGIN {
                    // A dive is dearer than a float: ranked after every floating cell.
                    crate::walk::REACH + dive
                } else {
                    continue;
                };
                if best.is_none_or(|(b, ..)| r < b) {
                    best = Some((r, wc, d));
                }
            }
        }
    }
    best.map(|(_, wc, d)| (wc, d))
}
/// Pickaxe uses kept to dig a way to a chest: `home::WOOD_TUNNEL_USES`'s 10, the same short
/// dig through a wall or a slope.
pub const DIG_WAY_USES: i32 = crate::home::WOOD_TUNNEL_USES;

fn feet(w: &World) -> Option<Cell> {
    w.body.map(|b| crate::path::feet_cell(b.pos))
}

fn fmt_cell(c: Cell) -> String {
    format!("({}, {}, {})", c.0, c.1, c.2)
}

fn fmt_take(take: &[(ItemKind, i32)]) -> String {
    take.iter()
        .map(|(k, _)| k.name().unwrap_or("?"))
        .collect::<Vec<_>>()
        .join(", ")
}

impl Plan {
    /// The one call site, as the planner chooses an idle task (after the stash gate): notes
    /// every structure first seen, weighs a detour to each seen well enough, and runs the
    /// detour in hand. A chest task or an `Enter` already chosen is left alone, and nothing is
    /// begun under danger.
    pub fn structures_gate(&mut self, w: &World, chosen: Task, tick: u64) -> Task {
        // The chosen task's reason, the tick's last note before the gate's: written again when
        // the task goes ahead after the gate noted something, so the task ledger's reason stays
        // its own (`track` takes the tick's last note; the stash gate's rule). Judge race
        // 46226835620 read "start #69 walk-to-log: structure seen: ...".
        let (before, reason) = (self.event_count, self.events.last().cloned());
        let kept = chosen.clone();
        let out = self.structures_choice(w, chosen, tick);
        if self.event_count > before
            && out == kept
            && !matches!(out, Task::Idle)
            && let Some(e) = reason.filter(|e| e.tick == tick)
        {
            self.note(tick, e.what, e.why);
        }
        out
    }

    /// The gate's own choice: the chosen task, a dig refused, or the detour's next task.
    fn structures_choice(&mut self, w: &World, chosen: Task, tick: u64) -> Task {
        if matches!(
            chosen,
            Task::Stash(_) | Task::Fetch(_) | Task::Enter(_) | Task::Defend(_)
        ) {
            return chosen;
        }
        // A dig chosen over a desert temple's hidden room is refused (wall 5): the drop onto its
        // plate sets off its TNT.
        if let Task::Dig(d) = &chosen
            && let Some(why) = trap_refusal(w, &[d.target])
        {
            let target = d.target;
            self.refuse(target, tick);
            self.note(
                tick,
                format!("dig refused at {}", fmt_cell(target)),
                format!("{why}: the floor drops onto the plate"),
            );
            return Task::Idle;
        }
        let loaded = match self.structures.rules.clone() {
            Some(r) => Ok(r),
            None => rules().map(std::sync::Arc::new),
        };
        let rules = match loaded {
            Ok(r) => {
                self.structures.rules = Some(std::sync::Arc::clone(&r));
                r
            }
            Err(e) => {
                if !self.structures.unread {
                    self.structures.unread = true;
                    self.note(
                        tick,
                        "structures: the rules could not be read".to_owned(),
                        e,
                    );
                }
                return chosen;
            }
        };
        if let Some(t) = self.structure_trip(w, &rules, tick) {
            return t;
        }
        if tick < self.structures.looked + rules.detour.every_ticks {
            return chosen;
        }
        self.structures.looked = tick;
        // The world's marker faces left to the look round so the load's rays go to the ores
        // (`memory::structures::MARKER_RAYS_LEFT`): said at the first, then at each doubling.
        let deferred = w.memory.markers_deferred();
        if deferred > 0 && deferred >= self.structures.deferred_said.saturating_mul(2).max(1) {
            self.structures.deferred_said = deferred;
            self.note(
                tick,
                format!("structure markers left to the look round: {deferred}"),
                "a column's load spent half its rays: the ores were judged first".to_owned(),
            );
        }
        let (Some(dim), Some(at)) = (w.dimension.as_ref().map(|d| d.name.clone()), feet(w)) else {
            return chosen;
        };
        let r = rules.detour.look_columns;
        let markers = w.memory.markers_near(&dim, at.0 >> 4, at.2 >> 4, r);
        let seen = read(&rules, &dim, &markers);
        for s in &seen {
            self.note_structure(&rules, s, tick);
        }
        // Under danger, or with a trip in hand (waiting for its next search), nothing new is
        // weighed: a second structure never takes the first one's place.
        if !rules.detour.enabled
            || self.structure_danger(w).is_some()
            || self.structures.trip.is_some()
        {
            return chosen;
        }
        let mut want = Want::of(&rules, w);
        // With the barter switched off (#82 parked) no bot is barter-ready: the bastion's bar
        // stays as the detour rows have it.
        want.barter &= self.barter_rules().enabled;
        // A bot that turns barter-ready (or stops being) weighs the barter's structures again:
        // a bastion refused before the boots were made is a different question after.
        if want.barter != self.structures.barter_ready {
            self.structures.barter_ready = want.barter;
            let kinds: Vec<StructureKind> = rules
                .structure
                .iter()
                .filter(|r| r.barter)
                .map(|r| r.kind)
                .collect();
            self.structures
                .weighed
                .retain(|(k, _), _| !kinds.contains(k));
        }
        for s in seen.iter().filter(|s| s.confidence >= rules.detour.bar) {
            let key = (s.kind, s.anchor);
            let st = &mut self.structures;
            if st.visited.iter().any(|(k, c)| same_place(s, *k, *c))
                || st
                    .weighed
                    .iter()
                    .any(|((k, c), r)| *r == want.reached && same_place(s, *k, *c))
            {
                continue;
            }
            st.weighed.retain(|(k, c), _| !same_place(s, *k, *c));
            st.weighed.insert(key, want.reached);
            let name = format!(
                "{} at {} (confidence {:.2})",
                s.kind.name(),
                fmt_cell(s.centre),
                s.confidence
            );
            match decide(&rules, s, at, &want) {
                Decision::Barred(why) => {
                    self.note(tick, format!("structure detour refused: {name}"), why);
                }
                Decision::Refuse { value, cost } => {
                    self.note(
                        tick,
                        format!("structure detour refused: {name}"),
                        format!(
                            "its loot is worth {:.0} ticks, the walk costs {cost:.0}{}",
                            value.ticks,
                            parts(&value)
                        ),
                    );
                }
                Decision::Take { value, cost } => {
                    self.note(
                        tick,
                        format!("structure detour taken: {name}"),
                        format!(
                            "its loot is worth {:.0} ticks, the walk costs {cost:.0}{}; take {}",
                            value.ticks,
                            parts(&value),
                            fmt_take(&value.take)
                        ),
                    );
                    let radius = rules
                        .structure
                        .iter()
                        .find(|x| x.kind == s.kind)
                        .map_or(16, |x| x.radius);
                    let held_before = value
                        .take
                        .iter()
                        .map(|(k, _)| (*k, w.inventory.count(*k)))
                        .collect();
                    self.structures.trip = Some(Trip {
                        kind: s.kind,
                        anchor: s.anchor,
                        centre: s.centre,
                        radius,
                        take: value.take.clone(),
                        chests: BTreeSet::new(),
                        walks: 0,
                        began: tick,
                        held_before,
                        paused: false,
                        strikes: 0,
                        best: None,
                        retry_at: 0,
                        walked: false,
                        cost,
                        span: Some(s.span),
                        arrived: false,
                        stops: Vec::new(),
                    });
                    if let Some(t) = self.structure_trip(w, &rules, tick) {
                        return t;
                    }
                    return chosen;
                }
            }
        }
        chosen
    }

    /// A structure first seen, or its confidence first past the detour's bar: one note each.
    fn note_structure(&mut self, rules: &Rules, s: &Seen, tick: u64) {
        let key = (s.kind, s.anchor);
        let was = self
            .structures
            .noted
            .iter()
            .filter(|((k, c), _)| same_place(s, *k, *c))
            .map(|(_, n)| *n)
            .reduce(f64::max);
        let bar = rules.detour.bar;
        // A weak reading (one magma block in a cave) is not said: a structure is noted once it
        // reaches `note_from`, and again once past the bar.
        if s.confidence < rules.detour.note_from {
            return;
        }
        let first = was.is_none();
        let crossed = was.is_some_and(|c| c < bar) && s.confidence >= bar;
        if !first && !crossed {
            return;
        }
        self.structures.noted.insert(key, s.confidence);
        let markers = s
            .counts
            .iter()
            .map(|(n, c)| format!("{n} {c}"))
            .collect::<Vec<_>>()
            .join(", ");
        let what = if first {
            format!(
                "structure seen: {} at {}, confidence {:.2}",
                s.kind.name(),
                fmt_cell(s.centre),
                s.confidence
            )
        } else {
            format!(
                "structure sure: {} at {}, confidence {:.2} past {bar}",
                s.kind.name(),
                fmt_cell(s.centre),
                s.confidence
            )
        };
        self.note(tick, what, format!("markers seen exposed: {markers}"));
    }

    /// Danger that stops a detour: under the danger line, or a foe in range.
    fn structure_danger(&self, w: &World) -> Option<String> {
        let rules = &self.table.as_ref()?.survival;
        if crate::defend::in_danger(w, rules) {
            return Some(format!(
                "health {:.1} at or under the danger line {}",
                w.player.health.unwrap_or(0.0),
                rules.danger_health
            ));
        }
        crate::defend::foe(w, rules, &[]).map(|(id, k)| format!("a foe in range ({k:?} {id})"))
    }

    /// The detour in hand, a step at each idle choice: a chest memory holds within the
    /// structure's radius not yet fetched from, else the walk there (at most `walks`), else the
    /// end (noted with what it got). `None` once it is over or dropped.
    fn structure_trip(&mut self, w: &World, rules: &Rules, tick: u64) -> Option<Task> {
        let trip = self.structures.trip.clone()?;
        // Under danger the trip waits (the planner's own choice goes ahead: a defence, an
        // escape); it is said once a trip, and the trip goes on once the danger has passed.
        if let Some(why) = self.structure_danger(w) {
            if !trip.paused {
                if let Some(t) = self.structures.trip.as_mut() {
                    t.paused = true;
                }
                self.note(
                    tick,
                    format!(
                        "structure detour waits: the {} at {}",
                        trip.kind.name(),
                        fmt_cell(trip.centre)
                    ),
                    why,
                );
            }
            return None;
        }
        let dim = w.dimension.as_ref()?.name.clone();
        let at = feet(w)?;
        let near = |c: Cell| {
            flat(c, trip.centre) <= f64::from(trip.radius)
                || trip.span.is_some_and(|s| s.off(c) <= OWN_MARGIN)
        };
        // Never opened, and no trip went to it: a chest whose window has shown its contents has
        // nothing new, or is the bot's own stash.
        let chest = w
            .memory
            .chests(&dim)
            .into_iter()
            .filter(|(_, c)| c.contents.is_none())
            .map(|(c, _)| c)
            .filter(|c| near(*c) && !self.structures.tried.contains(c))
            .min_by(|a, b| flat(*a, at).total_cmp(&flat(*b, at)));
        if let Some(c) = chest {
            self.structures.tried.insert(c);
            if let Some(t) = self.structures.trip.as_mut() {
                t.chests.insert(c);
            }
            if let Some(f) = Fetch::new(w, c, &trip.take, tick) {
                self.note(
                    tick,
                    format!("structure chest: fetch from {}", fmt_cell(c)),
                    format!(
                        "the {} at {}: take {}",
                        trip.kind.name(),
                        fmt_cell(trip.centre),
                        fmt_take(&trip.take)
                    ),
                );
                return Some(Task::Fetch(Box::new(f)));
            }
        }
        // A chest this trip went to that is still unopened and out of reach had no way to it (a
        // chest up a house wall, wall 8's (111, 78, 49) sought 6 times): a dug way to it, at most
        // `DIG_WAY_TRIES` legs, with pickaxe uses to spare, each leg followed by one more fetch.
        // Inside the trip's budget only (the overrun cap below).
        let over = trip.cost > 0.0
            && tick.saturating_sub(trip.began) as f64 > trip.cost * rules.detour.overrun;
        let eye = w
            .body
            .map(|b| [b.pos[0], b.pos[1] + physics::EYE_HEIGHT, b.pos[2]]);
        let out_of_reach = |c: Cell| {
            eye.is_some_and(|e| {
                let m = [
                    f64::from(c.0) + 0.5,
                    f64::from(c.1) + 0.5,
                    f64::from(c.2) + 0.5,
                ];
                (0..3).map(|i| (e[i] - m[i]).powi(2)).sum::<f64>().sqrt() > crate::walk::REACH
            })
        };
        let unopened: BTreeSet<Cell> = w
            .memory
            .chests(&dim)
            .into_iter()
            .filter(|(_, c)| c.contents.is_none())
            .map(|(c, _)| c)
            .collect();
        let stuck = trip.chests.iter().copied().find(|c| {
            unopened.contains(c)
                && self.structures.dug.get(c).copied().unwrap_or(0) < DIG_WAY_TRIES
                && out_of_reach(*c)
        });
        // Wall 12: a wreck's chest under its sunk deck, which no walk reaches (the walk does
        // not dive): a hole in the deck over a water cell within reach of it, then one more
        // fetch, floating there. No pickaxe needed: the deck is wood. Every chest out of reach
        // is asked, not the first alone (smoke 47145046288: the wreck's deep supply chest came
        // first, with no deck over it, and its treasure chest was never asked).
        let decked = trip.chests.iter().copied().find_map(|c| {
            (unopened.contains(&c)
                && out_of_reach(c)
                && self.structures.holed.get(&c).copied().unwrap_or(0) < DECK_TRIES)
                .then(|| deck_over(w, c).map(|d| (c, d)))
                .flatten()
        });
        if !over && let Some((c, (water, deck))) = decked {
            let n = self.structures.holed.get(&c).copied().unwrap_or(0) + 1;
            self.structures.holed.insert(c, n);
            self.structures.tried.remove(&c);
            let why = format!(
                "the {} at {}: no walk reached it, the deck over the water at {} is wood; try {n} of {DECK_TRIES}",
                trip.kind.name(),
                fmt_cell(trip.centre),
                fmt_cell(water)
            );
            let in_reach = eye.is_some_and(|e| {
                let m = [
                    f64::from(deck.0) + 0.5,
                    f64::from(deck.1) + 0.5,
                    f64::from(deck.2) + 0.5,
                ];
                (0..3).map(|i| (e[i] - m[i]).powi(2)).sum::<f64>().sqrt() <= crate::walk::REACH
            });
            self.structures.deck = Some((deck, c));
            self.structures.deck_waited = false;
            if in_reach {
                self.note(
                    tick,
                    format!(
                        "structure chest: open the deck at {} for {}",
                        fmt_cell(deck),
                        fmt_cell(c)
                    ),
                    why,
                );
                return Some(Task::Dig(crate::dig::Dig::new(w, deck, tick)));
            }
            let mut walk = Walk::to_block(deck, tick);
            if walk.route_now(w, tick) {
                self.note(
                    tick,
                    format!(
                        "structure chest: to the deck at {} over {}",
                        fmt_cell(deck),
                        fmt_cell(c)
                    ),
                    why,
                );
                return Some(Task::Explore(walk));
            }
            self.note(
                tick,
                format!("structure chest: no way to the deck at {}", fmt_cell(deck)),
                why,
            );
        }
        if !over
            && let Some(c) = stuck
            && crate::endermen::pickaxe_uses_left(w) >= DIG_WAY_USES
        {
            let n = self.structures.dug.get(&c).copied().unwrap_or(0) + 1;
            let why = format!(
                "the {} at {}: no walk reached it; leg {n} of {DIG_WAY_TRIES}",
                trip.kind.name(),
                fmt_cell(trip.centre)
            );
            if let Some(t) = self.tunnel_toward(w, c, ("a structure chest", &why), tick) {
                self.structures.dug.insert(c, n);
                // The leg ends nearer, or within reach: the chest is fetched from once more.
                self.structures.tried.remove(&c);
                self.note(
                    tick,
                    format!("structure chest: dig a way to {}", fmt_cell(c)),
                    why,
                );
                return Some(t);
            }
            self.structures.dug.insert(c, DIG_WAY_TRIES);
            self.note(
                tick,
                format!("structure chest: no dug way to {}", fmt_cell(c)),
                why,
            );
        }
        let off = flat(at, trip.centre);
        if off <= rules.detour.arrive_range || trip.arrived {
            if !trip.arrived
                && let Some(t) = self.structures.trip.as_mut()
            {
                t.arrived = true;
            }
            // Wall 9: arriving at the markers' centre saw no chest in a village's rooms (judge
            // 46987365837: 11 of 21 village trips over "arrived, 0 chests"). The survey walks
            // to its markers until its stops or its budget are spent; chests seen on the way are
            // fetched from first (above).
            if !over && let Some(t) = self.structure_survey(w, rules, &trip, &dim, at, tick) {
                return Some(t);
            }
            let why = format!(
                "arrived, {} survey stops, {} chests seen and fetched from{}",
                self.structures.trip.as_ref().map_or(0, |t| t.stops.len()),
                trip.chests.len(),
                if over { ", its budget spent" } else { "" }
            );
            self.structure_trip_end(w, &trip, tick, why);
            return None;
        }
        // Resources per unit of progress: a trip that has spent its cost `overrun` times over is
        // given up, however near it is.
        let spent = tick.saturating_sub(trip.began) as f64;
        // (A trip read from an older snapshot has no cost: no cap.)
        if trip.cost > 0.0 && spent > trip.cost * rules.detour.overrun {
            let why = format!(
                "{spent:.0} ticks spent against a cost of {:.0}, {off:.0} blocks off",
                trip.cost
            );
            self.structure_trip_end(w, &trip, tick, why);
            return None;
        }
        // The progress invariant: each walk must end `nearer` closer than the nearest a walk
        // began from; one that did not is a strike.
        let mut strikes = trip.strikes;
        if trip.walked
            && let Some(t) = self.structures.trip.as_mut()
        {
            t.walked = false;
        }
        if trip.walked
            && let Some(best) = trip.best
            && off > best - rules.detour.nearer
        {
            strikes += 1;
            self.note(
                tick,
                format!(
                    "structure walk ended no nearer: the {} at {}",
                    trip.kind.name(),
                    fmt_cell(trip.centre)
                ),
                format!(
                    "{off:.0} blocks off, the nearest a walk began {best:.0}; strike {strikes} of {}",
                    rules.detour.walks
                ),
            );
            if let Some(t) = self.structures.trip.as_mut() {
                t.strikes = strikes;
            }
            if strikes >= rules.detour.walks {
                let why = format!("{strikes} walks or searches came no nearer");
                self.structure_trip_end(w, &trip, tick, why);
                return None;
            }
        }
        if tick < trip.retry_at {
            // A search found no way: the planner's own choice goes ahead until the retry.
            return None;
        }
        // A far walk's way is what `route_now` answers: a found route, or a partial one toward the
        // centre (a ruin 120 blocks off is past the far search's budget; the walk plans again as
        // it goes, and the strike above ends a trip that stops getting nearer).
        let mut walk = Walk::far(trip.centre, rules.detour.arrive_range, tick);
        let way = walk.route_now(w, tick);
        let steps = walk.waypoints.as_ref().map_or(0, Vec::len);
        if way {
            if let Some(t) = self.structures.trip.as_mut() {
                t.walks += 1;
                t.walked = true;
                t.best = Some(t.best.map_or(off, |b| b.min(off)));
            }
            self.note(
                tick,
                format!(
                    "structure walk: to the {} at {}",
                    trip.kind.name(),
                    fmt_cell(trip.centre)
                ),
                format!(
                    "walk {}, {off:.0} blocks off, {:?} route of {steps} cells in {} expansions",
                    trip.walks + 1,
                    walk.route,
                    walk.expanded
                ),
            );
            return Some(Task::Explore(walk));
        }
        strikes += 1;
        if strikes >= rules.detour.walks {
            let why = format!(
                "no route there: {:?} after {} expansions, {strikes} searches or walks came no nearer",
                walk.route, walk.expanded
            );
            self.structure_trip_end(w, &trip, tick, why);
            return None;
        }
        if let Some(t) = self.structures.trip.as_mut() {
            t.strikes = strikes;
            t.retry_at = tick + crate::walk::FAR_RETRY_TICKS;
        }
        self.note(
            tick,
            format!(
                "structure walk: no way yet to the {} at {}",
                trip.kind.name(),
                fmt_cell(trip.centre)
            ),
            format!(
                "{:?} after {} expansions, {off:.0} blocks off; strike {strikes} of {}, searched \
                 again in {} ticks",
                walk.route,
                walk.expanded,
                rules.detour.walks,
                crate::walk::FAR_RETRY_TICKS
            ),
        );
        None
    }

    /// The survey's next stop once a trip has arrived: a walk to one of the structure's own
    /// markers seen, the rarest kind among them first (a job site or a bed marks a room; a
    /// village's paths are many), then the nearest, never within `SURVEY_COVER` of the feet or of
    /// a stop already made. A stop with no way is counted and the next is tried. `None` once the
    /// rule's `survey` stops are made or none is left. Each stop is noted.
    fn structure_survey(
        &mut self,
        w: &World,
        rules: &Rules,
        trip: &Trip,
        dim: &str,
        at: Cell,
        tick: u64,
    ) -> Option<Task> {
        let rule = rules.structure.iter().find(|r| r.kind == trip.kind)?;
        let near = |c: Cell| {
            flat(c, trip.centre) <= f64::from(trip.radius)
                || trip.span.is_some_and(|s| s.off(c) <= OWN_MARGIN)
        };
        let markers: Vec<(String, Cell)> = w
            .memory
            .markers_near(
                dim,
                trip.centre.0 >> 4,
                trip.centre.2 >> 4,
                rules.detour.look_columns,
            )
            .into_iter()
            .filter(|m| (rule.band.0..=rule.band.1).contains(&m.pos.1) && near(m.pos))
            .filter_map(|m| {
                rule.markers
                    .iter()
                    .find(|(n, _)| names(n, m.kind))
                    .map(|(n, _)| (n.clone(), m.pos))
            })
            .collect();
        let mut count: BTreeMap<&str, usize> = BTreeMap::new();
        for (n, _) in &markers {
            *count.entry(n.as_str()).or_insert(0) += 1;
        }
        let mut stops = self
            .structures
            .trip
            .as_ref()
            .map(|t| t.stops.clone())
            .unwrap_or_default();
        let first = |n: &str| {
            rule.survey_first
                .iter()
                .position(|f| f == n)
                .unwrap_or(usize::MAX)
        };
        let mut order: Vec<&(String, Cell)> = markers.iter().collect();
        order.sort_by(|a, b| {
            let ka = count.get(a.0.as_str()).copied().unwrap_or(0);
            let kb = count.get(b.0.as_str()).copied().unwrap_or(0);
            first(&a.0)
                .cmp(&first(&b.0))
                .then(ka.cmp(&kb))
                .then(flat(a.1, at).total_cmp(&flat(b.1, at)))
                .then(a.1.cmp(&b.1))
        });
        let mut result = None;
        for (name, c) in order {
            if stops.len() as u32 >= rule.survey {
                break;
            }
            if flat(*c, at) <= SURVEY_COVER || stops.iter().any(|s| flat(*s, *c) <= SURVEY_COVER) {
                continue;
            }
            stops.push(*c);
            let mut walk = Walk::far(*c, SURVEY_RANGE, tick);
            let way = walk.route_now(w, tick);
            let what = format!(
                "structure survey: the {} at {}, stop {} of {} at the {name} {}",
                trip.kind.name(),
                fmt_cell(trip.centre),
                stops.len(),
                rule.survey,
                fmt_cell(*c)
            );
            if way {
                self.note(
                    tick,
                    what,
                    format!(
                        "{:?} route of {} cells; {} chests seen so far",
                        walk.route,
                        walk.waypoints.as_ref().map_or(0, Vec::len),
                        trip.chests.len()
                    ),
                );
                result = Some(Task::Explore(walk));
                break;
            }
            self.note(
                tick,
                what,
                format!(
                    "no way: {:?} after {} expansions",
                    walk.route, walk.expanded
                ),
            );
        }
        if let Some(t) = self.structures.trip.as_mut() {
            t.stops = stops;
        }
        result
    }

    fn structure_trip_end(&mut self, w: &World, trip: &Trip, tick: u64, why: String) {
        let got = trip
            .held_before
            .iter()
            .filter_map(|(k, n)| {
                let d = w.inventory.count(*k) - n;
                (d > 0).then(|| format!("{d} {}", k.name().unwrap_or("?")))
            })
            .collect::<Vec<_>>();
        let got = if got.is_empty() {
            "nothing".to_owned()
        } else {
            got.join(", ")
        };
        self.note(
            tick,
            format!(
                "structure detour over: the {} at {}, got {got}",
                trip.kind.name(),
                fmt_cell(trip.centre)
            ),
            format!("{why}, {} ticks", tick.saturating_sub(trip.began)),
        );
        self.structures.visited.insert((trip.kind, trip.anchor));
        self.structures.visited.insert((trip.kind, trip.centre));
        self.structures.trip = None;
    }
}

fn parts(v: &Value) -> String {
    if v.parts.is_empty() {
        return String::new();
    }
    format!(
        " ({})",
        v.parts
            .iter()
            .map(|(n, t)| format!("{n} {t:.0}"))
            .collect::<Vec<_>>()
            .join(", ")
    )
}

// ---------------------------------------------------------------- a ruined portal's frame

/// A standard frame (4 by 5, its corners not needed) a ruined portal shows, every one of its ten
/// cells seen (`cast::seen`, the shared seen rule: a cell inside rock is unseen, and a frame
/// with an unseen cell is never one). `PortalShape`'s frame is obsidian alone, so crying obsidian
/// counts toward finding the ruin but is dug and replaced in the frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ruin {
    pub frame: crate::build::Frame,
    pub obsidian: usize,
    pub crying: usize,
    /// Frame cells holding anything else (air, a plant, stone): each needs obsidian.
    pub missing: usize,
    /// Open cells seen in the row in front of the frame on its facing's side: the side worked
    /// from.
    pub open_front: usize,
}

impl Ruin {
    pub fn cells(&self) -> Vec<Cell> {
        crate::build::FRAME_CELLS
            .iter()
            .map(|(dx, dy)| self.frame.at((*dx, *dy, 0)))
            .collect()
    }

    /// Frame cells to fill with obsidian: the missing and the crying ones.
    pub fn to_fill(&self) -> usize {
        self.missing + self.crying
    }
}

fn d3(a: Cell, b: Cell) -> f64 {
    let (dx, dy, dz) = (
        f64::from(a.0 - b.0),
        f64::from(a.1 - b.1),
        f64::from(a.2 - b.2),
    );
    (dx * dx + dy * dy + dz * dz).sqrt()
}

/// The frame's bottom middle cell: where its distance is measured from.
fn frame_foot(f: crate::build::Frame) -> Cell {
    f.at((1, 0, 0))
}

/// The ruined portals' frames seen within `radius` of the feet, in the overworld: anchored on
/// obsidian memory holds (a watched kind, seen exposed) and crying obsidian markers, each frame
/// through such a cell tried in every facing, kept when its ten cells are all seen and at least
/// `min_frame` hold obsidian or crying obsidian, and none of its six inside cells does. Most
/// frame blocks first, then the nearest.
pub fn ruins(w: &World, radius: f64, min_frame: usize, max_anchors: usize) -> Vec<Ruin> {
    use crate::build::{FRAME_CELLS, Facing, Frame};
    let (Some(body), Some(dim)) = (w.body, w.dimension.as_ref().map(|d| d.name.clone())) else {
        return Vec::new();
    };
    if dim != memory::structures::OVERWORLD {
        return Vec::new();
    }
    let at = crate::path::feet_cell(body.pos);
    let r = (radius / 16.0).ceil() as i32;
    let mut anchors: BTreeSet<Cell> = BTreeSet::new();
    for cx in (at.0 >> 4) - r..=(at.0 >> 4) + r {
        for cz in (at.2 >> 4) - r..=(at.2 >> 4) + r {
            for s in w.memory.in_column(&dim, cx, cz) {
                if data::block_of_state(s.state) == Some(BlockKind::Obsidian) {
                    anchors.insert(s.pos);
                }
            }
        }
    }
    for m in w.memory.markers_near(&dim, at.0 >> 4, at.2 >> 4, r) {
        if m.kind == BlockKind::CryingObsidian {
            anchors.insert(m.pos);
        }
    }
    let mut near: Vec<Cell> = anchors
        .into_iter()
        .filter(|a| d3(*a, at) <= radius)
        .collect();
    near.sort_by(|a, b| d3(*a, at).total_cmp(&d3(*b, at)).then(a.cmp(b)));
    near.truncate(max_anchors);
    let mut found: BTreeMap<Vec<Cell>, Ruin> = BTreeMap::new();
    for a in &near {
        for facing in Facing::ALL {
            let probe = Frame {
                origin: (0, 0, 0),
                facing,
            };
            for (dx, dy) in FRAME_CELLS {
                let off = probe.at((dx, dy, 0));
                let frame = Frame {
                    origin: (a.0 - off.0, a.1 - off.1, a.2 - off.2),
                    facing,
                };
                let Some(ruin) = read_frame(w, frame, min_frame) else {
                    continue;
                };
                let mut key = ruin.cells();
                key.sort_unstable();
                let better = found
                    .get(&key)
                    .is_none_or(|was| ruin.open_front > was.open_front);
                if better {
                    found.insert(key, ruin);
                }
            }
        }
    }
    let mut out: Vec<Ruin> = found.into_values().collect();
    out.sort_by(|a, b| {
        (b.obsidian + b.crying)
            .cmp(&(a.obsidian + a.crying))
            .then(d3(frame_foot(a.frame), at).total_cmp(&d3(frame_foot(b.frame), at)))
            .then(a.frame.origin.cmp(&b.frame.origin))
    });
    out
}

/// One frame read through the seen rule, or `None` when a frame cell is unseen, too few hold
/// frame blocks, or an inside cell holds one (the frame is not aligned with the ruin).
fn read_frame(w: &World, frame: crate::build::Frame, min_frame: usize) -> Option<Ruin> {
    let mut ruin = Ruin {
        frame,
        obsidian: 0,
        crying: 0,
        missing: 0,
        open_front: 0,
    };
    // The frame blocks by kind alone first (one read a cell): most frames tried hold too few,
    // and the seen rule's six neighbours are read only for those that may pass. It decides
    // nothing the seen rule would not: a frame passes only with all ten cells seen, and a seen
    // cell's kind is the kind read here (strict no X-ray: no choice rests on an unseen cell).
    let blocks = crate::build::FRAME_CELLS
        .iter()
        .filter(|(dx, dy)| {
            let c = frame.at((*dx, *dy, 0));
            matches!(
                w.block_at(world::BlockPos::new(c.0, c.1, c.2)),
                Some(BlockKind::Obsidian | BlockKind::CryingObsidian)
            )
        })
        .count();
    if blocks < min_frame {
        return None;
    }
    for (dx, dy) in crate::build::FRAME_CELLS {
        match crate::cast::seen(w, frame.at((dx, dy, 0)))? {
            BlockKind::Obsidian => ruin.obsidian += 1,
            BlockKind::CryingObsidian => ruin.crying += 1,
            _ => ruin.missing += 1,
        }
    }
    if ruin.obsidian + ruin.crying < min_frame {
        return None;
    }
    for dx in 1..=2 {
        for dy in 1..=3 {
            // Through the seen rule: an inside cell hidden in rock tells nothing.
            let k = crate::cast::seen(w, frame.at((dx, dy, 0)));
            if matches!(k, Some(BlockKind::Obsidian | BlockKind::CryingObsidian)) {
                return None;
            }
        }
    }
    let solid =
        |k: BlockKind| data::generated::shapes::collision(k) == Some(data::types::Collision::Full);
    ruin.open_front = (0..4)
        .flat_map(|dx| (0..5).map(move |dy| (dx, dy)))
        .filter(|(dx, dy)| crate::cast::seen(w, frame.at((*dx, *dy, 1))).is_some_and(|k| !solid(k)))
        .count();
    Some(ruin)
}

/// Ticks to dig a crying obsidian cell with the best pickaxe held (`data::dig`, the server's
/// rule: crying obsidian is in `incorrect_for_iron_tool`, so an iron pickaxe breaks it at a
/// hundredth of its speed over the hardness, about 834 ticks, and drops nothing).
fn crying_ticks(w: &World) -> f64 {
    let picks = [
        ItemKind::NetheritePickaxe,
        ItemKind::DiamondPickaxe,
        ItemKind::IronPickaxe,
        ItemKind::StonePickaxe,
        ItemKind::WoodenPickaxe,
    ];
    picks
        .iter()
        .filter(|p| crate::craft::count(w, **p) > 0)
        .map(|p| Some(*p))
        .chain(std::iter::once(None))
        .filter_map(|t| crate::dig::break_ticks(BlockKind::CryingObsidian, t, false, true))
        .min()
        .map_or(f64::INFINITY, |t| t as f64)
}

/// What completing a ruin and casting beside lava would each cost, in ticks, from the feet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PortalCosts {
    pub held: usize,
    pub ruin_blocks: f64,
    pub ruin_pours: usize,
    pub ruin_ticks: f64,
    /// The lava a ruin's pours take, when it needs any: the nearest seen to the frame.
    pub ruin_lava: Option<Cell>,
    pub lava_blocks: Option<f64>,
    pub lava_ticks: Option<f64>,
}

/// The two costs for a ruin against a lava site (if any): the walk at `ticks_per_block`, each
/// crying cell's dig, and every cell neither already obsidian nor filled from the pack at
/// `cell_ticks`; the lava site casts the ten cells less those the pack fills.
pub fn portal_costs(
    w: &World,
    p: &PortalRules,
    ruin: &Ruin,
    lava_site: Option<&crate::cast::Site>,
) -> Option<PortalCosts> {
    let at = crate::path::feet_cell(w.body?.pos);
    let held = usize::try_from(crate::craft::count(w, ItemKind::Obsidian)).unwrap_or(0);
    let ruin_blocks = d3(frame_foot(ruin.frame), at);
    let ruin_pours = ruin.to_fill().saturating_sub(held);
    let ruin_lava = if ruin_pours > 0 {
        crate::cast::lava_sources(w)
            .into_iter()
            .filter(|l| d3(*l, frame_foot(ruin.frame)) <= p.lava_radius)
            .min_by(|a, b| {
                d3(*a, frame_foot(ruin.frame)).total_cmp(&d3(*b, frame_foot(ruin.frame)))
            })
    } else {
        None
    };
    let ruin_ticks = ruin_blocks * p.ticks_per_block
        + ruin.crying as f64 * crying_ticks(w)
        + ruin_pours as f64 * p.cell_ticks;
    let lava_blocks = lava_site.map(|s| d3(frame_foot(s.frame), at));
    let cells = crate::build::FRAME_CELLS.len();
    let lava_ticks = lava_blocks
        .map(|d| d * p.ticks_per_block + cells.saturating_sub(held) as f64 * p.cell_ticks);
    Some(PortalCosts {
        held,
        ruin_blocks,
        ruin_pours,
        ruin_ticks,
        ruin_lava,
        lava_blocks,
        lava_ticks,
    })
}

/// The ruin chosen over the cast beside lava (`cast::site_choice_report`'s last word): the
/// cheapest seen ruin, not given up, whose pours (if any) have lava seen near it, taken when it
/// costs fewer ticks than the lava site (or there is none). Its site's lava is that source, or
/// the frame's foot when the pack fills every cell. Routed when a walk reaches its landing.
pub fn ruin_choice(
    w: &World,
    given_up: &[Cell],
    lava_site: Option<crate::cast::Site>,
) -> Option<crate::cast::SiteChoice> {
    let rules = rules().ok()?;
    if !rules.detour.enabled {
        return None;
    }
    let p = &rules.portal;
    let from = crate::path::feet_cell(w.body?.pos);
    let refused = |c: Cell| {
        given_up
            .iter()
            .any(|g| d3(*g, c) <= crate::cast::GIVE_UP_RADIUS)
    };
    let best = ruins(w, crate::cast::LAVA_RADIUS, p.min_frame, p.max_anchors)
        .into_iter()
        .filter(|r| !refused(r.frame.origin))
        .filter_map(|r| portal_costs(w, p, &r, lava_site.as_ref()).map(|c| (r, c)))
        .filter(|(_, c)| c.ruin_pours == 0 || c.ruin_lava.is_some())
        .min_by(|a, b| a.1.ruin_ticks.total_cmp(&b.1.ruin_ticks))?;
    let (ruin, costs) = best;
    if costs.lava_ticks.is_some_and(|t| costs.ruin_ticks >= t) {
        return None;
    }
    let site = crate::cast::Site {
        frame: ruin.frame,
        lava: costs.ruin_lava.unwrap_or(frame_foot(ruin.frame)),
        h: 0,
    };
    let landing = ruin.frame.at(crate::build::landing(0));
    let routed = crate::path::plan(
        w,
        from,
        &crate::path::Goal::Block { pos: landing },
        crate::path::Budget::Far.expansions(),
    )
    .status
        == crate::path::Status::Found;
    Some(crate::cast::SiteChoice {
        site,
        landing,
        routed,
    })
}

/// The portal choice's ledger note, once a cast (`cast::Cast::step`): completing a ruin, placing
/// held obsidian, or casting beside lava, with the counts and the distances. `fresh`: a site
/// chosen now (a cast resumed after a fetch shows its own frame part cast, never a ruin).
/// `None` for a plain cast, no obsidian held and no ruin seen: there is no choice to say, and
/// the planner's own "cast at" note stands (a cast's notes are otherwise its own steps').
pub fn portal_note(w: &World, site: &crate::cast::Site, fresh: bool) -> Option<(String, String)> {
    let held = crate::craft::count(w, ItemKind::Obsidian);
    let at = w.body.map(|b| crate::path::feet_cell(b.pos));
    let off = at.map_or(0.0, |a| d3(frame_foot(site.frame), a));
    let Ok(rules) = rules() else {
        return Some((
            "portal: cast".to_owned(),
            "config/structures.toml could not be read".to_owned(),
        ));
    };
    let p = &rules.portal;
    let here = read_frame(w, site.frame, p.min_frame).filter(|_| fresh);
    if let Some(r) = here {
        let costs = portal_costs(w, p, &r, None);
        return Some((
            format!(
                "portal: complete the ruin at {} facing {}",
                fmt_cell(site.frame.origin),
                site.frame.facing.name()
            ),
            format!(
                "obsidian {}, crying {} (dug and replaced), missing {}; {held} obsidian held, {} pours from {}; the ruin {off:.0} blocks off, {:.0} ticks",
                r.obsidian,
                r.crying,
                r.missing,
                costs.map_or(0, |c| c.ruin_pours),
                fmt_cell(site.lava),
                costs.map_or(0.0, |c| c.ruin_ticks)
            ),
        ));
    }
    let ruins = ruins(w, crate::cast::LAVA_RADIUS, p.min_frame, p.max_anchors);
    if held <= 0 && ruins.is_empty() {
        return None;
    }
    let against = ruins
        .first()
        .and_then(|r| portal_costs(w, p, r, Some(site)).map(|c| (r, c)))
        .map_or_else(
            || "no ruin seen".to_owned(),
            |(r, c)| {
                format!(
                    "the ruin at {} ({} frame blocks, {:.0} blocks off) costs {:.0} ticks against {:.0}{}",
                    fmt_cell(r.frame.origin),
                    r.obsidian + r.crying,
                    c.ruin_blocks,
                    c.ruin_ticks,
                    c.lava_ticks.unwrap_or(0.0),
                    if c.ruin_pours > 0 && c.ruin_lava.is_none() {
                        ", no lava seen near it"
                    } else {
                        ""
                    }
                )
            },
        );
    let what = if held > 0 {
        format!(
            "portal: place held obsidian at the cast at {}",
            fmt_cell(site.frame.origin)
        )
    } else {
        format!("portal: cast beside lava at {}", fmt_cell(site.lava))
    };
    Some((
        what,
        format!(
            "{held} obsidian held for {} frame cells; the site {off:.0} blocks off; {against}",
            crate::build::FRAME_CELLS.len()
        ),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn marker(kind: BlockKind, pos: Cell, first_tick: u64) -> Marker {
        Marker {
            kind,
            pos,
            first_tick,
        }
    }

    fn portal_markers(at: Cell) -> Vec<Marker> {
        let (x, y, z) = at;
        vec![
            marker(BlockKind::CryingObsidian, (x, y, z), 10),
            marker(BlockKind::Netherrack, (x + 2, y - 1, z), 12),
            marker(BlockKind::Obsidian, (x - 1, y, z + 1), 14),
        ]
    }

    #[test]
    fn the_rules_read_and_every_name_is_a_kind() {
        let r = rules().unwrap();
        for s in &r.structure {
            for (n, _) in &s.markers {
                let known = match n.strip_prefix('#') {
                    Some(tag) => data::generated::tags::block_tag(tag).is_some(),
                    None => BlockKind::from_name(n).is_some(),
                };
                assert!(known, "marker {n}");
            }
            for (t, _) in &s.tables {
                assert!(r.table.iter().any(|x| &x.name == t), "table {t}");
            }
        }
        for t in &r.table {
            for (n, _) in &t.items {
                assert!(item(n).is_some(), "item {n} in {}", t.name);
            }
        }
        for w in &r.worth {
            assert!(item(&w.item).is_some(), "worth {}", w.item);
            assert!(Stage::from_name(&w.until).is_some(), "until {}", w.until);
        }
        for c in &r.counts_as {
            assert!(item(&c.item).is_some(), "counts_as {}", c.item);
        }
        for f in &r.food.items {
            assert!(item(f).is_some_and(|k| data::generated::item_props::food_of(k).is_some()));
        }
    }

    #[test]
    fn markers_read_as_one_ruined_portal_with_its_confidence() {
        let r = rules().unwrap();
        let seen = read(
            &r,
            memory::structures::OVERWORLD,
            &portal_markers((60, 70, 0)),
        );
        assert_eq!(seen.len(), 1);
        let s = &seen[0];
        assert_eq!(s.kind, StructureKind::RuinedPortal);
        assert_eq!(s.anchor, (60, 70, 0));
        // 1 - (0.1 * 0.3 * 0.8)
        assert!((s.confidence - 0.976).abs() < 1e-9, "{}", s.confidence);
        // In the Nether the same blocks are no ruined portal.
        assert!(read(&r, "minecraft:the_nether", &portal_markers((60, 70, 0))).is_empty());
    }

    /// The issue's done line: a ruined portal seen 60 blocks away is chosen when the bot lacks
    /// obsidian (before the Nether: no portal yet, so its flint and steel, flint and food are
    /// wanted); once the Nether is reached it is refused, both numbers said.
    #[test]
    fn a_ruined_portal_60_blocks_away_is_chosen_when_the_bot_lacks_obsidian() {
        let r = rules().unwrap();
        let seen = read(
            &r,
            memory::structures::OVERWORLD,
            &portal_markers((60, 70, 0)),
        );
        let s = &seen[0];
        let feet = (0, 70, 0);
        let lacking = Want {
            held: BTreeMap::new(),
            food: 0,
            reached: Some(Stage::StonePickaxe),
            hungry: true,
            barter: false,
        };
        let d = decide(&r, s, feet, &lacking);
        let Decision::Take { value, cost } = &d else {
            unreachable!("chosen, not {d:?}")
        };
        assert!(value.ticks > *cost, "{} > {cost}", value.ticks);
        assert!(value.take.contains(&(ItemKind::FlintAndSteel, 64)));
        // The walk there and back, the climb to the ruin's centre (wall 15), one chest, and the
        // ruin's 2 survey stops of 16 blocks each.
        let rise = f64::from((s.centre.1 - feet.1).abs()) * r.detour.ticks_per_rise;
        let plane = flat(feet, s.centre) * 6.0 * 2.0;
        assert!(
            (cost - (plane + rise + 100.0 + 2.0 * 16.0 * 6.0)).abs() < 1.0,
            "{cost}: plane {plane}, rise {rise}, centre {:?}",
            s.centre
        );
        let past = Want {
            held: BTreeMap::new(),
            food: 40,
            reached: Some(Stage::Nether),
            hungry: true,
            barter: false,
        };
        assert!(matches!(
            decide(&r, s, feet, &past),
            Decision::Refuse { .. }
        ));
    }

    /// Wall 12: a ruin's or a wreck's iron is mostly nuggets; nine count as an ingot, so they
    /// are worth taking and are taken.
    #[test]
    fn iron_nuggets_count_nine_to_an_ingot_and_are_taken() {
        let r = rules().unwrap();
        let seen = read(
            &r,
            memory::structures::OVERWORLD,
            &portal_markers((60, 70, 0)),
        );
        let lacking = Want {
            held: BTreeMap::new(),
            food: 0,
            reached: Some(Stage::StonePickaxe),
            hungry: true,
            barter: false,
        };
        let v = value(&r, &seen[0], &lacking);
        assert!(v.take.contains(&(ItemKind::IronNugget, 64)), "{:?}", v.take);
        let iron = v
            .parts
            .iter()
            .find(|(n, _)| n == "iron_ingot")
            .map(|(_, t)| *t)
            .unwrap_or(0.0);
        // The ruin's 8.141 nuggets are 0.9 of an ingot, its flint and steel's 0.603 one more.
        let ingots = (8.141 / 9.0 + 0.603) * 1380.0 * seen[0].confidence;
        assert!((iron - ingots).abs() < 1.0, "{iron} against {ingots}");
    }

    #[test]
    fn a_portal_far_off_is_refused_and_a_full_pack_wants_nothing() {
        let r = rules().unwrap();
        let seen = read(
            &r,
            memory::structures::OVERWORLD,
            &portal_markers((900, 70, 0)),
        );
        let lacking = Want {
            reached: Some(Stage::StonePickaxe),
            hungry: true,
            ..Want::default()
        };
        assert!(matches!(
            decide(&r, &seen[0], (0, 70, 0), &lacking),
            Decision::Refuse { .. }
        ));
        let mut held = BTreeMap::new();
        held.insert(ItemKind::IronIngot, 40);
        held.insert(ItemKind::Flint, 3);
        held.insert(ItemKind::Obsidian, 10);
        let full = Want {
            held,
            food: 40,
            reached: Some(Stage::StonePickaxe),
            hungry: true,
            barter: false,
        };
        let near = read(
            &r,
            memory::structures::OVERWORLD,
            &portal_markers((20, 70, 0)),
        );
        let v = value(&r, &near[0], &full);
        assert_eq!(v.ticks, 0.0, "{v:?}");
    }

    /// Wall 13 and the director's rule of Dec 4: a structure's food counts only while the bot is
    /// hungry, or once the ready stocking has begun (gear reached), never on a full stomach
    /// before it.
    #[test]
    fn food_counts_only_when_hungry_or_stocking() {
        let r = rules().unwrap();
        let near = read(
            &r,
            memory::structures::OVERWORLD,
            &portal_markers((20, 70, 0)),
        );
        let food = |want: &Want| {
            value(&r, &near[0], want)
                .parts
                .iter()
                .any(|(n, t)| n == "food" && *t > 0.0)
        };
        let at = |reached: Stage, hungry: bool| Want {
            reached: Some(reached),
            hungry,
            ..Want::default()
        };
        assert!(!food(&at(Stage::StonePickaxe, false)), "full, before gear");
        assert!(food(&at(Stage::StonePickaxe, true)), "hungry, before gear");
        assert!(food(&at(Stage::Gear, false)), "stocking, from gear");
        assert!(
            !food(&at(Stage::Ready, true)),
            "past ready: nothing to stock"
        );
    }

    /// Wall 15: a structure far over the feet (a ruin at the surface, the bot in a cave) costs
    /// its climb, so a trip that looked cheap on the plane is weighed with the stairs up.
    #[test]
    fn a_structure_over_a_cave_costs_its_climb() {
        let r = rules().unwrap();
        let near = read(
            &r,
            memory::structures::OVERWORLD,
            &portal_markers((20, 70, 0)),
        );
        let s = &near[0];
        let level = cost(&r, s, (s.centre.0 - 100, s.centre.1, s.centre.2));
        let deep = cost(&r, s, (s.centre.0 - 100, s.centre.1 - 50, s.centre.2));
        assert!(
            (deep - level - 50.0 * r.detour.ticks_per_rise).abs() < 1e-6,
            "{level} {deep}"
        );
        assert!(r.detour.ticks_per_rise > 0.0);
    }

    #[test]
    fn a_desert_temple_and_a_bastion_are_barred() {
        let r = rules().unwrap();
        let temple = vec![
            marker(BlockKind::BlueTerracotta, (100, 64, 100), 1),
            marker(BlockKind::OrangeTerracotta, (101, 64, 100), 2),
            marker(BlockKind::CutSandstone, (95, 70, 100), 3),
        ];
        let seen = read(&r, memory::structures::OVERWORLD, &temple);
        assert_eq!(seen[0].kind, StructureKind::DesertTemple);
        assert!(matches!(
            decide(&r, &seen[0], (90, 64, 90), &Want::default()),
            Decision::Barred(_)
        ));
        let bastion = vec![marker(BlockKind::GildedBlackstone, (0, 40, 0), 1)];
        let seen = read(&r, "minecraft:the_nether", &bastion);
        assert!(matches!(
            decide(&r, &seen[0], (5, 40, 5), &Want::default()),
            Decision::Barred(_)
        ));
    }

    /// Issue 82 wall 21: for a barter-ready bot past the rods the bastion's bar lifts, and its
    /// chests are worth their gold and the iron pickaxe's iron; in no gold it stays barred.
    #[test]
    fn a_bastion_is_open_to_a_barter_ready_bot_for_its_gold_and_iron() {
        let r = rules().unwrap();
        let ready = Want {
            reached: Some(Stage::Rods7),
            barter: true,
            ..Want::default()
        };
        let bastion = vec![
            marker(BlockKind::GildedBlackstone, (0, 40, 0), 1),
            marker(BlockKind::PolishedBlackstoneBricks, (2, 40, 0), 2),
        ];
        let seen = read(&r, "minecraft:the_nether", &bastion);
        let d = decide(&r, &seen[0], (5, 40, 5), &ready);
        assert!(matches!(d, Decision::Take { .. }), "{d:?}");
        let value = match d {
            Decision::Take { value, .. } => value,
            Decision::Refuse { value, .. } => value,
            Decision::Barred(_) => Value::default(),
        };
        let parts: Vec<&str> = value.parts.iter().map(|(n, _)| n.as_str()).collect();
        assert!(parts.contains(&"gold_ingot"), "{parts:?}");
        assert!(parts.contains(&"iron_pickaxe"), "{parts:?}");
        for k in [
            ItemKind::GoldIngot,
            ItemKind::GoldBlock,
            ItemKind::IronIngot,
        ] {
            assert!(value.take.iter().any(|(t, _)| *t == k), "{:?}", value.take);
        }
        // Past the rods but in no gold: barred.
        let bare = Want {
            barter: false,
            ..ready.clone()
        };
        assert!(matches!(
            decide(&r, &seen[0], (5, 40, 5), &bare),
            Decision::Barred(_)
        ));
        // An iron pickaxe held: its iron is worth nothing more.
        let mut held = ready;
        held.held.insert(ItemKind::IronPickaxe, 1);
        let d = decide(&r, &seen[0], (5, 40, 5), &held);
        assert!(
            matches!(d, Decision::Take { .. }),
            "gold alone is worth the walk: {d:?}"
        );
        let value = match d {
            Decision::Take { value, .. } => value,
            Decision::Refuse { value, .. } => value,
            Decision::Barred(_) => Value::default(),
        };
        assert!(value.parts.iter().all(|(n, _)| n != "iron_pickaxe"));
    }

    #[test]
    fn a_shipwreck_is_worth_its_iron_before_the_gear() {
        let r = rules().unwrap();
        let hull: Vec<Marker> = (0..6)
            .map(|i| marker(BlockKind::OakPlanks, (40 + i, 55, 10), 5))
            .collect();
        let seen = read(&r, memory::structures::OVERWORLD, &hull);
        assert_eq!(seen[0].kind, StructureKind::Shipwreck);
        let v = value(
            &r,
            &seen[0],
            &Want {
                reached: Some(Stage::StonePickaxe),
                hungry: true,
                food: 40,
                ..Want::default()
            },
        );
        assert!(v.take.contains(&(ItemKind::IronIngot, 64)), "{v:?}");
        assert!(v.ticks > 5000.0, "{v:?}");
        // Planks deep under ground (a flooded mineshaft) are no wreck.
        let shaft: Vec<Marker> = (0..6)
            .map(|i| marker(BlockKind::OakPlanks, (40 + i, 10, 10), 5))
            .collect();
        assert!(read(&r, memory::structures::OVERWORLD, &shaft).is_empty());
    }

    /// Wall 8 (race 46975865258): a village's houses spread past `radius` of its first marker,
    /// and it read as about ten villages; it is one, whatever marker is oldest in view, and a
    /// place already gone to is known again by its span. Planks in its pond are no wreck.
    #[test]
    fn a_village_spread_over_200_blocks_is_one_and_its_pond_is_no_wreck() {
        let rules = rules().unwrap_or_else(|e| unreachable!("{e}"));
        let path = |x: i32, tick: u64| marker(BlockKind::DirtPath, (x, 70, 0), tick);
        let mut m: Vec<Marker> = (0..7).map(|i| path(i * 30, 10 + i as u64)).collect();
        m.push(marker(BlockKind::AcaciaPlanks, (95, 62, 8), 5));
        let seen = read(&rules, "minecraft:overworld", &m);
        assert_eq!(seen.len(), 1, "{seen:#?}");
        let s = &seen[0];
        assert_eq!(s.kind, StructureKind::Village);
        // The near end out of view: another anchor and centre, the same place.
        let later = read(&rules, "minecraft:overworld", &m[3..]);
        let l = &later[0];
        assert_ne!(l.anchor, s.anchor);
        assert!(same_place(l, s.kind, s.centre));
        // Far apart, two villages stay two.
        let two = read(&rules, "minecraft:overworld", &[path(0, 1), path(200, 2)]);
        assert_eq!(two.len(), 2, "{two:#?}");
    }

    /// Wall 13: a village's weaponsmith table counts only once a grindstone is seen in it: with
    /// none, its worth holds no iron; with one, it does.
    #[test]
    fn a_village_counts_its_smiths_iron_only_once_a_grindstone_is_seen() {
        let r = rules().unwrap_or_else(|e| unreachable!("{e}"));
        let base = vec![
            marker(BlockKind::Bell, (0, 70, 0), 10),
            marker(BlockKind::DirtPath, (3, 70, 0), 11),
            marker(BlockKind::DirtPath, (-3, 70, 0), 12),
        ];
        let lacking = Want {
            held: BTreeMap::new(),
            food: 0,
            reached: Some(Stage::StonePickaxe),
            hungry: true,
            barter: false,
        };
        let iron = |m: &[Marker]| {
            let seen = read(&r, "minecraft:overworld", m);
            value(&r, &seen[0], &lacking)
                .parts
                .iter()
                .find(|(n, _)| n == "iron_ingot")
                .map_or(0.0, |(_, t)| *t)
        };
        assert!(iron(&base) <= 0.0, "{}", iron(&base));
        let mut smith = base.clone();
        smith.push(marker(BlockKind::Grindstone, (8, 70, 4), 13));
        assert!(iron(&smith) > 0.0, "{}", iron(&smith));
    }

    /// Two chains that grew to meet are one, whatever order their markers were seen in.
    #[test]
    fn two_ends_of_a_village_joined_by_a_later_marker_are_one() {
        let rules = rules().unwrap_or_else(|e| unreachable!("{e}"));
        let path = |x: i32, tick: u64| marker(BlockKind::DirtPath, (x, 70, 0), tick);
        let seen = read(
            &rules,
            "minecraft:overworld",
            &[path(0, 1), path(70, 2), path(35, 3)],
        );
        assert_eq!(seen.len(), 1, "{seen:#?}");
    }

    #[test]
    fn the_trap_cells_are_under_the_blue_terracotta() {
        let r = rules().unwrap();
        let (plate, tnt, shaft) = trap_cells(&r, (100, 64, 100));
        assert_eq!(plate, (100, 53, 100));
        assert_eq!(tnt.len(), 9);
        assert!(tnt.contains(&(99, 51, 101)));
        assert_eq!(shaft.len(), 99);
        assert!(shaft.contains(&plate), "the plate stands in the room's air");
        assert!(trap(BlockKind::StonePressurePlate));
        assert!(trap(BlockKind::OakPressurePlate));
        assert!(trap(BlockKind::Tripwire));
        assert!(!trap(BlockKind::Stone));
    }
}
