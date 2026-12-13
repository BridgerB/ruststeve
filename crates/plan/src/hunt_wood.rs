//! fx-ready (#167, docs/problems/ready-wood.md): the lava hunt's wood reserve. The hunt goes
//! down for lava by its own stairs, 118 of them from the surface to the lava sea's feet height,
//! three cells cut a stair, and it went down with the makings of no further pickaxe: its table
//! left on the surface (a bed's dig taken in place of the table's, a table placed for the
//! bucket's craft or the bow's and never dug) or its sticks spent on the pickaxes before. Race
//! 47668462141 lane 2: three of its bots broke their last pickaxe on the way down and dug
//! deepslate by hand, 355 ticks a cell, for 128,000 to 169,000 ticks, to the cap or
//! `no-progress`; the ledger said "spare pickaxes not makeable" each time the row was asked.
//!
//! Here, in the overworld with no site, while the digs held and makeable (a table's wood kept
//! back when none is held) are under `HUNT_DIGS`: first a table remembered within
//! `HUNT_WOOD_REACH` is taken back when none is held, then a log or stem seen within it is walked
//! to and dug, and more after it while one is near, up to a pickaxe's uses over the mark. A walk
//! with no route counts against `HUNT_WOOD_WALKS` too. Every step notes.

use world::World;

use crate::path::{Cell, Goal};
use crate::walk::{Arrive, Walk};
use crate::{Plan, Task, path};

/// Digs the hunt wants held before it goes on: six stone pickaxes' uses (131 each). The own
/// stairs from the surface (feet y 64) to the sea's feet height (y -54) are 118 stairs of three
/// cells, 354 digs, before a tunnel at the depth or a cast's room; race 47726293155's rs-l00-b01
/// went down with four stone pickaxes and had none left at y 11 (its first wood note there, with
/// the trees out of any walk's reach). A log is four pickaxes' sticks, so the mark costs a tree.
pub const HUNT_DIGS: i32 = 6 * STONE_PICKAXE_USES;
/// A stone pickaxe's uses (`lib.rs` `STONE_PICKAXE_USES`, the item's max damage).
const STONE_PICKAXE_USES: i32 = 131;
/// Sticks' worth of wood a table takes: four planks, two sticks' worth each.
const TABLE_WOOD: i32 = 8;
/// Blocks on the plane a log or a left table is gone back for: the fortress search's
/// `wood_reach` (24) was too near for a hunt begun from the surface, its trees around a clearing
/// (race 47726293155's rs-l01-b02 began 25 blocks from the table the bow kit left); two chunks.
pub const HUNT_WOOD_REACH: i32 = 48;
/// Walks for wood or a table a run makes, those with no route counted too: the hunt needs a table
/// and two or three logs, and race 47726293155's rs-l00-b01 tried one tree 33 times from under
/// it (each "no walk", the route `Partial`).
pub const HUNT_WOOD_WALKS: u32 = 16;

/// The digs the hunt can count on: every pickaxe's uses left, and a stone pickaxe's for each one
/// the held wood (two sticks) and stone (three) make, a table's wood kept back first when no table
/// is held (a table left on the surface makes nothing down at the sea).
pub fn hunt_dig_budget(w: &World) -> i32 {
    let picks = data::generated::tags::item_tag("pickaxes").unwrap_or(&[]);
    let held_uses: i32 = w
        .inventory
        .slots
        .iter()
        .filter(|(slot, (k, _))| **slot >= 1 && picks.contains(k))
        .filter_map(|(slot, _)| w.inventory.uses_left(*slot))
        .sum();
    let table = crate::craft::count(w, data::ItemKind::CraftingTable) > 0;
    let wood = crate::fortress_search::wood_sticks(w) - if table { 0 } else { TABLE_WOOD };
    let stone_kinds = data::generated::tags::item_tag("stone_tool_materials").unwrap_or(&[]);
    let stone: i32 = crate::held(w)
        .iter()
        .filter(|(k, _)| stone_kinds.contains(k))
        .map(|(_, n)| *n)
        .sum();
    let makeable = (wood.max(0) / 2).min(stone / 3);
    held_uses + makeable * STONE_PICKAXE_USES
}

/// fx-ready (#167, docs/problems/lean-gate.md wall 7): the digs a cast-first bot needs from feet
/// height `feet_y` on: three a stair down to the lava sea's feet height (`SEA_FEET`), a cast's
/// (`cast_digs`) and the climb reserve's margin (a leg's digs, `climb_margin`).
pub fn descent_need(feet_y: i32, rules: &crate::reserve::ReserveRules) -> i32 {
    rules.climb_digs * (feet_y - crate::SEA_FEET).max(0) + rules.cast_digs + rules.climb_margin
}

