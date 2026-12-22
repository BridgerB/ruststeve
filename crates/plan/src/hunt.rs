//! Hunting (issue 12c, brain/ruststeve/design/food-and-hunting.md): the `hunt` always-row, a port
//! of the core of clojurecraft's forage.clj. Hungry with nothing edible held: the nearest animal
//! in view within the hunt radius whose loot is safe food and that a route reaches; walk beside
//! it, hold the best weapon, strike paced by the weapon's cooldown (a swing before it is charged
//! does a fifth of the damage), then pick up what it dropped. The meat is eaten raw by `eat`.

use data::{EntityKind, ItemKind};
use physics::Controls;
use world::{Act, World};

use crate::hold::{self, Hold};
use crate::make::SurvivalRules;
use crate::path::{Cell, Goal, feet_cell};
use crate::walk::{Arrive, Failure, TaskStatus, Walk, yaw_to};

/// Eye to the animal's middle within which it is struck (the client's 3-block entity reach).
pub const STRIKE_REACH: f64 = 3.0;
/// The animal moved this far from where the walk aims: aim again.
pub const RE_AIM: f64 = 2.0;
/// A walk ends this near the animal (octile on the plane plus height).
pub const APPROACH_RANGE: f64 = 2.0;
/// The most a hunt takes, from its start (a minute).
pub const HUNT_TICKS: u64 = 1200;
/// After the kill, how long its drops are waited for and picked up.
pub const COLLECT_TICKS: u64 = 300;
/// Drops are looked for this near where the animal died.
pub const DROP_RANGE: f64 = 4.0;
// >>> string (issue 76, docs/problems/bow-mobs.md 4d): a sighted hunt.
/// A sighted hunt's prey out of sight this long ends it `Unseen`: five looks round
/// (`memory::sight::LOOK_EVERY` 20 ticks) without it.
pub const SIGHT_LOST_TICKS: u64 = 100;
/// Cells round the prey's feet a stand is looked for in, on the plane: the strike reach rounded
/// up.
pub const STAND_SPAN: i32 = 3;
/// Cells under and over the prey's feet a stand is looked for in: an eye 1.62 over the feet
/// reaches a middle 3 off, so a floor up to 4 under the prey and 1 over it.
pub const STAND_UNDER: i32 = 4;
pub const STAND_OVER: i32 = 1;
// <<< string
/// Animals asked for a route each choice (clojurecraft's `candidates`).
pub const CANDIDATES: usize = 3;

/// The count of hunts of one animal the water escape cut in a row, after one more of `prey`,
/// and whether the animal is now refused (`max` cuts reached; 0 never refuses). A cut hunt is
/// not a failed one, so nothing else refuses it: arm D's run 51085590677 rs-l02-b00 began
/// "hunt Pig 1616" 119 times, each cut by "escape-water", from 30,440 to the no-progress stop
/// at 54,560.
#[must_use]
pub fn water_cut(before: Option<(i32, u32)>, prey: i32, max: u32) -> ((i32, u32), bool) {
    let n = match before {
        Some((id, n)) if id == prey => n + 1,
        Some(_) | None => 1,
    };
    ((prey, n), max > 0 && n >= max)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum HuntFailure {
    /// No route to the animal.
    NoPath,
    /// The walk stopped getting closer.
    NoProgress,
    /// The animal is gone, not by the bot's hand.
    Lost,
    /// Over `HUNT_TICKS`.
    Slow,
    // >>> string (issue 76, 4d): the walk's failures named (`NoPath` stays the first route's).
    /// The prey moved and no route reached its new place.
    ReAim,
    /// The walk ran past its own deadline.
    Deadline,
    /// The walk's target was lost.
    TargetLost,
    /// A sighted hunt: no seen standable cell within strike reach of the prey.
    NoStand,
    /// A sighted hunt: the prey out of sight for `SIGHT_LOST_TICKS`.
    Unseen,
    // <<< string
}

// >>> string (issue 76, 4d)
/// How a hunt walks to its prey. A closed set.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Approach {
    /// Within `APPROACH_RANGE` of the prey's feet (`Goal::Near`): the food hunt's.
    #[default]
    Near,
    /// To a seen standable cell within strike reach of the prey (`stand_cells`), the prey
    /// followed only while seen (`seen::entity_seen`): the bow kit's spiders (race
    /// 46220686534: four spider hunts lost their way to caves 23 to 40 under the bot).
    Sighted,
}

