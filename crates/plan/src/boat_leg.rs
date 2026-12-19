//! A boat for any route that swims far (issue 73c, docs/problems/boats.md).
//!
//! 73b put the boat on the overland only, which runs at the end of a run: no race reached it on
//! an ocean seed. Routes swim from the first minute on a watery world (the `shore` seed's walks
//! to logs and its explore legs swim up to 37 cells: race 46946316924), so the boat goes where
//! the swimming is: on every task chosen with a walk.
//!
//! - **The gate** (`Plan::boat_gate`): a task chosen with a walk whose route swims a run of at
//!   least `min_swim` cells (`Walk::swim_run`) becomes a `Task::Boat` over that run when a boat
//!   is held: the walk's node before the run is the shore, the run's first cell the water, the
//!   first node after it the far side. Once across, the planner chooses again from the far side.
//! - **The boat made**: with none held, a pickaxe held (the wood for tools spent first) and the
//!   makings in wood, the gate makes one instead (planks, a table, the boat), up to
//!   `crafts_max` craft tasks in a run.
//! - **Refused**: a trip that fails to start or stalls refuses boats on water within
//!   `REFUSE_NEAR` of where it went on; after `fails_max` failures in a run the gate is off.
//! - **The switch**: `[boats] enabled = false` turns the gate and the overland's boat off, for
//!   the paired arm.
//!
//! Every path writes a ledger note: `boat leg N: ...`, `boat craft N: ...`, `boat leg refused:
//! ...`, and the trip's own `boat: ...` notes with its speed afloat.

use world::World;

use crate::path::Cell;
use crate::{Plan, Task};

/// The `[boats]` section of goals.toml.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct BoatRules {
    /// The switch: off, no task is turned into a boat trip and the overland turns round water.
    pub enabled: bool,
    /// Swum cells in one run of a route before a boat is taken over it.
    pub min_swim: usize,
    /// Craft tasks the gate may begin toward a boat in a run.
    pub crafts_max: u32,
    /// Failed trips in a run before the gate stops taking boats.
    pub fails_max: u32,
    /// Blocks of open water one overland trip may paddle with no far shore seen at its start;
    /// 0 is off (the shore is followed instead).
    pub open_water: i32,
    /// Steps of water on the bearing under which the overland takes no boat (0: any width).
    pub cross_min: i32,
}

impl Default for BoatRules {
    fn default() -> Self {
        Self {
            enabled: true,
            min_swim: 24,
            crafts_max: 12,
            fails_max: 4,
            open_water: 0,
            cross_min: 0,
        }
    }
}

/// Blocks from a failed trip's water cell within which no boat is put on again.
pub const REFUSE_NEAR: i32 = 8;

/// The gate's counts in a run.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct BoatState {
    /// Trips begun by the gate, and those that got across.
    pub legs: u32,
    pub across: u32,
    /// Craft tasks begun toward a boat.
    pub crafts: u32,
    /// Trips that failed, and the water cells they went on.
    pub fails: u32,
    pub refused: Vec<Cell>,
    /// Long swims taken with no boat and none made (no pickaxe yet, no wood, or the crafts
    /// spent), and the tick of the last one noted.
    pub unmet: u32,
    pub unmet_noted: u64,
    /// A boat's craft chain begun and not yet done: its next step comes ahead of the task chosen.
    /// Race 47553752517 (near-wreck): the table placed for the boat was dug again ("take the
    /// table along") before the next choice crafted at it, eight times over.
    pub pending: bool,
}

/// Ticks between the notes of long swims with no boat (a minute: the choice runs often).
pub const UNMET_NOTE_TICKS: u64 = 1200;

/// Planks a boat takes (the jar's `*_boat` recipes: five planks of one wood).
pub const BOAT_PLANKS: i32 = 5;
/// Planks the first tools take before a pickaxe: a table 4, a wooden pickaxe 3, and two sticks
/// (from 2 planks, the stick recipe's 4). The table's 4 drop out once a table is held.
pub const TOOL_PLANKS: i32 = 9;
pub const TABLE_PLANKS: i32 = 4;

/// Wood held in planks: a log or stem 4 (the jar's planks recipe), a plank 1.
pub fn wood_held(w: &World) -> i32 {
    let logs = data::generated::tags::item_tag("logs").unwrap_or(&[]);
    let planks = data::generated::tags::item_tag("planks").unwrap_or(&[]);
    crate::held(w)
        .iter()
        .map(|(k, n)| {
            if logs.contains(k) {
                4 * n
            } else if planks.contains(k) {
                *n
            } else {
                0
            }
        })
        .sum()
}

