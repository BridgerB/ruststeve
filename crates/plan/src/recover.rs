//! Death recovery (issue 81, brain/ruststeve/design/death-recovery.md): after an unplanned death
//! and the respawn, the walk back for what fell. Never a death as a plan: this only decides what
//! the bot does once one has happened.
//!
//! - **The record**: the world keeps the death's place, tick and what was held
//!   (`world::DiedAt`, taken at the bot's own `player_combat_kill`, sent before the drop).
//! - **The judgement** (`judge`), once a death, at the first choice after the respawn: refused
//!   when the drops are gone (lava, fire, the void: `[danger] refuse`), when lava lies at the
//!   place, in another dimension, when what fell is worth no more ticks than the walk costs
//!   (the worth rows of config/structures.toml and config/recover.toml), or when the walk would
//!   not end inside the drops' 6,000 ticks; else taken.
//! - **The trip** (`Plan::recover_gate`), a step at each idle choice, as the structures'
//!   detour: far walks to the place with the progress invariant (strikes, an overrun of its
//!   cost), waiting under danger or while a mob pack holds the place; at the place, each seen
//!   drop walked onto, nearest first; over when none is left, the window closes or the
//!   invariant gives up. What came back is noted, and armour regained goes back on (`equip`).
//!
//! Every judgement, wait, walk, drop and end writes a ledger note with its numbers.
//!
//! **No X-ray.** The place is the bot's own position; drops are walked to only when seen
//! (`seen::entity_seen`); the danger counts only mobs seen and lava memory holds.

use std::collections::{BTreeMap, BTreeSet};

use data::{EntityKind, ItemKind};
use world::stage::Stage;
use world::{DiedAt, World};

use crate::path::{self, Cell, Goal};
use crate::structures;
use crate::walk::{Arrive, Walk};
use crate::{Plan, Task};

/// The rules, compiled in (commit-pinned; an edit needs a rebuild).
pub const RECOVER_TOML: &str = include_str!("../../../config/recover.toml");

#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
pub struct Rules {
    pub window: Window,
    pub walk: WalkRules,
    pub danger: Danger,
    #[serde(default)]
    pub worth: Vec<structures::Worth>,
    #[serde(default)]
    pub counts_as: Vec<structures::CountsAs>,
    /// The covered trip to a shooter's kill (approach 9); none, shooters' kills in caves are
    /// refused.
    #[serde(default)]
    pub cover: Option<Cover>,
    /// The pickaxe cache (`cache`); none, no cache.
    #[serde(default)]
    pub cache: Option<crate::cache::CacheRules>,
}

#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
pub struct Cover {
    /// Within this many blocks of a shooter's kill, the way there is dug under rock.
    pub near: f64,
}

#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
pub struct Window {
    pub lifetime: u64,
    pub margin: u64,
}

#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
pub struct WalkRules {
    pub ticks_per_block: f64,
    pub arrive_range: f64,
    pub scatter: f64,
    pub walks: u32,
    pub nearer: f64,
    pub overrun: f64,
    pub pickup_ticks: u64,
    pub trail_leg: f64,
    /// The trip is taken only when what fell is worth more than its cost times this.
    pub risk: f64,
    /// A guarded trip over with no pickaxe held and the feet more than this under its start
    /// walks back to the start.
    #[serde(default)]
    pub back_under: f64,
}

#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
pub struct Danger {
    pub refuse: Vec<(String, String)>,
    /// Killers whose place is never gone back to: the entity name and the reason.
    #[serde(default)]
    pub refuse_killers: Vec<(String, String)>,
    /// Killers whose place is not gone back to when the trip would be guarded (a cave, a deep
    /// place): the entity name and the reason.
    #[serde(default)]
    pub refuse_guarded: Vec<(String, String)>,
    pub lava_near: i32,
    /// Sculk memory holds within this of the death's feet cell refuses the trip (the deep dark).
    pub sculk_near: i32,
    /// The overworld's sea level, and how far under it a death is deep (in the caves).
    pub sea_level: i32,
    pub deep: i32,
    /// Health at or under this ends any trip (a reserve kept above the danger line).
    #[serde(default)]
    pub reserve: f32,
    pub pack: usize,
    pub pack_radius: f64,
}

/// The rules from the compiled-in file.
pub fn rules() -> Result<Rules, String> {
    toml::from_str(RECOVER_TOML).map_err(|e| format!("config/recover.toml: {e}"))
}

/// What the bot knows now, for the judgement: the parts of the world it reads, so a test builds
/// one by hand.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Now {
    pub dimension: String,
    pub feet: [f64; 3],
    pub server_tick: u64,
    /// Each item held now.
    pub held: BTreeMap<ItemKind, i64>,
    pub reached: Option<Stage>,
    /// The dimension's lowest block y, if known.
    pub min_y: Option<i32>,
    /// Hostile mobs seen within `pack_radius` of the death's place.
    pub pack: Vec<EntityKind>,
    /// Lava memory holds within `lava_near` of the death's feet cell.
    pub lava_near: bool,
    /// Sculk memory holds within `sculk_near` of it.
    pub sculk_near: bool,
    /// Armour pieces held now (worn or carried), and whether it is night now.
    pub armour: i64,
    pub night: bool,
    /// A pickaxe is held, or a stocked cache shows one (approach 9): a shooter's kill in a cave
    /// is gone back to under rock.
    pub can_dig: bool,
}

impl Now {
    pub fn of(rules: &Rules, w: &World, died: &DiedAt) -> Self {
        let mut held: BTreeMap<ItemKind, i64> = BTreeMap::new();
        for (k, n) in w.inventory.slots.values() {
            *held.entry(*k).or_insert(0) += i64::from(*n);
        }
        Self {
            dimension: w
                .dimension
                .as_ref()
                .map(|d| d.name.clone())
                .unwrap_or_default(),
            feet: w.body.map_or(died.pos, |b| b.pos),
            server_tick: w.session.server_ticks,
            held,
            reached: w.stage_reached,
            min_y: w.dimension.as_ref().and_then(|d| d.min_y),
            pack: pack_at(rules, w, died.pos),
            lava_near: seen_near(w, died, rules.danger.lava_near, &LAVA),
            sculk_near: seen_near(w, died, rules.danger.sculk_near, &SCULK),
            armour: w
                .inventory
                .slots
                .values()
                .filter(|(k, _)| armour(*k))
                .map(|(_, n)| i64::from(*n))
                .sum(),
            night: w.is_night().unwrap_or(false),
            can_dig: holds_pickaxe(w),
        }
    }
}