/// The cells a strike reaches the prey at `at` from, nearest the bot's feet `from` first (then
/// by cell, so the order is fixed): standable, seen (`seen::source` admits the floor or the
/// cell), the eye within `STRIKE_REACH` of the prey's middle. At most `max`.
pub fn stand_cells(w: &World, at: [f64; 3], from: [f64; 3], max: usize) -> Vec<Cell> {
    let feet = feet_cell(at);
    let target = middle(at);
    let mut cells = crate::path::Cells::new(w);
    let mut v: Vec<(f64, Cell)> = Vec::new();
    for dy in -STAND_UNDER..=STAND_OVER {
        for dx in -STAND_SPAN..=STAND_SPAN {
            for dz in -STAND_SPAN..=STAND_SPAN {
                let c: Cell = (feet.0 + dx, feet.1 + dy, feet.2 + dz);
                let eye = [
                    f64::from(c.0) + 0.5,
                    f64::from(c.1) + physics::EYE_HEIGHT,
                    f64::from(c.2) + 0.5,
                ];
                if distance(eye, target) > STRIKE_REACH || !cells.standable(c) {
                    continue;
                }
                let centre = [f64::from(c.0) + 0.5, f64::from(c.1), f64::from(c.2) + 0.5];
                v.push((distance(centre, from), c));
            }
        }
    }
    v.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    v.into_iter()
        .map(|(_, c)| c)
        .filter(|c| {
            crate::seen::source(w, (c.0, c.1 - 1, c.2)).is_some()
                || crate::seen::source(w, *c).is_some()
        })
        .take(max)
        .collect()
}
// <<< string

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HuntStatus {
    Running,
    Done,
    Failed(HuntFailure),
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum HuntStage {
    Approach,
    Strike,
    /// The kill made: pick up its drops near `at`.
    Collect {
        at: [f64; 3],
        since: u64,
    },
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Hunt {
    pub prey: i32,
    pub kind: EntityKind,
    pub stage: HuntStage,
    pub walk: Option<Walk>,
    /// The cell the walk aims at.
    pub aimed: Option<Cell>,
    pub last_seen: [f64; 3],
    pub last_swing: Option<u64>,
    pub swings: u32,
    pub kills_before: u64,
    pub started: u64,
    // >>> E8 (issue 20, the bow line): drops picked up besides the meat (a chicken's feathers, a
    // spider's string; race 46047707279: the collect looked only for meat).
    #[serde(default)]
    pub extra: Vec<ItemKind>,
    // <<< E8
    // >>> string (issue 76, 4d): how it walks, and the tick the prey was last seen.
    #[serde(default)]
    pub approach: Approach,
    #[serde(default)]
    pub seen_at: u64,
    // <<< string
}

/// The foods a kind of animal drops that are safe, or cook into a safe one (a chicken's: never
/// eaten raw, cooked before the Nether; overworld-leg wall 4).
fn meat(kind: EntityKind, rules: &SurvivalRules) -> Vec<ItemKind> {
    data::generated::loot::mob_drops_of(kind)
        .iter()
        .map(|d| d.item)
        .filter(|i| {
            data::generated::item_props::food_of(*i).is_some()
                && (!rules.unsafe_foods.contains(i)
                    || crate::eat::cooks(*i)
                        .is_some_and(|r| !rules.unsafe_foods.contains(&r.result)))
        })
        .collect()
}

/// Is this kind of mob game: a creature (passive) whose loot is safe food?
pub fn game(kind: EntityKind, rules: &SurvivalRules) -> bool {
    data::generated::mobs::MOBS
        .iter()
        .any(|m| m.entity == kind && m.category == data::generated::mobs::MobCategory::Creature)
        && !meat(kind, rules).is_empty()
}

fn middle(p: [f64; 3]) -> [f64; 3] {
    [p[0], p[1] + 0.5, p[2]]
}

fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt()
}

/// The animals in view, nearest first: game, alive, not refused, within `radius` of the feet.
pub fn prey(
    w: &World,
    rules: &SurvivalRules,
    radius: f64,
    refused: &[i32],
) -> Vec<(i32, EntityKind)> {
    let Some(body) = w.body else {
        return Vec::new();
    };
    // >>> food (78): never an animal that fights back (config/food.toml [plan] fights_back,
    // docs/problems/food.md wall 3); the food plan notes "hunt: skip <kind> (fights back)".
    let back = crate::food::fights_back_kinds();
    // <<< food (78)
    let mut v: Vec<(f64, i32, EntityKind)> = w
        .entities
        .iter()
        .filter(|(id, e)| !e.dead && !refused.contains(id) && game(e.kind, rules))
        // >>> food (78)
        .filter(|(_, e)| !back.contains(&e.kind))
        // <<< food (78)
        .map(|(id, e)| (distance(body.pos, e.pos), *id, e.kind))
        .filter(|(d, _, _)| *d <= radius)
        // >>> sight (issue 76): an animal is prey only when seen (the server tracks mobs
        // through rock: race 46220686534 lane 0 hunted cave mobs 26 to 33 under its feet).
        // After the radius, so only the near are judged.
        .filter(|(_, id, _)| crate::seen::entity_id_seen(w, *id))
        // <<< sight
        .collect();
    v.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    v.into_iter().map(|(_, id, k)| (id, k)).collect()
}

/// The animals in view farther than `radius` from the feet, nearest first, with the distance:
/// game the hunt row does not take (alive, seen, never one that fights back), less the `known`
/// ids. What "seen and not hunted" is counted from (director Dec 21 2:10 PM).
pub fn game_beyond(
    w: &World,
    rules: &SurvivalRules,
    radius: f64,
    known: &[i32],
) -> Vec<(i32, EntityKind, f64)> {
    let Some(body) = w.body else {
        return Vec::new();
    };
    let back = crate::food::fights_back_kinds();
    let mut v: Vec<(f64, i32, EntityKind)> = w
        .entities
        .iter()
        .filter(|(id, e)| !e.dead && !known.contains(id) && game(e.kind, rules))
        .filter(|(_, e)| !back.contains(&e.kind))
        .map(|(id, e)| (distance(body.pos, e.pos), *id, e.kind))
        .filter(|(d, _, _)| *d > radius)
        .filter(|(_, id, _)| crate::seen::entity_id_seen(w, *id))
        .collect();
    v.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    v.into_iter().map(|(d, id, k)| (id, k, d)).collect()
}

/// The held item that hits hardest, if any hits harder than the hand.
pub fn weapon(w: &World) -> Option<ItemKind> {
    crate::held(w)
        .into_iter()
        .filter(|(_, n)| *n > 0)
        .filter_map(|(k, _)| data::generated::item_props::weapon_of(k).map(|wp| (k, wp.damage)))
        .filter(|(_, d)| *d > 0.0)
        .max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.id().cmp(&a.0.id())))
        .map(|(k, _)| k)
}

