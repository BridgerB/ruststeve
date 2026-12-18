//! Issue 78 wall 6 (docs/problems/food.md): no walk to a log after dusk, and a shelter for the
//! night with what the bot has. The seed relay (races 46213510644 and 46213513160): with the
//! opening's look gone the first night falls in the wood gather, and three badlands bots died
//! eleven times between them walking to far logs after dark (rs-l03-b01, b13, b04).
//!
//! After `dusk_near`, `Plan::choose` (the wood gather) asks `Plan::night_wood` first. It never
//! walks to a log or explores for one ("wood: no log walk after dusk"); it shelters:
//! 1. **a hut** of held shelter blocks round the feet (`cover::hut_block`, the cook's hut's own
//!    rule), "night: hut";
//! 2. else **dug in by hand**: a shaft three deep under the feet, then a pocket two high beside
//!    its foot, the bot stepped into it and the shaft filled over the pocket's mouth with two of
//!    the blocks the dig gave (placed on the shaft's floor, so a falling block never lands on
//!    the bot), "night: dug in by hand (<block> at <cell>)";
//! 3. else **a wait** where it stands, "night: no shelter (...)", naming the nearest
//!    hand-diggable block seen, or none.
//!
//! A cell is dug only when it is the next under the feet or beside the shaft's foot (each face is
//! seen when it is dug: the feet stand on it, or the shaft opened it), when it breaks by hand in
//! `[night] dig_max_ticks` and drops itself, with no lava beside it, a floor under the shaft's
//! cells and nothing that falls over the pocket (stairs.rs's rules). At dawn the bot digs the
//! mouth open again and cuts stairs back up ("night: out of the shelter").

use data::{BlockKind, ItemKind};
use world::{BlockPos, World};

use crate::path::{self, Cell, Goal};
use crate::walk::{Arrive, Walk};

/// Where the night stands. A closed set.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Phase {
    /// No shelter in hand.
    #[default]
    Day,
    /// Placing held blocks round the feet.
    Hut,
    /// Digging the shaft down.
    Shaft,
    /// Digging the pocket beside the shaft's foot, toward `side`.
    Pocket,
    /// Stepping into the pocket.
    Step,
    /// Filling the shaft over the pocket's mouth.
    Seal,
    /// No pocket (the ground falls): a block over the head in the shaft.
    Cover,
    /// In the shelter till dawn.
    Sheltered,
    /// No shelter could be made: waiting where it stands.
    Bare,
    /// Dawn: out again.
    Out,
    // >>> beds (79)
    /// A bed held or placed: placed, used, slept in (`bed::Beds` holds its stage).
    Bed,
    // <<< beds (79)
}

/// The night's state, kept in `food::Up` (its owner's field).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Night {
    pub phase: Phase,
    /// The feet's cell at the top of the shaft.
    pub top: Option<Cell>,
    /// The pocket's direction from the shaft (a unit step on the plane).
    pub side: Option<(i32, i32)>,
    /// Blocks placed (hut or seal).
    pub placed: u32,
    /// The day the log walk's refusal was noted (once a night).
    pub noted_day: Option<i64>,
    /// The next tick a block may be placed (the cook hut's pace).
    pub place_at: u64,
    /// The day the night's mining was noted (once a night; approach 12, issue 81).
    #[serde(default)]
    pub mined_day: Option<i64>,
    /// Near logs walked to after dusk (approach 12b, issue 81), counted in the note.
    #[serde(default)]
    pub near_logs: u32,
    /// The day the night's mining was held back for the dig reserve (noted once a night).
    #[serde(default)]
    pub reserve_day: Option<i64>,
    /// The day a near log was held for a hostile seen (noted once a night).
    #[serde(default)]
    pub guard_day: Option<i64>,
    /// The day the night's mining was held back for the kit's stocking under the open sky
    /// (noted once a night; fx-ready, #167).
    #[serde(default)]
    pub sky_day: Option<i64>,
    /// Night choices held back from mining for the kit's stocking, counted in the note.
    #[serde(default)]
    pub sky_held: u32,
    /// The day the kit's climb waited for the night's shelter (noted once a night).
    #[serde(default)]
    pub climb_day: Option<i64>,
}