/// Hostile mobs seen within `pack_radius` of `at`.
pub fn pack_at(rules: &Rules, w: &World, at: [f64; 3]) -> Vec<EntityKind> {
    w.entities
        .values()
        .filter(|e| !e.dead && crate::defend::hostile(e.kind))
        .filter(|e| dist(e.pos, at) <= rules.danger.pack_radius)
        .filter(|e| crate::seen::entity_seen(w, e))
        .map(|e| e.kind)
        .collect()
}

const LAVA: [data::BlockKind; 1] = [data::BlockKind::Lava];

/// The deep dark's blocks: a sensor or a shrieker that hears the bot calls the warden.
const SCULK: [data::BlockKind; 6] = [
    data::BlockKind::Sculk,
    data::BlockKind::SculkVein,
    data::BlockKind::SculkSensor,
    data::BlockKind::CalibratedSculkSensor,
    data::BlockKind::SculkShrieker,
    data::BlockKind::SculkCatalyst,
];

/// An armour piece: a helmet, chestplate, leggings or boots of any material.
pub fn armour(k: ItemKind) -> bool {
    k.name().is_some_and(|n| {
        ["_helmet", "_chestplate", "_leggings", "_boots"]
            .iter()
            .any(|s| n.ends_with(s))
    })
}

/// Whether memory holds one of `kinds` (seen exposed) within `r` of the death's feet cell.
fn seen_near(w: &World, died: &DiedAt, r: i32, kinds: &[data::BlockKind]) -> bool {
    let (x, y, z) = path::feet_cell(died.pos);
    (-r..=r).any(|dx| {
        (-r..=r).any(|dy| {
            (-r..=r).any(|dz| {
                crate::seen::seen(w, (x + dx, y + dy, z + dz)).is_some_and(|k| kinds.contains(&k))
            })
        })
    })
}

/// The killer's kind, from the death message's killer (`entity.minecraft.zombie` read as
/// `zombie`, protocol::nbt::death).
pub fn killer_kind(died: &DiedAt) -> Option<EntityKind> {
    died.by.as_deref().and_then(EntityKind::from_name)
}

pub fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt()
}

/// Why a recovery is refused.
#[derive(Clone, Debug, PartialEq)]
pub enum Refusal {
    /// The death's key says the drops are gone (lava, fire, the void): its reason.
    Gone(String),
    /// Below the world's floor: the drops fell out of it.
    Void,
    /// The killer is one whose place is never gone back to: its reason.
    Killer(String),
    /// Lava memory holds at the place.
    Lava,
    /// Sculk memory holds at the place: the deep dark.
    Sculk,
    /// A hostile mob killed the bot under the open sky at night, and it is night still: the
    /// same danger waits there, and the bot is no better armed than when it died. Its reason.
    Dark(String),
    /// The death was in another dimension.
    Elsewhere(String),
    /// Nothing fell that a stage ahead is short of.
    Nothing,
    /// What fell is worth no more ticks than the walk costs.
    NotWorth { value: f64, cost: f64 },
    /// The walk would end past the window (with its margin).
    Window { cost: f64, left: u64 },
}

impl Refusal {
    pub fn text(&self) -> String {
        match self {
            Refusal::Gone(why) => why.clone(),
            Refusal::Void => "the death was below the world's floor".to_owned(),
            Refusal::Killer(why) => why.clone(),
            Refusal::Lava => "lava memory holds at the death's place".to_owned(),
            Refusal::Sculk => "sculk memory holds at the death's place: the deep dark".to_owned(),
            Refusal::Dark(why) => why.clone(),
            Refusal::Elsewhere(d) => format!("the death was in {d}"),
            Refusal::Nothing => "nothing fell that a stage ahead is short of".to_owned(),
            Refusal::NotWorth { value, cost } => {
                format!("worth {value:.0} ticks, not more than the trip's {cost:.0} times the risk")
            }
            Refusal::Window { cost, left } => {
                format!("a walk of {cost:.0} ticks against {left} left of the drops' window")
            }
        }
    }
}

/// What the judgement says of one death.
#[derive(Clone, Debug, PartialEq)]
pub enum Judgement {
    /// Worth the walk and inside the window: its worth, cost, window left and the worth's parts.
    Go {
        value: f64,
        cost: f64,
        left: u64,
        parts: Vec<(String, f64)>,
        /// A guarded trip (a cave or a deep place): ended at the first hit. Its reason.
        guard: Option<String>,
    },
    Refuse(Refusal),
}

/// The base counts a list of held stacks stands for: each worth row's item (a `#tag` sums its
/// members), with what counts as it.
fn bases(
    worth: &[structures::Worth],
    counts_as: &[structures::CountsAs],
    held: &BTreeMap<ItemKind, i64>,
) -> BTreeMap<String, i64> {
    let count = |name: &str| -> i64 {
        match name.strip_prefix('#') {
            Some(tag) => data::generated::tags::item_tag(tag).map_or(0, |items| {
                items
                    .iter()
                    .map(|k| held.get(k).copied().unwrap_or(0))
                    .sum()
            }),
            None => ItemKind::from_name(name)
                .and_then(|k| held.get(&k).copied())
                .unwrap_or(0),
        }
    };
    let mut out: BTreeMap<String, i64> = BTreeMap::new();
    for row in worth {
        *out.entry(row.item.clone()).or_insert(0) += count(&row.item);
    }
    for row in counts_as {
        let n = count(&row.item);
        for (base, per) in &row.counts {
            *out.entry(base.clone()).or_insert(0) += n * per;
        }
    }
    out
}

/// Hunger points of the safe foods the structures' `[food]` row lists.
fn food_points(food: &structures::Food, held: &BTreeMap<ItemKind, i64>) -> i64 {
    food.items
        .iter()
        .filter_map(|n| ItemKind::from_name(n))
        .filter_map(|k| {
            let f = data::generated::item_props::food_of(k)?;
            Some(held.get(&k).copied().unwrap_or(0) * i64::from(f.nutrition))
        })
        .sum()
}

fn before(reached: Option<Stage>, until: &str) -> bool {
    match Stage::from_name(until) {
        Some(u) => reached.is_none_or(|r| r < u),
        None => false,
    }
}