/// Ticks between full swings with what is held: 20 / (4 + the attack speed modifier).
pub fn swing_ticks(w: &World) -> f64 {
    let held = crate::dig::held_item(w);
    let speed = 4.0
        + held
            .and_then(data::generated::item_props::weapon_of)
            .map_or(0.0, |wp| wp.speed);
    20.0 / speed.max(0.1)
}

fn approach(target: Cell, tick: u64) -> Walk {
    Walk::new(
        target,
        Goal::Near {
            pos: target,
            range: APPROACH_RANGE,
        },
        Arrive::Goal,
        tick,
    )
}

impl Hunt {
    pub fn new(w: &World, prey: i32, kind: EntityKind, tick: u64) -> Self {
        let last_seen = w.entities.get(&prey).map_or([0.0; 3], |e| e.pos);
        Self {
            prey,
            kind,
            stage: HuntStage::Approach,
            walk: None,
            aimed: None,
            last_seen,
            last_swing: None,
            swings: 0,
            kills_before: w.kills,
            started: tick,
            extra: Vec::new(),
            approach: Approach::Near,
            seen_at: tick,
        }
    }

    // >>> string (issue 76, 4d)
    /// A sighted hunt (`Approach::Sighted`) of a prey seen now.
    pub fn sighted(w: &World, prey: i32, kind: EntityKind, tick: u64) -> Self {
        Self {
            approach: Approach::Sighted,
            ..Self::new(w, prey, kind, tick)
        }
    }

