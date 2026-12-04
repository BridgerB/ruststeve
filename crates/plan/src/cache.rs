//! The pickaxe cache (issue 81, approach 8 in docs/problems/recovery.md): a chest put down on the
//! open ground before the caves, holding a spare pickaxe, so a respawned bot (which holds
//! nothing) has a tool to dig back to a death in the caves and to go on working after it.
//!
//! Races 47179016989 and 47192932233 (approach 7): cave deaths were reachable again only by
//! digging (the far route's status `None`: the open ground is enclosed from the place), and a
//! respawned bot had nothing to dig with inside the drops' 6,000 ticks; every trip that brought
//! items back was to an open place within 198 blocks. The home chest (#77) is put down only at
//! the portal, long after the caves.
//!
//! - **Put down** (`Plan::cache_gate`): in the overworld before the Nether leg, above the deep
//!   line (`[danger] sea_level - deep`), out of danger, the first time a spare pickaxe is held
//!   (one of the lowest tier from stone up whose kind is held twice, or under a better one held)
//!   and a second chest: the carried home chest is never used; a second is crafted at a table
//!   at hand when the wood spares past the Nether leg's logs. The spare is then stashed in it.
//! - **Fetched** (`Plan::cache_fetch`): after a death, with no pickaxe held, a far walk to the
//!   cache and a fetch of its pickaxe: before a recovery trip's walk (when the detour is within
//!   `[cache] detour` of the straight walk) and, with no trip in hand, before the planner goes
//!   on. Once a death.
//!
//! Every step writes a ledger note ("cache ..."), counted by the race's ledger reading. No X-ray:
//! the cache is the bot's own chest, its contents what its window showed.

use std::collections::BTreeMap;

use data::ItemKind;
use world::World;

use crate::path::{self, Cell};
use crate::recover::{Rules, dist};
use crate::stash::{CHEST_PLANKS, PLANKS_PER_LOG};
use crate::walk::Walk;
use crate::{Plan, Task};

/// Pickaxes by tier, lowest first (the jar's tool tiers: stone, copper, iron, diamond,
/// netherite). Only stone up is kept as a spare: a wooden pickaxe digs stone but not iron, and
/// gold digs as wood does.
const TIERS: [ItemKind; 5] = [
    ItemKind::StonePickaxe,
    ItemKind::CopperPickaxe,
    ItemKind::IronPickaxe,
    ItemKind::DiamondPickaxe,
    ItemKind::NetheritePickaxe,
];

fn tier(k: ItemKind) -> Option<usize> {
    TIERS.iter().position(|t| *t == k)
}

/// Tasks begun for the cache before it is given up: planks, sticks, a table put down, the chest
/// and the spare pickaxe crafted, the chest put down and the spare stashed are 7; one failure
/// each besides is 14 (the home chest's `CHEST_TASKS` rule).
pub const CACHE_TASKS: u32 = 14;
/// Caches put down anew as the work moves past `[cache] reach` of the last: each costs a chest
/// (2 logs) and a stone pickaxe (3 cobblestone, 2 sticks).
pub const MOVES: u32 = 4;
/// Within this of the cache (eye to the chest's centre, blocks) the fetch opens it; farther, a
/// far walk goes there first. The chest's reach (`walk::REACH` 4.5) less a step.
pub const FETCH_NEAR: f64 = 3.5;

/// The cache's rules (config/recover.toml `[cache]`).
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
pub struct CacheRules {
    /// A recovery trip with no pickaxe goes by the cache when the walk there and on to the
    /// death's place is at most this times the straight walk.
    pub detour: f64,
    /// Far walks to the cache a death, each ending no nearer by `[walk] nearer`, before the
    /// fetch is given up.
    pub walks: u32,
    /// A fetch with no trip in hand is not begun past this many blocks (the walk's ticks a
    /// block times this is the most the fetch may cost the run).
    pub reach: f64,
}

