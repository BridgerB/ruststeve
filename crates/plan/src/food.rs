//! Issue 78, the food plan (docs/problems/food.md, brain/ruststeve/design/food-and-hunting.md):
//! what a leg is expected to spend against what the bot holds, and the cheapest cover for the
//! gap among what it has seen. Wall 1 (G1): the first stocking asked `food_reserve` 48 in the
//! pack (the Nether's number) and looked for animals on an 18,000-tick clock alone; 111 of 112
//! bots of relay 46175459562 ran the clock out, the median one with 0 food points held. Now the
//! opening asks the food plan for its own leg, and a look that sees nothing and gains nothing
//! for `look_dry_walks` walks in a row ends.
//!
//! Numbers are data: `config/food.toml` (`FoodRules`), each with its source.

use data::{BlockKind, EntityKind, ItemKind};
use world::World;

use crate::make::SurvivalRules;
use crate::path::{self, Cell, Goal};
use crate::walk::{Arrive, Walk};

pub const FOOD_TOML: &str = include_str!("../../../config/food.toml");

/// `config/food.toml`.
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
pub struct FoodRules {
    pub exhaustion: Exhaustion,
    pub plan: PlanRules,
    pub leg: Vec<Leg>,
    pub crop: Vec<CropRow>,
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize)]
pub struct Exhaustion {
    pub sprint_per_metre: f64,
    pub jump: f64,
    pub sprint_jump: f64,
    pub per_point: f64,
    pub heal_per_hp: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize)]
pub struct PlanRules {
    pub walk_blocks_per_tick: f64,
    pub hunt_ticks: u64,
    pub crop_ticks: u64,
    pub look_dry_walks: u32,
}

/// What a leg is expected to spend: a measured rate over its ticks, the health expected to be
/// healed, and sprint beyond what the sprint budget pays for itself.
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
pub struct Leg {
    pub name: String,
    pub ticks: u64,
    pub rate_per_1000: f64,
    pub hurt_hp: f64,
    pub sprint_m: f64,
}

/// A crop's ripe drop, by name in the file.
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
pub struct CropRow {
    pub block: String,
    pub item: String,
    pub mean_count: f64,
}

impl FoodRules {
    pub fn parse(text: &str) -> Result<Self, String> {
        let r: Self = toml::from_str(text).map_err(|e| e.to_string())?;
        if let Some(c) = r.crop.iter().find(|c| {
            BlockKind::from_name(&c.block).is_none() || ItemKind::from_name(&c.item).is_none()
        }) {
            return Err(format!(
                "food.toml: crop {} / {} is no block or item",
                c.block, c.item
            ));
        }
        Ok(r)
    }

    /// The rules compiled in from `config/food.toml`.
    pub fn compiled() -> Result<Self, String> {
        Self::parse(FOOD_TOML)
    }

    pub fn leg(&self, name: &str) -> Option<&Leg> {
        self.leg.iter().find(|l| l.name == name)
    }

    /// The crops whose ripe drop is food, with the drop and its mean count.
    pub fn crops(&self) -> Vec<(BlockKind, ItemKind, f64)> {
        self.crop
            .iter()
            .filter_map(|c| {
                Some((
                    BlockKind::from_name(&c.block)?,
                    ItemKind::from_name(&c.item)?,
                    c.mean_count,
                ))
            })
            .collect()
    }
}

/// Food points (hunger and saturation) an item gives when eaten, if it is safe food.
pub fn points(item: ItemKind, rules: &SurvivalRules) -> f64 {
    if rules.unsafe_foods.contains(&item) {
        return 0.0;
    }
    data::generated::item_props::food_of(item)
        .map_or(0.0, |f| f64::from(f.nutrition) + f64::from(f.saturation))
}

/// The leg's expected spend in food points.
pub fn spend(leg: &Leg, ex: &Exhaustion) -> f64 {
    leg.ticks as f64 / 1000.0 * leg.rate_per_1000
        + (leg.sprint_m * ex.sprint_per_metre + leg.hurt_hp * ex.heal_per_hp) / ex.per_point
}

