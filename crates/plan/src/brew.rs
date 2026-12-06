//! Brewing and drinking (issue 85, docs/problems/potions.md, brain/ruststeve/design/potions.md).
//!
//! Every number is from the 26.1.2 jar (`config/brewing.toml`, probe 46885827994): a brew is 400
//! ticks, one blaze powder is 20 brews, a potion is drunk in 32 ticks. The bot brews three water
//! bottles into awkward potions with nether wart, and those into fire resistance with magma
//! cream, at a brewing stand it places; it drinks fire resistance when lava or fire is on it or at
//! its door, and healing at the danger line.
//!
//! - [`Brew`]: one brew at a placed stand, believing only the window (a smelt's shape): fuel,
//!   the bottles one by one (a potion stacks to one), the ingredient, the wait, the results out.
//! - [`Drink`]: a potion held and used, done when its effect shows or the server says the use
//!   finished.
//! - [`drink_why`]: when a potion held saves a death.

use data::ItemKind;
use world::{Act, BlockPos, World};

use crate::hold::{self, Hold};
use crate::walk::{TaskStatus, Walk};
use crate::{Cell, Task, craft};

pub const BREWING_TOML: &str = include_str!("../../../config/brewing.toml");

/// The brewing stand's window (`BrewingStandMenu`): the three potion slots, the ingredient, the
/// fuel, then the inventory's main 27 and hotbar 9.
pub const BOTTLES: [i16; 3] = [0, 1, 2];
pub const INGREDIENT: i16 = 3;
pub const FUEL: i16 = 4;
pub const STORE: std::ops::RangeInclusive<i16> = 5..=40;
/// The window's properties (`BrewingStandBlockEntity.DATA_BREW_TIME`, `DATA_FUEL_USES`).
pub const BREW_TIME: i16 = 0;
pub const FUEL_USES: i16 = 1;
/// Ticks to wait for the window after opening, and opens tried (a smelt's).
pub const OPEN_TICKS: u64 = crate::smelt::OPEN_TICKS;
pub const MAX_OPENS: u32 = crate::smelt::MAX_OPENS;
pub const CLICK_PATIENCE_TICKS: u64 = crate::smelt::CLICK_PATIENCE_TICKS;
pub const MAX_MISSES: u32 = crate::smelt::MAX_MISSES;
/// Past the brew time, how long the results may take (a smelt's slack, 5 s).
pub const BREW_SLACK_TICKS: u64 = crate::smelt::COOK_SLACK_TICKS;
/// The progress invariant: a brew is about twenty clicks; more than this is a loop.
pub const MAX_CLICKS: u32 = 60;
/// Past the drinking time, how long the server's answer may take (an eat's 3 s).
pub const ANSWER_TICKS: u64 = crate::eat::ANSWER_TICKS;

/// A brewing mix from `PotionBrewing.addVanillaMixes`: `from` with `ingredient` brews `to`.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Mix {
    pub from: String,
    pub ingredient: String,
    pub to: String,
}

/// A potion's effect and its length (`Potions`).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct EffectRow {
    pub potion: String,
    pub effect: String,
    pub ticks: u64,
}

/// `config/brewing.toml`.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Rules {
    pub brew_ticks: u64,
    pub fuel_uses: i32,
    pub drink_ticks: u64,
    #[serde(default)]
    pub mix: Vec<Mix>,
    #[serde(default)]
    pub effect: Vec<EffectRow>,
    pub bottles: i32,
    pub sand_reach: f64,
    #[serde(default)]
    pub fill_reach: f64,
    #[serde(default)]
    pub look_ticks: u64,
    pub detour_cap_ticks: u64,
    pub extra_rods: i32,
    pub wart_reach: f64,
    pub lava_near: i32,
    pub spawner_near: f64,
    #[serde(default)]
    pub lava_work: Vec<String>,
    /// Issue 85c: magma cubes hunted for their cream, within this reach, at most this many.
    #[serde(default)]
    pub cream_reach: f64,
    #[serde(default)]
    pub cream_hunts: u32,
    /// Issue 85c: the paired races' switch. `true` is no potion work at all: no bottles, no
    /// brewing, no drink, no extra rods (the control arm).
    #[serde(default)]
    pub off: bool,
    /// Issue 85c: the fortress walked for wart: walks, and the reach of the floors chosen.
    #[serde(default)]
    pub wart_walks: u32,
    #[serde(default)]
    pub wart_search_reach: i32,
    /// Issue 85k (wall 27): Nether ticks with no magma cream held and no cube the cream hunt could
    /// take seen (`cream_cubes`), after which the brewing is over; 0 is never.
    #[serde(default)]
    pub cream_grace_ticks: u64,
}

impl Rules {
    /// The rules as written; a file that does not parse is no brewing at all (every count 0),
    /// never a guess (`rules_parse` holds it to the file).
    pub fn load() -> Self {
        toml::from_str(BREWING_TOML).unwrap_or_default()
    }

    /// The mix that brews `to`.
    pub fn mix_for(&self, to: &str) -> Option<&Mix> {
        self.mix.iter().find(|m| m.to == to)
    }
}

/// A potion's id in the `minecraft:potion` registry.
pub fn potion_id(name: &str) -> Option<u32> {
    data::generated::registries::POTION
        .iter()
        .position(|n| *n == name)
        .and_then(|i| u32::try_from(i).ok())
}

/// The potions held that are `name`: the inventory's slots and the cursor.
pub fn potions_held(w: &World, name: &str) -> i32 {
    let Some(id) = potion_id(name) else {
        return 0;
    };
    let slots = w
        .inventory
        .slots
        .iter()
        .filter(|(s, (k, _))| {
            **s >= 1 && *k == ItemKind::Potion && w.inventory.potions.get(s) == Some(&id)
        })
        .map(|(_, (_, n))| *n)
        .sum::<i32>();
    let carried = match w.inventory.carried {
        Some((ItemKind::Potion, n)) if w.inventory.carried_potion == Some(id) => n,
        Some(_) | None => 0,
    };
    slots + carried
}

/// The effect is on the player now (its end past the server's clock).
pub fn effect_on(w: &World, effect: &str) -> bool {
    w.player
        .effects
        .get(effect)
        .is_some_and(|(_, until)| *until > w.session.server_ticks)
}

/// The fire resistance potions, the long one last (drunk first: the short one, kept longer).
pub const FIRE_POTIONS: [&str; 2] = ["fire_resistance", "long_fire_resistance"];
/// The healing potions, the strong one last.
pub const HEALING_POTIONS: [&str; 2] = ["healing", "strong_healing"];

/// Seen lava (a face exposed: strict no X-ray) within `n` of the feet on the plane, from two
/// under the feet to one over: the nearest.
pub fn lava_near(w: &World, feet: Cell, n: i32) -> Option<Cell> {
    let mut best: Option<(i32, Cell)> = None;
    for dx in -n..=n {
        for dz in -n..=n {
            for dy in -2..=1 {
                let c = (feet.0 + dx, feet.1 + dy, feet.2 + dz);
                let d = dx * dx + dy * dy + dz * dz;
                if w.block_at(BlockPos::new(c.0, c.1, c.2)) == Some(data::BlockKind::Lava)
                    && crate::escape::exposed(w, c)
                    && best.is_none_or(|(bd, bc)| d < bd || (d == bd && c < bc))
                {
                    best = Some((d, c));
                }
            }
        }
    }
    best.map(|(_, c)| c)
}