/// The cache's state.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct CacheState {
    /// The cache chest (overworld), once put down.
    pub at: Option<Cell>,
    /// A chest is being put down: the chests memory held before.
    pub placing: Option<Vec<Cell>>,
    /// The held table was put down to craft the chest: taken along again once stocked.
    pub table_placed: bool,
    pub tasks: u32,
    /// Put down and stocked, or given up.
    pub stocked: bool,
    pub over: bool,
    /// Caches left behind for a new one nearer the work (`MOVES`).
    pub moves: u32,
    /// The stocked cache was found gone from memory (noted once).
    pub gone: bool,
    /// The stash into the chest put down was begun: next time its window must show the spare.
    pub stashing: bool,
    /// The death (its server tick) the fetch is for, and its walks.
    pub fetch_for: Option<u64>,
    pub fetch_done: bool,
    pub walks: u32,
    pub best: Option<f64>,
    pub walked: bool,
    /// Counts for the summary: put down, stocked, fetches begun, pickaxes fetched.
    pub placed: u32,
    pub fetches: u32,
}

/// The spare pickaxe: the lowest tier from stone up whose kind is held twice, or held under a
/// better one; keeping it leaves the best tier held.
pub fn spare(held: &BTreeMap<ItemKind, i32>) -> Option<ItemKind> {
    let n = |k: ItemKind| held.get(&k).copied().unwrap_or(0);
    let best = TIERS
        .iter()
        .filter(|k| n(**k) > 0)
        .filter_map(|k| tier(*k))
        .max()?;
    TIERS
        .iter()
        .find(|k| n(**k) >= 2 || (n(**k) == 1 && tier(**k).is_some_and(|t| t < best)))
        .copied()
}

/// The pickaxes a chest shows, best first.
pub fn pickaxes_in(contents: &BTreeMap<ItemKind, i32>) -> Vec<ItemKind> {
    let mut v: Vec<ItemKind> = contents
        .iter()
        .filter(|(k, n)| **n > 0 && tier(**k).is_some())
        .map(|(k, _)| *k)
        .collect();
    v.sort_by_key(|k| std::cmp::Reverse(tier(*k)));
    v
}

pub fn rules(r: &Rules) -> Option<&CacheRules> {
    r.cache.as_ref()
}

fn centre(c: Cell) -> [f64; 3] {
    [
        f64::from(c.0) + 0.5,
        f64::from(c.1) + 0.5,
        f64::from(c.2) + 0.5,
    ]
}

fn overworld(w: &World) -> bool {
    w.dimension
        .as_ref()
        .is_some_and(|d| d.name == crate::stronghold::OVERWORLD)
}

impl Plan {
    /// The one call site, after the chest gate: the cache's next step (put down, stocked), or a
    /// fetch from it after a death with no trip in hand; else the task chosen.
    pub fn cache_gate(&mut self, w: &World, chosen: Task, tick: u64) -> Task {
        if matches!(
            chosen,
            Task::Defend(_)
                | Task::Escape(_)
                | Task::Swim(..)
                | Task::Eat(_)
                | Task::Enter(_)
                | Task::Dragon(_)
        ) {
            return chosen;
        }
        let Ok(rules) = crate::recover::rules() else {
            return chosen;
        };
        if rules.cache.is_none() {
            return chosen;
        }
        if self.recover.trip.is_none()
            && let Some(t) = self.cache_fetch(w, &rules, None, tick)
        {
            return t;
        }
        self.cache_placed(w, tick);
        self.cache_watch(w, tick);
        match self.cache_step(w, &rules, tick) {
            Some(t) => t,
            None => chosen,
        }
    }

    /// The chest just put down for the cache: the nearest chest memory holds that it did not
    /// hold before the place (no X-ray: memory has it from the block update).
    fn cache_placed(&mut self, w: &World, tick: u64) {
        let Some(before) = self.recover.cache.placing.clone() else {
            return;
        };
        if !matches!(self.task, Task::Idle) {
            return;
        }
        self.recover.cache.placing = None;
        let Some(feet) = w.body.map(|b| path::feet_cell(b.pos)) else {
            return;
        };
        let new = w
            .memory
            .chests(crate::stronghold::OVERWORLD)
            .into_iter()
            .map(|(c, _)| c)
            .filter(|c| !before.contains(c))
            .filter(|c| dist(centre(*c), centre(feet)) <= crate::TABLE_SEARCH)
            .min_by_key(|c| (c.0 - feet.0).abs() + (c.1 - feet.1).abs() + (c.2 - feet.2).abs());
        match new {
            Some(c) => {
                self.recover.cache.at = Some(c);
                self.recover.cache.placed += 1;
                self.note(
                    tick,
                    format!("cache chest at {c:?}"),
                    "put down for the spare pickaxe".to_owned(),
                );
            }
            None => self.note(
                tick,
                "cache chest not seen after the place".to_owned(),
                "no new chest in memory near the feet".to_owned(),
            ),
        }
    }