/// What the bot holds against a leg, in food points: the bar down to `hungry_below` (under it
/// the bot is hungry), the saturation, and every safe food in the pack, hunger and saturation.
pub fn held(w: &World, rules: &SurvivalRules) -> f64 {
    let bar = w
        .player
        .food
        .map_or(0.0, |f| f64::from((f - rules.hungry_below).max(0)));
    let saturation = w.player.saturation.map_or(0.0, f64::from);
    let pack: f64 = crate::held(w)
        .into_iter()
        .filter(|(_, n)| *n > 0)
        .map(|(k, n)| points(k, rules) * f64::from(n))
        .sum();
    bar + saturation + pack
}

/// The cheapest way seen to cover a gap. A closed set: fishing, breeding and a farm come as
/// their own variants when they are built.
#[derive(Clone, Debug, PartialEq)]
pub enum Cover {
    /// An animal seen: walk to it, kill it, pick up its meat.
    Hunt {
        entity: i32,
        kind: EntityKind,
        distance: f64,
        points: f64,
        ticks: u64,
    },
    /// Ripe crops seen with an exposed face, nearest first: walk, dig, pick up.
    Crops {
        kind: BlockKind,
        cells: Vec<Cell>,
        points: f64,
        ticks: u64,
    },
}

impl Cover {
    pub fn points(&self) -> f64 {
        match self {
            Cover::Hunt { points, .. } | Cover::Crops { points, .. } => *points,
        }
    }

    pub fn ticks(&self) -> u64 {
        match self {
            Cover::Hunt { ticks, .. } | Cover::Crops { ticks, .. } => *ticks,
        }
    }

    /// Food points a tick of work: the ranking.
    pub fn yield_per_tick(&self) -> f64 {
        self.points() / self.ticks().max(1) as f64
    }

    pub fn name(&self) -> String {
        match self {
            Cover::Hunt { kind, distance, .. } => format!("hunt {kind:?} {distance:.0} off"),
            Cover::Crops { kind, cells, .. } => {
                format!("{} ripe {kind:?} from {:?}", cells.len(), cells.first())
            }
        }
    }
}

/// The plan for a leg: need, have, the gap, and the covers seen, best first.
#[derive(Clone, Debug, PartialEq)]
pub struct FoodPlan {
    pub leg: String,
    pub need: f64,
    pub have: f64,
    pub gap: f64,
    pub covers: Vec<Cover>,
}

impl FoodPlan {
    pub fn covered(&self) -> bool {
        self.gap <= 0.0
    }

    pub fn best(&self) -> Option<&Cover> {
        self.covers.first()
    }

    /// The ledger's words: "need N, have H, gap G; cover C".
    pub fn say(&self) -> String {
        format!(
            "{} leg: need {:.1}, have {:.1}, gap {:.1}; {}",
            self.leg,
            self.need,
            self.have,
            self.gap.max(0.0),
            self.best().map_or("no cover seen".to_owned(), |c| format!(
                "cover {} ({:.1} points in {} ticks)",
                c.name(),
                c.points(),
                c.ticks()
            ))
        )
    }
}

fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt()
}

fn centre(c: Cell) -> [f64; 3] {
    [
        f64::from(c.0) + 0.5,
        f64::from(c.1) + 0.5,
        f64::from(c.2) + 0.5,
    ]
}

/// The mean food points of an animal's loot (each drop's count range's middle).
pub fn meat_points(kind: EntityKind, rules: &SurvivalRules) -> f64 {
    data::generated::loot::mob_drops_of(kind)
        .iter()
        .map(|d| points(d.item, rules) * (d.min + d.max) as f64 / 2.0)
        .sum()
}

