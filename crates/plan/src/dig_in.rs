//! Issue 75: dug in from a melee swarm (docs/problems/footwork.md, "The swarm"). Race 46855683980
//! (#76's typecraft lane, rs-l00-b00, tick 13,800): a defend held 900 ticks against five spiders
//! at night, the foe switched back and forth between two of them (each switch a fresh `Fight`),
//! the retreat's sprint refused by a wall, health 20 to 0.2, then death. A spider runs faster than
//! the bot walks and climbs any wall or pillar; no route away outruns five of them.
//!
//! A sealed pocket does: a shaft one wide and `depth` (3) deep under the feet, then a held block
//! placed in the shaft over the head (against the inner face of a shaft wall: the cell over the
//! head has walls on four sides, the mouth has none), so the bot stands in a cell one wide and two
//! high closed all round. There it eats (`Phase::Sealed`), the safest moment to.
//!
//! Each dig takes the block the feet stand on, so its top face is seen (strict no X-ray), when it
//! is solid, does not fall, breaks in `dig_max_ticks` with the tools held, no lava or water is
//! seen beside it, and the cell it drops the bot into is known safe: seen solid, or never seen
//! (the house rule: a cell never seen exposed is rock, `retreat_out`), never seen open, lava or
//! water. A dig that cannot be made, or a seal with nothing to place against, turns to a
//! **pillar** of held blocks, two high: no melee mob but a climbing one reaches a bot two blocks
//! up (their attack boxes grow sideways only). Bounded by `dig_in_ticks`. Pure: the world in,
//! controls and an act out; the defend writes the notes.

use data::{BlockKind, ItemKind};
use physics::Controls;
use world::{Act, BlockPos, World};

use crate::dig::{Dig, DigStatus};
use crate::path::{Cell, feet_cell};

/// Blocks a seal or a pillar is made of, the commonest first (`retreat_out`'s wall blocks).
pub const SEAL_BLOCKS: &[ItemKind] = &[
    ItemKind::Cobblestone,
    ItemKind::CobbledDeepslate,
    ItemKind::Dirt,
    ItemKind::Andesite,
    ItemKind::Granite,
    ItemKind::Diorite,
    ItemKind::Netherrack,
];

/// A pillar this high puts the bot's box over a zombie's head (1.95 tall).
pub const PILLAR_HIGH: u32 = 2;

/// Clicks a seal or a pillar block gets before it gives up.
const PLACE_TRIES: u32 = 3;
/// Ticks a click waits for its block to show.
const PLACE_WAIT: u64 = 10;

/// Times a dig-in with nothing dug or placed yet begins again where the feet were moved to
/// (#171): in wide race 47626280828 all 14 dig-ins that began failed "the feet left the shaft"
/// or "the pillar", 7 within the second they began (the retreat's own slide, a zombie's
/// knock-back), and none was ever dug in. Three melee foes knock the body about a block each
/// blow; this many follows a few blows, and `until` bounds the whole.
pub const MOVES: u32 = 6;
/// Ticks a dig-in steps back into its mouth when a blow knocks the feet into a cell beside it
/// (#171: race 47647520810's rs-l00-b00 was knocked back and forth across one cell edge, five
/// fresh mouths in 40 ticks and no block dug). A walk's step is about 5 ticks a block.
pub const STEP_BACK_TICKS: u32 = 40;
/// How far on the plane from the mouth's middle a body is still stepped back in from.
pub const STEP_BACK_WITHIN: f64 = 1.5;

/// Where a dig-in stands. A closed set.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Phase {
    /// Digging down.
    Dig,
    /// Down: the block over the head.
    Seal,
    /// Closed in: holding, eating when hungry.
    Sealed,
    /// Down, with no seal to be placed: holding three down, open over the head (no melee mob
    /// reaches that far down), eating when hungry.
    Open,
    /// No safe dig: blocks under the feet, `placed` so far.
    Pillar { placed: u32 },
    /// The pillar stands: holding on it.
    OnPillar,
}