    /// A stocked cache gone from memory (race 47219750026 rs-l02-b01's, stocked at 6,820, was
    /// not in memory at its death at 34,740): noted once, with where the feet were, to find why.
    fn cache_watch(&mut self, w: &World, tick: u64) {
        let c = &self.recover.cache;
        if !c.stocked || c.gone {
            return;
        }
        let Some(at) = c.at else {
            return;
        };
        if w.memory.chest(crate::stronghold::OVERWORLD, at).is_some() {
            return;
        }
        self.recover.cache.gone = true;
        let feet = w.body.map(|b| b.pos);
        let block = w.block_at(world::BlockPos::new(at.0, at.1, at.2));
        self.note(
            tick,
            format!("cache chest {at:?} gone from memory"),
            format!(
                "the feet at {}, the block there now {block:?}, in {}",
                feet.map_or("?".to_owned(), |p| format!(
                    "({:.0}, {:.0}, {:.0})",
                    p[0], p[1], p[2]
                )),
                w.dimension.as_ref().map_or("?", |d| d.name.as_str())
            ),
        );
    }

    /// The cache's next step: the second chest crafted, put down, the spare stashed.
    fn cache_step(&mut self, w: &World, rules: &Rules, tick: u64) -> Option<Task> {
        if self.recover.cache.stocked && std::mem::take(&mut self.recover.cache.table_placed) {
            return self.carry_table(w, tick);
        }
        // The work moved on past `reach` of the cache (race 47235578434: three deaths 345 to 430
        // blocks from theirs, past the fetch's reach): another is put down where the bot is.
        if self.recover.cache.stocked
            && self.recover.cache.moves < MOVES
            && overworld(w)
            && let (Some(at), Some(b), Some(cr)) =
                (self.recover.cache.at, w.body, rules.cache.as_ref())
            && dist(b.pos, centre(at)) > cr.reach
        {
            let c = &mut self.recover.cache;
            c.moves += 1;
            c.stocked = false;
            c.at = None;
            c.tasks = 0;
            c.over = false;
            c.gone = false;
            let moves = c.moves;
            self.note(
                tick,
                format!("cache left behind at {at:?}"),
                format!(
                    "{:.0} blocks off, past {}: another put down here (move {moves} of {MOVES})",
                    dist(b.pos, centre(at)),
                    cr.reach
                ),
            );
        }
        let c = &self.recover.cache;
        if c.stocked || c.over || c.placing.is_some() || !overworld(w) {
            return None;
        }
        if self.stash.legs.contains(&"nether".to_owned()) {
            return None;
        }
        // The stash begun: stocked once the chest's window has shown a pickaxe in it; else the
        // chest is no cache (race 47210955723 rs-l01-b04's was put down in a tunnel under a full
        // block: "it will not open"), and another is put down.
        if self.recover.cache.stashing && matches!(self.task, Task::Idle) {
            self.recover.cache.stashing = false;
            let at = self.recover.cache.at?;
            let shown = w
                .memory
                .chest(crate::stronghold::OVERWORLD, at)
                .and_then(|s| s.contents.clone())
                .unwrap_or_default();
            if let Some(k) = pickaxes_in(&shown).first() {
                self.recover.cache.stocked = true;
                self.note(
                    tick,
                    format!(
                        "cache stocked at {at:?}: it shows {}",
                        k.name().unwrap_or("?")
                    ),
                    "a spare pickaxe kept for after a death".to_owned(),
                );
                if std::mem::take(&mut self.recover.cache.table_placed) {
                    return self.carry_table(w, tick);
                }
                return None;
            }
            self.recover.cache.at = None;
            self.note(
                tick,
                format!("cache chest {at:?} not stocked"),
                "its window never showed the spare: another chest is put down".to_owned(),
            );
        }
        let held = crate::held(w);
        // With one pickaxe of stone up, the spare is a stone pickaxe crafted for the cache (race
        // 47219750026: most first deaths came 1,000 to 3,000 ticks after the first stone
        // pickaxe, with one held).
        let spare_now = spare(&held);
        let one = TIERS.iter().any(|k| held.get(k).copied().unwrap_or(0) > 0);
        if spare_now.is_none() && !one {
            return None;
        }
        let feet = w.body?.pos;
        let line = rules.danger.sea_level - rules.danger.deep;
        // A cell beside the feet with no full block over it (a chest under one does not open:
        // race 47210955723 rs-l01-b04's, in a tunnel). The open sky was asked first (race
        // 47227965217): 6 of 42 put down, the bots being in their staircases by then; the cache
        // at the top of the bot's own stairs is reached down them.
        // Asked at the put-down only: a table put down for the craft may fill the one such cell
        // (race 47235578434 rs-l00-b05: the gate stood down, the planner dug the table, and the
        // table went down again, 14 times).
        let room = crate::place::Place::with_headroom(data::BlockKind::Chest, tick)
            .is_some_and(|p| p.has_room(w));
        if (feet[1].floor() as i32) < line || self.stash_danger_now(w) {
            return None;
        }
        if self.recover.cache.tasks >= CACHE_TASKS {
            self.recover.cache.over = true;
            self.note(
                tick,
                "cache given up".to_owned(),
                format!("{CACHE_TASKS} tasks begun for it"),
            );
            return None;
        }
        // Put down: the spare stashed.
        if let Some(at) = self.recover.cache.at {
            let spare = spare_now?;
            let Some(s) = crate::stash::Stash::new(w, at, &[(spare, 1)], tick) else {
                self.recover.cache.over = true;
                self.note(
                    tick,
                    "cache given up".to_owned(),
                    format!("the cache chest {at:?} is not in memory"),
                );
                return None;
            };
            self.recover.cache.stashing = true;
            self.recover.cache.tasks += 1;
            self.note(
                tick,
                format!("cache stash at {at:?}: 1 {}", spare.name().unwrap_or("?")),
                "the spare pickaxe put in".to_owned(),
            );
            return Some(Task::Stash(Box::new(s)));
        }
        let chests = held.get(&ItemKind::Chest).copied().unwrap_or(0);
        // Two chests: one put down. The carried one is the home chest's (#77), never the cache.
        if chests >= 2
            && let Some(spare) = spare_now
        {
            if !room {
                return None;
            }
            let p = crate::place::Place::with_headroom(data::BlockKind::Chest, tick)?;
            self.recover.cache.placing = Some(
                w.memory
                    .chests(crate::stronghold::OVERWORLD)
                    .into_iter()
                    .map(|(c, _)| c)
                    .collect(),
            );
            self.recover.cache.tasks += 1;
            self.note(
                tick,
                "cache chest put down".to_owned(),
                format!(
                    "a spare {} held, above the deep line y {line}",
                    spare.name().unwrap_or("?")
                ),
            );
            return Some(Task::Place(p));
        }
        if chests < 1 {
            return None;
        }
        // The second chest: crafted at a table at hand, or at the held table put down (taken
        // along again once stocked), from wood past the Nether leg's logs and the planks held;
        // nothing is gathered for it.
        let table_cell = self.at_hand(w, data::BlockKind::CraftingTable, tick);
        let carried = held.get(&ItemKind::CraftingTable).copied().unwrap_or(0) > 0;
        if table_cell.is_none() && !carried {
            return None;
        }
        let planks = crate::stash::planks_held(&held);
        let ready = i32::try_from(world::stage::READY_LOGS).unwrap_or(i32::MAX);
        let spare_planks = planks - PLANKS_PER_LOG * ready;
        let sticks = held.get(&ItemKind::Stick).copied().unwrap_or(0);
        // The chest's 8 planks while one is wanted, and 2 planks for the pickaxe's sticks.
        let want = if chests < 2 { CHEST_PLANKS } else { 0 }
            + if spare_now.is_none() && sticks < 2 {
                2
            } else {
                0
            };
        if spare_planks < want {
            return None;
        }
        let table = self.table.clone()?;
        let goal = table.until(if chests < 2 {
            "cache-chest"
        } else {
            "cache-pick"
        })?;
        let at = table_cell.is_some();
        let near = move |b: data::BlockKind| b == data::BlockKind::CraftingTable && at;
        let row = match crate::make::make_with(&table, &held, &near, false, goal) {
            crate::make::Choice::Act(r) => r,
            crate::make::Choice::Done | crate::make::Choice::Stuck => return None,
        };
        let task = match row.act {
            Some(crate::make::Act::Craft(r)) if crate::make::fits_grid(r) => {
                Task::Craft(crate::craft::Craft::new(r, tick))
            }
            Some(crate::make::Act::Craft(r)) => {
                Task::Craft(crate::craft::Craft::at_table(r, table_cell?, tick))
            }
            Some(crate::make::Act::Place(b)) if b == data::BlockKind::CraftingTable => {
                self.recover.cache.table_placed = true;
                Task::Place(crate::place::Place::new(b, tick)?)
            }
            Some(
                crate::make::Act::Place(_)
                | crate::make::Act::Gather
                | crate::make::Act::Mine { .. }
                | crate::make::Act::Smelt(_)
                | crate::make::Act::Redig(_)
                | crate::make::Act::Scoop,
            )
            | None => return None,
        };
        self.recover.cache.tasks += 1;
        self.note(
            tick,
            format!("cache chest: {}", row.id),
            format!(
                "{}, {spare_planks} planks past the Nether leg's {ready} logs ({want} wanted); \
                 the table {}",
                spare_now.map_or("the spare stone_pickaxe made".to_owned(), |k| format!(
                    "a spare {} held",
                    k.name().unwrap_or("?")
                )),
                if at {
                    "at hand"
                } else {
                    "held, put down and taken along after"
                }
            ),
        );
        Some(task)
    }