/// `config/food.toml [night]`.
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
pub struct NightRules {
    /// The most ticks a block may take to break by hand to be dug in.
    pub dig_max_ticks: u64,
    /// The shaft's depth under the feet.
    pub shaft: i32,
    /// Most blocks a hut takes before it is given up.
    pub hut_max: u32,
    /// Ticks between two placings.
    pub place_every: u64,
    /// Approach 12 (issue 81): the mine rows (`config/goals.toml` ids, first held first) a bot
    /// whose held tools meet the row's `holds` works through the night instead of sheltering.
    /// Empty: every bot shelters (the control arm).
    #[serde(default)]
    pub mine_rows: Vec<String>,
    /// Approach 12b (issue 81): a log seen within this many blocks (flat) of the feet is still dug
    /// after dusk, its walk at most `log_route` cells. 0: no log after dusk (the control arm).
    #[serde(default)]
    pub log_near: f64,
    #[serde(default)]
    pub log_route: usize,
    /// No near log while a hostile is seen within this many blocks of the feet.
    #[serde(default)]
    pub log_guard: f64,
    /// No near log within this many server ticks of a hurt (an arrow from a shooter unseen).
    #[serde(default)]
    pub log_hurt_ticks: u64,
    /// Item 2b (lead, Dec 18): the dig-in counts the pickaxes and shovels held, not the hand
    /// alone. Case 1053 (stuck rs-l05-b09, sprint 50241337631) stood all night on granite with
    /// an iron pickaxe of 231 uses: "night: no shelter (... Granite under the feet does not dig
    /// by hand)", then idle to the cap. false: the hand only (the old rule).
    #[serde(default)]
    pub dig_with_tools: bool,
}

const SIDES: [(i32, i32, i32); 6] = [
    (1, 0, 0),
    (-1, 0, 0),
    (0, 1, 0),
    (0, -1, 0),
    (0, 0, 1),
    (0, 0, -1),
];

fn kind(w: &World, c: Cell) -> Option<BlockKind> {
    w.block_at(BlockPos::new(c.0, c.1, c.2))
}

fn open(k: Option<BlockKind>) -> bool {
    matches!(
        k,
        Some(BlockKind::Air | BlockKind::CaveAir | BlockKind::VoidAir)
    )
}

fn full(k: Option<BlockKind>) -> bool {
    k.and_then(data::generated::shapes::collision) == Some(data::types::Collision::Full)
}

fn lava_beside(w: &World, c: Cell) -> bool {
    SIDES
        .iter()
        .any(|(dx, dy, dz)| kind(w, (c.0 + dx, c.1 + dy, c.2 + dz)) == Some(BlockKind::Lava))
}

/// Breaks by hand in `max` ticks and surely drops a full block to seal with: itself (dirt,
/// sand, red sand) or another (grass, podzol and mycelium drop dirt). Approach 12 (issue 81):
/// "itself" alone refused grass, the commonest ground, and 8 of 13 bare nights in race
/// 47365763085 stood on grass ("GrassBlock under the feet does not dig by hand").
pub fn hand_diggable(k: Option<BlockKind>, max: u64) -> bool {
    let Some(k) = k else {
        return false;
    };
    full(Some(k))
        && data::dig::break_ticks(k, None, false, true).is_some_and(|t| t <= max)
        && data::generated::loot::drops_of(k).iter().any(|d| {
            d.chance >= 1.0
                && d.item
                    .name()
                    .and_then(BlockKind::from_name)
                    .is_some_and(|b| full(Some(b)))
        })
}

/// `hand_diggable`, or broken by one of `tools` in `max` ticks with the same full-block drop
/// (item 2b: a pickaxe takes stone, granite and deepslate in 12 to 23 ticks).
pub fn tool_diggable(k: Option<BlockKind>, tools: &[ItemKind], max: u64) -> bool {
    if hand_diggable(k, max) {
        return true;
    }
    let Some(b) = k else {
        return false;
    };
    full(Some(b))
        && tools
            .iter()
            .any(|t| data::dig::break_ticks(b, Some(*t), false, true).is_some_and(|n| n <= max))
        && data::generated::loot::drops_of(b).iter().any(|d| {
            d.chance >= 1.0
                && d.item
                    .name()
                    .and_then(BlockKind::from_name)
                    .is_some_and(|x| full(Some(x)))
        })
}