/// A dig-in under way or done.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DigIn {
    /// The feet's cell when it began: the shaft's mouth.
    pub mouth: Cell,
    pub phase: Phase,
    /// The dig under way, and its cell.
    pub dig: Option<(Box<Dig>, Cell)>,
    /// The tick it gives up by.
    pub until: u64,
    /// Cells dug so far.
    pub dug: u32,
    /// The block a seal or a pillar is made of.
    pub item: Option<ItemKind>,
    /// The last click to place, and the clicks made for the block in hand.
    pub clicked_at: Option<u64>,
    pub clicks: u32,
    /// A meal under way while sealed, and the meals eaten.
    pub eat: Option<crate::eat::Eat>,
    pub meals: u32,
    /// The notes it owes the ledger, taken by the defend.
    pub notes: Vec<String>,
    /// Times it began again where the feet were moved to (`MOVES`; #171).
    #[serde(default)]
    pub moves: u32,
    /// Ticks spent stepping back into the mouth (`STEP_BACK_TICKS`; #171).
    #[serde(default)]
    pub stepped_back: u32,
}

/// What a tick of the dig-in did.
#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    /// Under way (or holding): send these.
    Running(Controls, Option<Act>),
    /// It cannot go on (why, for the note).
    Failed(String),
}

fn liquid(k: Option<BlockKind>) -> bool {
    matches!(k, Some(BlockKind::Lava | BlockKind::Water))
}

fn solid(k: BlockKind) -> bool {
    data::generated::shapes::collision(k) != Some(data::types::Collision::Empty)
}

/// A block held for a seal or a pillar, and how many.
pub fn seal_item(w: &World) -> Option<(ItemKind, i32)> {
    SEAL_BLOCKS
        .iter()
        .map(|k| (*k, crate::craft::count(w, *k)))
        .find(|(_, n)| *n > 0)
}

/// Why the block under the feet cannot be dug now (`None`: it can): it is not seen, not solid,
/// falls, breaks too slowly, lava or water is seen beside it, or the cell it drops the bot into
/// is not known safe (seen open, lava or water; a cell never seen counts as rock).
pub fn refuse(w: &World, under: Cell, max_ticks: u64) -> Option<String> {
    let seen = |c: Cell| crate::cast::seen(w, c);
    let Some(k) = seen(under) else {
        return Some(format!("{under:?} not seen"));
    };
    if !solid(k) {
        return Some(format!("{k:?} at {under:?} is no floor"));
    }
    if crate::stairs::falls(Some(k)) {
        return Some(format!("{k:?} at {under:?} falls"));
    }
    let (x, y, z) = under;
    let landing = (x, y - 1, z);
    match seen(landing) {
        Some(l) if liquid(Some(l)) => return Some(format!("{l:?} seen under it at {landing:?}")),
        Some(l) if !solid(l) => return Some(format!("a drop: {l:?} seen under it at {landing:?}")),
        Some(_) | None => {}
    }
    let around = [
        (x + 1, y, z),
        (x - 1, y, z),
        (x, y, z + 1),
        (x, y, z - 1),
        (x + 1, y - 1, z),
        (x - 1, y - 1, z),
        (x, y - 1, z + 1),
        (x, y - 1, z - 1),
        (x, y - 2, z),
    ];
    if let Some(c) = around.into_iter().find(|c| liquid(seen(*c))) {
        return Some(format!("{:?} seen at {c:?}", seen(c)));
    }
    let body = w.body?;
    let items: Vec<ItemKind> = w
        .inventory
        .slots
        .values()
        .chain(w.inventory.carried.iter())
        .map(|(i, _)| *i)
        .collect();
    let tool = data::dig::best_tool(k, items).or_else(|| crate::dig::held_item(w));
    match crate::dig::break_ticks(k, tool, body.eye_in_water, true) {
        Some(t) if t <= max_ticks => None,
        Some(t) => Some(format!("{k:?} at {under:?} takes {t} ticks")),
        None => Some(format!("{k:?} at {under:?} does not break")),
    }
}