/// What fell is worth, in ticks: over each worth row the run is short of before its `until`,
/// what fell (less what is held again) capped at the shortfall, times the row's ticks; and the
/// food the same way. With its parts, for the ledger.
pub fn value(
    rules: &Rules,
    worth: &structures::Rules,
    fell: &BTreeMap<ItemKind, i64>,
    now: &Now,
) -> (f64, Vec<(String, f64)>) {
    let rows: Vec<structures::Worth> = worth
        .worth
        .iter()
        .chain(rules.worth.iter())
        .cloned()
        .collect();
    let counts: Vec<structures::CountsAs> = worth
        .counts_as
        .iter()
        .chain(rules.counts_as.iter())
        .cloned()
        .collect();
    let lost = bases(&rows, &counts, fell);
    let have = bases(&rows, &counts, &now.held);
    let mut ticks = 0.0;
    let mut parts = Vec::new();
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    for row in &rows {
        if row.ticks <= 0.0 || !before(now.reached, &row.until) || !seen.insert(&row.item) {
            continue;
        }
        let held = have.get(&row.item).copied().unwrap_or(0);
        let short = (row.want - held).max(0);
        let back = lost.get(&row.item).copied().unwrap_or(0).min(short);
        if back > 0 {
            #[allow(clippy::cast_precision_loss)]
            let t = back as f64 * row.ticks;
            ticks += t;
            parts.push((row.item.clone(), t));
        }
    }
    if before(now.reached, &worth.food.until) {
        let short = (worth.food.want - food_points(&worth.food, &now.held)).max(0);
        let back = food_points(&worth.food, fell).min(short);
        if back > 0 {
            #[allow(clippy::cast_precision_loss)]
            let t = back as f64 * worth.food.ticks_per_point;
            ticks += t;
            parts.push(("food".to_owned(), t));
        }
    }
    (ticks, parts)
}

/// The walk back's cost in ticks: the straight line from the feet times `ticks_per_block`.
pub fn cost(rules: &Rules, died: &DiedAt, now: &Now) -> f64 {
    dist(now.feet, died.pos) * rules.walk.ticks_per_block
}

/// The night rule: a hostile killer under the open sky at night, while it is night still,
/// refuses the trip (the night's spawns stand on all open ground, and the window of 6,000
/// ticks is shorter than a night), unless the bot now holds more armour than it died with.
///
/// The cave rule it replaces (round 5, race 46947567011: 26 of 32 deaths refused, no trip ran)
/// refused every death in a cave; a death there is now a guarded trip (`guard`) instead.
pub fn dark(died: &DiedAt, now: &Now) -> Option<String> {
    let worn_then: i64 = died
        .held
        .iter()
        .filter(|(k, _)| armour(*k))
        .map(|(_, n)| i64::from(*n))
        .sum();
    if now.armour > worn_then {
        return None;
    }
    let night_then = died.day_time.is_some_and(world::time::is_night);
    let k = killer_kind(died)
        .filter(|k| crate::defend::hostile(*k))
        .filter(|_| died.open_sky && night_then && now.night)?;
    Some(format!(
        "killed by a {k:?} at night, and it is night still; {} armour now against {worn_then} \
         at the death",
        now.armour
    ))
}

/// Whether a trip is guarded, and why: a death under no open sky or `deep` under sea level is in
/// the caves, where the dark that killed the bot still spawns mobs. A guarded trip is taken, but
/// ends at the first hit by an entity on the way (`Plan::recover_hurt`): the cause is still there.
pub fn guard(rules: &Rules, died: &DiedAt) -> Option<String> {
    let deep_y = rules.danger.sea_level - rules.danger.deep;
    if died.pos[1] < f64::from(deep_y) {
        Some(format!("deep: y {:.0}, under {deep_y}", died.pos[1]))
    } else if !died.open_sky {
        Some("under no open sky".to_owned())
    } else {
        None
    }
}

/// The judgement of one death (see the module's head). A mob pack at the place is not judged
/// here: the trip waits for it while the window lasts.
pub fn judge(rules: &Rules, worth: &structures::Rules, died: &DiedAt, now: &Now) -> Judgement {
    if let Some((_, why)) = died
        .key
        .as_ref()
        .and_then(|k| rules.danger.refuse.iter().find(|(key, _)| key == k))
    {
        return Judgement::Refuse(Refusal::Gone(why.clone()));
    }
    if let Some((_, why)) = died
        .by
        .as_ref()
        .and_then(|b| rules.danger.refuse_killers.iter().find(|(k, _)| k == b))
    {
        return Judgement::Refuse(Refusal::Killer(why.clone()));
    }
    if now.min_y.is_some_and(|m| died.pos[1] < f64::from(m)) {
        return Judgement::Refuse(Refusal::Void);
    }
    if died.dimension != now.dimension {
        return Judgement::Refuse(Refusal::Elsewhere(died.dimension.clone()));
    }
    if now.lava_near {
        return Judgement::Refuse(Refusal::Lava);
    }
    if now.sculk_near {
        return Judgement::Refuse(Refusal::Sculk);
    }
    if let Some(why) = dark(died, now) {
        return Judgement::Refuse(Refusal::Dark(why));
    }
    let shooter = guard(rules, died).and_then(|g| {
        died.by
            .as_ref()
            .and_then(|b| rules.danger.refuse_guarded.iter().find(|(k, _)| k == b))
            .map(|(_, why)| (g, why.clone()))
    });
    // With a pickaxe to dig with (held, or in the cache), a shooter's kill is gone back to under
    // rock (approach 9: race 47241013581 refused 21 of its 36 judged deaths so).
    if let Some((g, why)) = &shooter
        && !(now.can_dig && rules.cover.is_some())
    {
        return Judgement::Refuse(Refusal::Killer(format!("{why} (guarded: {g})")));
    }
    let fell: BTreeMap<ItemKind, i64> =
        died.held.iter().map(|(k, n)| (*k, i64::from(*n))).collect();
    let (value, parts) = value(rules, worth, &fell, now);
    if value <= 0.0 {
        return Judgement::Refuse(Refusal::Nothing);
    }
    let cost = cost(rules, died, now);
    if value <= cost * rules.walk.risk {
        return Judgement::Refuse(Refusal::NotWorth { value, cost });
    }
    let age = now.server_tick.saturating_sub(died.server_tick);
    let left = rules.window.lifetime.saturating_sub(age);
    #[allow(clippy::cast_precision_loss)]
    if cost + rules.window.margin as f64 >= left as f64 {
        return Judgement::Refuse(Refusal::Window { cost, left });
    }
    Judgement::Go {
        value,
        cost,
        left,
        parts,
        guard: guard(rules, died).map(|g| match &shooter {
            Some(_) => format!("{g}; covered: a shooter's kill, dug to under rock"),
            None => g,
        }),
    }
}