impl Plan {
    /// fx-ready (#167, wall 7): the digs held and makeable (`hunt_dig_budget`, a table's wood kept
    /// back when none is held) and the descent's need from the feet (`descent_need`).
    pub fn descent_digs_held(&self, w: &World) -> Option<(i32, i32)> {
        let feet = path::feet_cell(w.body?.pos);
        let rules = self
            .table
            .as_ref()
            .map(|t| t.tool_reserve.clone())
            .unwrap_or_default();
        Some((hunt_dig_budget(w), descent_need(feet.1, &rules)))
    }
}

/// The eye's distance to a cell's centre.
fn eye_to(body: &physics::Body, c: Cell) -> f64 {
    let eye = [body.pos[0], body.pos[1] + physics::EYE_HEIGHT, body.pos[2]];
    ((eye[0] - (f64::from(c.0) + 0.5)).powi(2)
        + (eye[1] - (f64::from(c.1) + 0.5)).powi(2)
        + (eye[2] - (f64::from(c.2) + 0.5)).powi(2))
    .sqrt()
}

impl Plan {
    /// The hunt's wood step, if one is due (module doc).
    pub fn hunt_wood(&mut self, w: &World, tick: u64) -> Option<Task> {
        let overworld = w
            .dimension
            .as_ref()
            .is_some_and(|d| d.name == "minecraft:overworld");
        let digs = hunt_dig_budget(w);
        let gathering = self.reserve.hunt_wood;
        if !overworld || (!gathering && digs >= HUNT_DIGS) {
            return None;
        }
        if gathering && digs >= HUNT_DIGS + STONE_PICKAXE_USES {
            self.reserve.hunt_wood = false;
            self.note(
                tick,
                "lava hunt: wood held".to_owned(),
                format!("{digs} digs held and makeable, {HUNT_DIGS} wanted"),
            );
            return None;
        }
        if self.reserve.hunt_wood_walks >= HUNT_WOOD_WALKS {
            if gathering {
                self.reserve.hunt_wood = false;
                self.note(
                    tick,
                    "lava hunt: wood walks spent".to_owned(),
                    format!("{HUNT_WOOD_WALKS} walks this run; {digs} digs held and makeable"),
                );
            }
            return None;
        }
        let body = w.body?;
        let feet = path::feet_cell(body.pos);
        // fx-ready (#167, docs/problems/lean-gate.md wall 6): on cast first's descent, under rock,
        // no walk or stairs back up to wood: the logs were carried down, and the trees the hunt
        // saw are up where the descent began (race 49131515250: "stairs up toward the log" 20 to
        // 120 blocks over the feet). The descent goes on with what is held.
        if self.cast_descent(w) && !world::stage::open_sky(w) {
            if gathering {
                self.reserve.hunt_wood = false;
            }
            self.reserve.descent_wood_kept += 1;
            let retry = self
                .table
                .as_ref()
                .map_or(2400, |t| t.tool_reserve.retry_ticks);
            if self
                .reserve
                .descent_wood_said
                .is_none_or(|t| tick >= t + retry)
            {
                self.reserve.descent_wood_said = Some(tick);
                self.note(
                    tick,
                    "cast first: no wood trip from below".to_owned(),
                    format!(
                        "{digs} digs held and makeable, {HUNT_DIGS} wanted, at {feet:?} under rock: the descent goes on; {} held so far",
                        self.reserve.descent_wood_kept
                    ),
                );
            }
            return None;
        }
        let plane = |c: Cell| (c.0 - feet.0).abs() + (c.2 - feet.2).abs();
        let wood = crate::fortress_search::wood_sticks(w);
        let why =
            format!("{digs} digs held and makeable, {HUNT_DIGS} wanted; {wood} sticks' worth held");
        // A table left placed is eight sticks' worth of wood a walk away: taken back first.
        let table_held = crate::craft::count(w, data::ItemKind::CraftingTable) > 0;
        let table = (!table_held)
            .then(|| {
                self.near_block_within(
                    w,
                    data::BlockKind::CraftingTable,
                    f64::from(HUNT_WOOD_REACH),
                    tick,
                )
            })
            .flatten()
            .filter(|c| plane(*c) <= HUNT_WOOD_REACH);
        if let Some(t) = table {
            return self.hunt_wood_go(w, &body, t, "table", &why, tick);
        }
        let log = self
            .nearest_log(w, body.pos, 0.0, tick)
            .filter(|c| plane(*c) <= HUNT_WOOD_REACH);
        let Some(log) = log else {
            if gathering {
                self.reserve.hunt_wood = false;
                self.note(
                    tick,
                    "lava hunt: no more wood near".to_owned(),
                    format!("{digs} digs held and makeable, {HUNT_DIGS} wanted"),
                );
            }
            return None;
        };
        self.hunt_wood_go(w, &body, log, "wood", &why, tick)
    }