    /// A route to beside the prey's last seen place: `approach` for `Near`; for `Sighted`, the
    /// first of `CANDIDATES` stand cells (`stand_cells`) a route reaches. `Err` names why none.
    fn route(&self, w: &World, tick: u64) -> Result<(Walk, Cell), HuntFailure> {
        let cell = feet_cell(self.last_seen);
        match self.approach {
            Approach::Near => {
                let mut walk = approach(cell, tick);
                if walk.route_now(w, tick) {
                    Ok((walk, cell))
                } else {
                    Err(HuntFailure::NoPath)
                }
            }
            Approach::Sighted => {
                let from = w.body.map_or(self.last_seen, |b| b.pos);
                let stands = stand_cells(w, self.last_seen, from, CANDIDATES);
                if stands.is_empty() {
                    return Err(HuntFailure::NoStand);
                }
                stands
                    .into_iter()
                    .find_map(|s| {
                        let mut walk = Walk::new(s, Goal::Block { pos: s }, Arrive::Goal, tick);
                        walk.route_now(w, tick).then_some((walk, cell))
                    })
                    .ok_or(HuntFailure::NoPath)
            }
        }
    }
    // <<< string

    /// Can a walk reach beside it now? (the churn invariant: no hunt starts without a way).
    pub fn reachable(&mut self, w: &World, tick: u64) -> bool {
        // >>> string (issue 76, 4d): the route by the hunt's approach.
        match self.route(w, tick) {
            Ok((walk, cell)) => {
                self.walk = Some(walk);
                self.aimed = Some(cell);
                true
            }
            Err(_) => false,
        }
        // <<< string
    }