    /// After a death with no pickaxe held: a far walk to the cache, then a fetch of its best
    /// pickaxe; once a death. With a trip in hand (`trip` the death's place and the straight
    /// walk's blocks) only when the detour is within `detour`; with none, within `reach`.
    pub fn cache_fetch(
        &mut self,
        w: &World,
        rules: &Rules,
        trip: Option<([f64; 3], f64)>,
        tick: u64,
    ) -> Option<Task> {
        let cr = rules.cache.clone()?;
        let died = w.died_at.as_ref()?.server_tick;
        let at = self.recover.cache.at?;
        if !self.recover.cache.stocked || !overworld(w) || crate::holds_pickaxe(w) {
            return None;
        }
        if self.recover.cache.fetch_for != Some(died) {
            self.recover.cache.fetch_for = Some(died);
            self.recover.cache.fetch_done = false;
            self.recover.cache.walks = 0;
            self.recover.cache.best = None;
            self.recover.cache.walked = false;
        }
        if self.recover.cache.fetch_done {
            return None;
        }
        let give_up = |p: &mut Plan, why: String| {
            p.recover.cache.fetch_done = true;
            p.note(tick, "cache fetch given up".to_owned(), why);
            None
        };
        let contents = w
            .memory
            .chest(crate::stronghold::OVERWORLD, at)
            .and_then(|s| s.contents.clone());
        let Some(contents) = contents else {
            return give_up(
                self,
                format!("the cache {at:?} is not in memory or never shown"),
            );
        };
        let Some(pick) = pickaxes_in(&contents).first().copied() else {
            return give_up(self, format!("the cache {at:?} shows no pickaxe"));
        };
        let feet = w.body?.pos;
        let off = dist(feet, centre(at));
        // The detour, judged at the first step only: once begun the walk goes on.
        if self.recover.cache.walks == 0 && !self.recover.cache.walked {
            match trip {
                Some((place, straight)) => {
                    let by = off + dist(centre(at), place);
                    if by > straight * cr.detour {
                        return give_up(
                            self,
                            format!(
                                "by the cache {by:.0} blocks against {straight:.0} straight, \
                                 over {} times",
                                cr.detour
                            ),
                        );
                    }
                }
                None if off > cr.reach => {
                    return give_up(
                        self,
                        format!("the cache is {off:.0} blocks off, past {}", cr.reach),
                    );
                }
                None => {}
            }
        }
        if self.stash_danger_now(w) {
            return None;
        }
        let eye = [feet[0], feet[1] + physics::EYE_HEIGHT, feet[2]];
        let mut walk = Walk::far(at, rules.walk.arrive_range, tick);
        let near = dist(eye, centre(at)) <= FETCH_NEAR;
        // Near with no far route (race 47210955723 rs-l00-b03: "Some(Partial), 6 blocks off"):
        // the fetch's own walk within reach.
        let close = !near && off <= rules.walk.scatter && !walk.route_now(w, tick);
        if near || close {
            self.recover.cache.fetch_done = true;
            let f = crate::stash::Fetch::new(w, at, &[(pick, 1)], tick)?;
            self.recover.cache.fetches += 1;
            self.note(
                tick,
                format!("cache fetch at {at:?}: 1 {}", pick.name().unwrap_or("?")),
                format!(
                    "no pickaxe held after the death{}",
                    if trip.is_some() {
                        "; before the recovery walk"
                    } else {
                        ""
                    }
                ),
            );
            return Some(Task::Fetch(Box::new(f)));
        }
        // The walk there, under the progress invariant: a walk ending no nearer is a strike.
        let c = &mut self.recover.cache;
        if c.walked && c.best.is_some_and(|b| off > b - rules.walk.nearer) {
            c.walks += 1;
        }
        c.walked = false;
        if c.walks >= cr.walks {
            return give_up(
                self,
                format!("{} walks came no nearer, {off:.0} blocks off", cr.walks),
            );
        }
        if !walk.route_now(w, tick) {
            self.recover.cache.walks += 1;
            if self.recover.cache.walks >= cr.walks {
                return give_up(
                    self,
                    format!("no route: {:?}, {off:.0} blocks off", walk.route),
                );
            }
            return None;
        }
        let c = &mut self.recover.cache;
        c.walked = true;
        c.best = Some(c.best.map_or(off, |b| b.min(off)));
        self.note(
            tick,
            format!("cache walk: to {at:?}"),
            format!("{off:.0} blocks off, {:?} route", walk.route),
        );
        Some(Task::Explore(walk))
    }