/// Every cover seen for a gap, best first (food points a tick of work; ties by kind of cover,
/// then nearest). Only what was seen: animals the server shows, crops with an exposed face and
/// at their last age (no X-ray). A crops cover takes the nearest ripe cells that fill the gap.
pub fn covers(
    w: &World,
    rules: &SurvivalRules,
    food: &FoodRules,
    gap: f64,
    refused: &[i32],
) -> Vec<Cover> {
    let Some(body) = w.body else {
        return Vec::new();
    };
    let walk = |d: f64| (d / food.plan.walk_blocks_per_tick).ceil() as u64;
    let mut v: Vec<Cover> = w
        .entities
        .iter()
        .filter(|(id, e)| !e.dead && !refused.contains(id) && crate::hunt::game(e.kind, rules))
        .map(|(id, e)| {
            let d = distance(body.pos, e.pos);
            Cover::Hunt {
                entity: *id,
                kind: e.kind,
                distance: d,
                points: meat_points(e.kind, rules),
                ticks: walk(d) + food.plan.hunt_ticks,
            }
        })
        .filter(|c| c.points() > 0.0)
        .collect();
    for (block, item, mean) in food.crops() {
        let each = points(item, rules) * mean;
        if each <= 0.0 {
            continue;
        }
        let ripe: Vec<Cell> = crate::exposed_near(w, &[block])
            .into_iter()
            .filter(|c| {
                w.crop_age(world::BlockPos::new(c.0, c.1, c.2))
                    .is_some_and(world::CropAge::ripe)
            })
            .collect();
        let Some(first) = ripe.first().copied() else {
            continue;
        };
        let n = ((gap.max(0.0) / each).ceil() as usize).clamp(1, ripe.len());
        let cells: Vec<Cell> = ripe.into_iter().take(n).collect();
        // The walk to the first, a crop's work each, and a block's walk between neighbours.
        let ticks = walk(distance(body.pos, centre(first)))
            + n as u64 * food.plan.crop_ticks
            + walk(n.saturating_sub(1) as f64);
        v.push(Cover::Crops {
            kind: block,
            cells,
            points: each * n as f64,
            ticks,
        });
    }
    v.sort_by(|a, b| {
        b.yield_per_tick()
            .total_cmp(&a.yield_per_tick())
            .then(a.ticks().cmp(&b.ticks()))
    });
    v
}

/// The food plan for a leg from where the bot stands.
pub fn plan(
    w: &World,
    rules: &SurvivalRules,
    food: &FoodRules,
    leg: &Leg,
    refused: &[i32],
) -> FoodPlan {
    let need = spend(leg, &food.exhaustion);
    let have = held(w, rules);
    let gap = need - have;
    FoodPlan {
        leg: leg.name.clone(),
        need,
        have,
        gap,
        covers: if gap > 0.0 {
            covers(w, rules, food, gap, refused)
        } else {
            Vec::new()
        },
    }
}

/// The look for food's progress invariant: walks in a row that saw no cover and gained no food.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Look {
    pub walks: u32,
    pub dry: u32,
    /// Food held (`held`) when the last walk began.
    pub have: Option<f64>,
    /// Over: no more walks this stocking.
    pub over: bool,
    /// The plan was noted (once a stocking).
    pub noted: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LookStep {
    /// Walk out once more.
    Walk,
    /// The look is over: `dry` walks in a row gained nothing.
    Over,
}

impl Look {
    /// A walk is about to begin with `have` food held and `seen` covers in sight: count it.
    pub fn walk(&mut self, have: f64, seen: usize, rules: &PlanRules) -> LookStep {
        if self.over {
            return LookStep::Over;
        }
        // The first walk has nothing behind it to judge; each later one judges the walk before.
        let dry = match self.have {
            None => false,
            Some(h) => have <= h + 1e-6 && seen == 0,
        };
        self.dry = if dry { self.dry + 1 } else { 0 };
        self.have = Some(have);
        if self.dry >= rules.look_dry_walks {
            self.over = true;
            return LookStep::Over;
        }
        self.walks += 1;
        LookStep::Walk
    }
}

/// The opening's stocking clock (the old `provision_ticks * 3`): the outer cap the look keeps
/// besides its own invariant.
pub const OPENING_CLOCKS: u64 = 3;