    pub fn step(
        &mut self,
        w: &World,
        rules: &SurvivalRules,
        tick: u64,
    ) -> (Controls, Option<Act>, HuntStatus) {
        let still = Controls::default();
        let Some(body) = w.body else {
            return (still, None, HuntStatus::Failed(HuntFailure::Lost));
        };
        if tick.saturating_sub(self.started) > HUNT_TICKS {
            return (still, None, HuntStatus::Failed(HuntFailure::Slow));
        }
        let alive = w
            .entities
            .get(&self.prey)
            .filter(|e| !e.dead)
            .map(|e| e.pos);
        // >>> string (issue 76, 4d): a sighted hunt follows its prey only while it is seen.
        let sighted = self.approach == Approach::Sighted;
        let in_sight = !sighted || crate::seen::entity_id_seen(w, self.prey);
        if let Some(p) = alive
            && in_sight
        {
            self.last_seen = p;
            self.seen_at = tick;
        }
        if sighted && alive.is_some() && tick.saturating_sub(self.seen_at) > SIGHT_LOST_TICKS {
            return (still, None, HuntStatus::Failed(HuntFailure::Unseen));
        }
        // <<< string
        if !matches!(self.stage, HuntStage::Collect { .. }) && alive.is_none() {
            if w.kills > self.kills_before {
                self.stage = HuntStage::Collect {
                    at: self.last_seen,
                    since: tick,
                };
                self.walk = None;
            } else {
                return (still, None, HuntStatus::Failed(HuntFailure::Lost));
            }
        }
        let eye = [body.pos[0], body.pos[1] + physics::EYE_HEIGHT, body.pos[2]];
        match self.stage {
            HuntStage::Collect { at, since } => {
                let mut foods = meat(self.kind, rules);
                foods.extend(self.extra.iter().copied());
                let drop = w
                    .entities
                    .values()
                    .filter(|e| e.item().is_some_and(|(k, _)| foods.contains(&k)))
                    .map(|e| e.pos)
                    .filter(|p| distance(*p, at) <= DROP_RANGE)
                    .min_by(|a, b| distance(*a, body.pos).total_cmp(&distance(*b, body.pos)));
                let waited = tick.saturating_sub(since);
                let Some(p) = drop else {
                    // Nothing (left) to pick up once the drops have had time to land.
                    return if waited > 20 {
                        (still, None, HuntStatus::Done)
                    } else {
                        (still, None, HuntStatus::Running)
                    };
                };
                if waited > COLLECT_TICKS {
                    return (still, None, HuntStatus::Done);
                }
                let cell = feet_cell(p);
                if self.aimed != Some(cell) || self.walk.is_none() {
                    let mut walk = Walk::new(
                        cell,
                        Goal::Near {
                            pos: cell,
                            range: 1.0,
                        },
                        Arrive::Goal,
                        tick,
                    );
                    if !walk.route_now(w, tick) {
                        return (still, None, HuntStatus::Done);
                    }
                    self.walk = Some(walk);
                    self.aimed = Some(cell);
                }
                let Some(walk) = self.walk.as_mut() else {
                    return (still, None, HuntStatus::Running);
                };
                let (c, status) = walk.step(w, tick);
                if !matches!(status, TaskStatus::Running) {
                    self.walk = None;
                }
                (c, None, HuntStatus::Running)
            }
            HuntStage::Approach | HuntStage::Strike => {
                let target = middle(self.last_seen);
                if distance(eye, target) <= STRIKE_REACH && in_sight {
                    self.stage = HuntStage::Strike;
                    self.walk = None;
                    let face = Controls {
                        yaw: yaw_to(body.pos, target),
                        ..still
                    };
                    if let Some(wp) = weapon(w) {
                        match hold::toward(w, wp) {
                            Hold::Held | Hold::Missing => {}
                            Hold::Act(a) => return (face, Some(a), HuntStatus::Running),
                            Hold::Wait => return (face, None, HuntStatus::Running),
                        }
                    }
                    let ready = (swing_ticks(w) * crate::dig::slowdown(w)).ceil() as u64 + 1;
                    if self
                        .last_swing
                        .is_none_or(|t| tick.saturating_sub(t) >= ready)
                    {
                        self.last_swing = Some(tick);
                        self.swings += 1;
                        return (
                            face,
                            Some(Act::Attack { entity: self.prey }),
                            HuntStatus::Running,
                        );
                    }
                    return (face, None, HuntStatus::Running);
                }
                self.stage = HuntStage::Approach;
                let cell = feet_cell(self.last_seen);
                let moved = self.aimed.is_none_or(|a| {
                    let d = |x: i32, y: i32| f64::from(x - y);
                    (d(a.0, cell.0).powi(2) + d(a.2, cell.2).powi(2)).sqrt() > RE_AIM
                });
                if moved || self.walk.is_none() {
                    // >>> string (issue 76, 4d): the route by the approach; a failed re-aim named.
                    match self.route(w, tick) {
                        Ok((walk, at)) => {
                            self.walk = Some(walk);
                            self.aimed = Some(at);
                        }
                        Err(f) => {
                            let f = if f == HuntFailure::NoPath && self.aimed.is_some() && moved {
                                HuntFailure::ReAim
                            } else {
                                f
                            };
                            return (still, None, HuntStatus::Failed(f));
                        }
                    }
                    // <<< string
                }
                let Some(walk) = self.walk.as_mut() else {
                    return (still, None, HuntStatus::Running);
                };
                let (c, status) = walk.step(w, tick);
                match status {
                    TaskStatus::Running => (c, None, HuntStatus::Running),
                    // Arrived beside it and still not in reach: aim again next tick.
                    TaskStatus::Done => {
                        self.walk = None;
                        (c, None, HuntStatus::Running)
                    }
                    TaskStatus::Failed(Failure::NoProgress) => {
                        (still, None, HuntStatus::Failed(HuntFailure::NoProgress))
                    }
                    // >>> string (issue 76, 4d): each walk failure named.
                    TaskStatus::Failed(Failure::NoPath) => {
                        (still, None, HuntStatus::Failed(HuntFailure::NoPath))
                    }
                    TaskStatus::Failed(Failure::Deadline) => {
                        (still, None, HuntStatus::Failed(HuntFailure::Deadline))
                    }
                    TaskStatus::Failed(Failure::TargetLost) => {
                        (still, None, HuntStatus::Failed(HuntFailure::TargetLost))
                    } // <<< string
                }
            }
        }
    }
}