    /// A stocked cache in the bot's dimension whose window showed a pickaxe.
    pub fn cache_ready(&self, w: &World) -> bool {
        overworld(w)
            && self.recover.cache.stocked
            && self.recover.cache.at.is_some_and(|at| {
                w.memory
                    .chest(crate::stronghold::OVERWORLD, at)
                    .and_then(|s| s.contents.as_ref())
                    .is_some_and(|c| !pickaxes_in(c).is_empty())
            })
    }

    /// Danger that holds a chest trip (the stash's own rule).
    fn stash_danger_now(&self, w: &World) -> bool {
        let Some(rules) = self.table.as_ref().map(|t| &t.survival) else {
            return false;
        };
        crate::defend::in_danger(w, rules) || crate::defend::foe(w, rules, &[]).is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn held(v: &[(ItemKind, i32)]) -> BTreeMap<ItemKind, i32> {
        v.iter().copied().collect()
    }

    #[test]
    fn a_spare_is_one_of_two_or_one_under_a_better() {
        assert_eq!(spare(&held(&[(ItemKind::StonePickaxe, 1)])), None);
        assert_eq!(
            spare(&held(&[(ItemKind::StonePickaxe, 2)])),
            Some(ItemKind::StonePickaxe)
        );
        assert_eq!(
            spare(&held(&[
                (ItemKind::StonePickaxe, 1),
                (ItemKind::IronPickaxe, 1)
            ])),
            Some(ItemKind::StonePickaxe)
        );
        // A wooden pickaxe is never the spare, nor the best kept for it.
        assert_eq!(
            spare(&held(&[
                (ItemKind::WoodenPickaxe, 3),
                (ItemKind::StonePickaxe, 1)
            ])),
            None
        );
        assert_eq!(spare(&held(&[(ItemKind::IronPickaxe, 1)])), None);
    }

    #[test]
    fn the_best_pickaxe_a_chest_shows_comes_first() {
        let c = held(&[
            (ItemKind::StonePickaxe, 1),
            (ItemKind::IronPickaxe, 1),
            (ItemKind::Cobblestone, 9),
        ]);
        assert_eq!(
            pickaxes_in(&c),
            vec![ItemKind::IronPickaxe, ItemKind::StonePickaxe]
        );
        assert!(pickaxes_in(&held(&[(ItemKind::WoodenPickaxe, 1)])).is_empty());
    }
}