/// Whether the bot stands in a shaft one wide: every side of its feet's cell and of the cell over
/// it seen solid. A new defend finds the bot so after a dig-in: it holds there, it does not dig
/// deeper.
pub fn in_shaft(w: &World) -> bool {
    let Some(body) = w.body else {
        return false;
    };
    let (x, y, z) = feet_cell(body.pos);
    [(1, 0), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .all(|(dx, dz)| {
            [y, y + 1]
                .into_iter()
                .all(|yy| crate::cast::seen(w, (x + dx, yy, z + dz)).is_some_and(solid))
        })
}

/// Whether the cell over the head is seen solid: a shaft sealed.
pub fn sealed(w: &World) -> bool {
    w.body.is_some_and(|b| {
        let (x, y, z) = feet_cell(b.pos);
        crate::cast::seen(w, (x, y + 2, z)).is_some_and(solid)
    })
}

/// Room for a pillar `PILLAR_HIGH` up: the cells over the head never seen solid.
fn pillar_room(w: &World, feet: Cell) -> bool {
    (2..=2 + i32::try_from(PILLAR_HIGH).unwrap_or(2))
        .all(|dy| !crate::cast::seen(w, (feet.0, feet.1 + dy, feet.2)).is_some_and(solid))
}

fn centre(c: Cell) -> [f64; 3] {
    [
        f64::from(c.0) + 0.5,
        f64::from(c.1) + 0.5,
        f64::from(c.2) + 0.5,
    ]
}

impl DigIn {
    /// A dig-in from the feet's cell, giving up `ticks` on: a dig when the block under the feet
    /// can be dug (`refuse`), a block is held for the seal and the shaft's floor (`depth` down)
    /// is over `lava_level` in the overworld, else a pillar when blocks and room allow. `Err`: neither (why, for the note).
    pub fn new(
        w: &World,
        tick: u64,
        ticks: u64,
        max_ticks: u64,
        depth: i32,
        lava_level: i32,
    ) -> Result<Self, String> {
        let body = w.body.ok_or("no body")?;
        let mouth = feet_cell(body.pos);
        let item = seal_item(w);
        let under = (mouth.0, mouth.1 - 1, mouth.2);
        let overworld = w
            .dimension
            .as_ref()
            .is_some_and(|d| d.name == "minecraft:overworld");
        let floor = mouth.1 - depth;
        let dig_refused = match item {
            None => Some("no block held for the seal".to_owned()),
            // Deep down, unseen lava is common: no shaft there.
            Some(_) if overworld && floor <= lava_level => Some(format!(
                "its floor at y {floor} is at or under the lava-lake level {lava_level}"
            )),
            Some(_) => refuse(w, under, max_ticks),
        };
        let mut notes = Vec::new();
        let phase = match dig_refused {
            None => Phase::Dig,
            Some(why) => {
                let enough =
                    item.is_some_and(|(_, n)| n >= i32::try_from(PILLAR_HIGH).unwrap_or(2));
                if !enough || !pillar_room(w, mouth) {
                    return Err(format!(
                        "no dig ({why}) and no pillar ({})",
                        if enough {
                            "no head room"
                        } else {
                            "too few blocks"
                        }
                    ));
                }
                notes.push(format!("dig in: no dig ({why}); a pillar instead"));
                Phase::Pillar { placed: 0 }
            }
        };
        Ok(Self {
            mouth,
            phase,
            dig: None,
            until: tick + ticks,
            dug: 0,
            item: item.map(|(k, _)| k),
            clicked_at: None,
            clicks: 0,
            eat: None,
            meals: 0,
            notes,
            moves: 0,
            stepped_back: 0,
        })
    }

    /// A bot already in a shaft one wide (an earlier defend's dig-in): held there, sealed or
    /// open as it is, eating when hungry.
    pub fn held(w: &World, tick: u64) -> Self {
        let mouth = w.body.map_or((0, 0, 0), |b| feet_cell(b.pos));
        Self {
            mouth,
            phase: if sealed(w) {
                Phase::Sealed
            } else {
                Phase::Open
            },
            dig: None,
            until: tick,
            dug: 0,
            item: seal_item(w).map(|(k, _)| k),
            clicked_at: None,
            clicks: 0,
            eat: None,
            meals: 0,
            notes: Vec::new(),
            moves: 0,
            stepped_back: 0,
        }
    }

    /// One tick. `food`: the best food held (`eat::best_food`), eaten once sealed (or on the
    /// pillar) when the bot is under full food.
    pub fn step(
        &mut self,
        w: &World,
        tick: u64,
        depth: i32,
        max_ticks: u64,
        food: Option<ItemKind>,
    ) -> Status {
        let Some(body) = w.body else {
            return Status::Failed("no body".to_owned());
        };
        let feet = feet_cell(body.pos);
        match self.phase.clone() {
            Phase::Dig => {
                if (feet.0, feet.2) != (self.mouth.0, self.mouth.2) {
                    if self.dug == 0
                        && let Some(s) = self.moved(&body, feet, "shaft")
                    {
                        return s;
                    }
                    return Status::Failed(format!("the feet left the shaft for {feet:?}"));
                }
                if feet.1 <= self.mouth.1 - depth && body.on_ground {
                    self.phase = Phase::Seal;
                    self.notes.push(format!(
                        "dug in at {feet:?}, {} cells dug, health {:?}",
                        self.dug, w.player.health
                    ));
                    return Status::Running(Controls::default(), None);
                }
                if tick > self.until {
                    return Status::Failed(format!("not down after its ticks, {} dug", self.dug));
                }
                self.dig_step(w, &body, feet, max_ticks, tick)
            }
            Phase::Seal => {
                let over = (feet.0, feet.1 + 2, feet.2);
                if sealed(w) {
                    self.phase = Phase::Sealed;
                    self.notes.push(format!(
                        "sealed in: {:?} over the head at {over:?}, health {:?}",
                        self.item, w.player.health
                    ));
                    return Status::Running(Controls::default(), None);
                }
                let full = |c: Cell| crate::cast::seen(w, c).is_some_and(solid);
                let Some((on, face)) = crate::escape::against(over, full) else {
                    return self.unsealed("nothing to seal against");
                };
                self.place(w, &body, on, face, tick, "seal")
            }
            Phase::Sealed => {
                if !sealed(w) {
                    self.phase = Phase::Seal;
                    self.clicks = 0;
                    self.clicked_at = None;
                    self.notes
                        .push("the seal is gone: sealing again".to_owned());
                    return Status::Running(Controls::default(), None);
                }
                Status::Running(Controls::default(), self.eat_step(w, tick, food))
            }
            Phase::Pillar { placed } => {
                if placed >= PILLAR_HIGH && body.on_ground {
                    self.phase = Phase::OnPillar;
                    self.notes.push(format!(
                        "on a pillar {placed} high at {feet:?}, health {:?}",
                        w.player.health
                    ));
                    return Status::Running(Controls::default(), None);
                }
                if tick > self.until {
                    return Status::Failed(format!(
                        "the pillar not up after its ticks, {placed} placed"
                    ));
                }
                self.pillar_step(w, &body, feet, placed, tick)
            }
            Phase::OnPillar | Phase::Open => {
                Status::Running(Controls::default(), self.eat_step(w, tick, food))
            }
        }
    }

    /// The feet moved off the mouth's column before anything was dug or placed (#171): begun
    /// again from the feet's cell, at most `MOVES` times, noted each. `None`: no more.
    fn moved(&mut self, body: &physics::Body, feet: Cell, what: &str) -> Option<Status> {
        // Knocked into a cell beside the mouth: stepped back in, the dig under way kept.
        let mid = centre(self.mouth);
        let off = (body.pos[0] - mid[0]).hypot(body.pos[2] - mid[2]);
        let beside = feet.1 == self.mouth.1
            && (feet.0 - self.mouth.0).abs() <= 1
            && (feet.2 - self.mouth.2).abs() <= 1;
        if beside && off <= STEP_BACK_WITHIN && self.stepped_back < STEP_BACK_TICKS {
            if self.stepped_back == 0 {
                self.notes.push(format!(
                    "dig in stepped back: knocked to {feet:?}, {off:.1} off the {what} at {:?}",
                    self.mouth
                ));
            }
            self.stepped_back += 1;
            let (yaw, _) = crate::walk::look_at(body.pos, [mid[0], body.pos[1], mid[2]]);
            return Some(Status::Running(
                Controls {
                    forward: true,
                    yaw,
                    ..Controls::default()
                },
                None,
            ));
        }
        if self.moves >= MOVES {
            return None;
        }
        self.moves += 1;
        self.notes.push(format!(
            "dig in moved: the feet left the {what} at {:?} for {feet:?} before it began; again there ({} of {MOVES})",
            self.mouth, self.moves
        ));
        self.mouth = feet;
        self.dig = None;
        self.clicks = 0;
        self.clicked_at = None;
        Some(Status::Running(Controls::default(), None))
    }

    /// A dig that stopped short: a pillar from where the feet stand (`mouth` set to them).
    fn pillar_instead(&mut self, why: &str) -> Status {
        self.notes.push(format!("dig in: {why}; a pillar instead"));
        if self.item.is_none() {
            return Status::Failed(format!("{why}, and no block for a pillar"));
        }
        self.phase = Phase::Pillar { placed: 0 };
        self.clicks = 0;
        self.clicked_at = None;
        Status::Running(Controls::default(), None)
    }

    /// Down with no seal: held open (no melee mob reaches three down).
    fn unsealed(&mut self, why: &str) -> Status {
        self.notes
            .push(format!("unsealed: {why}; held down, open over the head"));
        self.phase = Phase::Open;
        Status::Running(Controls::default(), None)
    }

    fn dig_step(
        &mut self,
        w: &World,
        body: &physics::Body,
        feet: Cell,
        max_ticks: u64,
        tick: u64,
    ) -> Status {
        let under = (feet.0, feet.1 - 1, feet.2);
        let fresh = self.dig.as_ref().is_none_or(|(_, c)| *c != under);
        if fresh {
            // The body falls a tick or two after its floor breaks: wait for it to land (a floor
            // just dug, open under feet that have not dropped yet, is waited on too).
            let open_under = crate::cast::seen(w, under).is_some_and(|k| !solid(k));
            if !body.on_ground || (self.dug > 0 && open_under) {
                return Status::Running(Controls::default(), None);
            }
            if let Some(why) = refuse(w, under, max_ticks) {
                self.dig = None;
                self.mouth = feet;
                return self.pillar_instead(&format!("the dig stops at {under:?}: {why}"));
            }
            let mut dig = Dig::new(w, under, tick);
            dig.drop = None;
            self.dig = Some((Box::new(dig), under));
        }
        let Some((dig, _)) = &mut self.dig else {
            return Status::Failed("no dig".to_owned());
        };
        let (c, act, status) = dig.step(w, tick);
        match status {
            DigStatus::Running => Status::Running(
                Controls {
                    forward: false,
                    back: false,
                    left: false,
                    right: false,
                    sprint: false,
                    ..c
                },
                act,
            ),
            DigStatus::Done => {
                self.dug += 1;
                self.dig = None;
                Status::Running(Controls::default(), act)
            }
            DigStatus::Failed(f) => Status::Failed(format!("the dig of {under:?} failed: {f:?}")),
        }
    }

    /// A click to place the held block on `on`'s face `face`, held for `PLACE_WAIT` ticks; after
    /// `PLACE_TRIES` clicks it turns to a pillar (a seal) or fails (a pillar).
    fn place(
        &mut self,
        w: &World,
        body: &physics::Body,
        on: Cell,
        face: i8,
        tick: u64,
        what: &str,
    ) -> Status {
        let eye = [body.pos[0], body.pos[1] + physics::EYE_HEIGHT, body.pos[2]];
        let (yaw, pitch) = crate::walk::look_at(eye, centre(on));
        let look = Controls {
            yaw,
            pitch: Some(pitch),
            ..Controls::default()
        };
        if self
            .clicked_at
            .is_some_and(|t| tick.saturating_sub(t) < PLACE_WAIT)
        {
            return Status::Running(look, None);
        }
        if self.clicks >= PLACE_TRIES {
            return if what == "seal" {
                self.unsealed("the seal would not place")
            } else {
                Status::Failed(format!("the {what} would not place"))
            };
        }
        let Some(item) = self.item.filter(|k| crate::craft::count(w, *k) > 0) else {
            return Status::Failed(format!("no block left for the {what}"));
        };
        match crate::hold::toward(w, item) {
            crate::hold::Hold::Held => {
                self.clicks += 1;
                self.clicked_at = Some(tick);
                Status::Running(
                    look,
                    Some(Act::UseOn {
                        pos: BlockPos::new(on.0, on.1, on.2),
                        face,
                    }),
                )
            }
            crate::hold::Hold::Act(a) => Status::Running(look, Some(a)),
            crate::hold::Hold::Wait => Status::Running(look, None),
            crate::hold::Hold::Missing => Status::Failed(format!("no block left for the {what}")),
        }
    }

    fn pillar_step(
        &mut self,
        w: &World,
        body: &physics::Body,
        feet: Cell,
        placed: u32,
        tick: u64,
    ) -> Status {
        // A block placed shows under the feet: counted, and the next jump begins.
        let base = self.mouth.1 + i32::try_from(placed).unwrap_or(0);
        if crate::cast::seen(w, (self.mouth.0, base, self.mouth.2)).is_some_and(solid) {
            self.phase = Phase::Pillar { placed: placed + 1 };
            self.clicks = 0;
            self.clicked_at = None;
            return Status::Running(Controls::default(), None);
        }
        if (feet.0, feet.2) != (self.mouth.0, self.mouth.2) {
            if placed == 0
                && let Some(s) = self.moved(body, feet, "pillar")
            {
                return s;
            }
            return Status::Failed(format!("the feet left the pillar for {feet:?}"));
        }
        // Up first; the block goes under the feet once they are clear of its cell.
        if body.pos[1] < f64::from(base) + 1.0 {
            return Status::Running(
                Controls {
                    jump: body.on_ground,
                    pitch: Some(90.0),
                    ..Controls::default()
                },
                None,
            );
        }
        self.place(
            w,
            body,
            (self.mouth.0, base - 1, self.mouth.2),
            1,
            tick,
            "pillar",
        )
    }

    /// Sealed or on the pillar: a meal when under full food and food is held.
    fn eat_step(&mut self, w: &World, tick: u64, food: Option<ItemKind>) -> Option<Act> {
        if let Some(e) = &mut self.eat {
            let (act, status) = e.step(w, tick);
            match status {
                crate::eat::EatStatus::Running => return act,
                crate::eat::EatStatus::Done => {
                    self.meals += 1;
                    self.notes.push(format!(
                        "ate {:?} dug in (meal {}), food {:?}, health {:?}",
                        e.item, self.meals, w.player.food, w.player.health
                    ));
                }
                crate::eat::EatStatus::Failed(f) => {
                    self.notes.push(format!("a meal dug in failed: {f:?}"));
                }
            }
            self.eat = None;
            return act;
        }
        let hungry = w.player.food.is_some_and(|f| f < 20);
        let item = food.filter(|_| hungry)?;
        self.notes.push(format!(
            "eat {item:?} dug in: food {:?}, health {:?}",
            w.player.food, w.player.health
        ));
        let mut e = crate::eat::Eat::new(w, item, tick);
        let (act, _) = e.step(w, tick);
        self.eat = Some(e);
        act
    }
}