/// The pickaxes and shovels held, for `tool_diggable`.
pub fn dig_tools(w: &World) -> Vec<ItemKind> {
    crate::held(w)
        .iter()
        .filter(|(k, n)| {
            **n > 0
                && k.name()
                    .is_some_and(|s| s.ends_with("_pickaxe") || s.ends_with("_shovel"))
        })
        .map(|(k, _)| *k)
        .collect()
}

/// Safe to dig `c` for a shelter: diggable by hand or by `tools`, no lava beside.
fn diggable(w: &World, c: Cell, max: u64, tools: &[ItemKind]) -> bool {
    tool_diggable(kind(w, c), tools, max) && !lava_beside(w, c)
}

/// A held block that can be placed as a full block: the item names a block of full collision.
fn placeable(w: &World) -> Option<ItemKind> {
    let held = crate::held(w);
    // Non-falling first: dirt before sand.
    let mut v: Vec<(bool, ItemKind)> = held
        .iter()
        .filter(|(_, n)| **n > 0)
        .filter_map(|(k, _)| {
            let b = BlockKind::from_name(k.name()?)?;
            full(Some(b)).then_some((crate::stairs::falls(Some(b)), *k))
        })
        .collect();
    v.sort_by_key(|(f, k)| (*f, k.id()));
    v.first().map(|(_, k)| *k)
}

/// The nearest hand-diggable block seen (an exposed face) within the search radius, for the note.
fn nearest_diggable(w: &World, max: u64) -> Option<Cell> {
    let kinds: Vec<BlockKind> = [
        BlockKind::Dirt,
        BlockKind::GrassBlock,
        BlockKind::Sand,
        BlockKind::RedSand,
        BlockKind::Gravel,
        BlockKind::CoarseDirt,
        BlockKind::RootedDirt,
        BlockKind::Podzol,
        BlockKind::Mycelium,
    ]
    .into_iter()
    .filter(|k| hand_diggable(Some(*k), max))
    .collect();
    crate::exposed_near(w, &kinds).into_iter().next()
}

impl crate::Plan {
    /// fx-ready (#167, docs/problems/ready-night.md wall 1): the night's shelter is begun or held
    /// (a hut, a shaft and its pocket, a bed), so the kit's climb to the open sky waits for dawn
    /// rather than cut up through it. Noted once a night ("night: climb waits").
    pub(crate) fn night_shelter_held(&mut self, w: &World, tick: u64) -> bool {
        let held = matches!(
            self.food_up.night.phase,
            Phase::Hut
                | Phase::Shaft
                | Phase::Pocket
                | Phase::Step
                | Phase::Seal
                | Phase::Cover
                | Phase::Sheltered
                | Phase::Bed
        );
        let day = w.day_time().map(|t| t.div_euclid(24_000));
        if held && day.is_some() && self.food_up.night.climb_day != day {
            self.food_up.night.climb_day = day;
            let phase = self.food_up.night.phase;
            self.note(
                tick,
                "night: climb waits".to_owned(),
                format!("the night's shelter ({phase:?}) is kept till dawn; the kit's climb after"),
            );
        }
        held
    }

