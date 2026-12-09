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

// The night after dusk on the wood gather (wall 6), its own file beside this one.
#[path = "night.rs"]
pub mod night;

pub const FOOD_TOML: &str = include_str!("../../../config/food.toml");

/// `config/food.toml`.
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
pub struct FoodRules {
    pub exhaustion: Exhaustion,
    pub plan: PlanRules,
    pub leg: Vec<Leg>,
    pub crop: Vec<CropRow>,
    pub night: night::NightRules,
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize)]
pub struct Exhaustion {
    pub sprint_per_metre: f64,
    pub jump: f64,
    pub sprint_jump: f64,
    pub per_point: f64,
    pub heal_per_hp: f64,
}

#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
pub struct PlanRules {
    pub walk_blocks_per_tick: f64,
    pub hunt_ticks: u64,
    pub crop_ticks: u64,
    pub look_dry_walks: u32,
    pub under_rock_margin: i32,
    pub up_stall_tasks: u32,
    /// Animals that answer a hit (wall 3): never a cover and never the hunt row's prey.
    pub fights_back: Vec<String>,
    /// #203 (wall 7): food at or under which unripe crops are covers (`CropRow::unripe_count`).
    pub unripe_when_food_at_most: i32,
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
    /// #203 (wall 7): the drop of the crop short of its last age (0: seeds only, no food).
    #[serde(default)]
    pub unripe_count: f64,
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
        if let Some(k) = r
            .plan
            .fights_back
            .iter()
            .find(|k| EntityKind::from_name(k).is_none())
        {
            return Err(format!("food.toml: fights_back {k} is no entity"));
        }
        Ok(r)
    }

    /// `[plan] fights_back` as kinds.
    pub fn fights_back(&self) -> Vec<EntityKind> {
        self.plan
            .fights_back
            .iter()
            .filter_map(|k| EntityKind::from_name(k))
            .collect()
    }

    /// The rules compiled in from `config/food.toml`.
    pub fn compiled() -> Result<Self, String> {
        Self::parse(FOOD_TOML)
    }

    pub fn leg(&self, name: &str) -> Option<&Leg> {
        self.leg.iter().find(|l| l.name == name)
    }

    /// #203 (wall 7): a crop's drop short of its last age, by block (0 when it drops no food).
    pub fn unripe_count(&self, block: BlockKind) -> f64 {
        self.crop
            .iter()
            .find(|c| BlockKind::from_name(&c.block) == Some(block))
            .map_or(0.0, |c| c.unripe_count)
    }

    /// Starving: the server's food at or under `unripe_when_food_at_most`.
    pub fn starving(&self, w: &World) -> bool {
        w.player
            .food
            .is_some_and(|f| f <= self.plan.unripe_when_food_at_most)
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

/// Wall 3: the animals that answer a hit, from `config/food.toml` (empty if the file does not
/// read, which its own test forbids). The hunt row skips them (`hunt::prey`).
pub fn fights_back_kinds() -> Vec<EntityKind> {
    FoodRules::compiled()
        .map(|r| r.fights_back())
        .unwrap_or_default()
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

/// #203 (wall 7): a crop cell short of its last age.
fn unripe(w: &World, c: Cell) -> bool {
    w.crop_age(world::BlockPos::new(c.0, c.1, c.2))
        .is_some_and(|a| !a.ripe())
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
    let back = food.fights_back();
    let mut v: Vec<Cover> = w
        .entities
        .iter()
        .filter(|(id, e)| {
            !e.dead
                && !refused.contains(id)
                && !back.contains(&e.kind)
                && crate::hunt::game(e.kind, rules)
        })
        // >>> sight (78 on 76's rule): an animal is a cover only when seen; the server tracks
        // mobs through rock (race 46220686534 lane 0 hunted cave mobs under its feet). Last, so
        // only the animals the other filters keep are judged.
        .filter(|(_, e)| crate::seen::entity_seen(w, e))
        // <<< sight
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
        // >>> #203 (wall 7): starving, the unripe crops too, after the ripe, for their own drop.
        let unripe_each = if food.starving(w) {
            points(item, rules) * food.unripe_count(block)
        } else {
            0.0
        };
        let seen = crate::exposed_near(w, &[block]);
        let ripe_at = |c: &Cell| {
            w.crop_age(world::BlockPos::new(c.0, c.1, c.2))
                .is_some_and(world::CropAge::ripe)
        };
        let mut ripe: Vec<(Cell, f64)> = seen
            .iter()
            .filter(|c| ripe_at(c))
            .map(|c| (*c, each))
            .collect();
        if unripe_each > 0.0 {
            ripe.extend(
                seen.iter()
                    .filter(|c| {
                        !ripe_at(c) && w.crop_age(world::BlockPos::new(c.0, c.1, c.2)).is_some()
                    })
                    .map(|c| (*c, unripe_each)),
            );
        }
        let Some(first) = ripe.first().map(|(c, _)| *c) else {
            continue;
        };
        // As many cells, in order, as fill the gap.
        let mut sum = 0.0;
        let mut n = 0usize;
        for (_, y) in &ripe {
            if n > 0 && sum >= gap {
                break;
            }
            sum += y;
            n += 1;
        }
        let cells: Vec<Cell> = ripe.iter().take(n).map(|(c, _)| *c).collect();
        let each = sum / n as f64;
        // <<< #203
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
    /// The animal the look walks toward, held until it is caught, gone or out of the covers
    /// (wall 3: rs-l01-b07 turned between two polar bears every 160 ticks for 15,000).
    #[serde(default)]
    pub target: Option<i32>,
    /// Kinds in view the look passed over because they fight back, noted once each.
    #[serde(default)]
    pub skipped: Vec<String>,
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
    /// The animals `covers` would take but the bot does not see, within the hunt row's radius,
    /// noted once each by the sight rule's note ("not in sight, never a target: ...; a food
    /// cover").
    fn note_unseen_covers(
        &mut self,
        w: &World,
        rules: &SurvivalRules,
        food: &FoodRules,
        tick: u64,
    ) {
        let back = food.fights_back();
        let radius = self.hunt_radius(w, rules);
        self.note_unseen(w, tick, radius, "a food cover", &|e| {
            !back.contains(&e.kind) && crate::hunt::game(e.kind, rules)
        });
    }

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
        self.note_unseen_covers(w, rules, &food, tick);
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
        // Wall 3: no walk out at dusk (rs-l02-b13 walked toward far rabbits into the night and a
        // creeper killed it at 13,580).
        if self.dusk_near(w, tick) {
            self.note(
                tick,
                "food look over".to_owned(),
                format!("{}; dusk", fp.say()),
            );
            return done(self);
        }
        let mut look = std::mem::take(&mut self.food_look);
        self.note_fights_back(w, &food, &mut look, tick);
        // A ripe crop in reach is dug: work, not a walk.
        if let Some(t) = self.crop_in_reach(w, &fp.covers, tick) {
            self.food_look = look;
            return Some(t);
        }
        // Every walk counts (wall 3): one that gained no food is dry, whatever it went after.
        let step = look.walk(fp.have, 0, &food.plan);
        if step == LookStep::Walk {
            let radius = self.hunt_radius(w, rules);
            let t = self.cover_walk(
                w,
                &fp.covers,
                radius,
                &mut look,
                "the food plan's cover",
                tick,
            );
            self.food_look = look;
            if t.is_some() {
                return t;
            }
        } else {
            self.food_look = look;
        }
        match step {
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

    /// #203 (wall 7): the crops seen, taken outside the look: one in reach dug; starving, the
    /// nearest walked to (`crop_walk`). Noted "food: crop outside the look" with why.
    fn crop_any_time(
        &mut self,
        w: &World,
        rules: &SurvivalRules,
        food: &FoodRules,
        tick: u64,
    ) -> Option<crate::Task> {
        let gap = f64::from(20 - w.player.food.unwrap_or(0));
        let found = covers(w, rules, food, gap, &self.refused_prey);
        if !found.iter().any(|c| matches!(c, Cover::Crops { .. })) {
            return None;
        }
        let why = if tick < self.food_up.rest_until {
            "the look resting after a dry trip"
        } else if self.dusk_near(w, tick) {
            "dusk"
        } else {
            "a crop seen"
        };
        let say = |p: &mut Self, what: &str| {
            p.note(
                tick,
                format!("food: crop outside the look ({what})"),
                format!(
                    "{why}; food {:?}, health {:?}",
                    w.player.food, w.player.health
                ),
            );
        };
        if let Some(t) = self.crop_in_reach(w, &found, tick) {
            say(self, "in reach");
            return Some(t);
        }
        if !food.starving(w) {
            return None;
        }
        let (cells, kind) = found.iter().find_map(|c| match c {
            Cover::Crops { cells, kind, .. } => Some((cells.clone(), *kind)),
            Cover::Hunt { .. } => None,
        })?;
        let t = self.crop_walk(w, &cells, kind, tick)?;
        say(self, "a walk, starving");
        Some(t)
    }

    /// A ripe crop of any crops cover within reach of the eye: dug for its drop.
    fn crop_in_reach(&mut self, w: &World, covers: &[Cover], tick: u64) -> Option<crate::Task> {
        let body = w.body?;
        let eye = [body.pos[0], body.pos[1] + physics::EYE_HEIGHT, body.pos[2]];
        let found = covers.iter().find_map(|c| match c {
            Cover::Crops { cells, kind, .. } => cells
                .iter()
                .find(|c| {
                    !self.refused_now(**c, tick) && distance(eye, centre(**c)) <= crate::walk::REACH
                })
                .map(|c| (*c, *kind)),
            Cover::Hunt { .. } => None,
        });
        let (c, kind) = found?;
        // >>> #203 (wall 7): an unripe crop, dug only starving, said so.
        if unripe(w, c) {
            self.note(
                tick,
                format!("food: dig unripe crop {kind:?} at {c:?}"),
                format!(
                    "starving (food {:?}): an unripe crop drops one",
                    w.player.food
                ),
            );
            return Some(crate::Task::Dig(crate::dig::Dig::new(w, c, tick)));
        }
        // <<< #203
        self.note(
            tick,
            format!("food: dig crop {kind:?} at {c:?}"),
            "a ripe crop in reach, dug for its drop".to_owned(),
        );
        Some(crate::Task::Dig(crate::dig::Dig::new(w, c, tick)))
    }

    /// The walk to the best cover (wall 3): the held animal while it is still a cover, else the
    /// covers in rank order, ripe crops walked to beside, an animal beyond the hunt row's radius
    /// walked toward (one in it is the hunt row's) and then held. A cover with no route is
    /// refused (a crop cell) or let go (an animal).
    fn cover_walk(
        &mut self,
        w: &World,
        covers: &[Cover],
        radius: f64,
        look: &mut Look,
        why: &str,
        tick: u64,
    ) -> Option<crate::Task> {
        let held = look.target.and_then(|id| {
            covers
                .iter()
                .find(|c| matches!(c, Cover::Hunt { entity, .. } if *entity == id))
        });
        if held.is_none() {
            look.target = None;
        }
        for c in held.into_iter().chain(covers.iter()) {
            match c {
                Cover::Crops { cells, kind, .. } => {
                    if let Some(t) = self.crop_walk(w, cells, *kind, tick) {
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
                        look.target = Some(*entity);
                        self.note(
                            tick,
                            format!("food: walk toward {target:?}"),
                            format!("{why}: {}; held, walk {} of the look", c.name(), look.walks),
                        );
                        return Some(crate::Task::Explore(walk));
                    }
                    self.expanded += walk.expanded;
                    if look.target == Some(*entity) {
                        look.target = None;
                    }
                }
            }
        }
        None
    }

    /// Wall 3: each kind in view that fights back and would be game, noted once a look.
    fn note_fights_back(&mut self, w: &World, food: &FoodRules, look: &mut Look, tick: u64) {
        let rules = self.table.as_ref().map(|t| t.survival.clone());
        let Some(rules) = rules else {
            return;
        };
        for k in food.fights_back() {
            let name = k.name().unwrap_or("?").to_owned();
            if look.skipped.contains(&name) {
                continue;
            }
            if w.entities
                .values()
                .any(|e| !e.dead && e.kind == k && crate::hunt::game(k, &rules))
            {
                look.skipped.push(name.clone());
                self.note(
                    tick,
                    format!("hunt: skip {name} (fights back)"),
                    "config/food.toml [plan] fights_back: never a cover, never the hunt's prey"
                        .to_owned(),
                );
            }
        }
    }

    /// A ripe crop of the cover walked to (the walk ends beside it and the next choice digs it).
    /// Refused crops are skipped.
    fn crop_walk(
        &mut self,
        w: &World,
        cells: &[Cell],
        kind: BlockKind,
        tick: u64,
    ) -> Option<crate::Task> {
        let open: Vec<Cell> = cells
            .iter()
            .copied()
            .filter(|c| !self.refused_now(*c, tick))
            .collect();
        for c in &open {
            let mut walk = Walk::to_dig(*c, tick);
            if walk.route_now(w, tick) {
                self.walks += 1;
                // #203 (wall 7): an unripe crop's walk says so.
                let (what, why) = if unripe(w, *c) {
                    (
                        "walk to unripe crop",
                        "starving: unripe crops seen, one drop each",
                    )
                } else {
                    ("walk to crop", "the food plan's cover: ripe crops seen")
                };
                self.note(
                    tick,
                    format!("food: {what} {kind:?} at {c:?}"),
                    why.to_owned(),
                );
                return Some(crate::Task::ToLog(walk));
            }
            self.expanded += walk.expanded;
            self.refuse(*c, tick);
        }
        None
    }
}

/// Wall 2's state (docs/problems/food.md): a hungry bot with nothing to eat, gone up from under
/// rock for food, and its look on the surface.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Up {
    /// Going up, or looking on the surface, since this tick.
    pub since: Option<u64>,
    pub look: Look,
    /// No new trip up before this tick (a look that ended with nothing).
    pub rest_until: u64,
    /// The highest feet y on the way up, and the choices since it last rose (the invariant).
    pub best_y: Option<i32>,
    pub stalls: u32,
    /// The stairs' target up, and the targets tried (as `Plan::stairs_to_surface` keeps its own).
    pub target: Option<Cell>,
    pub tries: u8,
    /// Wall 6: the night's shelter, kept across the trip's resets.
    #[serde(default)]
    pub night: night::Night,
    /// Waiting at food 0 (wall 5 row c): noted once a wait.
    #[serde(default)]
    pub waiting: bool,
}

/// Under rock, judged from what the bot has walked and seen, never from unseen chunk data: the
/// feet more than `under_rock_margin` below where the run began (its own walked record: the
/// spawn stands on the surface), and the block over the head solid and no tree (it touches the
/// air the head is in, so it is seen).
pub fn under_rock(w: &World, origin: [f64; 3], margin: i32) -> bool {
    let Some(body) = w.body else {
        return false;
    };
    let (x, y, z) = path::feet_cell(body.pos);
    let start = origin[1].floor() as i32;
    let tree = |k: BlockKind| {
        ["leaves", "logs"]
            .iter()
            .filter_map(|t| data::generated::tags::block_tag(t))
            .any(|ks| ks.contains(&k))
    };
    let roof = w.block_at(world::BlockPos::new(x, y + 2, z));
    y < start - margin
        && roof.is_some_and(|k| !matches!(k, BlockKind::Air | BlockKind::CaveAir) && !tree(k))
}

impl crate::Plan {
    /// Wall 5 row (c): a wait at food 0, no dig and no stair down; the always-rows (an escape,
    /// defend, eat, hunt) still answer. Noted once a wait.
    fn food_wait(&mut self, w: &World, why: &str, tick: u64) -> crate::Task {
        if !self.food_up.waiting {
            self.food_up.waiting = true;
            self.note(
                tick,
                "food: wait at food 0".to_owned(),
                format!(
                    "{why}; health {:?}, nothing to eat held: no dig and no stair down until food comes or the next trip",
                    w.player.health
                ),
            );
        }
        crate::Task::Idle
    }
}

/// Ticks a trip up for food that found nothing waits before the next: one `provision_ticks`
/// (goals.toml [survival], five game minutes), so a seed with no food in reach costs a trip each
/// five minutes, never the run.
pub const UP_REST_CLOCKS: u64 = 1;

impl crate::Plan {
    /// Wall 2: hungry with nothing safe held and no animal in view, in the overworld. Under rock
    /// (`under_rock`): up, by the stairs to the surface, while each choice gains height. Out of
    /// it, after a trip up: the best cover seen, else the look with its invariant. Fed
    /// (something to eat held, or the bar over the line), at dusk, the look over, a foe in
    /// range or health under the danger line: `None` (it never preempts a fight or a flight;
    /// those are always-rows, in force before any choice reaches here).
    pub(crate) fn food_leg(
        &mut self,
        w: &World,
        rules: &SurvivalRules,
        origin: [f64; 3],
        tick: u64,
    ) -> Option<crate::Task> {
        // Wall 5 (race 46214363674, pale-garden rs-l02-b11): low health alone never stands the
        // trip down. A starving bot on Normal is always at or under the danger line (starvation
        // takes health to 1), and standing down left it mining on at 1 health. The trip never
        // strikes: a foe in range stands it down, and defend's stance under the danger line is a
        // retreat that never strikes (defend.rs `stance_for`, `Stance::Retreat`'s
        // `in_danger` gate; tests/foe.rs `a_retreat_strikes_only_over_the_danger_line`).
        if crate::defend::foe(w, rules, &[]).is_some() {
            return None;
        }
        let food = FoodRules::compiled().ok()?;
        let overworld = w
            .dimension
            .as_ref()
            .is_some_and(|d| d.name == "minecraft:overworld");
        let starved = crate::eat::hungry(w, rules) && crate::eat::best_food(w, rules).is_none();
        // Wall 5 row (c) (race 46214363674, rs-l02-b11: a dry trip at 24,960, then stairs down
        // for iron at food 0 and health 1): at food 0 with nothing held the rest after a dry
        // trip, and dusk, hold the bot where it stands instead of handing it back to a dig.
        // >>> #203 (wall 7): a crop seen is taken whatever the look's state: its rest after a
        // dry trip, dusk, or no look at all. Race 48215231058 rs-l00-b01 walked to water beside
        // the village's potatoes at food 4 by day with the look resting; race 48247450266
        // rs-l01-b01 stood 18 off ripe potatoes at food 6 and health 2.5 at dusk and went back
        // under rock. A crop does not move and is never a fight.
        if overworld
            && starved
            && let Some(t) = self.crop_any_time(w, rules, &food, tick)
        {
            return Some(t);
        }
        // <<< #203
        let empty = overworld && starved && w.player.food == Some(0);
        if empty && crate::defend::foe(w, rules, &[]).is_none() {
            let why = if tick < self.food_up.rest_until {
                Some("the last trip came back dry or had no way up")
            } else if self.dusk_near(w, tick) {
                Some("dusk")
            } else {
                None
            };
            if let Some(why) = why {
                return Some(self.food_wait(w, why, tick));
            }
        }
        if !overworld || !starved || tick < self.food_up.rest_until {
            if self.food_up.since.is_some() && !starved {
                self.note(
                    tick,
                    "food: fed again".to_owned(),
                    format!(
                        "food {:?}, {:.1} points held after {} ticks up for food",
                        w.player.food,
                        held(w, rules),
                        tick.saturating_sub(self.food_up.since.unwrap_or(tick))
                    ),
                );
            }
            if !starved {
                self.food_up = Up {
                    night: std::mem::take(&mut self.food_up.night),
                    ..Up::default()
                };
            }
            return None;
        }
        let radius = self.hunt_radius(w, rules);
        if !crate::hunt::prey(w, rules, radius, &self.refused_prey).is_empty() {
            // The hunt row takes it.
            return None;
        }
        if self.dusk_near(w, tick) {
            return None;
        }
        let rock = under_rock(w, origin, food.plan.under_rock_margin);
        if self.food_up.since.is_none() && crate::defend::in_danger(w, rules) {
            self.note(
                tick,
                "food: up at danger health, no foe".to_owned(),
                format!(
                    "health {:?} at or under {}, food {:?}: starving, with no foe in range",
                    w.player.health, rules.danger_health, w.player.food
                ),
            );
        }
        self.food_up.waiting = false;
        if self.food_up.since.is_none() {
            self.food_up.since = Some(tick);
            self.note(
                tick,
                if rock {
                    "food: up for food"
                } else {
                    "food: look for food"
                }
                .to_owned(),
                format!(
                    "food {:?} under {} with nothing safe held and no animal in view",
                    w.player.food, rules.hungry_below
                ),
            );
        }
        if rock {
            let y = w.body.map(|b| path::feet_cell(b.pos).1);
            match (y, self.food_up.best_y) {
                (Some(y), Some(b)) if y <= b => self.food_up.stalls += 1,
                (Some(y), _) => {
                    self.food_up.best_y = Some(y);
                    self.food_up.stalls = 0;
                }
                (None, _) => {}
            }
            let stalled = self.food_up.stalls >= food.plan.up_stall_tasks;
            if !stalled && let Some(t) = self.food_stairs(w, tick) {
                return Some(t);
            }
            self.note(
                tick,
                "food: no way up".to_owned(),
                format!(
                    "{}; at y {:?}, best {:?}; again after {} ticks",
                    if stalled {
                        format!("{} choices with no height gained", self.food_up.stalls)
                    } else {
                        "no stairs up from here".to_owned()
                    },
                    y,
                    self.food_up.best_y,
                    rules.provision_ticks * UP_REST_CLOCKS
                ),
            );
            self.food_up = Up {
                rest_until: tick + rules.provision_ticks * UP_REST_CLOCKS,
                night: std::mem::take(&mut self.food_up.night),
                ..Up::default()
            };
            return None;
        }
        // The surface: the covers for a gap of the bar up to full. Every walk counts (wall 3).
        let gap = f64::from(20 - w.player.food.unwrap_or(0));
        self.note_unseen_covers(w, rules, &food, tick);
        let found = covers(w, rules, &food, gap, &self.refused_prey);
        let mut look = std::mem::take(&mut self.food_up.look);
        self.note_fights_back(w, &food, &mut look, tick);
        if let Some(t) = self.crop_in_reach(w, &found, tick) {
            self.food_up.look = look;
            return Some(t);
        }
        let have = held(w, rules);
        if look.walk(have, 0, &food.plan) == LookStep::Walk {
            let t = self
                .cover_walk(w, &found, radius, &mut look, "up for food", tick)
                .or_else(|| self.explore_walk(w, tick, "up for food: look for food"));
            self.food_up.look = look;
            // Wall 5: at danger health a fall of four, a lava edge or powder snow kills; such a
            // walk is refused, with the reason.
            let t = match t {
                Some(task) if crate::defend::in_danger(w, rules) => {
                    match unsafe_at_danger(w, &task) {
                        Some(why) => {
                            self.note(
                                tick,
                                "food: no safe way at danger health".to_owned(),
                                format!("health {:?}: the walk {why}", w.player.health),
                            );
                            None
                        }
                        None => Some(task),
                    }
                }
                other => other,
            };
            if t.is_some() {
                return t;
            }
        } else {
            self.food_up.look = look;
        }
        self.note(
            tick,
            "food look over".to_owned(),
            format!(
                "up for food: {} walks, the last {} with nothing seen or gained; again after {} ticks",
                self.food_up.look.walks,
                self.food_up.look.dry,
                rules.provision_ticks * UP_REST_CLOCKS
            ),
        );
        self.food_up = Up {
            rest_until: tick + rules.provision_ticks * UP_REST_CLOCKS,
            night: std::mem::take(&mut self.food_up.night),
            ..Up::default()
        };
        None
    }
}

impl crate::Plan {
    /// Stairs up for food: `Plan::stairs_to_surface`'s targets (`SURFACE_RISE` up, a quarter
    /// turn each time one is refused, `SURFACE_TRIES` at most), kept in `food::Up`, with the
    /// ledger's reason "up for food".
    fn food_stairs(&mut self, w: &World, tick: u64) -> Option<crate::Task> {
        let (fx, fy, fz) = path::feet_cell(w.body?.pos);
        for _ in 0..2 {
            let live = self
                .food_up
                .target
                .filter(|t| !self.refused_now(*t, tick) && fy < t.1 - 1);
            let target = match live {
                Some(t) => t,
                None => {
                    if self.food_up.target.is_some() {
                        self.food_up.tries += 1;
                    }
                    if self.food_up.tries >= crate::SURFACE_TRIES {
                        return None;
                    }
                    let (dx, dz) =
                        [(1, 0), (0, 1), (-1, 0), (0, -1)][usize::from(self.food_up.tries % 4)];
                    let t = (
                        fx + dx * crate::SURFACE_RISE,
                        fy + crate::SURFACE_RISE,
                        fz + dz * crate::SURFACE_RISE,
                    );
                    self.food_up.target = Some(t);
                    t
                }
            };
            if let Some(t) = self.dig_toward(
                w,
                target,
                true,
                (
                    "the surface",
                    "up for food: hungry under rock with nothing safe held",
                ),
                tick,
            ) {
                return Some(t);
            }
            self.refuse(target, tick);
        }
        None
    }
}

/// Wall 5: why a walk would hurt a bot at danger health, if it would. The route already never
/// drops more than `path::MAX_FALL` (3: fall damage starts above 3) and never enters a cell
/// beside or over lava (path.rs's rule); these are checked again on the waypoints, and powder
/// snow, which a route reads as clear, is refused here.
pub fn unsafe_at_danger(w: &World, task: &crate::Task) -> Option<String> {
    // Only walks are judged here; every other task (a dig, a stair, a craft) has no route.
    let (crate::Task::Explore(walk) | crate::Task::ToLog(walk)) = task else {
        return None;
    };
    let at = |c: Cell| w.block_at(world::BlockPos::new(c.0, c.1, c.2));
    let cells = walk.waypoints.as_deref().unwrap_or_default();
    let mut from = w.body.map(|b| path::feet_cell(b.pos));
    for c in cells {
        if let Some(f) = from
            && f.1 - c.1 > path::MAX_FALL
        {
            return Some(format!("drops {} at {c:?}", f.1 - c.1));
        }
        from = Some(*c);
        let powder = [c, &(c.0, c.1 - 1, c.2)]
            .iter()
            .any(|x| at(**x) == Some(BlockKind::PowderSnow));
        if powder {
            return Some(format!("crosses powder snow at {c:?}"));
        }
        let lava = [(1, 0, 0), (-1, 0, 0), (0, 0, 1), (0, 0, -1), (0, -1, 0)]
            .iter()
            .any(|(dx, dy, dz)| at((c.0 + dx, c.1 + dy, c.2 + dz)) == Some(BlockKind::Lava));
        if lava {
            return Some(format!("passes beside lava at {c:?}"));
        }
    }
    None
}
