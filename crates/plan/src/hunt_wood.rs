//! fx-ready (#167, docs/problems/ready-wood.md): the lava hunt's wood reserve. The hunt goes
//! down for lava by its own stairs, 118 of them from the surface to the lava sea's feet height,
//! three cells cut a stair, and it went down with the makings of no further pickaxe: its table
//! left on the surface (a bed's dig taken in place of the table's, a table placed for the
//! bucket's craft and never dug) or its sticks spent on the pickaxes before. Race 47668462141
//! lane 2: three of its bots broke their last pickaxe on the way down and dug deepslate by hand,
//! 355 ticks a cell, for 128,000 to 169,000 ticks, to the cap or `no-progress`; the ledger said
//! "spare pickaxes not makeable" each time the row was asked. Here, in the overworld with no
//! site, while the digs held and makeable (a table's wood kept back when none is held) are under
//! `HUNT_DIGS`, a log or stem seen within `HUNT_WOOD_REACH` on the plane is walked to and dug,
//! and more after it while one is near, up to a pickaxe's uses over the mark. Every step notes.

use world::World;

use crate::walk::Walk;
use crate::{Plan, Task, path};

/// Digs the hunt wants held before it goes on: three stone pickaxes' uses (131 each). The own
/// stairs from the surface (feet y 64) to the sea's feet height (y -54) are 118 stairs of three
/// cells, 354 digs, before a tunnel at the depth or a cast's room.
pub const HUNT_DIGS: i32 = 3 * STONE_PICKAXE_USES;
/// A stone pickaxe's uses (`lib.rs` `STONE_PICKAXE_USES`, the item's max damage).
const STONE_PICKAXE_USES: i32 = 131;
/// Sticks' worth of wood a table takes: four planks, two sticks' worth each.
const TABLE_WOOD: i32 = 8;
/// Blocks on the plane a log is gathered within: the fortress search's `wood_reach` (24) was
/// too near for a hunt begun from the surface, its trees around a clearing; two chunks' radius.
pub const HUNT_WOOD_REACH: i32 = 48;
/// Walks to wood a run makes: the fortress search's 48 was for a forest a log at a time; the
/// hunt needs two or three logs, and a walk that ends where no log is in reach is not taken
/// again (the log is refused a while).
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

impl Plan {
    /// The hunt's wood step, if one is due (module doc).
    pub(crate) fn hunt_wood(&mut self, w: &World, tick: u64) -> Option<Task> {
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
        let log = self
            .nearest_log(w, body.pos, 0.0, tick)
            .filter(|c| (c.0 - feet.0).abs() + (c.2 - feet.2).abs() <= HUNT_WOOD_REACH);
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
        let wood = crate::fortress_search::wood_sticks(w);
        let eye = [body.pos[0], body.pos[1] + physics::EYE_HEIGHT, body.pos[2]];
        let d = (eye[0] - (f64::from(log.0) + 0.5)).powi(2)
            + (eye[1] - (f64::from(log.1) + 0.5)).powi(2)
            + (eye[2] - (f64::from(log.2) + 0.5)).powi(2);
        if d.sqrt() <= crate::walk::REACH {
            self.reserve.hunt_wood = true;
            self.note(
                tick,
                format!("lava hunt: wood dug at {log:?}"),
                format!(
                    "{digs} digs held and makeable, {HUNT_DIGS} wanted; {wood} sticks' worth held"
                ),
            );
            return Some(Task::Dig(crate::dig::Dig::new(w, log, tick)));
        }
        let mut walk = Walk::to_dig(log, tick);
        let found = walk.route_now(w, tick) && walk.route == Some(path::Status::Found);
        self.expanded += walk.expanded;
        if !found {
            self.refuse(log, tick);
            self.note(
                tick,
                format!("lava hunt: no walk to the wood at {log:?}"),
                format!("{:?}; refused a while", walk.route),
            );
            return None;
        }
        self.reserve.hunt_wood = true;
        self.reserve.hunt_wood_walks += 1;
        self.walks += 1;
        self.note(
            tick,
            format!("lava hunt: wood walk to {log:?}"),
            format!(
                "{digs} digs held and makeable, {HUNT_DIGS} wanted; {wood} sticks' worth held; walk {} of {HUNT_WOOD_WALKS}",
                self.reserve.hunt_wood_walks
            ),
        );
        Some(Task::Explore(walk))
    }
}