/// Issue 73 (approach 2): before a pickaxe, a boat is made only from wood over the first tools'.
/// 81c's spawn races (12 seeds): most long swims came between the first log and the first
/// pickaxe (jungle, shore, near-wreck), where the gate waited for a pickaxe and never fired.
pub fn spare_for_boat(w: &World, wood: i32) -> bool {
    let table = crate::held(w)
        .get(&data::ItemKind::CraftingTable)
        .copied()
        .unwrap_or(0)
        > 0;
    let tools = TOOL_PLANKS - if table { TABLE_PLANKS } else { 0 };
    wood >= tools + BOAT_PLANKS
}

fn near(a: Cell, b: Cell, r: i32) -> bool {
    (a.0 - b.0).abs() <= r && (a.2 - b.2).abs() <= r
}

impl Plan {
    /// Issue 73c: `chosen`, or a boat trip over its route's long swim (or a craft toward the
    /// boat for it).
    pub fn boat_gate(&mut self, w: &World, chosen: Task, tick: u64) -> Task {
        let rules = self
            .table
            .as_ref()
            .map(|t| t.boats.clone())
            .unwrap_or_default();
        if !rules.enabled || self.boats.fails >= rules.fails_max {
            return chosen;
        }
        if self.boats.pending {
            if crate::boat_trip::boat_held(w).is_some() || self.boats.crafts >= rules.crafts_max {
                self.boats.pending = false;
            } else {
                let what = format!("boat craft {} (the chain begun)", self.boats.crafts + 1);
                let why = format!(
                    "ahead of {}: the boat's craft chain is not done",
                    chosen.name()
                );
                match self.boat_craft(w, tick, &what, why) {
                    Some(t) => {
                        self.boats.crafts += 1;
                        return t;
                    }
                    None => self.boats.pending = false,
                }
            }
        }
        let Some((shore, water, far, swum)) = chosen.walk().and_then(|walk| walk.swim_run(w))
        else {
            return chosen;
        };
        if swum < rules.min_swim {
            return chosen;
        }
        let name = chosen.name();
        if let Some(r) = self
            .boats
            .refused
            .iter()
            .copied()
            .find(|r| near(*r, water, REFUSE_NEAR))
        {
            self.note(
                tick,
                format!("boat leg refused: {swum} cells swum in the route of {name}"),
                format!("a trip failed on the water at {r:?}, within {REFUSE_NEAR} of {water:?}"),
            );
            return chosen;
        }
        if let Some(item) = crate::boat_trip::boat_held(w) {
            self.boats.legs += 1;
            self.note(
                tick,
                format!(
                    "boat leg {}: {swum} cells swum in the route of {name}",
                    self.boats.legs
                ),
                format!("{item:?} held; shore {shore:?}, water {water:?}, far side {far:?}"),
            );
            return Task::Boat(Box::new(crate::boat_trip::Trip::new(
                shore, water, far, tick,
            )));
        }
        let wood = wood_held(w);
        let spare = spare_for_boat(w, wood);
        if self.boats.crafts < rules.crafts_max && (crate::holds_pickaxe(w) || spare) {
            let what = format!("boat craft {}", self.boats.crafts + 1);
            let why = format!(
                "{swum} cells swum in the route of {name}, no boat held, {}",
                if crate::holds_pickaxe(w) {
                    "a pickaxe held".to_owned()
                } else {
                    format!("no pickaxe, wood {wood} planks' worth spare for a boat")
                }
            );
            if let Some(t) = self.boat_craft(w, tick, &what, why) {
                self.boats.crafts += 1;
                self.boats.pending = true;
                return t;
            }
        }
        self.boats.unmet += 1;
        if self.boats.unmet == 1 || tick >= self.boats.unmet_noted + UNMET_NOTE_TICKS {
            self.boats.unmet_noted = tick;
            self.note(
                tick,
                format!(
                    "boat leg unmet {}: {swum} cells swum in the route of {name}",
                    self.boats.unmet
                ),
                format!(
                    "no boat held; pickaxe {}, wood for one {}, crafts {} of {}",
                    crate::holds_pickaxe(w),
                    crate::boat_trip::boat_recipe(w).is_some(),
                    self.boats.crafts,
                    rules.crafts_max
                ),
            );
        }
        chosen
    }

    /// A boat trip ended: counted, and a failure's water refused.
    pub(crate) fn boat_ended(&mut self, end: Option<crate::boat_trip::End>, water: Cell) {
        use crate::boat_trip::End;
        match end {
            Some(End::Across | End::AcrossNoBoat) => self.boats.across += 1,
            Some(End::NoStart | End::Stalled | End::Thrown) | None => {
                self.boats.fails += 1;
                self.boats.refused.push(water);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refusal_is_on_the_plane() {
        assert!(near((0, 62, 0), (8, 70, -8), REFUSE_NEAR));
        assert!(!near((0, 62, 0), (9, 62, 0), REFUSE_NEAR));
    }
}