/// What ends a trip for the bot's own safety, and why: health at or under the reserve (any
/// trip), or a hit by an entity since a guarded trip began (the cave's danger is still there).
/// The planner's own choice (a defence, an escape) takes over; the bot does not walk on in.
pub fn recover_hurt(w: &World, rules: &Rules, trip: &Trip) -> Option<String> {
    let health = w.player.health?;
    if rules.danger.reserve > 0.0 && health <= rules.danger.reserve {
        return Some(format!(
            "health {health:.1} at or under the trip's reserve {}",
            rules.danger.reserve
        ));
    }
    let g = trip.guard.as_ref()?;
    let (by, kind) = w
        .hits
        .iter()
        .filter(|h| h.at_tick >= trip.began_server)
        .find_map(|h| h.cause.map(|k| (k, &h.damage_type)))?;
    Some(format!(
        "hit by a {by:?} ({kind}) on a guarded trip ({g}): the cause is still there; health \
         {health:.1}"
    ))
}

/// Whether any pickaxe is held (worn slots and carried alike).
pub fn holds_pickaxe(w: &World) -> bool {
    w.inventory
        .slots
        .values()
        .any(|(k, n)| *n > 0 && k.name().is_some_and(|s| s.ends_with("_pickaxe")))
}

/// A recovery in hand.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Trip {
    pub died: DiedAt,
    /// The world tick it began.
    pub began: u64,
    pub cost: f64,
    /// Each item held when it began: what came back is the rise over it.
    pub held_before: Vec<(ItemKind, i64)>,
    pub walks: u32,
    pub walked: bool,
    pub best: Option<f64>,
    pub strikes: u32,
    pub retry_at: u64,
    /// The danger's wait is said once a wait.
    pub paused: bool,
    /// When the wait in hand began, and the ticks waited in all (not counted against the cost).
    #[serde(default)]
    pub paused_at: u64,
    #[serde(default)]
    pub waited: u64,
    /// The drop walked to now: its entity id and when the walk to it began.
    pub drop: Option<(i32, u64)>,
    /// Drops given up (walked to past `pickup_ticks`).
    pub given_up: BTreeSet<i32>,
    /// Drops walked to.
    pub drops: u32,
    /// The drop last walked onto its own cell (after a walk beside it left it lying).
    #[serde(default)]
    pub onto: Option<i32>,
    /// The death's drops seen near the place, by entity id, and those the bot picked up
    /// (`take_item_entity` naming it): what came back, counted exactly.
    #[serde(default)]
    pub known: BTreeMap<i32, (ItemKind, i32)>,
    #[serde(default)]
    pub picked: BTreeMap<i32, (ItemKind, i32)>,
    /// The planner's trail as it stood at the death (the way the body walked there), and the
    /// next point of it a walk may take.
    #[serde(default)]
    pub trail: Vec<[f64; 3]>,
    #[serde(default)]
    pub trail_at: usize,
    /// A guarded trip's reason (a cave, a deep place): its first hit by an entity ends it.
    #[serde(default)]
    pub guard: Option<String>,
    /// The server tick it began: hits since then count against a guarded trip.
    #[serde(default)]
    pub began_server: u64,
    /// The feet when it began (the respawn's place, on the surface): the way back's end.
    #[serde(default)]
    pub start: Option<[f64; 3]>,
    /// A shooter's kill (approach 9): the last `[cover] near` blocks are dug under rock.
    #[serde(default)]
    pub covered: bool,
}

/// The way back out after a guarded trip that ended with no pickaxe held and the feet under its
/// start: a walk back to the start over the ground the trip just walked.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Back {
    pub to: [f64; 3],
    pub began: u64,
    /// Ticks it may take: its distance at `ticks_per_block` times `overrun`.
    pub budget: f64,
    pub walked: bool,
    pub best: Option<f64>,
    pub strikes: u32,
}

/// The planner's recovery state.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RecoverState {
    /// The server tick of the last death judged: each death is judged once.
    pub judged: Option<u64>,
    pub trip: Option<Trip>,
    /// Deaths judged, taken, refused, trips over with something back, items back in all.
    pub deaths: u32,
    pub taken: u32,
    pub refused: u32,
    pub recovered: u32,
    pub items_back: i64,
    /// The rules' read failure is said once.
    pub rules_noted: bool,
    /// The way back out in hand.
    #[serde(default)]
    pub back: Option<Back>,
    /// The pickaxe cache (`cache`, approach 8).
    #[serde(default)]
    pub cache: crate::cache::CacheState,
    /// Stretches of tunnel dug toward a death's place (approach 8).
    #[serde(default)]
    pub digs: u32,
}

fn fmt_cell(c: Cell) -> String {
    format!("({}, {}, {})", c.0, c.1, c.2)
}

fn fmt_held(held: &[(ItemKind, i32)]) -> String {
    if held.is_empty() {
        return "nothing".to_owned();
    }
    held.iter()
        .map(|(k, n)| format!("{n} {}", k.name().unwrap_or("?")))
        .collect::<Vec<_>>()
        .join(", ")
}