    /// Wall 6: the wood gather after dusk. `None` by day (and out of a shelter); otherwise the
    /// night's next step: refuse the log walk once a night, then shelter or wait.
    pub(crate) fn night_wood(&mut self, w: &World, tick: u64) -> Option<crate::Task> {
        let overworld = w
            .dimension
            .as_ref()
            .is_some_and(|d| d.name == "minecraft:overworld");
        let day_time = w.day_time()?;
        let rules = crate::food::FoodRules::compiled().ok()?.night;
        let body = w.body?;
        let feet = path::feet_cell(body.pos);
        let dusk = overworld && self.dusk_near(w, tick);
        let mut night = std::mem::take(&mut self.food_up.night);
        let t = if dusk {
            if night.noted_day != Some(day_time.div_euclid(24_000)) {
                night.noted_day = Some(day_time.div_euclid(24_000));
                let origin = self.origin.unwrap_or(body.pos);
                let log = self.nearest_log(w, origin, 0.0, tick);
                let d =
                    log.map(|l| f64::from((l.0 - feet.0).pow(2) + (l.2 - feet.2).pow(2)).sqrt());
                self.note(
                    tick,
                    format!(
                        "wood: no log walk after dusk ({:?} at {})",
                        log,
                        d.map_or("-".to_owned(), |d| format!("{d:.0}"))
                    ),
                    format!("day time {day_time}: after dusk the wood gather shelters instead"),
                );
            }
            // Approach 12 (issue 81): a pickaxe held, no bed and no shelter begun: the night is
            // worked under ground (the row's own stairs down are the dig-in), not waited out.
            let free = matches!(night.phase, Phase::Day | Phase::Bare) && !self.bed_wanted(w);
            let mined = if free {
                self.night_mine(w, &rules, &mut night, day_time, tick)
                    .or_else(|| self.night_log(w, &rules, &mut night, tick))
            } else {
                None
            };
            match mined {
                Some(t) => Some(t),
                None => self.night_step(w, &rules, &mut night, feet, tick),
            }
        } else {
            match night.phase {
                Phase::Day => None,
                Phase::Hut | Phase::Bare => {
                    night = Night::default();
                    None
                }
                // >>> beds (79): the morning after the bed's night (the pick-up below).
                Phase::Bed => {
                    night = Night::default();
                    None
                }
                // <<< beds (79)
                Phase::Shaft
                | Phase::Pocket
                | Phase::Step
                | Phase::Seal
                | Phase::Cover
                | Phase::Sheltered
                | Phase::Out => {
                    night.phase = Phase::Out;
                    let t = self.night_out(w, &mut night, feet, tick);
                    if t.is_none() {
                        night = Night::default();
                    }
                    t
                }
            }
        };
        // >>> beds (79): by day, a bed slept in or placed: the wake counted, the bed dug up.
        let t = match t {
            Some(t) => Some(t),
            None if !dusk
                && (self.beds.placed.is_some()
                    || matches!(self.beds.stage, crate::bed::Stage::Asleep { .. })) =>
            {
                self.bed_morning(w, tick)
            }
            None => None,
        };
        // <<< beds (79)
        self.food_up.night = night;
        t
    }