    /// Dig `c` (a log, or a table taken back) when in reach, else walk to it; with no route it is
    /// refused a while and the walk counted.
    fn hunt_wood_go(
        &mut self,
        w: &World,
        body: &physics::Body,
        c: Cell,
        what: &str,
        why: &str,
        tick: u64,
    ) -> Option<Task> {
        if eye_to(body, c) <= crate::walk::REACH {
            self.reserve.hunt_wood = true;
            self.note(
                tick,
                format!("lava hunt: {what} dug at {c:?}"),
                why.to_owned(),
            );
            return Some(Task::Dig(crate::dig::Dig::new(w, c, tick)));
        }
        let mut walk = Walk::to_dig(c, tick);
        let found = walk.route_now(w, tick) && walk.route == Some(path::Status::Found);
        self.expanded += walk.expanded;
        self.reserve.hunt_wood_walks += 1;
        if !found {
            self.refuse(c, tick);
            self.note(
                tick,
                format!("lava hunt: no walk to the {what} at {c:?}"),
                format!(
                    "{:?}; refused a while; walk {} of {HUNT_WOOD_WALKS}",
                    walk.route, self.reserve.hunt_wood_walks
                ),
            );
            return None;
        }
        self.reserve.hunt_wood = true;
        self.walks += 1;
        self.note(
            tick,
            format!("lava hunt: {what} walk to {c:?}"),
            format!(
                "{why}; walk {} of {HUNT_WOOD_WALKS}",
                self.reserve.hunt_wood_walks
            ),
        );
        Some(Task::Explore(walk))
    }

    /// The hunt gone dry (docs/problems/ready-wood.md wall 2): no pickaxe held and none makeable,
    /// in the overworld, the hunt digs nothing by hand. Race 47819125662's rs-l02-b09 broke its
    /// last stone pickaxe in the hunt's tunnel at the lava sea (y -54) with one stick and no log,
    /// stalled its cast beside lava twice (the room's deepslate by hand gives no drop) and dug a
    /// tunnel by hand, 600 ticks a stair, for 200,000 ticks to the cap; that race's 84 bots spent
    /// 20% of their rows in stairs, digs and casts with no pickaxe. Instead, until the digs held
    /// and makeable are `HUNT_DIGS` again: under rock, a walk back up the hunt's own stairs to
    /// where they began (no digs; a hop at a time, given up after `DRY_HOPS` that come no
    /// nearer), then the wood choice (`Plan::choose`: a log walked to, an explore, a climb).
    pub(crate) fn hunt_dry(&mut self, w: &World, tick: u64) -> Option<Task> {
        let overworld = w
            .dimension
            .as_ref()
            .is_some_and(|d| d.name == "minecraft:overworld");
        let body = w.body?;
        let feet = path::feet_cell(body.pos);
        let digs = hunt_dig_budget(w);
        if !self.reserve.hunt_dry {
            if !overworld || crate::holds_pickaxe(w) || self.pickaxe_at_hand(w, tick) {
                return None;
            }
            self.reserve.hunt_dry = true;
            self.reserve.hunt_dry_count += 1;
            self.reserve.dry_best = None;
            self.note(
                tick,
                "lava hunt: dry".to_owned(),
                format!(
                    "no pickaxe and none makeable at {feet:?} ({digs} digs); wood before any dig, \
                     back up the own stairs from {:?}; {} in the run",
                    self.reserve.own_top, self.reserve.hunt_dry_count
                ),
            );
        } else if !overworld || digs >= HUNT_DIGS {
            self.reserve.hunt_dry = false;
            self.note(
                tick,
                "lava hunt: dry ended".to_owned(),
                format!("{digs} digs held and makeable at {feet:?}, {HUNT_DIGS} wanted"),
            );
            return None;
        }
        if !world::stage::open_sky(w)
            && let Some(top) = self.reserve.own_top.filter(|t| !self.refused_now(*t, tick))
        {
            let d = f64::from(
                (top.0 - feet.0).pow(2) + (top.1 - feet.1).pow(2) + (top.2 - feet.2).pow(2),
            )
            .sqrt();
            let (best, hops) = match self.reserve.dry_best {
                Some((b, n)) if d > b - 1.0 => (b, n + 1),
                Some(_) | None => (d, 0),
            };
            self.reserve.dry_best = Some((best, hops));
            let mut walk = Walk::new(top, Goal::Block { pos: top }, Arrive::Goal, tick);
            if hops < DRY_HOPS && walk.route_now(w, tick) {
                self.walks += 1;
                self.note(
                    tick,
                    format!("lava hunt: dry: back up the own stairs to {top:?}"),
                    format!("{d:.0} from {feet:?}, nearest {best:.0}, hop {hops}"),
                );
                return Some(Task::Explore(walk));
            }
            self.refuse(top, tick);
            self.note(
                tick,
                format!("lava hunt: dry: no walk back to {top:?}"),
                format!(
                    "{d:.0} from {feet:?}, {hops} hops no nearer than {best:.0}; refused a while"
                ),
            );
        }
        Some(self.choose(w, body.pos, tick))
    }
}

/// Hops of the dry hunt's walk back that may come no nearer than the nearest before it is given
/// up: a partial route's end is a hop; three is the hunt's own `LAVA_AIM_STALLS`-like patience.
const DRY_HOPS: u32 = 3;
