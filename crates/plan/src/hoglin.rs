//! Fortress-search wall 26 (#218): pork from a hoglin before the fortress's long stay, while
//! healthy. Race 48177559505 (#218's spawner snapshot, main, 4 of 4): each bot stood at the
//! spawner in a crimson forest at 20 health with no food held and two hoglins 31 blocks off,
//! never hunted them (the barter's hunt runs only for a barter), ate nothing all run, and rested
//! to the cap at food 17 under the line health comes back from. A hoglin is the Nether's only
//! meat. The hunt is begun only at the engage line or over, never under the danger line; a fight
//! that brings the bot under the engage line ends it (the defend row takes the hoglin that
//! turns, and no hunt is begun again until health is back).

use data::{EntityKind, ItemKind};
use world::{Entity, World};

use crate::path::{self, Goal};
use crate::walk::{Arrive, Walk};
use crate::{Plan, Task};

/// Food points held under which a seen hoglin is hunted: two cooked meats.
pub const HOGLIN_FOOD: i32 = 16;
/// Hunts begun at most in a run (each a target that a route reaches).
pub const HOGLIN_HUNTS: u32 = 6;
/// Blocks round a hoglin within which another adult makes it a herd, never hunted (race
/// 48235969705 lane 0: its second hunt, a hoglin 10 off, killed it from 20 health in 100 ticks).
pub const HERD: f64 = 6.0;

/// A baby hoglin (`AgeableMob`'s baby flag, index 16): it drops nothing.
fn baby(e: &Entity) -> bool {
    matches!(
        e.metadata.get(&16),
        Some(protocol::metadata::MetaValue::Bool(true))
    )
}

fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// Whether a hoglin hunt may begin: health at the engage line or over, short of `HOGLIN_FOOD`,
/// hunts left. Pure, for the tests.
pub fn hunt_allowed(health: f32, engage: f32, food_points: i32, hunts: u32) -> bool {
    health >= engage && food_points < HOGLIN_FOOD && hunts < HOGLIN_HUNTS
}

impl Plan {
    /// Pork lying near, then the nearest seen adult hoglin a route reaches, within the starving
    /// radius with no food held, else the hunt radius. `None`: not allowed, or none to hunt.
    pub(crate) fn hoglin_food(&mut self, w: &World, tick: u64) -> Option<Task> {
        let rules = self.table.as_ref()?.survival.clone();
        let health = w.player.health?;
        let food = crate::eat::food_points(w, &rules);
        if !hunt_allowed(health, rules.engage_health, food, self.hoglin.hunts) {
            // The hunt's end, said once: a fight brought the bot under the engage line.
            if self.hoglin.hunts > 0
                && health < rules.engage_health
                && food < HOGLIN_FOOD
                && !self.hoglin.ended_noted
            {
                self.hoglin.ended_noted = true;
                self.note(
                    tick,
                    "hoglin hunt: over, health under the engage line".to_owned(),
                    format!(
                        "health {health:.1} under {}; {food} food points held after {} hunts",
                        rules.engage_health, self.hoglin.hunts
                    ),
                );
            }
            return None;
        }
        self.hoglin.ended_noted = false;
        // v2 (race 48235969705: 5 of 7 died, 0 of 8 on main): never from under fire. Lane 6 walked
        // to a hoglin 34 off under the awake spawner at tick 140 and burned at 520.
        if let Some(why) = crate::cover::unsafe_to_work(w) {
            if !self.hoglin.unsafe_noted {
                self.hoglin.unsafe_noted = true;
                self.note(
                    tick,
                    "hoglin hunt: not from here".to_owned(),
                    format!("{why}; {food} food points held"),
                );
            }
            return None;
        }
        let body = w.body?;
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
                self.note(
                    tick,
                    format!("hoglin hunt: pick up pork at {c:?}"),
                    format!("{food} food points held"),
                );
                return Some(Task::Explore(walk));
            }
        }
        let radius = if food == 0 {
            rules.starving_radius
        } else {
            rules.hunt_radius
        };
        let mut hogs: Vec<(f64, i32)> = w
            .entities
            .iter()
            .filter(|(id, e)| {
                e.kind == EntityKind::Hoglin
                    && !e.dead
                    && !baby(e)
                    && !self.refused_prey.contains(id)
            })
            .filter(|(id, e)| {
                crate::cover::spawners_awake(w, e.pos).is_empty()
                    && !w.entities.iter().any(|(o, x)| {
                        o != *id
                            && x.kind == EntityKind::Hoglin
                            && !x.dead
                            && !baby(x)
                            && dist(x.pos, e.pos) <= HERD
                    })
            })
            .map(|(id, e)| (dist(e.pos, body.pos), *id))
            .filter(|(d, id)| *d <= radius && crate::seen::entity_id_seen(w, *id))
            .collect();
        hogs.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        for (d, id) in hogs.into_iter().take(crate::hunt::CANDIDATES) {
            let mut h = crate::hunt::Hunt::new(w, id, EntityKind::Hoglin, tick);
            if h.reachable(w, tick) {
                self.hoglin.hunts += 1;
                self.note(
                    tick,
                    format!("hoglin hunt: hoglin {id}"),
                    format!(
                        "{d:.0} off; health {health:.1}, {food} food points held; hunt {} of {HOGLIN_HUNTS}",
                        self.hoglin.hunts
                    ),
                );
                return Some(Task::Hunt(Box::new(h)));
            }
            self.refused_prey.push(id);
        }
        None
    }
}

/// The hunt's counters on the plan.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct HoglinState {
    #[serde(default)]
    pub hunts: u32,
    #[serde(default)]
    pub ended_noted: bool,
    #[serde(default)]
    pub unsafe_noted: bool,
}