    fn night_step(
        &mut self,
        w: &World,
        rules: &NightRules,
        night: &mut Night,
        feet: Cell,
        tick: u64,
    ) -> Option<crate::Task> {
        let max = rules.dig_max_ticks;
        let tools = if rules.dig_with_tools {
            dig_tools(w)
        } else {
            Vec::new()
        };
        loop {
            match night.phase {
                Phase::Day | Phase::Out => {
                    // >>> beds (79): a bed held or placed comes before the hut and the dig-in.
                    if self.bed_wanted(w) {
                        night.phase = Phase::Bed;
                        continue;
                    }
                    // <<< beds (79)
                    if crate::SHELTER_BLOCKS
                        .iter()
                        .any(|k| crate::craft::count(w, *k) > 0)
                        && crate::cover::hut_block(
                            w,
                            [
                                f64::from(feet.0) + 0.5,
                                f64::from(feet.1),
                                f64::from(feet.2) + 0.5,
                            ],
                        )
                        .is_some()
                    {
                        night.phase = Phase::Hut;
                        continue;
                    }
                    let under = (feet.0, feet.1 - 1, feet.2);
                    if diggable(w, under, max, &tools) {
                        night.phase = Phase::Shaft;
                        night.top = Some(feet);
                        continue;
                    }
                    night.phase = Phase::Bare;
                    let near = nearest_diggable(w, max);
                    self.note(
                        tick,
                        "night: no shelter".to_owned(),
                        format!(
                            "no shelter block held and {:?} under the feet does not dig by hand; nearest hand-diggable block seen: {}",
                            kind(w, under),
                            near.map_or("none".to_owned(), |c| format!("{c:?}"))
                        ),
                    );
                    continue;
                }
                Phase::Hut => {
                    let pos = [
                        f64::from(feet.0) + 0.5,
                        f64::from(feet.1),
                        f64::from(feet.2) + 0.5,
                    ];
                    let item = crate::SHELTER_BLOCKS
                        .iter()
                        .copied()
                        .find(|k| crate::craft::count(w, *k) > 0);
                    let next = crate::cover::hut_block(w, pos);
                    match (item, next) {
                        (_, None) => {
                            night.phase = Phase::Sheltered;
                            self.note(
                                tick,
                                "night: hut".to_owned(),
                                format!("{} blocks placed round {feet:?}", night.placed),
                            );
                            continue;
                        }
                        (None, Some(_)) => {
                            night.phase = Phase::Day;
                            return self.bare(night, tick, "the hut's blocks ran out");
                        }
                        (Some(item), Some((cell, click, face))) => {
                            if night.placed >= rules.hut_max {
                                return self.bare(night, tick, "hut given up");
                            }
                            return Some(
                                self.place(w, night, rules, item, cell, click, face, tick),
                            );
                        }
                    }
                }
                Phase::Shaft => {
                    let top = night.top.unwrap_or(feet);
                    let bottom = top.1 - rules.shaft;
                    if feet.1 <= bottom {
                        night.phase = Phase::Pocket;
                        continue;
                    }
                    let under = (feet.0, feet.1 - 1, feet.2);
                    let floor = (feet.0, feet.1 - 2, feet.2);
                    if !diggable(w, under, max, &tools)
                        || !(full(kind(w, floor)) || feet.1 - 1 <= bottom)
                    {
                        // A shaft cut short: wait in what there is.
                        return self.bare(
                            night,
                            tick,
                            &format!("the shaft stops at {under:?} ({:?})", kind(w, under)),
                        );
                    }
                    return Some(crate::Task::Dig(crate::dig::Dig::new(w, under, tick)));
                }
                Phase::Pocket => {
                    let side = night.side.or_else(|| {
                        [(1, 0), (0, 1), (-1, 0), (0, -1)]
                            .into_iter()
                            .find(|(dx, dz)| {
                                let low = (feet.0 + dx, feet.1, feet.2 + dz);
                                let high = (feet.0 + dx, feet.1 + 1, feet.2 + dz);
                                let over = (feet.0 + dx, feet.1 + 2, feet.2 + dz);
                                [low, high]
                                    .iter()
                                    .all(|c| open(kind(w, *c)) || diggable(w, *c, max, &tools))
                                    && full(kind(w, (low.0, low.1 - 1, low.2)))
                                    && !crate::stairs::falls(kind(w, over))
                                    && !open(kind(w, over))
                            })
                    });
                    let Some((dx, dz)) = side else {
                        night.phase = Phase::Cover;
                        continue;
                    };
                    night.side = Some((dx, dz));
                    let high = (feet.0 + dx, feet.1 + 1, feet.2 + dz);
                    let low = (feet.0 + dx, feet.1, feet.2 + dz);
                    if let Some(c) = [high, low].into_iter().find(|c| !open(kind(w, *c))) {
                        return Some(crate::Task::Dig(crate::dig::Dig::new(w, c, tick)));
                    }
                    night.phase = Phase::Step;
                    continue;
                }
                Phase::Step => {
                    let (dx, dz) = night.side.unwrap_or((1, 0));
                    let top = night.top.unwrap_or(feet);
                    let shaft = (top.0, top.1 - rules.shaft, top.2);
                    let pocket = (shaft.0 + dx, shaft.1, shaft.2 + dz);
                    if feet == pocket {
                        night.phase = Phase::Seal;
                        continue;
                    }
                    let mut walk = Walk::new(
                        pocket,
                        Goal::Near {
                            pos: pocket,
                            range: 0.3,
                        },
                        Arrive::Goal,
                        tick,
                    );
                    if walk.route_now(w, tick) {
                        return Some(crate::Task::Explore(walk));
                    }
                    return self.bare(night, tick, "no step into the pocket");
                }
                Phase::Seal => {
                    let top = night.top.unwrap_or(feet);
                    let shaft = (top.0, top.1 - rules.shaft, top.2);
                    let mouth = [shaft, (shaft.0, shaft.1 + 1, shaft.2)];
                    let Some(cell) = mouth.into_iter().find(|c| open(kind(w, *c))) else {
                        night.phase = Phase::Sheltered;
                        self.note(
                            tick,
                            "night: dug in by hand".to_owned(),
                            format!(
                                "({:?} at {:?}): a pocket at {feet:?}, the shaft sealed with {} blocks",
                                kind(w, (feet.0, feet.1 - 1, feet.2)),
                                top,
                                night.placed
                            ),
                        );
                        continue;
                    };
                    let Some(item) = placeable(w) else {
                        return self.bare(night, tick, "no block held to seal the shaft");
                    };
                    // On the block under it, top face: the block rests there, never on the bot.
                    let click = (cell.0, cell.1 - 1, cell.2);
                    return Some(self.place(w, night, rules, item, cell, click, 1, tick));
                }
                Phase::Cover => {
                    let top = night.top.unwrap_or(feet);
                    let roof = (top.0, top.1 - rules.shaft + 2, top.2);
                    // What the bot dug into: the block under its feet at the shaft's foot.
                    let block = kind(w, (feet.0, feet.1 - 1, feet.2));
                    if !open(kind(w, roof)) {
                        night.phase = Phase::Sheltered;
                        self.note(
                            tick,
                            "night: dug in by hand".to_owned(),
                            format!(
                                "({block:?} at {top:?}): {} deep, covered at {roof:?}",
                                rules.shaft
                            ),
                        );
                        continue;
                    }
                    // A falling block over the head would land on the bot: only one that stays.
                    let item = placeable(w).filter(|k| {
                        k.name()
                            .and_then(BlockKind::from_name)
                            .is_some_and(|b| !crate::stairs::falls(Some(b)))
                    });
                    let wall = [(1, 0, 4i8), (-1, 0, 5), (0, 1, 2), (0, -1, 3)]
                        .into_iter()
                        .map(|(dx, dz, face)| ((roof.0 + dx, roof.1, roof.2 + dz), face))
                        .find(|(c, _)| full(kind(w, *c)));
                    match (item, wall) {
                        (Some(item), Some((click, face))) => {
                            return Some(
                                self.place(w, night, rules, item, roof, click, face, tick),
                            );
                        }
                        (None, _) | (_, None) => {
                            night.phase = Phase::Sheltered;
                            self.note(
                                tick,
                                "night: dug in by hand".to_owned(),
                                format!(
                                    "({block:?} at {top:?}): {} deep, no cover ({}): the ground falls, so no pocket opens beside the shaft",
                                    rules.shaft,
                                    if item.is_none() {
                                        "only blocks that fall are held"
                                    } else {
                                        "no wall to set a block on"
                                    }
                                ),
                            );
                            continue;
                        }
                    }
                }
                Phase::Sheltered | Phase::Bare => return Some(crate::Task::Idle),
                // >>> beds (79)
                Phase::Bed => match self.bed_night(w, tick) {
                    Some(t) => return Some(t),
                    // Given up tonight (`bed_wanted` false now): the hut or the dig-in.
                    None => {
                        night.phase = Phase::Day;
                        continue;
                    }
                },
                // <<< beds (79)
            }
        }
    }