fn fmt_parts(parts: &[(String, f64)]) -> String {
    parts
        .iter()
        .map(|(n, t)| format!("{n} {t:.0}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Armour kinds, for the re-equip's note.
const ARMOUR: [ItemKind; 4] = [
    ItemKind::IronHelmet,
    ItemKind::IronChestplate,
    ItemKind::IronLeggings,
    ItemKind::IronBoots,
];

impl Plan {
    /// The one call site, as the planner chooses a task: a death not yet judged is judged, and
    /// a recovery in hand takes its next step. Answers the task and whether it is the
    /// recovery's (then the chest and structure gates are passed over: drops despawn, a chest
    /// keeps). The always-rows chosen (a defence, an escape, a meal, a portal) go ahead.
    pub fn recover_gate(&mut self, w: &World, chosen: Task, tick: u64) -> (Task, bool) {
        if matches!(
            chosen,
            Task::Defend(_)
                | Task::Escape(_)
                | Task::Swim(..)
                | Task::Eat(_)
                | Task::Enter(_)
                | Task::Dragon(_)
        ) {
            return (chosen, false);
        }
        let Some(rules) = self.recover_rules(tick) else {
            return (chosen, false);
        };
        self.recover_judge(w, &rules, tick);
        if let Some(t) = self.recover_trip(w, &rules, tick) {
            return (t, true);
        }
        match self.recover_back(w, &rules, tick) {
            Some(t) => (t, true),
            None => (chosen, false),
        }
    }

    /// The way back's next walk: over once within `arrive_range` of its end, past its budget,
    /// or at `walks` walks that ended no nearer; each noted.
    fn recover_back(&mut self, w: &World, rules: &Rules, tick: u64) -> Option<Task> {
        let back = self.recover.back.clone()?;
        let feet = w.body?.pos;
        let off = dist(feet, back.to);
        let spent = tick.saturating_sub(back.began) as f64;
        let mut strikes = back.strikes;
        if back.walked && back.best.is_some_and(|b| off > b - rules.walk.nearer) {
            strikes += 1;
        }
        let over = if off <= rules.walk.arrive_range {
            Some(format!("back at the trip's start, {off:.0} blocks off"))
        } else if spent > back.budget {
            Some(format!(
                "{spent:.0} ticks spent against {:.0}, {off:.0} blocks off",
                back.budget
            ))
        } else if strikes >= rules.walk.walks {
            Some(format!(
                "{strikes} walks came no nearer, {off:.0} blocks off"
            ))
        } else {
            None
        };
        if let Some(why) = over {
            self.recover.back = None;
            self.note(tick, "recovery way back over".to_owned(), why);
            return None;
        }
        let target = path::feet_cell(back.to);
        let mut walk = Walk::far(target, rules.walk.arrive_range, tick);
        if !walk.route_now(w, tick) {
            self.recover.back = None;
            self.note(
                tick,
                "recovery way back over".to_owned(),
                format!(
                    "no route to {}: {:?}, {off:.0} blocks off",
                    fmt_cell(target),
                    walk.route
                ),
            );
            return None;
        }
        if let Some(b) = self.recover.back.as_mut() {
            b.walked = true;
            b.strikes = strikes;
            b.best = Some(b.best.map_or(off, |x| x.min(off)));
        }
        self.note(
            tick,
            format!("recovery way back: to {}", fmt_cell(target)),
            format!("{off:.0} blocks off, {:?} route", walk.route),
        );
        Some(Task::Explore(walk))
    }

    /// An always-row (a defence, an escape, a meal) cuts the task in hand, named `cut`: a
    /// recovery walk cut so did not end no nearer on its own, so it is not a strike. Race
    /// 47056463014 rs-l00-b06's trip ended at three strikes, each a walk cut by a retreat from a
    /// creeper; 5 of that race's 13 strikes followed a cut walk.
    pub fn recover_cut(&mut self, cut: &str, tick: u64) {
        if cut == "explore"
            && let Some(b) = self.recover.back.as_mut()
        {
            b.walked = false;
        }
        let Some(t) = self.recover.trip.as_mut() else {
            return;
        };
        if !t.walked || cut != "explore" {
            return;
        }
        t.walked = false;
        self.note(
            tick,
            "recovery walk cut".to_owned(),
            "by an always-row: not a strike; the walk is begun again after it".to_owned(),
        );
    }

    fn recover_rules(&mut self, tick: u64) -> Option<Rules> {
        match rules() {
            Ok(r) => Some(r),
            Err(e) => {
                if !self.recover.rules_noted {
                    self.recover.rules_noted = true;
                    self.note(
                        tick,
                        format!("recovery rules unreadable: {e}"),
                        "no recovery after a death".to_owned(),
                    );
                }
                None
            }
        }
    }

    /// A death not yet judged: judged, noted, and a trip begun when taken.
    fn recover_judge(&mut self, w: &World, rules: &Rules, tick: u64) {
        let Some(died) = w.died_at.clone() else {
            return;
        };
        if self.recover.judged == Some(died.server_tick) || w.death.is_some() || w.body.is_none() {
            return;
        }
        // Judged once the respawn's health has come: a judgement at the dead body's 0 began a
        // trip the reserve ended at once (races 47099898451 rs-l02-b01, 47147888372: 2 of 7
        // reserve ends were "health 0.0, 0 ticks since the death").
        if w.player.health.is_some_and(|h| h <= 0.0) {
            return;
        }
        self.recover.judged = Some(died.server_tick);
        self.recover.deaths += 1;
        // A way back from before this death leads from a place the body has left.
        self.recover.back = None;
        let place = fmt_cell(path::feet_cell(died.pos));
        let killer = died
            .by
            .clone()
            .or_else(|| died.key.clone())
            .unwrap_or_default();
        // A trip still in hand from an earlier death is over: its drops are not these.
        if let Some(old) = self.recover.trip.clone() {
            self.recover_end(w, &old, tick, "a newer death".to_owned());
        }
        let worth = match structures::rules() {
            Ok(r) => r,
            Err(e) => {
                self.recover.refused += 1;
                self.note(
                    tick,
                    format!("recovery refused at {place}"),
                    format!("the worth table could not be read: {e}"),
                );
                return;
            }
        };
        let mut now = Now::of(rules, w, &died);
        now.can_dig = now.can_dig || self.cache_ready(w);
        // The trail to the death: the points kept before it (a point taken after the respawn,
        // at the respawn's place, is not the way there).
        let mut trail = self.trail.clone();
        while trail.last().is_some_and(|p| {
            dist(*p, now.feet) < rules.walk.trail_leg && dist(*p, died.pos) > rules.walk.trail_leg
        }) {
            trail.pop();
        }
        match judge(rules, &worth, &died, &now) {
            Judgement::Refuse(r) => {
                self.recover.refused += 1;
                // Every judgement says its worth and cost, refused or taken.
                let fell: BTreeMap<ItemKind, i64> =
                    died.held.iter().map(|(k, n)| (*k, i64::from(*n))).collect();
                let (v, parts) = value(rules, &worth, &fell, &now);
                let c = cost(rules, &died, &now);
                self.note(
                    tick,
                    format!("recovery refused at {place} ({killer})"),
                    format!(
                        "{}; worth {v:.0} ticks ({}) against a trip of {c:.0} times the risk {}; \
                         held {}",
                        r.text(),
                        fmt_parts(&parts),
                        rules.walk.risk,
                        fmt_held(&died.held)
                    ),
                );
            }
            Judgement::Go {
                value,
                cost,
                left,
                parts,
                guard,
            } => {
                self.recover.taken += 1;
                self.note(
                    tick,
                    format!(
                        "recovery taken{}: back to {place} ({killer})",
                        if guard.is_some() { ", guarded" } else { "" }
                    ),
                    format!(
                        "worth {value:.0} ticks ({}) against a trip of {cost:.0} times the risk \
                         {}, {left} ticks left of the drops' window; held {}{}",
                        fmt_parts(&parts),
                        rules.walk.risk,
                        fmt_held(&died.held),
                        guard
                            .as_ref()
                            .map(|g| format!("; guarded ({g}): the first hit ends it"))
                            .unwrap_or_default()
                    ),
                );
                let guard_covered = guard.as_ref().is_some_and(|g| g.contains("covered:"));
                self.recover.trip = Some(Trip {
                    died,
                    began: tick,
                    cost,
                    held_before: now.held.into_iter().collect(),
                    walks: 0,
                    walked: false,
                    best: None,
                    strikes: 0,
                    retry_at: 0,
                    paused: false,
                    paused_at: 0,
                    waited: 0,
                    drop: None,
                    given_up: BTreeSet::new(),
                    drops: 0,
                    onto: None,
                    known: BTreeMap::new(),
                    picked: BTreeMap::new(),
                    trail,
                    trail_at: 0,
                    guard,
                    began_server: w.session.server_ticks,
                    start: Some(now.feet),
                    covered: guard_covered,
                });
            }
        }
    }

    /// The trip in hand, a step at each idle choice: over at the window's close, waiting under
    /// danger or a pack at the place, a far walk there, then each seen drop walked onto.
    fn recover_trip(&mut self, w: &World, rules: &Rules, tick: u64) -> Option<Task> {
        self.recover_count(w, rules);
        let trip = self.recover.trip.clone()?;
        let age = w.session.server_ticks.saturating_sub(trip.died.server_tick);
        if age >= rules.window.lifetime {
            let why = format!("the drops' window closed ({age} ticks since the death)");
            self.recover_end(w, &trip, tick, why);
            return None;
        }
        let dim = w.dimension.as_ref().map(|d| d.name.clone());
        if dim.as_deref() != Some(trip.died.dimension.as_str()) {
            let why = format!(
                "left {} for {}",
                trip.died.dimension,
                dim.unwrap_or_default()
            );
            self.recover_end(w, &trip, tick, why);
            return None;
        }
        if let Some(why) = recover_hurt(w, rules, &trip) {
            self.recover_end(w, &trip, tick, why);
            return None;
        }
        let feet = w.body?.pos;
        // Under danger the trip waits (the planner's own choice goes ahead: a defence, an
        // escape); said once a wait.
        let danger = self.recover_danger(w).or_else(|| {
            let pack = pack_at(rules, w, trip.died.pos);
            let killer = killer_kind(&trip.died).filter(|k| pack.contains(k));
            if pack.len() >= rules.danger.pack {
                Some(format!(
                    "{} hostile mobs seen at the death's place ({pack:?})",
                    pack.len()
                ))
            } else {
                killer.map(|k| format!("the killer's kind ({k:?}) seen at the death's place"))
            }
        });
        if let Some(why) = danger {
            if !trip.paused {
                if let Some(t) = self.recover.trip.as_mut() {
                    t.paused = true;
                    t.paused_at = tick;
                }
                self.note(
                    tick,
                    format!(
                        "recovery waits: {} ticks of the window left",
                        rules.window.lifetime - age
                    ),
                    why,
                );
            }
            return None;
        }
        // A wait is bounded by the window, not by the walk's cost: race 46905476005 rs-l01-b00 and
        // race 46889956217 rs-l00-b06 were ended by the overrun while held by their killer's kind
        // with the window still open, the wait counted as walking.
        let mut waited = trip.waited;
        if trip.paused
            && let Some(t) = self.recover.trip.as_mut()
        {
            t.paused = false;
            t.waited += tick.saturating_sub(t.paused_at);
            waited = t.waited;
        }
        let trip = Trip { waited, ..trip };
        let off = dist(feet, trip.died.pos);
        if off <= rules.walk.scatter {
            if let Some(t) = self.recover_drop(w, rules, &trip, tick) {
                return Some(t);
            }
            if off <= rules.walk.arrive_range || trip.drops > 0 {
                let why = format!("no drop left in sight within {} blocks", rules.walk.scatter);
                self.recover_end(w, &trip, tick, why);
                return None;
            }
        }
        // No pickaxe held: the cache's first (approach 8), when the detour is within its rule.
        if let Some(t) = self.cache_fetch(w, rules, Some((trip.died.pos, off)), tick) {
            return Some(t);
        }
        // A covered trip (approach 9): near the shooter's kill, dug under rock; with no pickaxe
        // (the cache's fetch given up) it is over.
        if trip.covered
            && let Some(cover) = rules.cover.as_ref()
            && off <= cover.near
        {
            if !holds_pickaxe(w) {
                self.recover_end(w, &trip, tick, "a covered trip with no pickaxe".to_owned());
                return None;
            }
            let target = path::feet_cell(trip.died.pos);
            if let Some(t) = self.tunnel_toward_covered(
                w,
                target,
                ("the death's place", "a shooter's kill: dug under rock"),
                tick,
            ) {
                self.recover.digs += 1;
                if let Some(tr) = self.recover.trip.as_mut() {
                    tr.walks += 1;
                    tr.walked = true;
                    tr.best = Some(tr.best.map_or(off, |b| b.min(off)));
                }
                self.note(
                    tick,
                    format!("recovery covered dig toward {}", fmt_cell(target)),
                    format!(
                        "{off:.0} blocks off, within {} of a shooter's kill",
                        cover.near
                    ),
                );
                return Some(t);
            }
        }
        self.recover_walk(w, rules, &trip, off, tick)
    }

    /// The nearest seen drop within `scatter` of the place, walked onto; one walked to past
    /// `pickup_ticks` is given up.
    fn recover_drop(&mut self, w: &World, rules: &Rules, trip: &Trip, tick: u64) -> Option<Task> {
        let feet = w.body?.pos;
        // A drop still lying after its two walks (beside it, then onto its cell: race 46889956217
        // rs-l00-b08's pickaxe under water had no path, and a walk retried every 20 ticks turned
        // the heading twelve times into a relocation), or walked to past `pickup_ticks`, is
        // given up.
        if let Some((id, since)) = trip.drop
            && w.entities.get(&id).is_some_and(|e| !e.dead)
        {
            let long = tick.saturating_sub(since) > rules.walk.pickup_ticks;
            let walked = trip.onto == Some(id);
            if long || walked {
                if let Some(t) = self.recover.trip.as_mut() {
                    t.given_up.insert(id);
                    t.drop = None;
                }
                self.note(
                    tick,
                    format!("recovery drop given up: {id}"),
                    if long {
                        format!("walked to for over {} ticks", rules.walk.pickup_ticks)
                    } else {
                        "still lying after a walk beside it and one onto its cell".to_owned()
                    },
                );
            }
        }
        let given_up = self
            .recover
            .trip
            .as_ref()
            .map(|t| t.given_up.clone())
            .unwrap_or_default();
        let (id, e) = w
            .entities
            .iter()
            .filter(|(id, e)| {
                !e.dead
                    && e.kind == EntityKind::Item
                    && !given_up.contains(id)
                    && dist(e.pos, trip.died.pos) <= rules.walk.scatter
                    && crate::seen::entity_seen(w, e)
            })
            .min_by(|a, b| {
                dist(a.1.pos, feet)
                    .total_cmp(&dist(b.1.pos, feet))
                    .then(a.0.cmp(b.0))
            })?;
        let (kind, n) = e.item().unwrap_or((ItemKind::Air, 0));
        let cell = path::feet_cell(e.pos);
        let same = trip.drop.is_some_and(|(d, _)| d == *id);
        // A walk beside the drop that left it lying (its cell's octile range is wider than the
        // touch box: the model's walk stood 1.9 blocks off) is followed by one onto its cell. Each
        // walk is noted: its note is the walk task's reason in the ledger.
        let onto = same;
        if let Some(t) = self.recover.trip.as_mut() {
            if onto {
                t.onto = Some(*id);
            } else {
                t.drop = Some((*id, tick));
                t.drops += 1;
            }
        }
        self.note(
            tick,
            format!(
                "recovery drop{}: {n} {} at {}",
                if onto { ", onto its cell" } else { "" },
                kind.name().unwrap_or("?"),
                fmt_cell(cell)
            ),
            format!(
                "seen {:.1} blocks from the death's place, {:.1} from the feet",
                dist(e.pos, trip.died.pos),
                dist(e.pos, feet)
            ),
        );
        let goal = if same {
            Goal::Block { pos: cell }
        } else {
            Goal::Pickup {
                pos: cell,
                range: path::DIAGONAL_COST,
                rise: 1,
            }
        };
        Some(Task::Explore(Walk::new(cell, goal, Arrive::Goal, tick)))
    }

    /// The far walk to the place, under the progress invariant (structures' own: strikes for a
    /// walk ending no nearer or no way found, given up past `overrun` times its cost).
    fn recover_walk(
        &mut self,
        w: &World,
        rules: &Rules,
        trip: &Trip,
        off: f64,
        tick: u64,
    ) -> Option<Task> {
        let spent = tick.saturating_sub(trip.began).saturating_sub(trip.waited) as f64;
        if trip.cost > 0.0 && spent > trip.cost * rules.walk.overrun {
            let why = format!(
                "{spent:.0} ticks spent against a cost of {:.0}, {off:.0} blocks off ({} waited)",
                trip.cost, trip.waited
            );
            self.recover_end(w, trip, tick, why);
            return None;
        }
        let mut strikes = trip.strikes;
        if trip.walked
            && let Some(t) = self.recover.trip.as_mut()
        {
            t.walked = false;
        }
        if trip.walked
            && let Some(best) = trip.best
            && off > best - rules.walk.nearer
        {
            strikes += 1;
            self.note(
                tick,
                "recovery walk ended no nearer".to_owned(),
                format!(
                    "{off:.0} blocks off, the nearest a walk began {best:.0}; strike {strikes} of {}",
                    rules.walk.walks
                ),
            );
            if let Some(t) = self.recover.trip.as_mut() {
                t.strikes = strikes;
            }
            if strikes >= rules.walk.walks {
                let why = format!("{strikes} walks or searches came no nearer");
                self.recover_end(w, trip, tick, why);
                return None;
            }
        }
        if tick < trip.retry_at {
            return None;
        }
        let target = path::feet_cell(trip.died.pos);
        let mut walk = Walk::far(target, rules.walk.arrive_range, tick);
        let way = walk.route_now(w, tick);
        // No route found all the way: the way the body walked there (the trail) is followed
        // instead, the furthest point along it within a leg of the feet. Race 46905476005: four
        // of twelve trips ended "no nearer" with their deaths in caves (y -35 to 6) a far search
        // over unknown ground did not reach.
        if walk.route != Some(path::Status::Found)
            && let Some(t) = self.recover_trail_walk(w, rules, trip, off, tick)
        {
            return Some(t);
        }
        // Still no route all the way and a pickaxe held: a tunnel dug toward the place (approach
        // 8: races 47179016989 and 47192932233's cave deaths were reachable only by digging).
        if walk.route != Some(path::Status::Found)
            && holds_pickaxe(w)
            && let Some(t) = self.recover_dig(w, trip, off, tick)
        {
            return Some(t);
        }
        if way {
            let steps = walk.waypoints.as_ref().map_or(0, Vec::len);
            if let Some(t) = self.recover.trip.as_mut() {
                t.walks += 1;
                t.walked = true;
                t.best = Some(t.best.map_or(off, |b| b.min(off)));
            }
            self.note(
                tick,
                format!("recovery walk: to {}", fmt_cell(target)),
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
        if strikes >= rules.walk.walks {
            let why = format!(
                "no route there: {:?} after {} expansions, {strikes} searches or walks came no nearer",
                walk.route, walk.expanded
            );
            self.recover_end(w, trip, tick, why);
            return None;
        }
        if let Some(t) = self.recover.trip.as_mut() {
            t.strikes = strikes;
            t.retry_at = tick + crate::walk::FAR_RETRY_TICKS;
        }
        self.note(
            tick,
            format!("recovery walk: no way yet to {}", fmt_cell(target)),
            format!(
                "{:?} after {} expansions, {off:.0} blocks off; strike {strikes} of {}, searched \
                 again in {} ticks",
                walk.route,
                walk.expanded,
                rules.walk.walks,
                crate::walk::FAR_RETRY_TICKS
            ),
        );
        None
    }

    /// A stretch of the travel tunnel toward the death's place (`tunnel_toward`: its own
    /// progress invariant blocks refused steps and gives up a tunnel that stops coming nearer),
    /// counted as a walk for the trip's strikes; noted.
    fn recover_dig(&mut self, w: &World, trip: &Trip, off: f64, tick: u64) -> Option<Task> {
        let target = path::feet_cell(trip.died.pos);
        let t = self.tunnel_toward(
            w,
            target,
            ("the death's place", "no walk there: dug toward it"),
            tick,
        )?;
        self.recover.digs += 1;
        if let Some(tr) = self.recover.trip.as_mut() {
            tr.walks += 1;
            tr.walked = true;
            tr.best = Some(tr.best.map_or(off, |b| b.min(off)));
        }
        self.note(
            tick,
            format!("recovery dig toward {}", fmt_cell(target)),
            format!(
                "walk {}, {off:.0} blocks off, no route found; stretch {} dug",
                trip.walks + 1,
                self.recover.digs
            ),
        );
        Some(t)
    }

    /// The next leg along the trail: the furthest point not yet taken within `trail_leg` of the
    /// feet and nearer the place than the feet, walked to when a route there is found.
    fn recover_trail_walk(
        &mut self,
        w: &World,
        rules: &Rules,
        trip: &Trip,
        off: f64,
        tick: u64,
    ) -> Option<Task> {
        let feet = w.body?.pos;
        let (i, p) = trip
            .trail
            .iter()
            .enumerate()
            .skip(trip.trail_at)
            .filter(|(_, p)| {
                dist(**p, feet) <= rules.walk.trail_leg && dist(**p, trip.died.pos) < off
            })
            .max_by_key(|(i, _)| *i)?;
        let cell = path::feet_cell(*p);
        let mut walk = Walk::far(cell, rules.walk.arrive_range, tick);
        if !walk.route_now(w, tick) || walk.route != Some(path::Status::Found) {
            return None;
        }
        let steps = walk.waypoints.as_ref().map_or(0, Vec::len);
        if let Some(t) = self.recover.trip.as_mut() {
            t.trail_at = i + 1;
            t.walks += 1;
            t.walked = true;
            t.best = Some(t.best.map_or(off, |b| b.min(off)));
        }
        self.note(
            tick,
            format!("recovery walk: along the trail to {}", fmt_cell(cell)),
            format!(
                "trail point {} of {}, {off:.0} blocks off the place, a route of {steps} cells",
                i + 1,
                trip.trail.len()
            ),
        );
        Some(Task::Explore(walk))
    }

    /// Danger that holds the trip: under the danger line, or a foe in range.
    fn recover_danger(&self, w: &World) -> Option<String> {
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

    /// The trip over: what came back (the rise over what was held when it began, of the kinds
    /// that fell), noted with the ticks since the death; armour back goes on (`equip`, sooner).
    /// The drops seen near the place are known by id; a pickup naming one is counted.
    fn recover_count(&mut self, w: &World, rules: &Rules) {
        let Some(t) = self.recover.trip.as_mut() else {
            return;
        };
        for (id, e) in &w.entities {
            if !e.dead
                && e.kind == EntityKind::Item
                && dist(e.pos, t.died.pos) <= rules.walk.scatter
                && let Some(stack) = e.item()
            {
                t.known.entry(*id).or_insert(stack);
            }
        }
        for p in &w.pickups {
            if let Some((k, _)) = t.known.get(&p.item_entity) {
                t.picked.entry(p.item_entity).or_insert((*k, p.amount));
            }
        }
    }

    fn recover_end(&mut self, w: &World, trip: &Trip, tick: u64, why: String) {
        if let Ok(r) = rules() {
            self.recover_count(w, &r);
        }
        let trip = self.recover.trip.clone().unwrap_or_else(|| trip.clone());
        let trip = &trip;
        let before: BTreeMap<ItemKind, i64> = trip.held_before.iter().copied().collect();
        let back: Vec<(ItemKind, i32)> = trip
            .died
            .held
            .iter()
            .filter_map(|(k, n)| {
                let rise = w.inventory.count(*k) - before.get(k).copied().unwrap_or(0);
                let got = rise.min(i64::from(*n));
                (got > 0).then(|| (*k, i32::try_from(got).unwrap_or(i32::MAX)))
            })
            .collect();
        let rise: i64 = back.iter().map(|(_, n)| i64::from(*n)).sum();
        let mut picked: BTreeMap<ItemKind, i32> = BTreeMap::new();
        for (k, n) in trip.picked.values() {
            *picked.entry(*k).or_insert(0) += n;
        }
        let back: Vec<(ItemKind, i32)> = picked.into_iter().collect();
        let items: i64 = back.iter().map(|(_, n)| i64::from(*n)).sum();
        let fell: i64 = trip.died.held.iter().map(|(_, n)| i64::from(*n)).sum();
        if items > 0 {
            self.recover.recovered += 1;
            self.recover.items_back += items;
        }
        self.note(
            tick,
            format!(
                "recovery over: {items} of {fell} items back ({})",
                fmt_held(&back)
            ),
            format!(
                "{why}; {} ticks since the death, {} on the trip, {} drops walked to, {} of the \
                 kinds that fell held more than at the trip's start",
                tick.saturating_sub(trip.died.tick),
                tick.saturating_sub(trip.began),
                trip.drops,
                rise
            ),
        );
        let armour: Vec<&str> = back
            .iter()
            .filter(|(k, _)| ARMOUR.contains(k))
            .filter_map(|(k, _)| k.name())
            .collect();
        if !armour.is_empty() {
            self.equip_at = tick;
            self.note(
                tick,
                format!("re-equip: {}", armour.join(", ")),
                "armour back from the drops goes on".to_owned(),
            );
        }
        self.recover.trip = None;
        // The held path back: a guarded trip over with no pickaxe held and the feet under its
        // start walks back to the start (race 47056463014 rs-l01-b13: a failed trip left it at y
        // 11 with no tool, 40,000 ticks stairing up to a log by hand).
        let Ok(rules) = rules() else {
            return;
        };
        if let (Some(_), Some(start), Some(body)) = (&trip.guard, trip.start, w.body)
            && !holds_pickaxe(w)
            && body.pos[1] < start[1] - rules.walk.back_under
        {
            let off = dist(body.pos, start);
            let budget = off * rules.walk.ticks_per_block * rules.walk.overrun;
            self.recover.back = Some(Back {
                to: start,
                began: tick,
                budget,
                walked: false,
                best: None,
                strikes: 0,
            });
            self.note(
                tick,
                format!(
                    "recovery way back begun: to {}",
                    fmt_cell(path::feet_cell(start))
                ),
                format!(
                    "no pickaxe held, {:.0} blocks under the trip's start, {off:.0} blocks off; \
                     {budget:.0} ticks at most",
                    start[1] - body.pos[1]
                ),
            );
        }
    }
}