/// Why a potion held is drunk now, and which: fire resistance, with none on, before the lava
/// reaches the body where it can (alight, lava at the door or near, the blaze spawner, a lava
/// task under way: `task` is the planner's task name), and in lava as the last of them; healing
/// at or under the danger line. `None` when nothing held saves anything now.
pub fn drink_why(
    w: &World,
    rules: &Rules,
    danger_health: f32,
    task: &str,
) -> Option<(&'static str, String)> {
    let body = w.body?;
    let fire = FIRE_POTIONS
        .into_iter()
        .find(|p| potions_held(w, p) > 0)
        .filter(|_| !effect_on(w, "fire_resistance"));
    if let Some(p) = fire {
        let feet = crate::path::feet_cell(body.pos);
        let spawner = || {
            world::stage::kind_near(w, data::BlockKind::Spawner, 1)
                .into_iter()
                .find(|c| crate::brew::dist(w, *c) <= rules.spawner_near)
        };
        let why = if w.player.on_fire && !body.in_lava {
            Some("on fire".to_owned())
        } else if body.in_lava {
            Some("in lava".to_owned())
        } else if let Some(c) = crate::escape::lava_door_at(w, feet) {
            Some(format!("lava at the door, {c:?}"))
        } else if let Some(c) = lava_near(w, feet, rules.lava_near) {
            Some(format!("lava within {} at {c:?}", rules.lava_near))
        } else if let Some(c) = spawner() {
            Some(format!("the blaze spawner at {c:?}"))
        } else if rules.lava_work.iter().any(|t| t == task) {
            Some(format!("lava work: {task}"))
        } else {
            None
        };
        if let Some(why) = why {
            return Some((p, why));
        }
    }
    let health = w.player.health?;
    if health <= danger_health
        && let Some(p) = HEALING_POTIONS.into_iter().find(|p| potions_held(w, p) > 0)
    {
        return Some((
            p,
            format!("health {health:.1} at the danger line {danger_health}"),
        ));
    }
    None
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum DrinkFailure {
    /// The potion is no longer held.
    Missing,
    /// No answer from the server in the drinking time and `ANSWER_TICKS`.
    NoAnswer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrinkStatus {
    Running,
    Done,
    Failed(DrinkFailure),
}

/// A potion drunk (an eat's shape, held by the potion it names).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Drink {
    pub potion: String,
    /// The effect it gives, when it gives one that lasts (`[[effect]]`).
    pub effect: Option<String>,
    pub uses_before: u64,
    pub held_before: i32,
    pub used_at: Option<u64>,
    pub started: u64,
    pub drink_ticks: u64,
}

impl Drink {
    pub fn new(w: &World, rules: &Rules, potion: &str, tick: u64) -> Self {
        let base = potion
            .trim_start_matches("long_")
            .trim_start_matches("strong_");
        Self {
            potion: potion.to_owned(),
            effect: rules
                .effect
                .iter()
                .find(|e| e.potion == base)
                .map(|e| e.effect.clone()),
            uses_before: w.player.uses_finished,
            held_before: potions_held(w, potion),
            used_at: None,
            started: tick,
            drink_ticks: rules.drink_ticks.max(1),
        }
    }

    pub fn step(&mut self, w: &World, tick: u64) -> (Option<Act>, DrinkStatus) {
        if w.player.uses_finished > self.uses_before
            || self.effect.as_deref().is_some_and(|e| effect_on(w, e))
        {
            return (None, DrinkStatus::Done);
        }
        if let Some(at) = self.used_at {
            let slow = crate::dig::slowdown(w);
            if (tick.saturating_sub(at) as f64) > (self.drink_ticks + ANSWER_TICKS) as f64 * slow {
                return (
                    Some(Act::ReleaseUse),
                    DrinkStatus::Failed(DrinkFailure::NoAnswer),
                );
            }
            return (None, DrinkStatus::Running);
        }
        let Some(id) = potion_id(&self.potion) else {
            return (None, DrinkStatus::Failed(DrinkFailure::Missing));
        };
        match hold::toward_potion(w, id) {
            Hold::Held => {
                self.used_at = Some(tick);
                (Some(Act::UseItem), DrinkStatus::Running)
            }
            Hold::Act(a) => (Some(a), DrinkStatus::Running),
            Hold::Wait => (None, DrinkStatus::Running),
            Hold::Missing => (None, DrinkStatus::Failed(DrinkFailure::Missing)),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum BrewStage {
    Approach,
    Open { since: u64 },
    Fuel,
    Bottles,
    Ingredient,
    Wait { since: u64 },
    Take,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum BrewFailure {
    /// No way to the stand, or it would not open.
    Unopened,
    /// The fuel, the bottles or the ingredient is not held.
    Missing,
    /// A potion slot or the ingredient slot holds something else.
    Occupied,
    StaleWindow,
    TooManyClicks,
    /// The results did not come in the brew time and the slack.
    Slow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrewStatus {
    Running,
    Done,
    Failed(BrewFailure),
}

/// One brew at a placed stand: up to three `from` potions with `ingredient` into `to`.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Brew {
    pub stand: Cell,
    pub from: u32,
    pub to: u32,
    pub ingredient: ItemKind,
    pub brew_ticks: u64,
    pub stage: BrewStage,
    pub walk: Option<Walk>,
    pub opens: u32,
    pub clicks: u32,
    pub misses: u32,
    pub started: u64,
    /// Bottles in the stand when the brew began.
    pub loaded: i32,
}

impl Brew {
    pub fn new(stand: Cell, mix: &Mix, rules: &Rules, tick: u64) -> Option<Self> {
        Some(Self {
            stand,
            from: potion_id(&mix.from)?,
            to: potion_id(&mix.to)?,
            ingredient: ItemKind::from_name(&mix.ingredient)?,
            brew_ticks: rules.brew_ticks,
            stage: BrewStage::Approach,
            walk: None,
            opens: 0,
            clicks: 0,
            misses: 0,
            started: tick,
            loaded: 0,
        })
    }

    fn slot(w: &World, s: i16) -> Option<(ItemKind, i32)> {
        w.window.as_ref().and_then(|win| win.slots.get(&s).copied())
    }

    fn potion_in(w: &World, s: i16) -> Option<u32> {
        match Self::slot(w, s) {
            Some((ItemKind::Potion, _)) => w
                .window
                .as_ref()
                .and_then(|win| win.potions.get(&s).copied()),
            Some(_) | None => None,
        }
    }

    fn property(w: &World, p: i16) -> i16 {
        w.window
            .as_ref()
            .and_then(|win| win.properties.get(&p).copied())
            .unwrap_or(0)
    }

    fn click(&mut self, slot: i16, button: i8, mode: i32) -> (Option<Act>, BrewStatus) {
        self.clicks += 1;
        if self.clicks > MAX_CLICKS {
            return (None, BrewStatus::Failed(BrewFailure::TooManyClicks));
        }
        (Some(Act::Click { slot, button, mode }), BrewStatus::Running)
    }

    /// Put the cursor down in the inventory: on a stack of the same item with room, else an
    /// empty slot.
    fn put_down(&mut self, w: &World) -> (Option<Act>, BrewStatus) {
        let Some((k, _)) = w.inventory.carried else {
            return (None, BrewStatus::Running);
        };
        let max = data::generated::item_props::max_stack(k);
        let same = STORE
            .clone()
            .find(|s| Self::slot(w, *s).is_some_and(|(h, n)| h == k && n < max));
        let empty = STORE.clone().find(|s| Self::slot(w, *s).is_none());
        match same.filter(|_| k != ItemKind::Potion).or(empty) {
            Some(s) => self.click(s, 0, 0),
            None => (None, BrewStatus::Failed(BrewFailure::Missing)),
        }
    }

    /// One of `item` into `slot`: the stack picked up, one right-clicked in; `None` once the slot
    /// holds it. The rest goes back by the next tick's `put_down`.
    fn one_into(
        &mut self,
        w: &World,
        slot: i16,
        item: ItemKind,
    ) -> Option<(Option<Act>, BrewStatus)> {
        match Self::slot(w, slot) {
            Some((k, _)) if k == item => return None,
            Some(_) => return Some((None, BrewStatus::Failed(BrewFailure::Occupied))),
            None => {}
        }
        match w.inventory.carried {
            Some((k, _)) if k == item => Some(self.click(slot, 1, 0)),
            Some(_) => Some(self.put_down(w)),
            None => match STORE
                .clone()
                .find(|s| Self::slot(w, *s).is_some_and(|(k, _)| k == item))
            {
                Some(s) => Some(self.click(s, 0, 0)),
                None => Some((None, BrewStatus::Failed(BrewFailure::Missing))),
            },
        }
    }

    fn approach(&mut self, w: &World, tick: u64) -> (physics::Controls, Option<Act>, BrewStatus) {
        let still = physics::Controls::default();
        let Some(body) = w.body else {
            return (still, None, BrewStatus::Failed(BrewFailure::Unopened));
        };
        let t = self.stand;
        let eye = [body.pos[0], body.pos[1] + physics::EYE_HEIGHT, body.pos[2]];
        let c = [
            f64::from(t.0) + 0.5,
            f64::from(t.1) + 0.5,
            f64::from(t.2) + 0.5,
        ];
        let d = (0..3).map(|i| (eye[i] - c[i]).powi(2)).sum::<f64>().sqrt();
        if d <= crate::walk::REACH {
            self.walk = None;
            self.stage = BrewStage::Open { since: 0 };
            return (still, None, BrewStatus::Running);
        }
        if self.walk.is_none() {
            let mut wk = Walk::to_block(t, tick);
            if !wk.route_now(w, tick) {
                return (still, None, BrewStatus::Failed(BrewFailure::Unopened));
            }
            self.walk = Some(wk);
        }
        let Some(wk) = self.walk.as_mut() else {
            return (still, None, BrewStatus::Running);
        };
        match wk.step(w, tick) {
            (controls, TaskStatus::Running) => (controls, None, BrewStatus::Running),
            (_, TaskStatus::Done) => {
                self.walk = None;
                self.stage = BrewStage::Open { since: 0 };
                (still, None, BrewStatus::Running)
            }
            (_, TaskStatus::Failed(_)) => (still, None, BrewStatus::Failed(BrewFailure::Unopened)),
        }
    }

    /// One tick: the walk's controls, the act, how it stands. The window is closed as it ends.
    pub fn step(&mut self, w: &World, tick: u64) -> (physics::Controls, Option<Act>, BrewStatus) {
        let (c, act, status) = self.step_inner(w, tick);
        match (status, act, w.window.is_some()) {
            (BrewStatus::Done | BrewStatus::Failed(_), None, true) => {
                (c, Some(Act::CloseWindow), status)
            }
            _ => (c, act, status),
        }
    }

    fn step_inner(&mut self, w: &World, tick: u64) -> (physics::Controls, Option<Act>, BrewStatus) {
        let still = physics::Controls::default();
        match self.stage {
            BrewStage::Approach => return self.approach(w, tick),
            BrewStage::Open { since } => {
                if w.window.is_some() && w.click.is_none() {
                    self.stage = BrewStage::Fuel;
                } else if since == 0 || tick.saturating_sub(since) > OPEN_TICKS {
                    if self.opens >= MAX_OPENS {
                        return (still, None, BrewStatus::Failed(BrewFailure::Unopened));
                    }
                    self.opens += 1;
                    self.stage = BrewStage::Open { since: tick.max(1) };
                    let t = self.stand;
                    let act = Act::UseOn {
                        pos: BlockPos::new(t.0, t.1, t.2),
                        face: 1,
                    };
                    return (still, Some(act), BrewStatus::Running);
                } else {
                    return (still, None, BrewStatus::Running);
                }
            }
            BrewStage::Fuel
            | BrewStage::Bottles
            | BrewStage::Ingredient
            | BrewStage::Wait { .. }
            | BrewStage::Take
                if w.window.is_none() =>
            {
                self.stage = BrewStage::Open { since: 0 };
                return (still, None, BrewStatus::Running);
            }
            BrewStage::Fuel
            | BrewStage::Bottles
            | BrewStage::Ingredient
            | BrewStage::Wait { .. }
            | BrewStage::Take => {}
        }
        if let Some(c) = w.click {
            if tick.saturating_sub(c.at_tick) <= CLICK_PATIENCE_TICKS {
                return (still, None, BrewStatus::Running);
            }
            self.misses += 1;
            if self.misses >= MAX_MISSES {
                return (still, None, BrewStatus::Failed(BrewFailure::StaleWindow));
            }
            return (still, Some(Act::Resync), BrewStatus::Running);
        }
        let (act, status) = self.stages(w, tick);
        (still, act, status)
    }

    /// The `from` potions in the stand's potion slots.
    fn bottles_in(&self, w: &World) -> i32 {
        BOTTLES
            .iter()
            .filter(|s| Self::potion_in(w, **s) == Some(self.from))
            .count() as i32
    }

    fn stages(&mut self, w: &World, tick: u64) -> (Option<Act>, BrewStatus) {
        match self.stage {
            BrewStage::Approach | BrewStage::Open { .. } => (None, BrewStatus::Running),
            BrewStage::Fuel => {
                let fuelled = Self::property(w, FUEL_USES) > 0
                    || Self::slot(w, FUEL).is_some_and(|(k, _)| k == ItemKind::BlazePowder);
                if fuelled {
                    if w.inventory.carried.is_some() {
                        return self.put_down(w);
                    }
                    self.stage = BrewStage::Bottles;
                    return self.stages(w, tick);
                }
                match self.one_into(w, FUEL, ItemKind::BlazePowder) {
                    Some(r) => r,
                    None => {
                        self.stage = BrewStage::Bottles;
                        self.stages(w, tick)
                    }
                }
            }
            BrewStage::Bottles => {
                let carried_from = matches!(w.inventory.carried, Some((ItemKind::Potion, _)))
                    && w.inventory.carried_potion == Some(self.from);
                // A finished potion of an earlier brew in a potion slot comes out first.
                if !carried_from
                    && let Some(s) = BOTTLES.iter().find(|s| {
                        Self::slot(w, **s).is_some() && Self::potion_in(w, **s) != Some(self.from)
                    })
                {
                    if w.inventory.carried.is_some() {
                        return self.put_down(w);
                    }
                    return self.click(*s, 0, 1);
                }
                let empty = BOTTLES.iter().find(|s| Self::slot(w, **s).is_none());
                if carried_from {
                    return match empty {
                        Some(s) => self.click(*s, 0, 0),
                        None => self.put_down(w),
                    };
                }
                if w.inventory.carried.is_some() {
                    return self.put_down(w);
                }
                let source = STORE.clone().find(|s| {
                    Self::slot(w, *s).is_some_and(|(k, _)| k == ItemKind::Potion)
                        && w.window.as_ref().and_then(|win| win.potions.get(s)) == Some(&self.from)
                });
                match (empty, source) {
                    (Some(_), Some(s)) => self.click(s, 0, 0),
                    _ => {
                        self.loaded = self.bottles_in(w);
                        if self.loaded == 0 {
                            return (None, BrewStatus::Failed(BrewFailure::Missing));
                        }
                        self.stage = BrewStage::Ingredient;
                        self.stages(w, tick)
                    }
                }
            }
            BrewStage::Ingredient => {
                if Self::slot(w, INGREDIENT).is_some_and(|(k, _)| k == self.ingredient)
                    || Self::property(w, BREW_TIME) > 0
                {
                    if w.inventory.carried.is_some() {
                        return self.put_down(w);
                    }
                    self.stage = BrewStage::Wait { since: tick };
                    return (None, BrewStatus::Running);
                }
                match self.one_into(w, INGREDIENT, self.ingredient) {
                    Some(r) => r,
                    None => {
                        self.stage = BrewStage::Wait { since: tick };
                        (None, BrewStatus::Running)
                    }
                }
            }
            BrewStage::Wait { since } => {
                if w.inventory.carried.is_some() {
                    return self.put_down(w);
                }
                if self.bottles_in(w) == 0 {
                    self.stage = BrewStage::Take;
                    return self.stages(w, tick);
                }
                let limit =
                    (self.brew_ticks as f64 * crate::dig::slowdown(w)) as u64 + BREW_SLACK_TICKS;
                if tick.saturating_sub(since) > limit {
                    return (None, BrewStatus::Failed(BrewFailure::Slow));
                }
                (None, BrewStatus::Running)
            }
            BrewStage::Take => {
                if w.inventory.carried.is_some() {
                    return self.put_down(w);
                }
                match BOTTLES
                    .iter()
                    .find(|s| Self::potion_in(w, **s) == Some(self.to))
                {
                    Some(s) => self.click(*s, 0, 1),
                    None => (None, BrewStatus::Done),
                }
            }
        }
    }
}

/// Our own: tasks the Nether's brewing leg may begin, and its ticks from the first, before it is
/// given up (a progress invariant: a leg that loops ends, noted). Six thousand ticks is five
/// minutes: a wart walk, two crafts, two placings and two brews of 400 ticks fit three times.
/// Issue 85c: doubled for the wart search (up to `wart_walks` walks of the fortress, about 400
/// ticks each, race 47264521615) before the brews.
pub const LEG_TASKS: u32 = 40;
pub const LEG_CAP_TICKS: u64 = 12_000;
/// Our own: tasks the overworld's bottle detour may begin (its ticks are `detour_cap_ticks`).
pub const DETOUR_TASKS: u32 = 30;
/// Our own: the most ticks one bottle task is charged (a fight that cut it is not the bottles').
const BOTTLE_TASK_TICKS: u64 = 1_200;
/// Our own: smelts of the glass begun before the bottles are given up.
const BOTTLE_SMELTS: u32 = 3;
/// Our own: a wart search's walk goes this far on the plane from every cell walked from or to
/// before (a corridor's look reaches past it).
const WART_SEARCH_APART: i32 = 16;
/// Our own: past this far from every cell walked, a floor is far enough and the nearest such is
/// walked to (a route is found within it). Was 24: race 47287745256's walks, judged against
/// their ends only, went back over the east wing they had crossed.
const WART_SEARCH_FAR: i32 = 32;
/// Our own: every this many of a wart walk's waypoints is kept as ground covered (a corridor's
/// look reaches past it; `WART_SEARCH_APART` keeps the next walk off it).
const WART_SEARCH_TRACE: usize = 6;
/// Our own: empty wart searches (no floor to walk to) before the brewing ends for want of wart.
const WART_NONE_MAX: u32 = 3;
/// Our own: floors over or under the feet a wart search looks at (a fortress's rooms and bridges
/// span about a dozen; the spawner's leave walk ends on the netherrack up to 8 over them, race
/// 47275609760).
const WART_SEARCH_HEIGHT: i32 = 16;
/// Our own: floors asked for a route each wart search (`hunt::CANDIDATES`' budget).
const WART_SEARCH_TRIES: usize = 8;
/// Our own: the wart search reads every this many columns (corridor floors are 3 to 5 wide).
const WART_SEARCH_STRIDE: usize = 2;
/// Our own: tunnels a wart search may begin when no seen floor has a walk. Race 47292262325
/// (probe 47307785758, navmap at b03's tick 25,560): the far-fortress wings at z -418 are cut by
/// 14 blocks of netherrack, every walk west ended Partial within the far walk's 40,000 nodes, and
/// the only walked way (200,000 nodes) ran 431 cells round by z -526; a tunnel is about 60.
const WART_TUNNELS: u32 = 3;
/// Our own: walks to cover a held wart tunnel may take in a leg (`wart_dig_held`), and the
/// cover cells routed to for one (defend's `COVER_TRIES` is the same idea, per retreat).
const WART_COVER_WALKS: u32 = 8;
const WART_COVER_TRIES: usize = 4;
/// Our own: ticks a bot just out of a wart tunnel looks round before it searches again (five
/// seconds). Race 47389170492's b07 searched in the tick it came out in the west wing, with only
/// the east wing's floors on record, and walked back east 76 blocks.
const WART_LOOK_TICKS: u64 = 100;
/// Our own: within this of the tunnel's floor (on the plane) it is reached (`stronghold`'s 4).
const WART_TUNNEL_NEAR: f64 = 4.0;
/// Our own: the longest tunnel a wart search begins, in steps (a stair or a level cut each). The
/// far-fortress wall is 14 blocks thick, about 30 steps from the east wing's end to the west
/// wing's floors (probe 47307785758); race 47309720210's 108-step tunnel, dug by hand, outran its
/// leg's cap. 48 since race 47323618574: from the east wing's west end the west wing's nearest
/// floor was 42 steps. 100 since race 47335850047 (85e): the leg's cap waits on a tunnel under way
/// (3f8e384d), a hand tunnel cut 6 steps in 40 to 1,240 ticks (about 100 a step), and no log or
/// stem was ever seen in that Nether for a pickaxe; the west floors were 61 to 95 steps off.
const WART_TUNNEL_STEPS: usize = 100;
/// Our own: the longest tunnel begun with a pickaxe held. A stone pickaxe is 131 uses (the jar's
/// `stone` tool material) and a step digs two blocks or fewer; the far-fortress garden's floors were
/// 61 to 95 steps off the east wing (race 47326912897, "no short tunnel"), and a worn pickaxe is
/// made again on the way (`wart_pickaxe`).
const WART_TUNNEL_STEPS_PICK: usize = 100;
/// Our own: under this many pickaxe uses held a stone pickaxe is made before a wart tunnel (a step
/// is two blocks; about ten steps left).
const WART_PICK_USES: i32 = 20;
/// Our own: stone pickaxes the wart search makes (the far-fortress lineage holds 33 blackstone,
/// eleven pickaxes' worth; two logs are sticks for four).
const WART_PICKS: u32 = 4;
/// Our own: walks to a log or stem for the wart search's pickaxe, and the reach a seen one is
/// walked to within (twice the table's: the fortress stands in the wastes, a forest further).
const WART_PICK_WOOD_WALKS: u32 = 4;
const WART_PICK_WOOD_REACH: i32 = 48;
/// Our own: tasks the wart search's pickaxe may take in all (planks, sticks, a table crafted,
/// placed and dug back, the pickaxes, the wood walks): a bound on a craft that never lands.
const WART_PICK_TASKS: u32 = 24;
/// Our own: a log or stem for the waited table is walked to within this (the home leg's
/// `WOOD_REACH`).
const TABLE_WOOD_REACH: i32 = 24;
/// Our own: walks for the waited table's wood (one log is four planks, a table).
const TABLE_WOOD_WALKS: u32 = 4;
/// Our own: explore legs the waited table looks for a Nether forest with (a leg is up to the
/// explore distance; twelve cover a few hundred blocks, a forest biome is wider).
const TABLE_FOREST_LEGS: u32 = 12;
/// Issue 85h: ticks between the starts of two wood legs, the walk's own patience
/// (`walk::PATIENCE_TICKS`). Race 47420246258's b02 took all twelve legs in 360 ticks, each
/// failing NoPath in 0 to 40 ticks, flipping north and south (potions.md wall 15).
const TABLE_FOREST_APART: u64 = crate::walk::PATIENCE_TICKS;
/// Our own: a crafting table seen within this of the eye is taken along before the portal (the
/// cook's or the cast's, left in the mine: potions.md wall 10), in at most `ENTRY_TABLE_TRIES` walks or
/// digs.
const ENTRY_TABLE_REACH: f64 = 32.0;
const ENTRY_TABLE_TRIES: u32 = 4;
/// Our own: pours of the held bucket begun before the bottles go back to seen water only.
const MAX_POURS: u32 = 2;
/// Our own: the hardest block a hole for the poured water is dug in (deepslate's 3.0; obsidian's
/// 50 and bedrock's -1 are never).
const POUR_HARDNESS: f32 = 3.0;

fn full_at(w: &World, c: Cell) -> bool {
    w.block_at(BlockPos::new(c.0, c.1, c.2))
        .and_then(data::generated::shapes::collision)
        == Some(data::types::Collision::Full)
}

/// Issue 85c: the hole for the held bucket's water, so the bottles need no water seen: a straight
/// neighbour of the feet one under the floor, a full block (hardness up to `POUR_HARDNESS`, no
/// block a click opens) with a full block under it and air over it, no fluid on any side.
/// Water poured into it stays there: it has no lower air to run into.
pub fn pour_hole(w: &World) -> Option<Cell> {
    use data::BlockKind as B;
    let body = w.body?;
    let (fx, fy, fz) = crate::path::feet_cell(body.pos);
    let at = |c: Cell| w.block_at(BlockPos::new(c.0, c.1, c.2));
    [(1, 0), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .map(|(dx, dz)| (fx + dx, fy - 1, fz + dz))
        .find(|c| {
            let k = at(*c);
            full_at(w, *c)
                && full_at(w, (c.0, c.1 - 1, c.2))
                && matches!(at((c.0, c.1 + 1, c.2)), Some(B::Air | B::CaveAir))
                && k.and_then(data::generated::hardness::hardness)
                    .is_some_and(|h| (0.0..=POUR_HARDNESS).contains(&h))
                && !k.is_some_and(|k| crate::place::OPENS.contains(&k))
                && [(1, 0, 0), (-1, 0, 0), (0, 0, 1), (0, 0, -1), (0, -1, 0)]
                    .iter()
                    .all(|(dx, dy, dz)| {
                        !matches!(
                            at((c.0 + dx, c.1 + dy, c.2 + dz)),
                            Some(B::Water | B::Lava | B::BubbleColumn)
                        )
                    })
        })
}

/// Our own: cream hunts of one cube before it is refused. Race 47393935091 hunted one cube six
/// times in b06 and in b07 (35 hunts in 6 bots, none a kill; 25 ended NoProgress), spending the
/// whole hunt budget on one cube (potions.md wall 13).
const CUBE_HUNTS: usize = 2;

/// Our own (issue 85h, `cream_lure`): a cube in sight this near is waited for rather than walked
/// to (the three cream of races 47430254946 and 47430260438 came from cubes that closed in);
/// 400 ticks a cube (20 s, a cube hops about every second), 1,200 ticks in all.
const CUBE_LURE_RANGE: f64 = 16.0;
const CUBE_LURE_TICKS: u64 = 400;
const CREAM_LURE_TICKS: u64 = 1_200;

/// Our own (issue 85i, potions.md wall 21): a cube more than this many blocks over or under the
/// feet is not hunted or waited for. Race 47437410789 (32 cream hunts, the cubes placed by
/// `why` at each start): all 27 hunts that ended NoProgress or NoPath chased a cube 6 to 22
/// blocks over or under the bot (most 8 to 19 over: cubes on the delta tops, the bot in a search
/// tunnel); the 3 with the cube within 4 never failed on the walk.
pub const CUBE_RISE: f64 = 4.0;

/// Our own (issue 85i, wall 22): a cream cube this near (a defend's reach plus a hop) is hunted
/// at once, not waited for; race 47456661333's 11 defends against cubes ended with the cube
/// alive beside the bot, and the lure then waited on it.
const CUBE_ENGAGE: f64 = 6.0;

/// Our own (issue 85i, wall 22): a cell off a lava edge is looked for this far from the feet
/// (a cube's knock-back is about 2; 5 leaves room for the fight), tried at most
/// `CREAM_EDGE_TRIES` cells a time and walked to at most `CREAM_EDGE_WALKS` times a run.
/// Race 47456661333: 56 "cream hunt held (at a lava edge)" notes in 8 bots.
const CREAM_EDGE_REACH: i32 = 5;
const CREAM_EDGE_TRIES: usize = 6;
const CREAM_EDGE_WALKS: u32 = 12;

/// Our own (issue 85i): stair runs (`Stairs::up`, six steps each) cut up toward cubes standing
/// over the bot, at most; four runs climb 24, past the 22 seen in race 47437410789.
const CREAM_CLIMBS: u32 = 4;

/// Our own: a leg waiting on unsafe ground says so at most this often.
const WAIT_NOTE_TICKS: u64 = 600;

/// What the potions hold across ticks (`Plan::potions`): the drink under way, the legs' state,
/// and the counts the ledger and the summary read.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Leg {
    pub rules: Rules,
    pub drink: Option<Drink>,
    pub drink_retry_at: u64,
    pub drunk: u32,
    pub drinks_failed: u32,
    /// Potions out of the stand, and brews that failed.
    pub brewed: i32,
    pub brews_failed: u32,
    /// The Nether's brewing leg.
    pub over: bool,
    pub started: Option<u64>,
    pub tasks: u32,
    pub wait_noted_at: u64,
    pub table_placed: bool,
    /// The overworld's bottle detour.
    pub bottles_over: bool,
    pub bottles_started: Option<u64>,
    pub bottles_tasks: u32,
    /// Issue 85b: ticks its tasks took, the tick the last one was handed out, the next look, the
    /// smelts begun, and what it put down to take along again.
    #[serde(default)]
    pub bottles_spent: u64,
    #[serde(default)]
    pub bottles_last: Option<u64>,
    #[serde(default)]
    pub bottles_look_at: u64,
    #[serde(default)]
    pub bottles_smelts: u32,
    #[serde(default)]
    pub bottles_table: bool,
    #[serde(default)]
    pub bottles_furnace: bool,
    /// Choices of sand for bottles that left sand touching water (`by_water`, gen-g4 wall 14).
    #[serde(default)]
    pub wet_sand_left: u32,
    /// Issue 85b: rods the brewing has turned into a stand and powder.
    #[serde(default)]
    pub rods_spent: i32,
    /// Issue 85k (wall 27): the first Nether tick the potions were asked, and whether a magma
    /// cube or a magma cream lying was seen in the Nether since.
    #[serde(default)]
    pub nether_since: Option<u64>,
    #[serde(default)]
    pub cream_seen: bool,
    /// Issue 85c: magma cubes hunted for cream, and those no route reached.
    #[serde(default)]
    pub cream_hunts: u32,
    #[serde(default)]
    pub refused_cubes: Vec<i32>,
    /// Issue 85h: the cube of each cream hunt begun, one entry a hunt (`CUBE_HUNTS` each).
    #[serde(default)]
    pub hunted_cubes: Vec<i32>,
    /// Issue 85c: "potions off" noted once.
    #[serde(default)]
    pub off_noted: bool,
    /// Issue 85c: the next tick refused bottle fills may be noted.
    #[serde(default)]
    pub refused_fills_noted_at: u64,
    /// Issue 85c: the hole the held bucket's water is poured into for the bottles, and the pours
    /// begun.
    #[serde(default)]
    pub pour: Option<Cell>,
    #[serde(default)]
    pub pours: u32,
    /// Issue 85c: walks of the fortress for wart, and the cells walked from and to.
    #[serde(default)]
    pub wart_walks: u32,
    #[serde(default)]
    pub wart_walked: Vec<Cell>,
    /// Issue 85c: the next tick a wart search with nothing to walk to may be noted.
    #[serde(default)]
    pub wart_none_noted_at: u64,
    #[serde(default)]
    pub wart_none: u32,
    /// Issue 85d: the floor a wart search tunnels to (no walk reached any seen floor), and the
    /// tunnels begun.
    #[serde(default)]
    pub wart_tunnel: Option<Cell>,
    #[serde(default)]
    pub wart_tunnels: u32,
    /// Issue 85e: a stone pickaxe wanted before the wart search's next tunnel, the floors the
    /// tunnel is to choose from, and the pickaxes made, wood walks and tasks spent on them.
    #[serde(default)]
    pub wart_pick_wanted: bool,
    #[serde(default)]
    pub wart_pick_floors: Vec<Cell>,
    #[serde(default)]
    pub wart_picks: u32,
    #[serde(default)]
    pub wart_pick_walks: u32,
    #[serde(default)]
    pub wart_pick_tasks: u32,
    /// Issue 85e: a table placed for the pickaxe, dug back once it is made; the next tick a
    /// pickaxe with no wood may be noted.
    #[serde(default)]
    pub wart_pick_table_out: bool,
    #[serde(default)]
    pub wart_pick_noted_at: u64,
    /// Issue 85d: wart held and no table at hand, held or craftable: the brewing waits for one
    /// (the home leg crafts one of warped planks) instead of ending.
    #[serde(default)]
    pub awaiting_table: bool,
    /// Issue 85d: walks to a log or stem for the waited table.
    #[serde(default)]
    pub table_wood_walks: u32,
    /// Issue 85e: explore legs taken to look for a Nether forest for the waited table.
    #[serde(default)]
    pub table_forest_legs: u32,
    /// Issue 85e: walks and digs to take a seen table along before the portal, and whether the
    /// entry stock was noted.
    #[serde(default)]
    pub entry_table_tries: u32,
    #[serde(default)]
    pub entry_noted: bool,
    /// Issue 85c: awkward held, the cream wanted for the rest of the Nether; the stand dug once.
    #[serde(default)]
    pub awaiting_cream: bool,
    #[serde(default)]
    pub stand_taken: bool,
    /// Issue 85c: the next tick a held cream hunt may be noted.
    #[serde(default)]
    pub cream_held_noted_at: u64,
    /// Issue 85g: the next tick a wart search held for a shooter or a spawner may be noted, and
    /// the walks to cover a held tunnel took.
    #[serde(default)]
    pub wart_held_noted_at: u64,
    #[serde(default)]
    pub wart_cover_walks: u32,
    /// Issue 85, wall 29: the next tick wart or a search floor refused under a spawner may be
    /// noted.
    #[serde(default)]
    pub spawner_wart_noted_at: u64,
    /// Issue 85h: the next tick a Nether-wood leg held for a shooter or a spawner may be noted,
    /// and the next a bottle craft waiting for a table may.
    #[serde(default)]
    pub forest_held_noted_at: u64,
    #[serde(default)]
    pub bottles_table_noted_at: u64,
    /// Issue 85h: no wood leg begins before this tick (`TABLE_FOREST_APART`).
    #[serde(default)]
    pub forest_leg_at: u64,
    /// Issue 85h: the cube waited for (id, since, the last tick), the lure ticks spent, and the
    /// cubes that did not come.
    #[serde(default)]
    pub lure: Option<(i32, u64, u64)>,
    #[serde(default)]
    pub lure_spent: u64,
    #[serde(default)]
    pub lured_cubes: Vec<i32>,
    /// Issue 85i: stair runs cut up toward cubes standing over the bot.
    #[serde(default)]
    pub cream_climbs: u32,
    /// Issue 85i: walks off a lava edge for the cream.
    #[serde(default)]
    pub cream_edge_walks: u32,
    /// Issue 85g: after a wart tunnel's floor is reached, no search before this tick.
    #[serde(default)]
    pub wart_look_at: u64,
}

/// A magma cube drops cream only at size 2 or more (the `entities/magma_cube` loot table's
/// `type_specific` size condition; docs/problems/potions.md wall 2).
pub const CREAM_SIZE: i32 = 2;

/// Magma cubes in sight (no X-ray: `seen::entity_id_seen`) of a size that drops cream, within
/// `reach` and not in `refused`: `(distance, id, size)`, the nearest first.
pub fn cream_cubes(w: &World, reach: f64, refused: &[i32]) -> Vec<(f64, i32, i32)> {
    let Some(body) = w.body else {
        return Vec::new();
    };
    let mut v: Vec<(f64, i32, i32)> = w
        .entities
        .iter()
        .filter(|(id, e)| !e.dead && e.kind == data::EntityKind::MagmaCube && !refused.contains(id))
        .filter_map(|(id, e)| {
            let s = crate::home::cube_size(e);
            let d = crate::home::dist(e.pos, body.pos);
            (s >= CREAM_SIZE && d <= reach).then_some((d, *id, s))
        })
        .filter(|(_, id, _)| crate::seen::entity_id_seen(w, *id))
        .collect();
    v.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    v
}

impl Leg {
    pub fn new() -> Self {
        Self {
            rules: Rules::load(),
            ..Self::default()
        }
    }
}

/// The crafting recipe whose result is `item`.
pub fn recipe_for(item: ItemKind) -> Option<&'static data::types::Recipe> {
    data::generated::recipes::RECIPES
        .iter()
        .find(|r| r.result == item)
}

/// The floor of `floors` with the shortest found tunnel from the feet at `pos`, and its steps.
fn shortest_tunnel(w: &World, pos: [f64; 3], floors: &[Cell]) -> Option<(Cell, usize)> {
    let feet = crate::path::stand_cell(w, pos);
    floors
        .iter()
        .filter_map(|f| {
            let r = crate::tunnel::route(
                w,
                feet,
                &[*f],
                &std::collections::BTreeSet::new(),
                true,
                crate::tunnel::MAX_NODES,
            )?;
            r.found.then_some((*f, r.cells.len()))
        })
        .min_by_key(|(f, n)| (*n, *f))
}

/// The planks recipe of a log or stem held (`oak_log` to `oak_planks`, `warped_stem` to
/// `warped_planks`: a one-ingredient recipe of the `#planks` tag whose ingredient is held).
fn planks_recipe(w: &World) -> Option<&'static data::types::Recipe> {
    let planks = data::generated::tags::item_tag("planks").unwrap_or(&[]);
    data::generated::recipes::RECIPES.iter().find(|r| {
        planks.contains(&r.result)
            && matches!(&r.shape, data::types::Shape::Shapeless { ingredients }
                if ingredients.len() == 1
                    && ingredients[0].iter().any(|k| craft::count(w, *k) > 0
                        && data::generated::tags::item_tag("logs").unwrap_or(&[]).contains(k)))
    })
}

/// Planks held of any wood the crafting table's recipe takes (its one ingredient, the `#planks`
/// tag as the jar's recipe lists it).
pub fn planks_held(w: &World) -> i32 {
    let Some(r) = recipe_for(ItemKind::CraftingTable) else {
        return 0;
    };
    let data::types::Shape::Shaped { cells, .. } = &r.shape else {
        return 0;
    };
    cells
        .first()
        .copied()
        .flatten()
        .map_or(0, |kinds| kinds.iter().map(|k| craft::count(w, *k)).sum())
}

fn in_dimension(w: &World, name: &str) -> bool {
    w.dimension.as_ref().is_some_and(|d| d.name == name)
}

pub(crate) fn dist(w: &World, c: Cell) -> f64 {
    w.body.map_or(f64::MAX, |b| {
        let p = [
            f64::from(c.0) + 0.5,
            f64::from(c.1) + 0.5,
            f64::from(c.2) + 0.5,
        ];
        (0..3)
            .map(|i| (b.pos[i] - p[i]).powi(2))
            .sum::<f64>()
            .sqrt()
    })
}

/// Cells of `kinds` seen exposed (strict no X-ray: the sight rules of `mine`) within `reach`.
/// Water on a side of `c` or over it: dug, `c` floods (wall 14).
pub fn by_water(w: &World, (x, y, z): Cell) -> bool {
    [(1, 0, 0), (-1, 0, 0), (0, 0, 1), (0, 0, -1), (0, 1, 0)]
        .iter()
        .any(|(dx, dy, dz)| {
            w.block_at(world::BlockPos::new(x + dx, y + dy, z + dz)) == Some(data::BlockKind::Water)
        })
}

/// The feet's cell or the one over it holds water (wall 14).
pub fn feet_in_water(w: &World) -> bool {
    w.body.is_some_and(|b| {
        let (x, y, z) = crate::path::feet_cell(b.pos);
        [y, y + 1]
            .iter()
            .any(|y| w.block_at(world::BlockPos::new(x, *y, z)) == Some(data::BlockKind::Water))
    })
}

/// The spawners on record that could be within `cover::SPAWNER_QUIET` of a cell `reach` from the
/// feet (a chunk column more than the sum, for the feet off a column's centre).
fn spawners_within(w: &World, reach: f64) -> Vec<Cell> {
    // Reaches are tens of blocks (brewing.toml), so the cast cannot truncate.
    #[allow(clippy::cast_possible_truncation)]
    let chunks = ((reach + crate::cover::SPAWNER_QUIET) / 16.0).ceil() as i32 + 1;
    world::stage::kind_near(w, data::BlockKind::Spawner, chunks)
}

/// Whether a body standing in cell `c` is within a spawner's quiet range (wall 29).
fn under_spawner(spawners: &[Cell], c: Cell) -> bool {
    let pos = [f64::from(c.0) + 0.5, f64::from(c.1), f64::from(c.2) + 0.5];
    spawners.iter().any(|s| crate::cover::awake_at(*s, pos))
}

fn seen_within(w: &World, kinds: &[data::BlockKind], reach: f64) -> Vec<Cell> {
    crate::exposed_near_admitted(w, kinds)
        .0
        .into_iter()
        .map(|(c, _)| c)
        .filter(|c| dist(w, *c) <= reach)
        .collect()
}

impl crate::Plan {
    /// A drink under way, or one begun because a potion held saves a death now: ahead of every
    /// always-row (`always`). `Some` holds the body still while it drinks.
    pub(crate) fn drink_step(&mut self, w: &World, tick: u64) -> Option<physics::Controls> {
        if self.potions.rules.off {
            return None;
        }
        let still = physics::Controls::default();
        if let Some(d) = self.potions.drink.as_mut() {
            let (act, status) = d.step(w, tick);
            let potion = d.potion.clone();
            self.acts.extend(act);
            match status {
                DrinkStatus::Running => return Some(still),
                DrinkStatus::Done => {
                    self.potions.drunk += 1;
                    self.potions.drink = None;
                    self.note(
                        tick,
                        format!("drank {potion}"),
                        format!(
                            "health {:?}; {} drunk in the run; {} fire resistance left",
                            w.player.health,
                            self.potions.drunk,
                            FIRE_POTIONS.iter().map(|p| potions_held(w, p)).sum::<i32>()
                        ),
                    );
                }
                DrinkStatus::Failed(f) => {
                    self.potions.drinks_failed += 1;
                    self.potions.drink = None;
                    self.potions.drink_retry_at = tick + crate::RETRY_TICKS;
                    self.note(
                        tick,
                        format!("drink {potion} failed: {f:?}"),
                        "the rows go on".to_owned(),
                    );
                }
            }
            return None;
        }
        if tick < self.potions.drink_retry_at || w.window.is_some() || w.inventory.carried.is_some()
        {
            return None;
        }
        let danger = self.table.as_ref()?.survival.danger_health;
        let (potion, why) = drink_why(w, &self.potions.rules, danger, self.task.name())?;
        self.note(
            tick,
            format!("drink {potion}"),
            format!(
                "{why}; health {:?}; cut {}",
                w.player.health,
                self.task.name()
            ),
        );
        self.potions.drink = Some(Drink::new(w, &self.potions.rules, potion, tick));
        self.drink_step(w, tick)
    }

    /// Water or awkward potions held with what brews them fire resistant, and the Nether's brewing
    /// not over: the race's rods take `extra_rods` more (a stand, the fuel).
    pub(crate) fn brewing_wanted(&self, w: &World) -> bool {
        self.aim == crate::Aim::Race
            && !self.potions.rules.off
            && !self.potions.over
            && potions_held(w, "water") + potions_held(w, "awkward") > 0
            // Issue 85c: the extra rods only once fire resistance can be brewed from what is
            // held. Held out for with nothing to brew, they kept the bots at the spawner (race
            // 47271083708 from the rods_7 snapshot: 3 of 4 dead to blazes by tick 4,820, no wart
            // or cream held); the brewing's rods are spent from the race's own when it comes.
            && craft::count(w, ItemKind::MagmaCream) > 0
            && (potions_held(w, "awkward") > 0 || craft::count(w, ItemKind::NetherWart) > 0)
    }

    /// The blaze rods the race holds out for (`RODS_WANTED`, and the brewing's when it is wanted).
    pub(crate) fn rods_wanted(&self, w: &World) -> i32 {
        crate::RODS_WANTED
            + if self.brewing_wanted(w) {
                (self.potions.rules.extra_rods - self.potions.rods_spent).max(0)
            } else {
                0
            }
    }

    /// The potions' task, if one is due: the bottle detour in the overworld before the Nether,
    /// the brewing in the Nether once the rods are held and the spawner left.
    pub(crate) fn potions_task(&mut self, w: &World, tick: u64) -> Option<Task> {
        if self.aim != crate::Aim::Race {
            return None;
        }
        if self.potions.rules.off {
            if !std::mem::replace(&mut self.potions.off_noted, true) {
                self.note(
                    tick,
                    "potions off".to_owned(),
                    "config/brewing.toml off = true: no bottles, brewing or drinks (the control arm)"
                        .to_owned(),
                );
            }
            return None;
        }
        if in_dimension(w, "minecraft:the_nether") {
            if let Some(t) = self.cream_grace(w, tick) {
                return t;
            }
            if self.potions.awaiting_cream {
                return self.cream_wait(w, tick);
            }
            if self.potions.awaiting_table {
                return self.table_wait(w, tick);
            }
            return self.brew_leg(w, tick);
        }
        if in_dimension(w, "minecraft:overworld") {
            return self.bottles_leg(w, tick);
        }
        None
    }

    /// Issue 85k (wall 27): fire resistance needs magma cream, and a Nether with none to be had
    /// held the bots for nothing. Far-fortress rods_7 (race 47537211658, 2x8): no cube in the
    /// spawner wing, no wood for a table; the wart search, the table wait and the wood legs held
    /// all 16 bots in the fortress to the cap and none left rods_7 (potions off, 47543007266: 5 of
    /// 8 reached endermen). With no cream held, no cube or cream lying seen within
    /// `cream_grace_ticks` of the first Nether ask, the brewing is over. `Some` when it ends here
    /// (the inner `Option` is what `brew_over` hands on: the carried table).
    fn cream_grace(&mut self, w: &World, tick: u64) -> Option<Option<Task>> {
        if self.potions.over || self.potions.cream_seen {
            return None;
        }
        // In sight only (no X-ray: `seen::entity_seen`): the server tracks cubes far past any
        // sight, and race 47549704698 counted those, so the grace never ran out.
        let held = craft::count(w, ItemKind::MagmaCream) > 0;
        // A cube the cream hunt could take (`cream_cubes`: in sight, a cream size, within
        // `cream_reach`), or cream lying in sight within it: race 47554716828 latched 15 of 16
        // bots on cubes 70 blocks off and 40 over, across the open Nether.
        let reach = self.potions.rules.cream_reach;
        let seen = cream_cubes(w, reach, &[])
            .first()
            .map(|(d, id, size)| format!("magma cube {id} (size {size}) at {d:.0}"))
            .or_else(|| {
                w.entities
                    .values()
                    .filter(|e| !e.dead && e.item().is_some_and(|(k, _)| k == ItemKind::MagmaCream))
                    .filter(|e| crate::seen::entity_seen(w, e))
                    .find(|e| dist(w, crate::path::feet_cell(e.pos)) <= reach)
                    .map(|e| format!("magma cream lying at {:?}", crate::path::feet_cell(e.pos)))
            });
        if held || seen.is_some() {
            self.potions.cream_seen = true;
            self.note(
                tick,
                "cream: a source seen, the brewing kept".to_owned(),
                seen.unwrap_or_else(|| "magma cream held".to_owned()),
            );
            return None;
        }
        let since = *self.potions.nether_since.get_or_insert(tick);
        let grace = self.potions.rules.cream_grace_ticks;
        if grace == 0 || tick.saturating_sub(since) <= grace {
            return None;
        }
        Some(self.brew_over(
            w,
            tick,
            &format!("no magma cream held and no magma cube seen in {grace} Nether ticks"),
        ))
    }

    fn brew_over(&mut self, w: &World, tick: u64, why: &str) -> Option<Task> {
        self.potions.over = true;
        self.note(
            tick,
            format!("brewing over: {why}"),
            format!(
                "{} brewed in {} tasks; held: water {}, awkward {}, fire resistance {}",
                self.potions.brewed,
                self.potions.tasks,
                potions_held(w, "water"),
                potions_held(w, "awkward"),
                FIRE_POTIONS.iter().map(|p| potions_held(w, p)).sum::<i32>()
            ),
        );
        if std::mem::take(&mut self.potions.table_placed) {
            return self.carry_table(w, tick);
        }
        None
    }

    /// Whether every brew up to fire resistance can be done from what is held (issue 85b).
    fn brew_ready(&self, w: &World, water: i32, awkward: i32, tick: u64) -> bool {
        let stand = craft::count(w, ItemKind::BrewingStand) > 0
            || self
                .near_block(w, data::BlockKind::BrewingStand, tick)
                .is_some();
        let fuel = craft::count(w, ItemKind::BlazePowder) > 0 || self.potions.brewed > 0;
        let rods = i32::from(!stand) + i32::from(!fuel);
        craft::count(w, ItemKind::MagmaCream) > 0
            && (awkward > 0 || (water > 0 && craft::count(w, ItemKind::NetherWart) > 0))
            && craft::count(w, ItemKind::BlazeRod) >= rods
    }

    /// A walk onto an item of `kinds` lying within `ROD_REACH`, on a found route; each tried once
    /// a while.
    fn pick_up_near(&mut self, w: &World, kinds: &[ItemKind], tick: u64) -> Option<Task> {
        let c = w
            .entities
            .values()
            .filter(|e| e.item().is_some_and(|(k, _)| kinds.contains(&k)))
            .map(|e| crate::path::feet_cell(e.pos))
            .find(|c| dist(w, *c) <= crate::ROD_REACH && !self.refused_now(*c, tick))?;
        let goal = crate::path::Goal::Near { pos: c, range: 1.0 };
        let mut walk = Walk::new(c, goal, crate::walk::Arrive::Goal, tick);
        self.refuse(c, tick);
        if !(walk.route_now(w, tick) && walk.route == Some(crate::path::Status::Found)) {
            return None;
        }
        self.walks += 1;
        self.note(
            tick,
            format!("pick up {kinds:?} at {c:?}"),
            "lying near, for the potions".to_owned(),
        );
        Some(Task::Explore(walk))
    }

    /// Before the brewing (issue 85b): nether wart seen near and magma cream lying near, with a
    /// found route, on safe ground.
    fn brew_gather(&mut self, w: &World, water: i32, tick: u64) -> Option<Task> {
        // Issue 85i: a lure in force holds every tick, not once a look (it held one tick and the
        // search leg took the next: race 47437407167, 4 lures, one cube waited out).
        if self.potions.lure.is_some()
            && let Some(t) = self.cream_hunt(w, tick)
        {
            return Some(t);
        }
        if tick < self.potions.bottles_look_at {
            return None;
        }
        self.potions.bottles_look_at = tick + self.potions.rules.look_ticks;
        if self.potions.tasks >= LEG_TASKS || crate::cover::unsafe_to_work(w).is_some() {
            return None;
        }
        if let Some(t) = self.pick_up_near(w, &[ItemKind::MagmaCream], tick) {
            self.potions.tasks += 1;
            return Some(t);
        }
        if let Some(t) = self.cream_hunt(w, tick) {
            return Some(t);
        }
        if water > 0 && craft::count(w, ItemKind::NetherWart) == 0 {
            // Issue 85c: wart seen within `wart_reach` (85b asked `sand_reach`, 12: a garden room
            // is rarely that near the way in).
            let reach = self.potions.rules.wart_reach;
            let seen = self.wart_off_spawners(w, reach, tick);
            let Some((c, t)) = self.walk_to_dig(w, &seen, tick) else {
                return self.wart_search(w, tick);
            };
            self.potions.tasks += 1;
            self.note(
                tick,
                format!("nether wart for brewing at {c:?}"),
                format!("{} seen within {reach}, before the rods", seen.len()),
            );
            return Some(t);
        }
        None
    }

    /// Issue 85c: nether wart grows only in a fortress's garden rooms, and none is near the way
    /// in (far-fortress: the one garden in its loaded chunks, 40 plants at (-46, 60, -398), is 80
    /// blocks from the spawner and 68 from the fortress snapshot's feet; races 47260065244 and
    /// 47261274813 ended "no nether wart seen with a walk to it"). With the fortress reached and
    /// no wart seen, the fortress is walked: to a nether brick floor seen (strict no X-ray) within
    /// `wart_search_reach`, the farthest on the plane from every cell walked from or to before
    /// (at least `WART_SEARCH_APART`), on a found route; at most `wart_walks` walks, over `engage_health`.
    fn wart_search_waits(&self, w: &World, tick: u64) -> bool {
        let Some(survival) = self.table.as_ref().map(|t| &t.survival) else {
            return false;
        };
        self.potions.wart_walks < self.potions.rules.wart_walks
            && w.stage_reached
                .is_some_and(|s| s >= world::stage::Stage::Fortress)
            && (crate::cover::unsafe_to_work(w).is_some()
                || tick < self.potions.wart_look_at
                || w.player
                    .health
                    .is_some_and(|h| h < survival.engage_health.max(survival.danger_health))
                || (self.potions.wart_none > 0 && self.potions.wart_none < WART_NONE_MAX))
    }

    /// Issue 85g: no wart tunnel begun or routed again, and no pickaxe made for one, while a
    /// shooter sees the body or a spawner is awake beside it (`cover::unsafe_to_work`, the rule
    /// standing work already keeps). Walks still go: they lead off such ground. A tunnel is
    /// minutes of digging in one place: race 47365956794's b03 routed its tunnel again at tick
    /// 2,420 with a blaze in touch and 8 in range, and burned to death at 3,960. `None` when the
    /// ground is safe; else `Some` of a walk to the nearest cover cell (`cover::cover_cells`:
    /// unseen and out of every spawner's quiet range, within `COVER_RADIUS`), at most
    /// `WART_COVER_WALKS` a leg, so the tunnel begins from about where it was chosen: a hold that
    /// only waited let the next leg walk the bot off (race 47378200547's b00, held 16 blocks from
    /// the spawner at the west end of its wing, walked east, and tunnelled east from there; the
    /// off arm's b00 tunnelled west from that spot to the garden). Noted at most every
    /// `WAIT_NOTE_TICKS`, the cover walks every time; the leg waits (`wart_search_waits`).
    fn wart_dig_held(&mut self, w: &World, tick: u64) -> Option<Option<Task>> {
        let why = crate::cover::unsafe_to_work(w)?;
        if tick >= self.potions.wart_held_noted_at {
            self.potions.wart_held_noted_at = tick + WAIT_NOTE_TICKS;
            self.note(
                tick,
                "wart tunnel held: not safe".to_owned(),
                format!(
                    "{why}; tunnel {} of {}; walk {} of {}",
                    self.potions.wart_tunnels,
                    WART_TUNNELS,
                    self.potions.wart_walks,
                    self.potions.rules.wart_walks
                ),
            );
        }
        if self.potions.wart_cover_walks >= WART_COVER_WALKS {
            return Some(None);
        }
        let eyes = crate::cover::shooters(w);
        let feet = crate::path::feet_cell(w.body?.pos);
        // Not the feet's own cell: the body off its centre can be seen where the centre is not
        // (race 47389170492's b04 "walked" to its own cell and dug on under 8 blazes).
        let cells: Vec<Cell> = crate::cover::cover_cells(w, &eyes)
            .into_iter()
            .filter(|c| *c != feet && !self.refused_now(*c, tick))
            .take(WART_COVER_TRIES)
            .collect();
        for c in cells {
            let goal = crate::path::Goal::Block { pos: c };
            let mut walk = Walk::new(c, goal, crate::walk::Arrive::Goal, tick);
            self.refuse(c, tick);
            if walk.route_now(w, tick) && walk.route == Some(crate::path::Status::Found) {
                self.potions.wart_cover_walks += 1;
                self.potions.tasks += 1;
                self.walks += 1;
                self.note(
                    tick,
                    format!("wart tunnel held: to cover at {c:?}"),
                    format!(
                        "{why}; from {feet:?}; cover walk {} of {WART_COVER_WALKS}",
                        self.potions.wart_cover_walks
                    ),
                );
                return Some(Some(Task::Explore(walk)));
            }
        }
        Some(None)
    }

    /// Issue 85, wall 29: wart seen within `reach`, less what grows within a spawner's quiet range
    /// (`cover::SPAWNER_QUIET`). The brewing is optional; a blaze spawner is not walked into for
    /// it. Deltas rods_7 (race 47585030738): the one garden, (576 to 580, 57, 1341 to 1347), lies
    /// 13 blocks from the spawner at (571, 60, 1329); 3 of 16 bots walked to it with the rods
    /// held and blazes awake, and the brewing-on arm burned 7 of 16 against 1 of 8 off.
    /// Noted with what was refused, at most every `WAIT_NOTE_TICKS`.
    fn wart_off_spawners(&mut self, w: &World, reach: f64, tick: u64) -> Vec<Cell> {
        let seen = seen_within(w, &[data::BlockKind::NetherWart], reach);
        let spawners = spawners_within(w, reach);
        let (kept, under): (Vec<Cell>, Vec<Cell>) = seen
            .into_iter()
            .partition(|c| !under_spawner(&spawners, *c));
        if let Some(c) = under.first() {
            self.spawner_refused_note(tick, "wart", under.len(), *c, &spawners);
        }
        kept
    }

    /// Notes cells the brewing refused under a spawner (wall 29), at most every
    /// `WAIT_NOTE_TICKS`.
    fn spawner_refused_note(
        &mut self,
        tick: u64,
        what: &str,
        n: usize,
        c: Cell,
        spawners: &[Cell],
    ) {
        if tick < self.potions.spawner_wart_noted_at {
            return;
        }
        self.potions.spawner_wart_noted_at = tick + WAIT_NOTE_TICKS;
        let sp = spawners.iter().find(|s| under_spawner(&[**s], c)).copied();
        self.note(
            tick,
            format!("brewing refuses {what} under a spawner"),
            format!(
                "{n} cells within {} of a spawner, first {c:?}, spawner {sp:?}",
                crate::cover::SPAWNER_QUIET
            ),
        );
    }

    fn wart_search(&mut self, w: &World, tick: u64) -> Option<Task> {
        use data::BlockKind as B;
        let rules = &self.potions.rules;
        if self.potions.wart_walks >= rules.wart_walks
            || w.stage_reached
                .is_none_or(|s| s < world::stage::Stage::Fortress)
        {
            return None;
        }
        let survival = self.table.as_ref()?.survival.clone();
        if w.player.health? < survival.engage_health.max(survival.danger_health) {
            return None;
        }
        let body = w.body?;
        let (fx, fy, fz) = crate::path::feet_cell(body.pos);
        if self.potions.wart_tunnel.is_some()
            && let Some(t) = self.wart_dig_held(w, tick)
        {
            return t;
        }
        if let Some(t) = self.wart_tunnel_on(w, (fx, fy, fz), tick) {
            return Some(t);
        }
        if tick < self.potions.wart_look_at {
            return None;
        }
        // Issue 85e: the pickaxe wanted for a tunnel is made first, then the tunnel is chosen
        // from the floors kept for it (a search now would find them refused).
        if self.potions.wart_pick_wanted {
            if let Some(t) = self.wart_dig_held(w, tick) {
                return t;
            }
            if let Some(t) = self.wart_pickaxe(w, tick) {
                return Some(t);
            }
            self.potions.wart_pick_wanted = false;
            let floors = std::mem::take(&mut self.potions.wart_pick_floors);
            if let Some(t) = self.wart_tunnel_begin(w, body.pos, &floors, false, tick) {
                return Some(t);
            }
        }
        let rules = &self.potions.rules;
        let r = rules.wart_search_reach;
        let at = |c: Cell| w.block_at(BlockPos::new(c.0, c.1, c.2));
        let air = |c: Cell| matches!(at(c), Some(B::Air | B::CaveAir));
        // The plane's squared distance to the nearest cell walked from or to (the feet when none
        // is): the walks spread over the fortress instead of going back and forth along its
        // longest corridor (race 47264521615: farthest-from-the-feet walks went east six times,
        // the one garden lies west).
        let walked = &self.potions.wart_walked;
        let spread = |c: Cell| {
            walked
                .iter()
                .chain(walked.is_empty().then_some(&(fx, fy, fz)))
                .map(|v| (v.0 - c.0).pow(2) + (v.2 - c.2).pow(2))
                .min()
                .unwrap_or(0)
        };
        let mut floors: Vec<(i32, i32, Cell)> = Vec::new();
        // Every `WART_SEARCH_STRIDE`th column: a corridor's floor is 3 to 5 wide, and the reach
        // doubled at the cost it had.
        for dx in (-r..=r).step_by(WART_SEARCH_STRIDE) {
            for dz in (-r..=r).step_by(WART_SEARCH_STRIDE) {
                for dy in -WART_SEARCH_HEIGHT..=WART_SEARCH_HEIGHT {
                    let c = (fx + dx, fy + dy, fz + dz);
                    let stand = (c.0, c.1 + 1, c.2);
                    if at(c) == Some(B::NetherBricks)
                        && air(stand)
                        && air((c.0, c.1 + 2, c.2))
                        && spread(stand) >= WART_SEARCH_APART * WART_SEARCH_APART
                        && !self.refused_now(stand, tick)
                    {
                        // Far enough from where it has been, the nearer the better: the farthest
                        // floors had no route (race 47277695311: 1,280 floors, the 8 farthest
                        // seen tried, none reached).
                        floors.push((
                            spread(stand).min(WART_SEARCH_FAR * WART_SEARCH_FAR),
                            -(dx * dx + dz * dz),
                            stand,
                        ));
                    }
                }
            }
        }
        // Wall 29: no search floor within a spawner's quiet range.
        let spawners = spawners_within(w, f64::from(r));
        let before = floors.len();
        let first_under = floors
            .iter()
            .map(|f| f.2)
            .find(|s| under_spawner(&spawners, *s));
        floors.retain(|f| !under_spawner(&spawners, f.2));
        if let Some(c) = first_under {
            let n = before - floors.len();
            self.spawner_refused_note(tick, "search floors", n, c, &spawners);
        }
        floors.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)).then(a.2.cmp(&b.2)));
        let total = floors.len();
        let seen: Vec<Cell> = floors
            .into_iter()
            .map(|(_, _, s)| s)
            .filter(|s| crate::seen::exposed(w, (s.0, s.1 - 1, s.2)))
            .take(WART_SEARCH_TRIES)
            .collect();
        let tried = seen.len();
        let mut unwalked: Vec<Cell> = Vec::new();
        for stand in seen {
            let goal = crate::path::Goal::Near {
                pos: stand,
                range: 2.0,
            };
            // Open ground first, else a far walk laying a few bridge cells (far-fortress: the
            // bridge to the one garden ends at a lava pool, race 47281994019's 50 walks stayed
            // east of it), as the fortress search's legs do (`fortress_search::search_walk`).
            // The fortress search's own bound (`far_bridges`): race 47292262325's walks reached the
            // spawner wing's west end and stopped, two lava pools 13 across (and a 22-block gap
            // north) from the corridor to the garden, past a bound of 10.
            let search = crate::fortress_search::rules(self);
            let keep = search.keep;
            let filler = crate::path::bridge_blocks(w);
            let mut chosen: Option<(Walk, i64)> = None;
            for bridged in [false, true] {
                let mut walk = if bridged {
                    let mut walk = Walk::far_to(stand, goal, tick);
                    walk.more.keep = Some(keep);
                    walk
                } else {
                    Walk::new(stand, goal, crate::walk::Arrive::Goal, tick)
                };
                walk.more.shun = true;
                let found =
                    walk.route_now(w, tick) && walk.route == Some(crate::path::Status::Found);
                self.expanded += walk.expanded;
                let bridges = i64::try_from(walk.bridges_ahead()).unwrap_or(i64::MAX);
                let ok = found
                    && if bridged {
                        bridges <= search.far_bridges && bridges <= filler - keep
                    } else {
                        bridges == 0
                    };
                if ok {
                    chosen = Some((walk, bridges));
                    break;
                }
            }
            let Some((walk, bridges)) = chosen else {
                unwalked.push(stand);
                self.refuse(stand, tick);
                continue;
            };
            self.potions.wart_walks += 1;
            self.potions.tasks += 1;
            self.potions.wart_walked.push((fx, fy, fz));
            // The ground the walk crosses counts as walked, not only its ends (race
            // 47287745256: walks to the east wing's middle went back over its far end).
            if let Some(points) = walk.waypoints.as_ref() {
                self.potions
                    .wart_walked
                    .extend(points.iter().step_by(WART_SEARCH_TRACE).copied());
            }
            self.potions.wart_walked.push(stand);
            self.walks += 1;
            self.note(
                tick,
                format!("wart search: walk the fortress to {stand:?}"),
                format!(
                    "no wart seen within {}; {total} brick floors apart within {r}; {bridges} to \
                     bridge; walk {} of {}",
                    self.potions.rules.wart_reach,
                    self.potions.wart_walks,
                    self.potions.rules.wart_walks
                ),
            );
            return Some(Task::Explore(walk));
        }
        // Where the bot stands when nothing is walked to is covered too (other legs move it).
        self.potions.wart_walked.push((fx, fy, fz));
        // Floors seen but none walked to, on unsafe ground: no tunnel from here, and no empty
        // search counted (the floors are there; the ground is what is wrong).
        if !unwalked.is_empty()
            && let Some(t) = self.wart_dig_held(w, tick)
        {
            return t;
        }
        // Floors seen and none walked to: the one with the shortest tunnel is tunnelled to, if that
        // is short (the wings of a fortress can be cut by rock a walk goes far round; race
        // 47309720210's b01 tunnelled by hand to the farthest, 108 steps, and its leg ran out at
        // step 48). Looked for once a note's span: each look is up to `WART_SEARCH_TRIES` searches.
        if !unwalked.is_empty()
            && tick >= self.potions.wart_none_noted_at
            && let Some(t) = self.wart_tunnel_begin(w, body.pos, &unwalked, true, tick)
        {
            return Some(t);
        }
        // Nothing to walk to: said, so a search that never walks reads as held, not as absent
        // (race 47275609760: four bots ended "no wart" with no walk and no note).
        // One empty search a note's span: the planner looks several times a tick, and race
        // 47309720210's b00 and b02 counted all three in the tick of the first (1,320, 1,200).
        if tick >= self.potions.wart_none_noted_at {
            self.potions.wart_none += 1;
            self.potions.wart_none_noted_at = tick + WAIT_NOTE_TICKS;
            self.note(
                tick,
                "wart search: no floor to walk to".to_owned(),
                format!(
                    "{total} brick floors within {r} and {WART_SEARCH_HEIGHT} up or down, {tried} \
                     seen tried, none with a route"
                ),
            );
        }
        None
    }

    /// Issue 85d: of `floors` (seen, none with a walk), the one with the shortest tunnel is
    /// tunnelled to if that is at most `WART_TUNNEL_STEPS` by hand, `WART_TUNNEL_STEPS_PICK` with
    /// a pickaxe held. Issue 85e: with `pick` and a stone pickaxe makeable, one is made first and
    /// the floors kept for after it (the far-fortress lineage digs by hand, about 300 ticks a
    /// step: docs/problems/potions.md wall 9).
    fn wart_tunnel_begin(
        &mut self,
        w: &World,
        pos: [f64; 3],
        floors: &[Cell],
        pick: bool,
        tick: u64,
    ) -> Option<Task> {
        if floors.is_empty() || self.potions.wart_tunnels >= WART_TUNNELS {
            return None;
        }
        let uses = crate::endermen::pickaxe_uses_left(w);
        if pick && uses < WART_PICK_USES && self.wart_pick_makeable(w) {
            self.potions.wart_pick_wanted = true;
            self.potions.wart_pick_floors = floors.to_vec();
            self.note(
                tick,
                "wart search: a pickaxe before the tunnel".to_owned(),
                format!(
                    "{} floors with no walk; pickaxe uses {uses}; {} blackstone, {} cobblestone, \
                     {} sticks, {} planks, {} logs, {} tables",
                    floors.len(),
                    craft::count(w, ItemKind::Blackstone),
                    craft::count(w, ItemKind::Cobblestone),
                    craft::count(w, ItemKind::Stick),
                    planks_held(w),
                    crate::base::logs_held(w),
                    craft::count(w, ItemKind::CraftingTable)
                ),
            );
            if let Some(t) = self.wart_pickaxe(w, tick) {
                return Some(t);
            }
            self.potions.wart_pick_wanted = false;
            self.potions.wart_pick_floors.clear();
        }
        let (floor, steps) = shortest_tunnel(w, pos, floors)?;
        let most = if uses >= WART_PICK_USES {
            WART_TUNNEL_STEPS_PICK
        } else {
            WART_TUNNEL_STEPS
        };
        if steps > most {
            self.note(
                tick,
                "wart search: no short tunnel".to_owned(),
                format!(
                    "the shortest of {} floors with no walk is {steps} steps to {floor:?}, over \
                     {most} (pickaxe uses {uses})",
                    floors.len()
                ),
            );
            return None;
        }
        self.potions.wart_tunnels += 1;
        self.potions.wart_walks += 1;
        self.potions.tasks += 1;
        self.potions.wart_tunnel = Some(floor);
        self.note(
            tick,
            format!("wart search: tunnel to {floor:?}"),
            format!(
                "{} floors with no walk; {steps} steps; pickaxe uses {uses}; tunnel {} of \
                 {WART_TUNNELS}",
                floors.len(),
                self.potions.wart_tunnels
            ),
        );
        let feet = crate::path::feet_cell(pos);
        self.wart_tunnel_on(w, feet, tick)
    }

    /// Issue 85e: a stone pickaxe can be begun: three stone-tool blocks held (`#stone_tool_materials`:
    /// blackstone, cobblestone, cobbled deepslate) and the search's bounds not spent.
    fn wart_pick_makeable(&self, w: &World) -> bool {
        let stone = craft::count(w, ItemKind::Blackstone)
            + craft::count(w, ItemKind::Cobblestone)
            + craft::count(w, ItemKind::CobbledDeepslate);
        stone >= 3
            && self.potions.wart_picks < WART_PICKS
            && self.potions.wart_pick_tasks < WART_PICK_TASKS
    }

    /// Issue 85e: one step toward a stone pickaxe for the wart search's tunnels (the way home's
    /// `CLIMB_STEPS` made from the deltas' blackstone, here by hand in the 2x2 grid and at a
    /// carried table): the table placed for it dug back once the pickaxe is held; planks from a
    /// log held; a log or stem seen within `WART_PICK_WOOD_REACH` walked to and dug; sticks; a
    /// table crafted and placed; the pickaxe. `None` once one is held or none can be had (noted).
    fn wart_pickaxe(&mut self, w: &World, tick: u64) -> Option<Task> {
        use data::BlockKind as B;
        let uses = crate::endermen::pickaxe_uses_left(w);
        let table = self.at_hand(w, B::CraftingTable, tick);
        if uses >= WART_PICK_USES {
            if self.potions.wart_pick_table_out {
                self.potions.wart_pick_table_out = false;
                if let Some(c) = table {
                    self.potions.wart_pick_tasks += 1;
                    self.note(
                        tick,
                        format!("wart pickaxe: the table at {c:?} taken back"),
                        format!("pickaxe uses {uses}"),
                    );
                    return Some(Task::Dig(crate::dig::Dig::new(w, c, tick)));
                }
            }
            return None;
        }
        if !self.wart_pick_makeable(w) {
            return None;
        }
        let tables = craft::count(w, ItemKind::CraftingTable);
        let sticks = craft::count(w, ItemKind::Stick);
        let planks = planks_held(w);
        // A table is four planks and two sticks are two (the jar's `crafting_table` and `stick`).
        let need =
            (if table.is_none() && tables == 0 { 4 } else { 0 }) + (if sticks < 2 { 2 } else { 0 });
        let step: Option<(String, Task)> = if planks < need {
            if let Some(r) = planks_recipe(w) {
                Some((
                    "wart pickaxe: planks".to_owned(),
                    Task::Craft(crate::craft::Craft::new(r, tick)),
                ))
            } else {
                return self.wart_pick_wood(w, need - planks, tick);
            }
        } else if sticks < 2 {
            let r = recipe_for(ItemKind::Stick)?;
            Some((
                "wart pickaxe: sticks".to_owned(),
                Task::Craft(crate::craft::Craft::new(r, tick)),
            ))
        } else if let Some(c) = table {
            let r = recipe_for(ItemKind::StonePickaxe)?;
            self.potions.wart_picks += 1;
            Some((
                format!(
                    "wart pickaxe: stone pickaxe {} at {c:?}",
                    self.potions.wart_picks
                ),
                Task::Craft(crate::craft::Craft::at_table(r, c, tick)),
            ))
        } else if tables > 0 {
            let p = crate::place::Place::new(B::CraftingTable, tick)?;
            self.potions.wart_pick_table_out = true;
            Some(("wart pickaxe: table placed".to_owned(), Task::Place(p)))
        } else {
            let r = recipe_for(ItemKind::CraftingTable)?;
            Some((
                "wart pickaxe: table crafted".to_owned(),
                Task::Craft(crate::craft::Craft::new(r, tick)),
            ))
        };
        let (what, task) = step?;
        self.potions.wart_pick_tasks += 1;
        self.note(
            tick,
            what,
            format!(
                "pickaxe uses {uses}; {} blackstone, {} cobblestone, {sticks} sticks, {planks} \
                 planks, {} logs, {tables} tables; task {} of {WART_PICK_TASKS}",
                craft::count(w, ItemKind::Blackstone),
                craft::count(w, ItemKind::Cobblestone),
                crate::base::logs_held(w),
                self.potions.wart_pick_tasks
            ),
        );
        Some(task)
    }

    /// Issue 85e: wood for the wart search's pickaxe: the nearest log or stem seen, walked to and
    /// dug when within `WART_PICK_WOOD_REACH` with a found walk; else noted with how far the
    /// nearest seen one is (none seen reads as such).
    fn wart_pick_wood(&mut self, w: &World, short: i32, tick: u64) -> Option<Task> {
        let body = w.body?;
        let feet = crate::path::feet_cell(body.pos);
        let log = self.nearest_log(w, body.pos, 0.0, tick);
        let d = log.map(|c| (feet.0 - c.0).abs().max((feet.2 - c.2).abs()));
        let walk = (self.potions.wart_pick_walks < WART_PICK_WOOD_WALKS)
            .then_some(log.zip(d))
            .flatten()
            .filter(|(_, d)| *d <= WART_PICK_WOOD_REACH)
            .and_then(|(c, _)| {
                let mut walk = Walk::to_dig(c, tick);
                let found =
                    walk.route_now(w, tick) && walk.route == Some(crate::path::Status::Found);
                self.expanded += walk.expanded;
                if !found {
                    self.refuse(c, tick);
                }
                found.then_some((c, walk))
            });
        let Some((c, walk)) = walk else {
            if tick >= self.potions.wart_pick_noted_at {
                self.potions.wart_pick_noted_at = tick + WAIT_NOTE_TICKS;
                self.note(
                    tick,
                    "wart pickaxe: no wood".to_owned(),
                    format!(
                        "{short} planks short; nearest log or stem seen {}; walk {} of \
                         {WART_PICK_WOOD_WALKS} within {WART_PICK_WOOD_REACH}",
                        d.map_or("none".to_owned(), |d| format!("{d} off at {log:?}")),
                        self.potions.wart_pick_walks
                    ),
                );
            }
            return None;
        };
        self.potions.wart_pick_walks += 1;
        self.potions.wart_pick_tasks += 1;
        self.walks += 1;
        self.note(
            tick,
            format!("wart pickaxe: wood at {c:?}"),
            format!(
                "{short} planks short; {} off; walk {} of {WART_PICK_WOOD_WALKS}",
                d.unwrap_or(0),
                self.potions.wart_pick_walks
            ),
        );
        Some(Task::ToLog(walk))
    }

    /// Issue 85d: the wart search's tunnel, one stretch at a time: on while its floor is more
    /// than `WART_TUNNEL_NEAR` off; reached or given up (the tunnel refuses it), it ends and its
    /// floor counts as walked. Issue 85e: a pickaxe worn out on the way is made again first.
    fn wart_tunnel_on(&mut self, w: &World, feet: Cell, tick: u64) -> Option<Task> {
        let floor = self.potions.wart_tunnel?;
        if self.potions.wart_picks > 0
            && let Some(t) = self.wart_pickaxe(w, tick)
        {
            return Some(t);
        }
        if crate::path::octile(feet, floor) > WART_TUNNEL_NEAR {
            let why = "no seen floor of the fortress had a walk".to_owned();
            if let Some(t) = self.tunnel_toward(w, floor, ("the wart search", &why), tick) {
                return Some(t);
            }
            self.note(
                tick,
                format!("wart search: tunnel to {floor:?} given up"),
                format!("from {feet:?}"),
            );
        } else {
            // Issue 85g: the floor reached is new ground; the leg starts again from it (as a
            // table found does, `table_wait`), after a look round. Race 47389170492's b07 came
            // out in the west wing at 16,880, 24 blocks from its garden, and its leg's cap (held
            // off while it tunnelled) ended the brewing at 17,600.
            self.potions.started = Some(tick);
            self.potions.tasks = 0;
            self.potions.wart_look_at = tick + WART_LOOK_TICKS;
            self.note(
                tick,
                format!("wart search: tunnelled to {floor:?}"),
                format!("from {feet:?}; the leg starts again, a look round first"),
            );
        }
        self.potions.wart_tunnel = None;
        self.potions.wart_walked.push(floor);
        // A new floor reached is new ground: the empty searches start again.
        self.potions.wart_none = 0;
        None
    }

    /// Issue 85d: the brewing waiting for a table: it resumes as a new leg once one is held or
    /// planks for one are, and ends only when nothing is left to brew.
    fn table_wait(&mut self, w: &World, tick: u64) -> Option<Task> {
        if potions_held(w, "water") + potions_held(w, "awkward") == 0 {
            self.potions.awaiting_table = false;
            return self.brew_over(w, tick, "the bottles are gone");
        }
        if craft::count(w, ItemKind::CraftingTable) == 0 && planks_held(w) < 4 {
            return self.table_wood(w, tick);
        }
        self.potions.awaiting_table = false;
        self.potions.started = None;
        self.potions.tasks = 0;
        self.note(
            tick,
            "brewing resumes: a table held".to_owned(),
            format!(
                "{} tables, {} planks, {} wart held",
                craft::count(w, ItemKind::CraftingTable),
                planks_held(w),
                craft::count(w, ItemKind::NetherWart)
            ),
        );
        self.brew_leg(w, tick)
    }

    /// Issue 85d: wood for the waited table: a log held is made planks; else a log or stem seen
    /// within `TABLE_WOOD_REACH` with a found walk is dug by hand (`Task::ToLog`, the home leg's
    /// wood), at most `TABLE_WOOD_WALKS`. Noted; `None` while none is to be had.
    fn table_wood(&mut self, w: &World, tick: u64) -> Option<Task> {
        if let Some(r) = planks_recipe(w) {
            self.note(
                tick,
                "brewing: planks for a table".to_owned(),
                format!("{} logs held", crate::base::logs_held(w)),
            );
            return Some(Task::Craft(crate::craft::Craft::new(r, tick)));
        }
        if self.potions.table_wood_walks >= TABLE_WOOD_WALKS {
            return None;
        }
        let body = w.body?;
        let feet = crate::path::feet_cell(body.pos);
        let near = self
            .nearest_log(w, body.pos, 0.0, tick)
            .map(|log| (log, (feet.0 - log.0).abs().max((feet.2 - log.2).abs())));
        let Some((log, d)) = near.filter(|(_, d)| *d <= TABLE_WOOD_REACH) else {
            return self.table_forest(w, near, tick);
        };
        let mut walk = Walk::to_dig(log, tick);
        if !walk.route_now(w, tick) || walk.route != Some(crate::path::Status::Found) {
            self.expanded += walk.expanded;
            self.refuse(log, tick);
            return None;
        }
        self.potions.table_wood_walks += 1;
        self.walks += 1;
        self.note(
            tick,
            format!("brewing: wood for a table at {log:?}"),
            format!(
                "{d} off; walk {} of {TABLE_WOOD_WALKS}",
                self.potions.table_wood_walks
            ),
        );
        Some(Task::ToLog(walk))
    }

    /// Issue 85e (the director, 2026-12-04): a crafting table, or four planks, is Nether entry
    /// stock (`config/keep.toml`'s `crafting_table` row keeps it through the stash). Asked at the
    /// lit portal, after the kit: with neither held, a log held is made planks, or a table seen
    /// within `ENTRY_TABLE_REACH` (never the floor under the body) is walked to and dug, at most
    /// `ENTRY_TABLE_TRIES`. What goes in is noted once ("nether entry: ...").
    pub(crate) fn entry_table(&mut self, w: &World, tick: u64) -> Option<Task> {
        use data::BlockKind as B;
        if !in_dimension(w, "minecraft:overworld") || self.potions.entry_noted {
            return None;
        }
        let tables = craft::count(w, ItemKind::CraftingTable);
        let planks = planks_held(w);
        let held = |p: &mut Self, what: &str| {
            p.potions.entry_noted = true;
            p.note(
                tick,
                format!("nether entry: {what}"),
                format!(
                    "{} tables, {} planks, {} logs, {} sticks held; {} takes",
                    craft::count(w, ItemKind::CraftingTable),
                    planks_held(w),
                    crate::base::logs_held(w),
                    craft::count(w, ItemKind::Stick),
                    p.potions.entry_table_tries
                ),
            );
            None
        };
        if tables > 0 {
            return held(self, "a crafting table carried");
        }
        if planks >= 4 {
            return held(self, "planks for a table carried");
        }
        if let Some(r) = planks_recipe(w) {
            self.note(
                tick,
                "nether entry: planks for a table".to_owned(),
                format!("{} logs held", crate::base::logs_held(w)),
            );
            return Some(Task::Craft(crate::craft::Craft::new(r, tick)));
        }
        if self.potions.entry_table_tries >= ENTRY_TABLE_TRIES {
            return held(self, "no table");
        }
        let body = w.body?;
        let feet = crate::path::stand_cell(w, body.pos);
        let under_body =
            |c: Cell| c.1 == feet.1 - 1 && (c.0 - feet.0).abs() <= 1 && (c.2 - feet.2).abs() <= 1;
        if let Some(c) = self
            .at_hand(w, B::CraftingTable, tick)
            .filter(|c| !under_body(*c))
        {
            self.potions.entry_table_tries += 1;
            self.note(
                tick,
                format!("nether entry: the table at {c:?} taken along"),
                format!(
                    "take {} of {ENTRY_TABLE_TRIES}",
                    self.potions.entry_table_tries
                ),
            );
            return Some(Task::Dig(crate::dig::Dig::new(w, c, tick)));
        }
        let Some(c) = self
            .near_block_within(w, B::CraftingTable, ENTRY_TABLE_REACH, tick)
            .filter(|c| !under_body(*c))
        else {
            return held(self, "no table");
        };
        let goal = crate::path::Goal::Near { pos: c, range: 2.0 };
        let mut walk = Walk::new(c, goal, crate::walk::Arrive::Goal, tick);
        let found = walk.route_now(w, tick) && walk.route == Some(crate::path::Status::Found);
        self.expanded += walk.expanded;
        self.potions.entry_table_tries += 1;
        if !found {
            self.refuse(c, tick);
            return None;
        }
        self.walks += 1;
        self.note(
            tick,
            format!("nether entry: walk to the table at {c:?}"),
            format!(
                "take {} of {ENTRY_TABLE_TRIES}",
                self.potions.entry_table_tries
            ),
        );
        Some(Task::Explore(walk))
    }

    /// Issue 85e: no log or stem seen within `TABLE_WOOD_REACH` while the brewing waits for a
    /// table: an explore leg to look for a Nether forest (crimson and warped stems are the
    /// Nether's only wood), at most `TABLE_FOREST_LEGS`, over `engage_health` only. Race
    /// 47338434465: the first real bot to hold wart waited 19,000 ticks for a table with no wood
    /// in sight (potions.md wall 10). `near` is the nearest seen and how far, for the note.
    fn table_forest(&mut self, w: &World, near: Option<(Cell, i32)>, tick: u64) -> Option<Task> {
        if self.potions.table_forest_legs >= TABLE_FOREST_LEGS
            || !in_dimension(w, "minecraft:the_nether")
            || tick < self.potions.forest_leg_at
        {
            return None;
        }
        let survival = self.table.as_ref()?.survival.clone();
        if w.player.health? < survival.engage_health.max(survival.danger_health) {
            return None;
        }
        // Not under a shooter's eye or by an awake spawner: race 47397782430's b06 began its
        // second leg at full health with a piglin shooting (1 shooter in range), walked on into
        // three piglins and died to their arrows 1,100 ticks later (potions.md wall 12).
        if let Some(why) = crate::cover::unsafe_to_work(w) {
            if tick >= self.potions.forest_held_noted_at {
                self.potions.forest_held_noted_at = tick + WAIT_NOTE_TICKS;
                self.note(
                    tick,
                    "brewing: wood leg held: not safe".to_owned(),
                    format!(
                        "{why}; leg {} of {TABLE_FOREST_LEGS} taken",
                        self.potions.table_forest_legs
                    ),
                );
            }
            return None;
        }
        let t = self.explore_walk(w, tick, "brewing: look for Nether wood")?;
        self.potions.table_forest_legs += 1;
        self.potions.forest_leg_at = tick + TABLE_FOREST_APART;
        self.note(
            tick,
            format!(
                "brewing: a leg to look for Nether wood ({} of {TABLE_FOREST_LEGS})",
                self.potions.table_forest_legs
            ),
            format!(
                "no log or stem seen within {TABLE_WOOD_REACH}; nearest seen {}; {} planks held",
                near.map_or("none".to_owned(), |(c, d)| format!("{d} off at {c:?}")),
                planks_held(w)
            ),
        );
        Some(t)
    }

    /// Issue 85c: awkward potions held and the brewing waiting for cream: the stand dug up once,
    /// then cream lying near picked up and cubes hunted on safe ground; with cream held the
    /// brewing resumes as a new leg.
    fn cream_wait(&mut self, w: &World, tick: u64) -> Option<Task> {
        use data::BlockKind as B;
        if craft::count(w, ItemKind::MagmaCream) > 0 {
            self.potions.awaiting_cream = false;
            self.potions.started = None;
            self.potions.tasks = 0;
            self.note(
                tick,
                "brewing resumes: cream held".to_owned(),
                format!(
                    "{} awkward, {} stands, {} blaze powder held",
                    potions_held(w, "awkward"),
                    craft::count(w, ItemKind::BrewingStand),
                    craft::count(w, ItemKind::BlazePowder)
                ),
            );
            return self.brew_leg(w, tick);
        }
        if potions_held(w, "awkward") == 0 {
            self.potions.awaiting_cream = false;
            return self.brew_over(w, tick, "the awkward potions are gone");
        }
        if !self.potions.stand_taken
            && craft::count(w, ItemKind::BrewingStand) == 0
            && let Some(c) = self.near_block(w, B::BrewingStand, tick)
        {
            self.potions.stand_taken = true;
            self.note(
                tick,
                format!("dig the brewing stand {c:?}"),
                "taken along while the cream is wanted".to_owned(),
            );
            return Some(Task::Dig(crate::dig::Dig::new(w, c, tick)));
        }
        // Issue 85i: a lure in force holds every tick, not once a look (it held one tick and the
        // search leg took the next: race 47437407167, 4 lures, one cube waited out).
        if self.potions.lure.is_some()
            && let Some(t) = self.cream_hunt(w, tick)
        {
            return Some(t);
        }
        if tick < self.potions.bottles_look_at || crate::cover::unsafe_to_work(w).is_some() {
            return None;
        }
        self.potions.bottles_look_at = tick + self.potions.rules.look_ticks;
        if let Some(t) = self.pick_up_near(w, &[ItemKind::MagmaCream], tick) {
            return Some(t);
        }
        self.cream_hunt(w, tick)
    }

    /// Issue 85h: a cube is waited for, not walked to. Every cream real bots held came from a
    /// cube that came to them (the defend row's fight, then "pick up [MagmaCream] lying near"):
    /// races 47430254946 and 47430260438, 3 cream in 16 bots, none from the 70 hunts (potions.md
    /// wall 17). The nearest cube in sight within `CUBE_LURE_RANGE` is waited for, holding still,
    /// at most `CUBE_LURE_TICKS` a cube and `CREAM_LURE_TICKS` in all; never while
    /// `cover::unsafe_to_work`. Then the hunt as before.
    fn cream_lure(&mut self, w: &World, cubes: &[(f64, i32, i32)], tick: u64) -> Option<Task> {
        if crate::cover::unsafe_to_work(w).is_some() {
            self.potions.lure = None;
            return None;
        }
        if let Some((_, _, last)) = self.potions.lure {
            self.potions.lure_spent += tick.saturating_sub(last);
        }
        if self.potions.lure_spent >= CREAM_LURE_TICKS {
            self.potions.lure = None;
            return None;
        }
        let &(d, id, size) = cubes
            .iter()
            .find(|(d, id, _)| *d <= CUBE_LURE_RANGE && !self.potions.lured_cubes.contains(id))?;
        let since = match self.potions.lure {
            Some((lid, since, _)) if lid == id => since,
            _ => {
                self.note(
                    tick,
                    format!("cream: wait for magma cube {id} to come"),
                    format!(
                        "size {size}, {d:.1} off; {} of {CREAM_LURE_TICKS} lure ticks spent",
                        self.potions.lure_spent
                    ),
                );
                tick
            }
        };
        if tick.saturating_sub(since) >= CUBE_LURE_TICKS {
            self.potions.lured_cubes.push(id);
            self.potions.lure = None;
            self.note(
                tick,
                format!("cream: magma cube {id} did not come"),
                format!("{d:.1} off after {CUBE_LURE_TICKS} ticks; hunted instead"),
            );
            return None;
        }
        self.potions.lure = Some((id, since, tick));
        Some(Task::Idle)
    }

    /// Issue 85i (wall 22): a cell within `CREAM_EDGE_REACH` of the feet, on the feet's level or
    /// one off, that stands and has no lava edge at it or beside it (`home::near_lava_edge`'s
    /// test), walked to on a found route, the nearest first; at most `CREAM_EDGE_WALKS` walks.
    /// Noted "cream: off the lava edge to <cell>".
    fn cream_off_edge(&mut self, w: &World, tick: u64) -> Option<Task> {
        if self.potions.cream_edge_walks >= CREAM_EDGE_WALKS {
            return None;
        }
        let feet = crate::path::stand_cell(w, w.body?.pos);
        let mut cells = crate::path::Cells::new(w);
        let r = CREAM_EDGE_REACH;
        let mut near: Vec<(i32, Cell)> = (-r..=r)
            .flat_map(|dx| (-1..=1).flat_map(move |dy| (-r..=r).map(move |dz| (dx, dy, dz))))
            .map(|(dx, dy, dz)| (feet.0 + dx, feet.1 + dy, feet.2 + dz))
            .filter(|c| *c != feet && !self.refused_now(*c, tick))
            .map(|c| {
                (
                    (c.0 - feet.0).pow(2) + (c.1 - feet.1).pow(2) + (c.2 - feet.2).pow(2),
                    c,
                )
            })
            .collect();
        near.sort();
        let safe: Vec<Cell> = near
            .into_iter()
            .map(|(_, c)| c)
            .filter(|c| {
                cells.standable(*c)
                    && ![(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)]
                        .iter()
                        .any(|(dx, dz)| {
                            crate::walk::lava_edge(&mut cells, (c.0 + dx, c.1, c.2 + dz))
                        })
            })
            .take(CREAM_EDGE_TRIES)
            .collect();
        for c in safe {
            let goal = crate::path::Goal::Block { pos: c };
            let mut walk = Walk::new(c, goal, crate::walk::Arrive::Goal, tick);
            self.refuse(c, tick);
            if walk.route_now(w, tick) && walk.route == Some(crate::path::Status::Found) {
                self.potions.cream_edge_walks += 1;
                self.potions.tasks += 1;
                self.walks += 1;
                self.note(
                    tick,
                    format!("cream: off the lava edge to {c:?}"),
                    format!(
                        "from {feet:?}; walk {} of {CREAM_EDGE_WALKS}",
                        self.potions.cream_edge_walks
                    ),
                );
                return Some(Task::Explore(walk));
            }
        }
        None
    }

    /// Issue 85i: every cube in sight more than `CUBE_RISE` over or under the feet. With the
    /// nearest of them over the bot, a stair run is cut up toward it (along the larger of its
    /// two flat offsets), at most `CREAM_CLIMBS` runs; noted "cream: stairs up toward magma
    /// cube N". Cubes only under the bot are passed, noted with the held hunts.
    fn cream_climb(&mut self, w: &World, off: &[(f64, i32, i32)], tick: u64) -> Option<Task> {
        let body = w.body?;
        let over = off.iter().find_map(|(d, id, size)| {
            let e = w.entities.get(id)?;
            (e.pos[1] - body.pos[1] > CUBE_RISE).then_some((*d, *id, *size, e.pos))
        });
        let Some((d, id, size, pos)) = over else {
            if tick >= self.potions.cream_held_noted_at {
                self.potions.cream_held_noted_at = tick + WAIT_NOTE_TICKS;
                self.note(
                    tick,
                    "cream hunt held".to_owned(),
                    format!(
                        "{} cubes in sight, none within {CUBE_RISE} of the feet's level",
                        off.len()
                    ),
                );
            }
            return None;
        };
        if self.potions.cream_climbs >= CREAM_CLIMBS {
            if tick >= self.potions.cream_held_noted_at {
                self.potions.cream_held_noted_at = tick + WAIT_NOTE_TICKS;
                self.note(
                    tick,
                    "cream hunt held".to_owned(),
                    format!("cube {id} over the bot, {CREAM_CLIMBS} stair runs up spent"),
                );
            }
            return None;
        }
        let (dx, dz) = (pos[0] - body.pos[0], pos[2] - body.pos[2]);
        let dir = if dx.abs() >= dz.abs() {
            (if dx >= 0.0 { 1 } else { -1 }, 0)
        } else {
            (0, if dz >= 0.0 { 1 } else { -1 })
        };
        self.potions.cream_climbs += 1;
        self.potions.tasks += 1;
        self.note(
            tick,
            format!("cream: stairs up toward magma cube {id}"),
            format!(
                "size {size}, {d:.1} off, {:.1} over the feet; run {} of {CREAM_CLIMBS}",
                pos[1] - body.pos[1],
                self.potions.cream_climbs
            ),
        );
        Some(Task::Stairs(Box::new(crate::stairs::Stairs::up(dir, tick))))
    }

    /// Issue 85c: magma cream for fire resistance. Magma cubes are a fortress's spawns and the
    /// basalt deltas'; none of the race's legs kills one on purpose, so no bot held cream (race
    /// 47246527650: 28 cubes in sight of 16 Nether bots, 0 cream). A cube big enough to drop it,
    /// in sight within `cream_reach` and reached by a route, is hunted (the `hunt` row walks to it,
    /// the defend row fights it, its cream is picked up after): over `engage_health` only, never
    /// at a lava edge (a split knocks the bot in: `home`'s Q8), at most `cream_hunts` times.
    fn cream_hunt(&mut self, w: &World, tick: u64) -> Option<Task> {
        let rules = &self.potions.rules;
        if craft::count(w, ItemKind::MagmaCream) > 0
            || self.potions.cream_hunts >= rules.cream_hunts
        {
            return None;
        }
        let survival = self.table.as_ref()?.survival.clone();
        let health = w.player.health?;
        let cubes = cream_cubes(w, rules.cream_reach, &self.potions.refused_cubes);
        if cubes.is_empty() {
            return None;
        }
        // A cube in sight passed is said why, at most every `WAIT_NOTE_TICKS`: a hunt that never
        // begins must read as held, not as no cube (AGENTS.md 4.8).
        let held = if health < survival.engage_health.max(survival.danger_health) {
            Some(format!(
                "health {health:.1} under {}",
                survival.engage_health
            ))
        } else if crate::home::near_lava_edge(w) {
            Some("at a lava edge".to_owned())
        } else {
            None
        };
        // Issue 85i (wall 22): at a lava edge with health to fight, a cell off the edge near by
        // is walked to first; the hunt or the lure begins there.
        let at_edge = held.as_deref() == Some("at a lava edge");
        if at_edge && let Some(t) = self.cream_off_edge(w, tick) {
            return Some(t);
        }
        if let Some(why) = held {
            if tick >= self.potions.cream_held_noted_at {
                self.potions.cream_held_noted_at = tick + WAIT_NOTE_TICKS;
                self.note(
                    tick,
                    "cream hunt held".to_owned(),
                    format!("{why}; {} cubes of size 2 or more in sight", cubes.len()),
                );
            }
            return None;
        }
        // Issue 85i: only cubes at the feet's level are hunted or waited for; with all of them
        // over the bot, stairs up toward them.
        let feet_y = w.body.map_or(0.0, |b| b.pos[1]);
        let dy = |id: i32| w.entities.get(&id).map_or(0.0, |e| e.pos[1] - feet_y);
        let (cubes, off): (Vec<_>, Vec<_>) = cubes
            .into_iter()
            .partition(|(_, id, _)| dy(*id).abs() <= CUBE_RISE);
        if cubes.is_empty() {
            return self.cream_climb(w, &off, tick);
        }
        // Issue 85i (wall 22): a cube already this near is fought, not waited for (a defend that
        // ended with it, or its splits, still beside the bot).
        let engaged = cubes.first().is_some_and(|(d, _, _)| *d <= CUBE_ENGAGE);
        if engaged {
            self.potions.lure = None;
        } else if let Some(t) = self.cream_lure(w, &cubes, tick) {
            return Some(t);
        }
        let n = cubes.len();
        for (d, id, size) in cubes.into_iter().take(crate::hunt::CANDIDATES) {
            let before = self
                .potions
                .hunted_cubes
                .iter()
                .filter(|c| **c == id)
                .count();
            if before >= CUBE_HUNTS {
                self.potions.refused_cubes.push(id);
                self.note(
                    tick,
                    format!("cream hunt: cube {id} given up"),
                    format!("{before} hunts of it ended without a kill; {d:.1} off"),
                );
                continue;
            }
            let mut h = crate::hunt::Hunt::new(w, id, data::EntityKind::MagmaCube, tick);
            h.extra = vec![ItemKind::MagmaCream];
            if !h.reachable(w, tick) {
                self.potions.refused_cubes.push(id);
                continue;
            }
            self.potions.cream_hunts += 1;
            self.potions.hunted_cubes.push(id);
            self.potions.tasks += 1;
            self.note(
                tick,
                format!("hunt magma cube {id} for cream"),
                format!(
                    "size {size}, {d:.1} off; hunt {} of {}; health {health:.1}",
                    self.potions.cream_hunts, self.potions.rules.cream_hunts
                ),
            );
            return Some(Task::Hunt(Box::new(h)));
        }
        if tick >= self.potions.cream_held_noted_at {
            self.potions.cream_held_noted_at = tick + WAIT_NOTE_TICKS;
            self.note(
                tick,
                "cream hunt held".to_owned(),
                format!("no route to any of {n} cubes of size 2 or more in sight"),
            );
        }
        None
    }

    /// The Nether's brewing (issue 85): nether wart seen, a stand made and placed, blaze powder
    /// for fuel, the water brewed awkward, the awkward brewed fire resistant with magma cream.
    fn brew_leg(&mut self, w: &World, tick: u64) -> Option<Task> {
        if self.potions.over {
            return None;
        }
        let water = potions_held(w, "water");
        let awkward = potions_held(w, "awkward");
        if water + awkward == 0 {
            let why = if self.potions.brewed > 0 {
                "all brewed"
            } else {
                "no water bottle or awkward potion held"
            };
            return self.brew_over(w, tick, why);
        }
        // The rods first and out of the blazes' sight (the spawner task's leave walk); or at once
        // when everything the brews need is held (issue 85b), so the potion is drunk for the
        // blazes too.
        if !self.ender.left && !self.brew_ready(w, water, awkward, tick) {
            return self.brew_gather(w, water, tick);
        }
        let started = *self.potions.started.get_or_insert(tick);
        if self.potions.tasks == 0 && tick == started {
            self.note(
                tick,
                "brewing begins".to_owned(),
                format!(
                    "{water} water, {awkward} awkward held; {} rods, {} magma cream",
                    craft::count(w, ItemKind::BlazeRod),
                    craft::count(w, ItemKind::MagmaCream)
                ),
            );
        }
        // A wart tunnel under way is bounded by its own progress (the tunnel's stalls and
        // refusals, `tunnel::MAX_STALLS`), not by the leg's clock: race 47317108894's bot dug by
        // hand, about 300 ticks a step, and its leg's cap came 12 steps from the floor.
        let tunnelling = self.potions.wart_tunnel.is_some();
        if (tick.saturating_sub(started) > LEG_CAP_TICKS && !tunnelling)
            || self.potions.tasks >= LEG_TASKS
        {
            return self.brew_over(w, tick, "the leg's cap");
        }
        // Unsafe ground holds the stand and the brews, not the walks for wart: they lead off it
        // (race 47287749488: by the spawner, 20 waits through the leg's cap, no walk begun).
        let unsafe_why = crate::cover::unsafe_to_work(w);
        let reach = self.potions.rules.wart_reach;
        let no_wart = water > 0 && craft::count(w, ItemKind::NetherWart) == 0;
        if no_wart && (awkward == 0 || unsafe_why.is_none()) {
            // Awkward held, the mix needs no wart: only a safe stand goes on to it.
            if let Some(why) = unsafe_why.as_ref() {
                let walked = self.potions.tasks;
                let t = self.wart_walk(w, water, awkward, reach, tick);
                if self.potions.tasks > walked {
                    self.note(
                        tick,
                        "brewing walks off unsafe ground for wart".to_owned(),
                        why.clone(),
                    );
                }
                return t;
            }
            return self.wart_walk(w, water, awkward, reach, tick);
        }
        if let Some(why) = unsafe_why {
            if tick >= self.potions.wait_noted_at {
                self.potions.wait_noted_at = tick + WAIT_NOTE_TICKS;
                self.note(tick, "brewing waits for safe ground".to_owned(), why);
            }
            return None;
        }
        self.brew_mix(w, water, awkward, tick)
    }

    /// The wart for the brews: one seen walked to and dug, else the fortress searched; `None`
    /// while the search waits or the brewing has ended.
    fn wart_walk(
        &mut self,
        w: &World,
        water: i32,
        awkward: i32,
        reach: f64,
        tick: u64,
    ) -> Option<Task> {
        {
            let seen = self.wart_off_spawners(w, reach, tick);
            match self.walk_to_dig(w, &seen, tick) {
                Some((c, t)) => {
                    self.potions.tasks += 1;
                    self.note(
                        tick,
                        format!("nether wart for brewing at {c:?}"),
                        format!(
                            "{} seen within {reach}, walked to on a found route",
                            seen.len()
                        ),
                    );
                    return Some(t);
                }
                None if awkward == 0 => {
                    // Issue 85c: the fortress walked for a garden before the brewing ends.
                    if let Some(t) = self.wart_search(w, tick) {
                        return Some(t);
                    }
                    // Walks left but the health under the line: the leg waits for it, never ends
                    // (race 47273409711: one walk, then "no wart" at 13 health after the blazes).
                    if self.wart_search_waits(w, tick) {
                        if tick >= self.potions.wait_noted_at {
                            self.potions.wait_noted_at = tick + WAIT_NOTE_TICKS;
                            self.note(
                                tick,
                                "wart search waits".to_owned(),
                                format!(
                                    "health {:?}; walk {} of {}; {} of {WART_NONE_MAX} searches empty",
                                    w.player.health,
                                    self.potions.wart_walks,
                                    self.potions.rules.wart_walks,
                                    self.potions.wart_none
                                ),
                            );
                        }
                        return None;
                    }
                    return self.brew_over(w, tick, "no nether wart seen with a walk to it");
                }
                None => {}
            }
        }
        // Awkward held: the wart is not needed; the mix goes on.
        self.brew_mix(w, water, awkward, tick)
    }

    /// The stand found or placed, then the brews: on safe ground only.
    fn brew_mix(&mut self, w: &World, water: i32, awkward: i32, tick: u64) -> Option<Task> {
        use data::BlockKind as B;
        let rods = craft::count(w, ItemKind::BlazeRod);
        let Some(stand) = self.near_block(w, B::BrewingStand, tick) else {
            if craft::count(w, ItemKind::BrewingStand) > 0 {
                let p = crate::place::Place::new(B::BrewingStand, tick)?;
                self.potions.tasks += 1;
                self.note(
                    tick,
                    "place the brewing stand".to_owned(),
                    "held".to_owned(),
                );
                return Some(Task::Place(p));
            }
            if rods < 1 {
                return self.brew_over(w, tick, "no blaze rod for a stand");
            }
            let Some(table) = self.at_hand(w, B::CraftingTable, tick) else {
                if craft::count(w, ItemKind::CraftingTable) > 0
                    && let Some(p) = crate::place::Place::new(B::CraftingTable, tick)
                {
                    self.potions.tasks += 1;
                    self.potions.table_placed = true;
                    self.note(
                        tick,
                        "place CraftingTable for a brewing stand".to_owned(),
                        "one held".to_owned(),
                    );
                    return Some(Task::Place(p));
                }
                // Issue 85d: planks for one, crafted in the 2x2 grid.
                if let Some(r) = recipe_for(ItemKind::CraftingTable)
                    && planks_held(w) >= 4
                {
                    self.potions.tasks += 1;
                    self.note(
                        tick,
                        "craft a crafting table for a brewing stand".to_owned(),
                        format!("{} planks held", planks_held(w)),
                    );
                    return Some(Task::Craft(crate::craft::Craft::new(r, tick)));
                }
                // Issue 85d: none to be had here: the brewing waits for a table, never ends for
                // it (race 47312724005, dev-garden: 4 of 4 bots dug wart, then "brewing over: no
                // crafting table at hand or held"; the home leg crafts one of warped planks).
                self.potions.awaiting_table = true;
                self.note(
                    tick,
                    "brewing waits for a table".to_owned(),
                    format!(
                        "{} wart, {} planks, {rods} rods held; resumes with a table held",
                        craft::count(w, ItemKind::NetherWart),
                        planks_held(w)
                    ),
                );
                return None;
            };
            let r = recipe_for(ItemKind::BrewingStand)?;
            self.potions.tasks += 1;
            self.potions.rods_spent += 1;
            self.note(
                tick,
                format!("craft a brewing stand at {table:?}"),
                format!("{rods} rods held"),
            );
            return Some(Task::Craft(crate::craft::Craft::at_table(r, table, tick)));
        };
        if craft::count(w, ItemKind::BlazePowder) == 0 && self.potions.brewed == 0 {
            if rods < 1 {
                return self.brew_over(w, tick, "no blaze rod for fuel");
            }
            let r = recipe_for(ItemKind::BlazePowder)?;
            self.potions.tasks += 1;
            self.potions.rods_spent += 1;
            self.note(
                tick,
                "craft blaze powder for the stand's fuel".to_owned(),
                format!("{rods} rods held"),
            );
            return Some(Task::Craft(crate::craft::Craft::new(r, tick)));
        }
        // Issue 85c: the cream before the awkward potions are all that is left to brew.
        if craft::count(w, ItemKind::MagmaCream) == 0 {
            if let Some(t) = self.pick_up_near(w, &[ItemKind::MagmaCream], tick) {
                self.potions.tasks += 1;
                return Some(t);
            }
            if let Some(t) = self.cream_hunt(w, tick) {
                return Some(t);
            }
        }
        let mix = if water > 0 && craft::count(w, ItemKind::NetherWart) > 0 {
            self.potions.rules.mix_for("awkward").cloned()
        } else if awkward > 0 && craft::count(w, ItemKind::MagmaCream) > 0 {
            self.potions.rules.mix_for("fire_resistance").cloned()
        } else {
            None
        };
        let Some(mix) = mix else {
            // Issue 85c: awkward potions and no cream: the cream stays wanted for the rest of the
            // Nether, the stand and the table are taken along, and the brewing resumes once cream
            // is held (race 47273413218: 9 cubes met on the endermen leg, after the brewing ends).
            if awkward > 0 {
                self.potions.awaiting_cream = true;
                self.note(
                    tick,
                    "brewing waits for cream".to_owned(),
                    format!(
                        "{awkward} awkward held, no magma cream; the stand at {stand:?} taken along"
                    ),
                );
                if std::mem::take(&mut self.potions.table_placed)
                    && let Some(t) = self.carry_table(w, tick)
                {
                    return Some(t);
                }
                return None;
            }
            let why = if awkward > 0 {
                "awkward held, no magma cream"
            } else {
                "nothing left to brew"
            };
            return self.brew_over(w, tick, why);
        };
        let b = Brew::new(stand, &mix, &self.potions.rules, tick)?;
        self.potions.tasks += 1;
        self.note(
            tick,
            format!("brew {} from {} with {}", mix.to, mix.from, mix.ingredient),
            format!("at the stand {stand:?}; {water} water, {awkward} awkward held"),
        );
        Some(Task::Brew(Box::new(b)))
    }

    /// The one call site's step of a `Task::Brew`.
    pub(crate) fn brew_step(&mut self, w: &World, tick: u64) -> physics::Controls {
        let Task::Brew(b) = &mut self.task else {
            return physics::Controls::default();
        };
        let (c, act, status) = b.step(w, tick);
        let (loaded, to) = (b.loaded, b.to);
        self.acts.extend(act);
        let name = data::generated::registries::POTION
            .get(usize::try_from(to).unwrap_or(usize::MAX))
            .copied()
            .unwrap_or("unknown");
        match status {
            BrewStatus::Running => return c,
            BrewStatus::Done => {
                self.potions.brewed += loaded;
                self.note(
                    tick,
                    format!("brewed {loaded} {name}"),
                    format!("{} brewed in the run", self.potions.brewed),
                );
            }
            BrewStatus::Failed(f) => {
                self.potions.brews_failed += 1;
                *self.failures.entry(format!("brew {f:?}")).or_default() += 1;
                self.retry_at = tick + crate::RETRY_TICKS;
                self.note(
                    tick,
                    format!("brew {name} failed: {f:?}"),
                    format!("{} brews failed", self.potions.brews_failed),
                );
            }
        }
        self.task = Task::Idle;
        physics::Controls::default()
    }

    fn bottles_over(&mut self, w: &World, tick: u64, why: &str) -> Option<Task> {
        self.potions.bottles_over = true;
        self.note(
            tick,
            format!("bottle detour over: {why}"),
            format!(
                "{} water bottles held after {} tasks, {} ticks",
                potions_held(w, "water"),
                self.potions.bottles_tasks,
                self.potions
                    .bottles_started
                    .map_or(0, |s| tick.saturating_sub(s))
            ),
        );
        None
    }

    /// The overworld's water bottles (issue 85, 85b), each step taken only where it costs little:
    /// sand with a short walk, smelted at a furnace at hand or held, crafted at a table at hand or
    /// held, filled at water near. No step needs another's place: the one detour that asked for
    /// sand, water and a remembered furnace at once began 15 times and filled none (9 of 15 had
    /// their sand and walked to a furnace down an old mine: docs/problems/potions.md wall 3). Its
    /// tasks' ticks are capped at `detour_cap_ticks` in all.
    fn bottles_leg(&mut self, w: &World, tick: u64) -> Option<Task> {
        if let Some(from) = self.potions.bottles_last.take() {
            self.potions.bottles_spent += tick.saturating_sub(from).min(BOTTLE_TASK_TICKS);
        }
        // The poured water comes back into the bucket before anything else (the portal's cast
        // needs it), the leg over or not.
        if let Some(t) = self.pour_back(w, tick) {
            return Some(t);
        }
        if self.potions.bottles_over
            || w.stage_reached
                .is_some_and(|s| s >= world::stage::Stage::Nether)
            || !crate::holds_pickaxe(w)
        {
            return None;
        }
        if let Some(t) = self.bottles_take_back(w, tick) {
            self.potions.bottles_tasks += 1;
            self.potions.bottles_last = Some(tick);
            return Some(t);
        }
        if potions_held(w, "water") >= self.potions.rules.bottles {
            return None;
        }
        if tick < self.potions.bottles_look_at {
            return None;
        }
        self.potions.bottles_look_at = tick + self.potions.rules.look_ticks;
        if self.potions.bottles_spent > self.potions.rules.detour_cap_ticks
            || self.potions.bottles_tasks >= DETOUR_TASKS
        {
            return self.bottles_over(w, tick, "the detour's cap");
        }
        let t = self.bottles_next(w, tick)?;
        self.potions.bottles_started.get_or_insert(tick);
        self.potions.bottles_tasks += 1;
        self.potions.bottles_last = Some(tick);
        self.potions.bottles_look_at = tick;
        Some(t)
    }

    /// Issue 85c: the bottles filled from the held bucket's water, so no water need be seen near
    /// (race 47244713296's b06 held three bottles and a water bucket and filled none: its one
    /// source had no way to it). A hole is dug beside the feet, the water poured in, the bottles
    /// filled there, and `pour_back` scoops it up again. Each step is noted "bottle water: ...".
    fn pour_step(&mut self, w: &World, tick: u64) -> Option<Task> {
        use data::BlockKind as B;
        if let Some(h) = self.potions.pour {
            let k = w.block_at(BlockPos::new(h.0, h.1, h.2));
            if k == Some(B::Water) {
                self.note(
                    tick,
                    format!("fill a glass bottle at {h:?}"),
                    format!(
                        "the bucket's water; {} of {} water bottles held",
                        potions_held(w, "water"),
                        self.potions.rules.bottles
                    ),
                );
                return Some(Task::Scoop(Box::new(crate::scoop::Scoop::bottle(h, tick))));
            }
            // Issue 85h: the body in the hole (it stepped or slid in) leaves no room for the
            // water: race 47423559885's typecraft b00 stood in its hole at (-97, 63, -60) and
            // sent pours that failed NoRoom to the detour's cap (potions.md wall 16).
            let inside = w.body.is_some_and(|b| {
                (b.pos[0] - (f64::from(h.0) + 0.5)).abs() < 0.8
                    && (b.pos[2] - (f64::from(h.2) + 0.5)).abs() < 0.8
                    && b.pos[1] < f64::from(h.1) + 1.0
            });
            if matches!(k, Some(B::Air | B::CaveAir))
                && craft::count(w, ItemKind::WaterBucket) > 0
                && !inside
            {
                self.note(
                    tick,
                    format!("bottle water: pour the bucket into {h:?}"),
                    "the hole dug for it".to_owned(),
                );
                return Some(Task::Place(crate::place::Place::into_cell(
                    B::Water,
                    ItemKind::WaterBucket,
                    h,
                    tick,
                )));
            }
            // Not dug, the water gone, or no bucket of it: the seen sources only.
            self.refuse(h, tick);
            self.potions.pour = None;
            self.note(
                tick,
                format!("bottle water: the hole {h:?} given up"),
                if inside {
                    "the body stands in it".to_owned()
                } else {
                    format!("{k:?} there")
                },
            );
            return None;
        }
        if self.potions.pours >= MAX_POURS
            || craft::count(w, ItemKind::WaterBucket) == 0
            || !in_dimension(w, "minecraft:overworld")
        {
            return None;
        }
        let h = pour_hole(w).filter(|h| !self.refused_now(*h, tick))?;
        self.potions.pour = Some(h);
        self.potions.pours += 1;
        self.note(
            tick,
            format!("bottle water: dig a hole at {h:?} for the bucket's water"),
            format!(
                "{} glass bottles held; pour {} of {MAX_POURS}",
                craft::count(w, ItemKind::GlassBottle),
                self.potions.pours
            ),
        );
        Some(Task::Dig(crate::dig::Dig::new(w, h, tick)))
    }

    /// Issue 85c: the poured water scooped back into the bucket once the bottles are filled, or
    /// the leg is over.
    fn pour_back(&mut self, w: &World, tick: u64) -> Option<Task> {
        let h = self.potions.pour?;
        let done = craft::count(w, ItemKind::GlassBottle) == 0
            || self.potions.bottles_over
            || potions_held(w, "water") >= self.potions.rules.bottles;
        if !done {
            return None;
        }
        self.potions.pour = None;
        if w.block_at(BlockPos::new(h.0, h.1, h.2)) != Some(data::BlockKind::Water)
            || craft::count(w, ItemKind::Bucket) == 0
        {
            return None;
        }
        self.note(
            tick,
            format!("bottle water: scoop the water back at {h:?}"),
            format!("{} water bottles held", potions_held(w, "water")),
        );
        Some(Task::Scoop(Box::new(crate::scoop::Scoop::new(h, tick))))
    }

    /// The table or furnace put down for the bottles, dug back once its craft or smelt is done.
    fn bottles_take_back(&mut self, w: &World, tick: u64) -> Option<Task> {
        use data::BlockKind as B;
        let glass = craft::count(w, ItemKind::Glass);
        if self.potions.bottles_table && glass < 3 {
            self.potions.bottles_table = false;
            if let Some(t) = self.carry_table(w, tick) {
                return Some(t);
            }
        }
        if self.potions.bottles_furnace && glass >= 3 {
            self.potions.bottles_furnace = false;
            let f = self.at_hand(w, B::Furnace, tick);
            if craft::count(w, ItemKind::Furnace) == 0
                && let Some(f) = f
            {
                self.note(
                    tick,
                    format!("dig the furnace {f:?}"),
                    "placed for the glass: taken along".to_owned(),
                );
                return Some(Task::Dig(crate::dig::Dig::new(w, f, tick)));
            }
        }
        None
    }

    /// The next bottle step that is cheap here, if one is.
    fn bottles_next(&mut self, w: &World, tick: u64) -> Option<Task> {
        use data::BlockKind as B;
        let want = self.potions.rules.bottles;
        let water = potions_held(w, "water");
        let glass = craft::count(w, ItemKind::Glass);
        let sand = craft::count(w, ItemKind::Sand) + craft::count(w, ItemKind::RedSand);
        if craft::count(w, ItemKind::GlassBottle) > 0 {
            if let Some(t) = self.pour_step(w, tick) {
                return Some(t);
            }
            // Issue 85c: a source a fill failed at is refused a while (`scoop_step`), and the
            // next is tried: race 47244713296's b06 held three bottles and tried one source with
            // no way to it nine times, to the detour's cap, with others in reach.
            let (refused, open): (Vec<Cell>, Vec<Cell>) = crate::scoop::sources(w)
                .into_iter()
                .filter(|s| dist(w, *s) <= self.potions.rules.fill_reach)
                .partition(|s| self.refused_now(*s, tick));
            let (refused, sources) = (refused.len(), open.into_iter().take(3));
            if refused > 0 && self.potions.refused_fills_noted_at <= tick {
                self.potions.refused_fills_noted_at = tick + WAIT_NOTE_TICKS;
                self.note(
                    tick,
                    "bottle fill: refused sources passed".to_owned(),
                    format!("{refused} sources refused a while, the others tried"),
                );
            }
            for s in sources {
                if dist(w, s) > self.potions.rules.fill_reach {
                    break;
                }
                let mut scoop = crate::scoop::Scoop::bottle(s, tick);
                if scoop.route_now(w, tick) {
                    self.note(
                        tick,
                        format!("fill a glass bottle at {s:?}"),
                        format!("{water} of {want} water bottles held"),
                    );
                    return Some(Task::Scoop(Box::new(scoop)));
                }
            }
            return None;
        }
        if glass >= 3 {
            if let Some(table) = self.at_hand(w, B::CraftingTable, tick) {
                let r = recipe_for(ItemKind::GlassBottle)?;
                self.note(
                    tick,
                    format!("craft {} glass bottles at {table:?}", r.count),
                    format!("{glass} glass held"),
                );
                return Some(Task::Craft(crate::craft::Craft::at_table(r, table, tick)));
            }
            if craft::count(w, ItemKind::CraftingTable) == 0 {
                // Issue 85h: no table at hand or held: one from four planks, the planks from a
                // log held (both in the 2x2 grid). Race 47351418118's typecraft b01 smelted its
                // three glass at 26,780 holding 6 oak logs and no table, and waited here, unnoted,
                // to the end of the run (potions.md wall 14).
                if let Some(r) = recipe_for(ItemKind::CraftingTable)
                    && planks_held(w) >= 4
                {
                    self.note(
                        tick,
                        "craft a crafting table for glass bottles".to_owned(),
                        format!("{} planks held", planks_held(w)),
                    );
                    return Some(Task::Craft(crate::craft::Craft::new(r, tick)));
                }
                if let Some(r) = planks_recipe(w) {
                    self.note(
                        tick,
                        "glass bottles: planks for a table".to_owned(),
                        format!("{} logs held", crate::base::logs_held(w)),
                    );
                    return Some(Task::Craft(crate::craft::Craft::new(r, tick)));
                }
                if tick >= self.potions.bottles_table_noted_at {
                    self.potions.bottles_table_noted_at = tick + WAIT_NOTE_TICKS;
                    self.note(
                        tick,
                        "glass bottles wait for a table".to_owned(),
                        format!("{glass} glass, {} planks, no log held", planks_held(w)),
                    );
                }
                return None;
            }
            let p = crate::place::Place::new(B::CraftingTable, tick)?;
            self.potions.bottles_table = true;
            self.note(
                tick,
                "place CraftingTable for glass bottles".to_owned(),
                "one held".to_owned(),
            );
            return Some(Task::Place(p));
        }
        if sand + glass >= 3 {
            if self.potions.bottles_smelts >= BOTTLE_SMELTS {
                return self.bottles_over(w, tick, "its smelts failed");
            }
            if crate::smelt::fuels_held(w).is_empty() {
                return None;
            }
            // Wall 14: never from the water. A furnace put down from the water goes on the bank
            // the escape needs, and the smelt keeps the feet there (race 47247949954 b03 dug its
            // sand from the shallows, put the furnace on the bank and was soaked 340 ticks on).
            if feet_in_water(w) {
                self.potions.wet_sand_left += 1;
                self.note(
                    tick,
                    "glass waits for dry feet".to_owned(),
                    format!(
                        "{sand} sand held, the feet in water; {} times in the run",
                        self.potions.wet_sand_left
                    ),
                );
                return None;
            }
            if let Some(f) = self.at_hand(w, B::Furnace, tick) {
                let r = data::generated::recipes::SMELTING
                    .iter()
                    .find(|r| r.result == ItemKind::Glass)?;
                let n = 3 - glass;
                let sm = crate::smelt::Smelt::new(w, f, r, n, tick)?;
                self.potions.bottles_smelts += 1;
                self.note(
                    tick,
                    format!("smelt {n} sand into glass at {f:?}"),
                    format!("{sand} sand, {glass} glass held"),
                );
                return Some(Task::Smelt(Box::new(sm)));
            }
            if craft::count(w, ItemKind::Furnace) == 0 {
                return None;
            }
            let p = crate::place::Place::new(B::Furnace, tick)?;
            self.potions.bottles_furnace = true;
            self.note(
                tick,
                "place Furnace for glass".to_owned(),
                format!("one held; {sand} sand"),
            );
            return Some(Task::Place(p));
        }
        if let Some(t) = self.pick_up_near(w, &[ItemKind::Sand, ItemKind::RedSand], tick) {
            return Some(t);
        }
        // Only sand with a walk to it: a dig toward sand behind rock, or stairs down for it, is no
        // cheap detour (race 46903394570: 1,006 ticks spent so, none dug).
        let reach = self.potions.rules.sand_reach;
        let all = seen_within(w, &[B::Sand, B::RedSand], reach);
        // gen-g4 (docs/problems/fortress-search.md wall 14): sand with water beside it or over it
        // is left. A dug cell by water floods, the next dug beside it widens the pool, and the
        // bot is swimming in a pit of its own with its furnace on the one bank: race 47237006650
        // (far-fortress, the ready snapshot) ended 6 of 24 bots "trapped in water" so at y 62.
        let (seen, wet): (Vec<Cell>, Vec<Cell>) = all.into_iter().partition(|c| !by_water(w, *c));
        if !wet.is_empty() {
            self.potions.wet_sand_left += 1;
            self.note(
                tick,
                "sand by water left".to_owned(),
                format!(
                    "{} of {} seen sand touch water; {} times in the run",
                    wet.len(),
                    wet.len() + seen.len(),
                    self.potions.wet_sand_left
                ),
            );
        }
        let (c, t) = self.walk_to_dig(w, &seen, tick)?;
        self.note(
            tick,
            format!("dig sand for glass bottles at {c:?}"),
            format!("{} seen within {reach}; {sand} held", seen.len()),
        );
        Some(t)
    }

    /// A walk to dig the nearest of `cells` (seen, admitted) on a found route, three tried, each
    /// that has none refused: never a tunnel or stairs toward one (that is `mine`'s, not a
    /// detour's).
    fn walk_to_dig(&mut self, w: &World, cells: &[Cell], tick: u64) -> Option<(Cell, Task)> {
        let mut sorted: Vec<Cell> = cells
            .iter()
            .copied()
            .filter(|c| !self.refused_now(*c, tick))
            .collect();
        sorted.sort_by(|a, b| dist(w, *a).total_cmp(&dist(w, *b)).then(a.cmp(b)));
        for c in sorted.into_iter().take(3) {
            let mut walk = Walk::to_dig(c, tick);
            if walk.route_now(w, tick) {
                self.walks += 1;
                return Some((c, Task::ToLog(walk)));
            }
            self.expanded += walk.expanded;
            self.refuse(c, tick);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use world::Window;

    #[test]
    fn rules_parse() {
        let r = Rules::load();
        assert_eq!(r.brew_ticks, 400);
        assert_eq!(r.fuel_uses, 20);
        assert_eq!(r.drink_ticks, 32);
        assert_eq!(r.bottles, 3);
        let awkward = r.mix_for("awkward").map(|m| m.ingredient.as_str());
        assert_eq!(awkward, Some("nether_wart"));
        let fire = r
            .mix_for("fire_resistance")
            .map(|m| (m.from.as_str(), m.ingredient.as_str()));
        assert_eq!(fire, Some(("awkward", "magma_cream")));
        for m in &r.mix {
            assert!(
                potion_id(&m.from).is_some() && potion_id(&m.to).is_some(),
                "{m:?}"
            );
            assert!(ItemKind::from_name(&m.ingredient).is_some(), "{m:?}");
        }
    }

    fn id(name: &str) -> u32 {
        potion_id(name).unwrap_or(u32::MAX)
    }

    fn stand_window(w: &mut World) {
        w.window = Some(Window {
            id: 2,
            menu: 11,
            size: 41,
            ..Window::default()
        });
    }

    fn put(w: &mut World, s: i16, k: ItemKind, n: i32, potion: Option<&str>) {
        let win = w.window.as_mut().unwrap();
        win.slots.insert(s, (k, n));
        if let Some(p) = potion {
            win.potions.insert(s, id(p));
        }
    }

    fn brew() -> Brew {
        let r = Rules::load();
        let mut b = Brew::new((0, 64, 0), r.mix_for("awkward").unwrap(), &r, 0).unwrap();
        b.stage = BrewStage::Fuel;
        b
    }

    /// A stand with no fuel: the powder is picked up, one right-clicked into the fuel slot.
    #[test]
    fn fuel_goes_in_first_one_powder() {
        let mut w = World::new();
        stand_window(&mut w);
        put(&mut w, 10, ItemKind::BlazePowder, 2, None);
        let mut b = brew();
        assert_eq!(
            b.stages(&w, 10).0,
            Some(Act::Click {
                slot: 10,
                button: 0,
                mode: 0
            })
        );
        w.inventory.carried = Some((ItemKind::BlazePowder, 2));
        assert_eq!(
            b.stages(&w, 11).0,
            Some(Act::Click {
                slot: FUEL,
                button: 1,
                mode: 0
            })
        );
        // In: the rest goes back, then the bottles.
        put(&mut w, FUEL, ItemKind::BlazePowder, 1, None);
        w.inventory.carried = Some((ItemKind::BlazePowder, 1));
        assert_eq!(
            b.stages(&w, 12).0,
            Some(Act::Click {
                slot: 10,
                button: 0,
                mode: 0
            })
        );
        assert_eq!(b.stage, BrewStage::Fuel);
    }

    /// The water bottles go in one by one, never an awkward potion held, then the wart.
    #[test]
    fn water_bottles_then_the_wart() {
        let mut w = World::new();
        stand_window(&mut w);
        put(&mut w, FUEL, ItemKind::BlazePowder, 1, None);
        put(&mut w, 6, ItemKind::Potion, 1, Some("awkward"));
        put(&mut w, 7, ItemKind::Potion, 1, Some("water"));
        put(&mut w, 8, ItemKind::NetherWart, 3, None);
        let mut b = brew();
        assert_eq!(
            b.stages(&w, 1).0,
            Some(Act::Click {
                slot: 7,
                button: 0,
                mode: 0
            })
        );
        assert_eq!(b.stage, BrewStage::Bottles);
        w.inventory.carried = Some((ItemKind::Potion, 1));
        w.inventory.carried_potion = Some(id("water"));
        w.window.as_mut().unwrap().slots.remove(&7);
        assert_eq!(
            b.stages(&w, 2).0,
            Some(Act::Click {
                slot: 0,
                button: 0,
                mode: 0
            })
        );
        w.inventory.carried = None;
        w.inventory.carried_potion = None;
        put(&mut w, 0, ItemKind::Potion, 1, Some("water"));
        // No more water held: one loaded, on to the wart.
        assert_eq!(
            b.stages(&w, 3).0,
            Some(Act::Click {
                slot: 8,
                button: 0,
                mode: 0
            })
        );
        assert_eq!((b.stage, b.loaded), (BrewStage::Ingredient, 1));
        w.inventory.carried = Some((ItemKind::NetherWart, 3));
        assert_eq!(
            b.stages(&w, 4).0,
            Some(Act::Click {
                slot: INGREDIENT,
                button: 1,
                mode: 0
            })
        );
    }

    /// Brewed: the bottle slots hold the result, shift-clicked out; then done.
    #[test]
    fn the_results_come_out_and_it_is_done() {
        let mut w = World::new();
        stand_window(&mut w);
        put(&mut w, 1, ItemKind::Potion, 1, Some("awkward"));
        let mut b = brew();
        b.stage = BrewStage::Wait { since: 0 };
        assert_eq!(
            b.stages(&w, 420).0,
            Some(Act::Click {
                slot: 1,
                button: 0,
                mode: 1
            })
        );
        assert_eq!(b.stage, BrewStage::Take);
        w.window.as_mut().unwrap().slots.remove(&1);
        assert_eq!(b.stages(&w, 421), (None, BrewStatus::Done));
    }

    /// Still water in the stand past the brew time and the slack: `Slow`.
    #[test]
    fn a_brew_that_never_comes_is_slow() {
        let mut w = World::new();
        stand_window(&mut w);
        put(&mut w, 1, ItemKind::Potion, 1, Some("water"));
        let mut b = brew();
        b.stage = BrewStage::Wait { since: 0 };
        assert_eq!(b.stages(&w, 300), (None, BrewStatus::Running));
        assert_eq!(
            b.stages(&w, 400 + BREW_SLACK_TICKS + 1),
            (None, BrewStatus::Failed(BrewFailure::Slow))
        );
    }

    fn body_at(w: &mut World, in_lava: bool) {
        w.body = Some(physics::Body {
            pos: [0.5, 64.0, 0.5],
            in_lava,
            ..physics::Body::default()
        });
    }

    fn hold_potion(w: &mut World, s: i16, p: &str) {
        w.inventory.slots.insert(s, (ItemKind::Potion, 1));
        w.inventory.potions.insert(s, id(p));
    }

    /// Fire resistance is drunk in lava or on fire, not when it is on already or not held; a
    /// healing potion at the danger line.
    #[test]
    fn when_a_potion_is_drunk() {
        let mut w = World::new();
        body_at(&mut w, true);
        assert_eq!(drink_why(&w, &Rules::load(), 6.0, "idle"), None);
        hold_potion(&mut w, 40, "fire_resistance");
        assert_eq!(
            drink_why(&w, &Rules::load(), 6.0, "idle").map(|(p, _)| p),
            Some("fire_resistance")
        );
        w.player
            .effects
            .insert("fire_resistance".to_owned(), (0, 100));
        assert_eq!(drink_why(&w, &Rules::load(), 6.0, "idle"), None);
        w.session.server_ticks = 101;
        assert!(
            drink_why(&w, &Rules::load(), 6.0, "idle").is_some(),
            "the effect ran out"
        );
        body_at(&mut w, false);
        assert_eq!(drink_why(&w, &Rules::load(), 6.0, "idle"), None);
        w.player.on_fire = true;
        assert!(
            drink_why(&w, &Rules::load(), 6.0, "idle").is_some_and(|(_, why)| why == "on fire")
        );
        w.player.on_fire = false;
        hold_potion(&mut w, 41, "healing");
        w.player.health = Some(8.0);
        assert_eq!(drink_why(&w, &Rules::load(), 6.0, "idle"), None);
        w.player.health = Some(5.0);
        assert_eq!(
            drink_why(&w, &Rules::load(), 6.0, "idle").map(|(p, _)| p),
            Some("healing")
        );
    }

    /// Main, 2026-12-02: drunk before the lava reaches the body. Alight out of lava, seen lava
    /// three off, a lava task: each is a reason; lava four off and unseen lava are not.
    #[test]
    fn fire_resistance_is_drunk_before_the_lava() {
        let r = Rules::load();
        let mut w = World::new();
        body_at(&mut w, false);
        hold_potion(&mut w, 40, "fire_resistance");
        w.player.health = Some(20.0);
        w.player.on_fire = true;
        assert!(drink_why(&w, &r, 6.0, "stairs").is_some_and(|(_, why)| why == "on fire"));
        w.player.on_fire = false;
        assert_eq!(drink_why(&w, &r, 6.0, "stairs"), None);
        assert!(drink_why(&w, &r, 6.0, "cast").is_some_and(|(_, why)| why == "lava work: cast"));
        // Lava three east of the feet (0, 64, 0), open to air over it: seen, near.
        let put = |w: &mut World, (x, y, z): Cell, b: data::BlockKind| {
            let pos = BlockPos::new(x, y, z);
            let state = b.info().map_or(0, |i| i.default_state);
            w.overlay.entry(pos.chunk()).or_default().insert(pos, state);
        };
        put(&mut w, (4, 63, 0), data::BlockKind::Lava);
        put(&mut w, (4, 64, 0), data::BlockKind::Air);
        assert_eq!(
            drink_why(&w, &r, 6.0, "stairs"),
            None,
            "four off is not near"
        );
        put(&mut w, (3, 63, 0), data::BlockKind::Lava);
        put(&mut w, (3, 64, 0), data::BlockKind::Air);
        assert!(
            drink_why(&w, &r, 6.0, "stairs")
                .is_some_and(|(_, why)| why.starts_with("lava within 3"))
        );
    }

    /// A drink holds the potion by what it names, uses it, and is done when the effect shows.
    #[test]
    fn a_drink_holds_the_named_potion_and_ends_on_its_effect() {
        let mut w = World::new();
        hold_potion(&mut w, 36, "awkward");
        hold_potion(&mut w, 37, "fire_resistance");
        let r = Rules::load();
        let mut d = Drink::new(&w, &r, "fire_resistance", 0);
        assert_eq!(d.effect.as_deref(), Some("fire_resistance"));
        assert_eq!(
            d.step(&w, 1),
            (Some(Act::Hold { slot: 1 }), DrinkStatus::Running)
        );
        w.held = 1;
        assert_eq!(d.step(&w, 2), (Some(Act::UseItem), DrinkStatus::Running));
        assert_eq!(d.step(&w, 20), (None, DrinkStatus::Running));
        w.player
            .effects
            .insert("fire_resistance".to_owned(), (0, 3600));
        assert_eq!(d.step(&w, 34), (None, DrinkStatus::Done));
    }

    /// Issue 85k (wall 27): far-fortress rods_7 has no magma cube near and no wood, and the
    /// brewing held all 16 bots of race 47537211658 in the fortress to the cap. With no cream
    /// held and no cube or cream lying seen for `cream_grace_ticks` of Nether, the brewing is
    /// over and noted; cream held keeps it on.
    #[test]
    fn no_cream_and_no_cube_seen_ends_the_brewing() {
        let nether = || {
            let mut w = World::new();
            w.step(&world::Event::Packet(protocol::S2c::Login {
                entity_id: 1,
                view_distance: 8,
                simulation_distance: 3,
                dimension_type: 0,
                dimension: "minecraft:the_nether".to_owned(),
                game_type: 0,
            }));
            body_at(&mut w, false);
            w
        };
        let w = nether();
        let mut p = crate::Plan::new(crate::Aim::Race);
        let grace = p.potions.rules.cream_grace_ticks;
        assert!(grace > 0, "{grace}");
        assert!(p.cream_grace(&w, 1).is_none());
        assert!(p.cream_grace(&w, 1 + grace).is_none());
        assert!(p.cream_grace(&w, 2 + grace).is_some());
        assert!(p.potions.over);
        assert!(p.events_since(0).iter().any(|e| {
            e.what
                .starts_with("brewing over: no magma cream held and no magma cube seen")
        }));

        let mut w = nether();
        give(&mut w, 37, ItemKind::MagmaCream, 1);
        let mut p = crate::Plan::new(crate::Aim::Race);
        assert!(p.cream_grace(&w, 1).is_none());
        assert!(p.cream_grace(&w, 2 + grace).is_none());
        assert!(p.potions.cream_seen);
        assert!(!p.potions.over);
    }

    fn give(w: &mut World, s: i16, k: ItemKind, n: i32) {
        w.inventory.slots.insert(s, (k, n));
    }

    /// Issue 85b: sand is smelted at a furnace held, put down here, never at one remembered
    /// elsewhere; with neither, or no fuel, no task.
    #[test]
    fn sand_waits_for_a_furnace_at_hand_or_held() {
        let mut w = World::new();
        body_at(&mut w, false);
        give(&mut w, 36, ItemKind::StonePickaxe, 1);
        give(&mut w, 37, ItemKind::Sand, 3);
        let mut p = crate::Plan::new(crate::Aim::Race);
        assert!(p.bottles_leg(&w, 0).is_none(), "no furnace");
        give(&mut w, 38, ItemKind::Furnace, 1);
        assert!(p.bottles_leg(&w, 200).is_none(), "no fuel");
        give(&mut w, 39, ItemKind::Coal, 2);
        assert!(matches!(p.bottles_leg(&w, 400), Some(Task::Place(_))));
        assert!(p.potions.bottles_furnace);
    }

    /// gen-g4 wall 14: sand with water on a side or over it floods when dug, so it is left; sand
    /// with water only under it or a diagonal off is dug. Race 47237006650 ended 6 of 24 bots
    /// trapped in water in pits dug for bottle sand at the shore.
    #[test]
    fn sand_by_water_is_left() {
        let mut w = World::new();
        let put = |w: &mut World, (x, y, z): Cell, b: data::BlockKind| {
            let pos = BlockPos::new(x, y, z);
            let state = b.info().map_or(0, |i| i.default_state);
            w.overlay.entry(pos.chunk()).or_default().insert(pos, state);
        };
        put(&mut w, (0, 62, 0), data::BlockKind::Sand);
        assert!(!by_water(&w, (0, 62, 0)));
        put(&mut w, (0, 61, 0), data::BlockKind::Water);
        put(&mut w, (1, 62, 1), data::BlockKind::Water);
        assert!(
            !by_water(&w, (0, 62, 0)),
            "under and diagonal do not flood it"
        );
        put(&mut w, (-1, 62, 0), data::BlockKind::Water);
        assert!(by_water(&w, (0, 62, 0)), "a side");
        put(&mut w, (-1, 62, 0), data::BlockKind::Sand);
        put(&mut w, (0, 63, 0), data::BlockKind::Water);
        assert!(by_water(&w, (0, 62, 0)), "over it");
    }

    /// gen-g4 wall 14: no glass furnace is put down from the water; on dry feet it is.
    #[test]
    fn glass_waits_for_dry_feet() {
        let mut w = World::new();
        body_at(&mut w, false);
        give(&mut w, 36, ItemKind::StonePickaxe, 1);
        give(&mut w, 37, ItemKind::Sand, 3);
        give(&mut w, 38, ItemKind::Furnace, 1);
        give(&mut w, 39, ItemKind::Coal, 2);
        let pos = BlockPos::new(0, 64, 0);
        let water = data::BlockKind::Water.info().map_or(0, |i| i.default_state);
        w.overlay.entry(pos.chunk()).or_default().insert(pos, water);
        let mut p = crate::Plan::new(crate::Aim::Race);
        assert!(p.bottles_leg(&w, 0).is_none(), "feet in water");
        assert!(
            p.events
                .iter()
                .any(|e| e.what.starts_with("glass waits for dry feet"))
        );
        w.overlay.entry(pos.chunk()).or_default().insert(pos, 0);
        assert!(matches!(p.bottles_leg(&w, 400), Some(Task::Place(_))));
    }

    /// Issue 85b: bare after a respawn (no pickaxe), no bottle step at all.
    #[test]
    fn a_bare_bot_makes_no_bottles() {
        let mut w = World::new();
        body_at(&mut w, false);
        give(&mut w, 37, ItemKind::Sand, 3);
        give(&mut w, 38, ItemKind::Furnace, 1);
        give(&mut w, 39, ItemKind::Coal, 2);
        let mut p = crate::Plan::new(crate::Aim::Race);
        assert!(p.bottles_leg(&w, 0).is_none());
    }

    /// Issue 85b: glass is crafted at a table held, put down here.
    #[test]
    fn glass_is_crafted_at_a_held_table() {
        let mut w = World::new();
        body_at(&mut w, false);
        give(&mut w, 36, ItemKind::StonePickaxe, 1);
        give(&mut w, 37, ItemKind::Glass, 3);
        let mut p = crate::Plan::new(crate::Aim::Race);
        assert!(p.bottles_leg(&w, 0).is_none(), "no table");
        give(&mut w, 38, ItemKind::CraftingTable, 1);
        assert!(matches!(p.bottles_leg(&w, 200), Some(Task::Place(_))));
        assert!(p.potions.bottles_table);
    }

    /// Issue 85h: glass held and no table: a log held is made planks, four planks a table;
    /// with neither, the wait is noted (race 47351418118's b01 waited unnoted with 6 logs held).
    #[test]
    fn glass_with_no_table_makes_one_of_wood() {
        let mut w = World::new();
        body_at(&mut w, false);
        give(&mut w, 36, ItemKind::StonePickaxe, 1);
        give(&mut w, 37, ItemKind::Glass, 3);
        let mut p = crate::Plan::new(crate::Aim::Race);
        assert!(p.bottles_leg(&w, 0).is_none(), "no wood");
        assert!(
            p.events
                .iter()
                .any(|e| e.what.starts_with("glass bottles wait for a table"))
        );
        give(&mut w, 38, ItemKind::OakLog, 6);
        assert!(matches!(p.bottles_leg(&w, 200), Some(Task::Craft(_))));
        assert!(
            p.events
                .iter()
                .any(|e| e.what.starts_with("glass bottles: planks for a table"))
        );
        w.inventory.slots.remove(&38);
        give(&mut w, 38, ItemKind::OakPlanks, 4);
        assert!(matches!(p.bottles_leg(&w, 400), Some(Task::Craft(_))));
        assert!(p.events.iter().any(|e| {
            e.what
                .starts_with("craft a crafting table for glass bottles")
        }));
    }

    /// Issue 85b: the tasks' ticks past the cap end the bottles for the run.
    #[test]
    fn the_bottles_end_at_their_ticks() {
        let mut w = World::new();
        body_at(&mut w, false);
        give(&mut w, 36, ItemKind::StonePickaxe, 1);
        let mut p = crate::Plan::new(crate::Aim::Race);
        p.potions.bottles_spent = p.potions.rules.detour_cap_ticks;
        p.potions.bottles_last = Some(0);
        assert!(p.bottles_leg(&w, 50).is_none());
        assert!(p.potions.bottles_over);
    }

    /// Issue 85b: the brew is ready before the spawner is left once two rods, the wart and the
    /// cream are held with the water; the rods it spends are no longer held out for.
    #[test]
    fn brewing_is_ready_with_all_held() {
        let mut w = World::new();
        body_at(&mut w, false);
        hold_potion(&mut w, 36, "water");
        give(&mut w, 37, ItemKind::NetherWart, 1);
        give(&mut w, 38, ItemKind::BlazeRod, 2);
        let mut p = crate::Plan::new(crate::Aim::Race);
        assert!(!p.brew_ready(&w, 1, 0, 0), "no cream");
        assert_eq!(
            p.rods_wanted(&w),
            crate::RODS_WANTED,
            "no cream: no extra rods"
        );
        give(&mut w, 39, ItemKind::MagmaCream, 1);
        assert!(p.brew_ready(&w, 1, 0, 0));
        give(&mut w, 38, ItemKind::BlazeRod, 1);
        assert!(!p.brew_ready(&w, 1, 0, 0), "one rod");
        assert_eq!(p.rods_wanted(&w), crate::RODS_WANTED + 2);
        p.potions.rods_spent = 2;
        assert_eq!(p.rods_wanted(&w), crate::RODS_WANTED);
    }
}