    /// Approach 12 (issue 81, docs/problems/recovery.md): after a death the respawned bot spent
    /// 81% of its surface nights idle in the wood gather's shelter, while in its first life it
    /// mined through them under ground. With a pickaxe that meets one of `[night] mine_rows`,
    /// the night goes to that row's mining (its stairs down from the surface); noted once a
    /// night, "night: mining".
    fn night_mine(
        &mut self,
        w: &World,
        rules: &NightRules,
        night: &mut Night,
        day_time: i64,
        tick: u64,
    ) -> Option<crate::Task> {
        let table = self.table.clone()?;
        let counts = crate::held(w);
        let row = rules.mine_rows.iter().find_map(|id| {
            table.producers.iter().find(|r| {
                &r.id == id
                    && !r.holds.is_empty()
                    && r.holds.iter().all(|(k, n)| k.have(&counts) >= *n)
            })
        })?;
        let Some(crate::make::Act::Mine { blocks, depth }) = row.act.as_ref() else {
            return None;
        };
        let day = day_time.div_euclid(24_000);
        // fx-ready (#167, docs/problems/ready-night.md wall 1): with the kit made and the second
        // stocking under way, the clean flow climbs back to the open sky from any stair under
        // rock, so a night mine there cut one stair down and the climb one back up, 60 ticks a
        // task, until dawn: race 47885744408's rs-l00-b03 flipped 38 times over 7,000 ticks and
        // went to the lava hunt late enough to meet the cap. The night is sheltered at the top.
        if self.kit_stocking(w) {
            night.sky_held += 1;
            if night.sky_day != Some(day) {
                night.sky_day = Some(day);
                self.note(
                    tick,
                    format!("night: mining held back, kit stocking ({})", row.id),
                    format!(
                        "day time {day_time}: the kit is made and the stocking is under the open \
                         sky; sheltered at the top ({} choices held back)",
                        night.sky_held
                    ),
                );
            }
            return None;
        }
        // The digs to get back out are kept (race 47372149200 rs-l00-b04 mined coal at y 18 all
        // night, its pickaxes down from 83 uses to none, and spent the next day's 10,000 ticks
        // cutting stairs at a log it could not reach): under the travel reserve the night is
        // sheltered, as the planner keeps it for a walk out (blaze wall 7).
        let digs = crate::dig_budget(w, false);
        let reserve = table.survival.travel_reserve_digs;
        if digs < reserve {
            if night.reserve_day != Some(day) {
                night.reserve_day = Some(day);
                self.note(
                    tick,
                    format!("night: mining held back ({})", row.id),
                    format!("{digs} digs held, under the travel reserve {reserve}: sheltered"),
                );
            }
            return None;
        }
        night.phase = Phase::Day;
        if night.mined_day != Some(day) {
            night.mined_day = Some(day);
            self.note(
                tick,
                format!("night: mining ({})", row.id),
                format!(
                    "day time {day_time}: a pickaxe meets {}'s holds, so the night is worked under \
                     ground, not sheltered",
                    row.id
                ),
            );
        }
        Some(self.mine(w, blocks, *depth, tick))
    }