impl crate::Plan {
    /// The first stocking's food (G1): the opening leg's plan. Covered, or the look over, or the
    /// old clock out: `None`, and the stocking goes on. A gap: the best cover seen (ripe crops dug
    /// in reach or walked to; an animal out of the hunt row's radius walked toward; one in it is
    /// the hunt row's), else a look walk while it keeps finding something.
    pub(crate) fn opening_food(
        &mut self,
        w: &World,
        rules: &SurvivalRules,
        tick: u64,
        spent: u64,
    ) -> Option<crate::Task> {
        let done = |p: &mut Self| {
            p.food_look = Look::default();
            None
        };
        let food = match FoodRules::compiled() {
            Ok(f) => f,
            Err(e) => {
                self.note(tick, "food plan: no rules".to_owned(), e);
                return done(self);
            }
        };
        let Some(leg) = food.leg("opening").cloned() else {
            self.note(
                tick,
                "food plan: no rules".to_owned(),
                "config/food.toml has no opening leg".to_owned(),
            );
            return done(self);
        };
        let fp = plan(w, rules, &food, &leg, &self.refused_prey);
        if !self.food_look.noted {
            self.food_look.noted = true;
            self.note(tick, "food plan".to_owned(), fp.say());
        }
        if fp.covered() {
            if self.food_look.walks > 0 {
                self.note(
                    tick,
                    "food plan: covered".to_owned(),
                    format!("{}; after {} look walks", fp.say(), self.food_look.walks),
                );
            }
            return done(self);
        }
        if spent >= rules.provision_ticks * OPENING_CLOCKS {
            self.note(
                tick,
                "food look over".to_owned(),
                format!("{}; the clock, {spent} ticks", fp.say()),
            );
            return done(self);
        }
        // The best cover first: crops are this path's own; an animal in the hunt row's radius is
        // left to it (it is in force whenever one is in view while provisioning).
        let radius = self.hunt_radius(w, rules);
        for c in &fp.covers {
            match c {
                Cover::Crops { cells, kind, .. } => {
                    if let Some(t) = self.crop_task(w, cells, *kind, tick) {
                        return Some(t);
                    }
                }
                Cover::Hunt {
                    entity, distance, ..
                } => {
                    if *distance <= radius {
                        continue;
                    }
                    let Some(e) = w.entities.get(entity) else {
                        continue;
                    };
                    let target = path::feet_cell(e.pos);
                    let mut walk = Walk::new(
                        target,
                        Goal::Near {
                            pos: target,
                            range: radius / 2.0,
                        },
                        Arrive::Goal,
                        tick,
                    );
                    if walk.route_now(w, tick) {
                        self.walks += 1;
                        self.note(
                            tick,
                            format!("food: walk toward {target:?}"),
                            format!("the food plan's cover: {}", c.name()),
                        );
                        return Some(crate::Task::Explore(walk));
                    }
                    self.expanded += walk.expanded;
                }
            }
        }
        match self.food_look.walk(fp.have, fp.covers.len(), &food.plan) {
            LookStep::Over => {
                self.note(
                    tick,
                    "food look over".to_owned(),
                    format!(
                        "{}; {} walks, the last {} with no cover seen and no food gained",
                        fp.say(),
                        self.food_look.walks,
                        self.food_look.dry
                    ),
                );
                done(self)
            }
            LookStep::Walk => {
                let why = format!("{}: look for food", fp.say());
                let t = self.explore_walk(w, tick, &why);
                if t.is_none() {
                    return done(self);
                }
                t
            }
        }
    }

    /// A ripe crop of the cover: dug when in reach, else walked to (the walk ends beside it and
    /// the next choice digs it). Refused crops are skipped.
    fn crop_task(
        &mut self,
        w: &World,
        cells: &[Cell],
        kind: BlockKind,
        tick: u64,
    ) -> Option<crate::Task> {
        let body = w.body?;
        let eye = [body.pos[0], body.pos[1] + physics::EYE_HEIGHT, body.pos[2]];
        let open: Vec<Cell> = cells
            .iter()
            .copied()
            .filter(|c| !self.refused_now(*c, tick))
            .collect();
        for c in &open {
            if distance(eye, centre(*c)) <= crate::walk::REACH {
                self.note(
                    tick,
                    format!("food: dig crop {kind:?} at {c:?}"),
                    "a ripe crop in reach, dug for its drop".to_owned(),
                );
                return Some(crate::Task::Dig(crate::dig::Dig::new(w, *c, tick)));
            }
            let mut walk = Walk::to_dig(*c, tick);
            if walk.route_now(w, tick) {
                self.walks += 1;
                self.note(
                    tick,
                    format!("food: walk to crop {kind:?} at {c:?}"),
                    "the food plan's cover: ripe crops seen".to_owned(),
                );
                return Some(crate::Task::ToLog(walk));
            }
            self.expanded += walk.expanded;
            self.refuse(*c, tick);
        }
        None
    }
}