    /// Approach 12b (issue 81): the night's wait was mostly beside a tree. At the dusk refusal
    /// the nearest seen log was within 5 blocks on 20 of 29 nights (race 47336992688), and a
    /// bot with no pickaxe then waited the night out. A log within `log_near` whose dig walk
    /// routes in at most `log_route` cells is still dug (wall 6's deaths were walks to far logs);
    /// with a pickaxe made from it, the night's mining (`night_mine`) follows. Noted
    /// "night: near log".
    fn night_log(
        &mut self,
        w: &World,
        rules: &NightRules,
        night: &mut Night,
        tick: u64,
    ) -> Option<crate::Task> {
        if rules.log_near <= 0.0 {
            return None;
        }
        let body = w.body?;
        // A hostile seen near holds the walk (race 47404110342: rs-l01-b06 and rs-l02-b08 died
        // three times each to skeletons and strays within 1,000 ticks of a near log's walk).
        let foe = w
            .entities
            .values()
            .filter(|e| !e.dead && e.kind != data::EntityKind::Enderman)
            .filter(|e| crate::defend::hostile(e.kind))
            .map(|e| {
                (
                    e,
                    (0..3)
                        .map(|i| (e.pos[i] - body.pos[i]).powi(2))
                        .sum::<f64>()
                        .sqrt(),
                )
            })
            // The distance first, the sight rule after (#188): the sight rule floods the open
            // cells from the eye for each mob it is asked about, and it was asked about every
            // hostile loaded at every choice of the night. Case 188-table-dig (a cave at y -43,
            // the reserve's climb asking the wood choice each tick) ran 14,599 ticks in 37
            // minutes of CI, both stacks of probe 48983875047 in `sight::flood` under here.
            .filter(|(_, d)| *d <= rules.log_guard)
            .filter(|(e, _)| crate::seen::entity_seen(w, e))
            .map(|(e, d)| (e.kind, d))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(k, d)| format!("{k:?} at {d:.0}"))
            .or_else(|| {
                w.hurt_from
                    .filter(|(at, _)| {
                        w.session.server_ticks.saturating_sub(*at) <= rules.log_hurt_ticks
                    })
                    .map(|(at, _)| format!("hurt at {at}"))
            });
        if let Some(why) = foe {
            let day = w.day_time().map(|t| t.div_euclid(24_000));
            if night.guard_day != day {
                night.guard_day = day;
                self.note(
                    tick,
                    format!("night: near log held ({why})"),
                    format!(
                        "a hostile seen within {} or a hurt within {} ticks",
                        rules.log_guard, rules.log_hurt_ticks
                    ),
                );
            }
            return None;
        }
        // The nearest few, as the wood gather tries them: one out of reach (race 47365763085
        // rs-l02-b06: the nearest log 5 blocks over the feet, no route) is refused and the next
        // tried.
        let mut found = None;
        for _ in 0..crate::CANDIDATES_PER_TICK {
            let log = self.nearest_log(w, body.pos, 0.0, tick)?;
            let d = ((body.pos[0] - (f64::from(log.0) + 0.5)).powi(2)
                + (body.pos[2] - (f64::from(log.2) + 0.5)).powi(2))
            .sqrt();
            if d > rules.log_near {
                return None;
            }
            let mut walk = Walk::to_dig(log, tick);
            if walk.route_now(w, tick)
                && walk.waypoints.as_ref().map_or(0, Vec::len) <= rules.log_route
            {
                found = Some((log, d, walk));
                break;
            }
            self.expanded += walk.expanded;
            self.refuse(log, tick);
        }
        let (log, d, walk) = found?;
        night.phase = Phase::Day;
        night.near_logs += 1;
        self.walks += 1;
        self.note(
            tick,
            format!("night: near log {log:?} at {d:.0}"),
            format!(
                "within {} blocks with a route of {} cells or fewer; near log {} tonight's walks",
                rules.log_near, rules.log_route, night.near_logs
            ),
        );
        Some(crate::Task::ToLog(walk))
    }

    fn bare(&mut self, night: &mut Night, tick: u64, why: &str) -> Option<crate::Task> {
        night.phase = Phase::Bare;
        self.note(
            tick,
            "night: no shelter".to_owned(),
            format!("{why}: waiting where it stands"),
        );
        Some(crate::Task::Idle)
    }

    #[allow(clippy::too_many_arguments)]
    fn place(
        &mut self,
        w: &World,
        night: &mut Night,
        rules: &NightRules,
        item: ItemKind,
        cell: Cell,
        click: Cell,
        face: i8,
        tick: u64,
    ) -> crate::Task {
        if w.window.is_some() || w.click.is_some() || !self.acts.is_empty() || tick < night.place_at
        {
            return crate::Task::Idle;
        }
        match crate::hold::toward(w, item) {
            crate::hold::Hold::Held => {
                night.place_at = tick + rules.place_every;
                night.placed += 1;
                self.acts.push(world::Act::UseOn {
                    pos: BlockPos::new(click.0, click.1, click.2),
                    face,
                });
                self.note(
                    tick,
                    format!("night: block {} at {cell:?}", night.placed),
                    format!("{item:?} on {click:?}"),
                );
            }
            crate::hold::Hold::Act(a) => self.acts.push(a),
            crate::hold::Hold::Wait | crate::hold::Hold::Missing => {}
        }
        crate::Task::Idle
    }

    /// Dawn: the mouth dug open again, then stairs up to the shaft's top.
    fn night_out(
        &mut self,
        w: &World,
        night: &mut Night,
        feet: Cell,
        tick: u64,
    ) -> Option<crate::Task> {
        let top = night.top?;
        if feet.1 >= top.1 {
            self.note(
                tick,
                "night: out of the shelter".to_owned(),
                format!("at {feet:?}, the shaft's top {top:?}"),
            );
            return None;
        }
        let (dx, dz) = night.side.unwrap_or((1, 0));
        let target = (top.0 - dx * 3, top.1, top.2 - dz * 3);
        self.dig_toward(
            w,
            target,
            true,
            ("the surface", "night over: out of the shelter"),
            tick,
        )
    }
}
