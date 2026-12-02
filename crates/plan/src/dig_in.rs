//! Issue 75: dug in from a melee swarm (docs/problems/footwork.md, "The swarm"). Race 46855683980
//! (#76's typecraft lane, rs-l00-b00, tick 13,800): a defend held 900 ticks against five spiders
//! at night, the foe switched back and forth between two of them (each switch a fresh `Fight`),
//! the retreat's sprint refused by a wall, health 20 to 0.2, then death. A spider runs faster than
//! the bot walks and climbs any wall or pillar; no route away outruns five of them.
//!
//! A shaft one wide and two deep under the feet does: a melee mob strikes only when its attack
//! box, its own box grown sideways and not up (config/footwork.toml), overlaps the bot's box in
//! height. With the feet two blocks down the bot's box ends 0.2 under the floor the mobs stand
//! on, so none of them reaches it; and a spider, 1.4 wide, cannot enter a cell one wide.
//!
//! Each step digs the block the feet stand on, so its top face is seen (strict no X-ray), when it
//! breaks in `dig_max_ticks` with the tools held, does not fall, and no lava or water is seen
//! beside it or under it. Bounded by `dig_in_ticks`. Pure: the world in, controls and an act
//! out; the defend writes the notes.

use data::BlockKind;
use physics::Controls;
use world::{Act, World};

use crate::dig::{Dig, DigStatus};
use crate::path::{Cell, feet_cell};

/// Where a dig-in stands.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DigIn {
    /// The feet's cell when it began: the shaft's mouth.
    pub mouth: Cell,
    /// The dig under way, and its cell.
    pub dig: Option<(Box<Dig>, Cell)>,
    /// The tick it gives up by.
    pub until: u64,
    /// Cells dug so far.
    pub dug: u32,
}

/// What a tick of the dig-in did.
#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    /// Digging: send these.
    Running(Controls, Option<Act>),
    /// The feet are `depth` under the mouth: dug in.
    In,
    /// It cannot go on (why, for the note).
    Failed(String),
}

fn liquid(k: Option<BlockKind>) -> bool {
    matches!(k, Some(BlockKind::Lava | BlockKind::Water))
}

fn solid(k: BlockKind) -> bool {
    data::generated::shapes::collision(k) != Some(data::types::Collision::Empty)
}

/// Why the cell under the feet cannot be dug now (`None`: it can): it is not seen, not solid,
/// falls, breaks too slowly, or lava or water is seen beside it or under it.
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
    let around = [
        (x + 1, y, z),
        (x - 1, y, z),
        (x, y, z + 1),
        (x, y, z - 1),
        (x, y - 1, z),
    ];
    if let Some(c) = around.into_iter().find(|c| liquid(seen(*c))) {
        return Some(format!("{:?} seen at {c:?}", seen(c)));
    }
    let body = w.body?;
    let items: Vec<data::ItemKind> = w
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

impl DigIn {
    /// A dig-in from the feet's cell, giving up `ticks` on.
    pub fn new(w: &World, tick: u64, ticks: u64) -> Option<Self> {
        let body = w.body?;
        Some(Self {
            mouth: feet_cell(body.pos),
            dig: None,
            until: tick + ticks,
            dug: 0,
        })
    }

    /// One tick: dig the block under the feet until the feet are `depth` under the mouth.
    pub fn step(&mut self, w: &World, tick: u64, depth: i32, max_ticks: u64) -> Status {
        let Some(body) = w.body else {
            return Status::Failed("no body".to_owned());
        };
        let feet = feet_cell(body.pos);
        if (feet.0, feet.2) != (self.mouth.0, self.mouth.2) {
            return Status::Failed(format!("the feet left the shaft for {feet:?}"));
        }
        if feet.1 <= self.mouth.1 - depth && body.on_ground {
            return Status::In;
        }
        if tick > self.until {
            return Status::Failed(format!("not in after its ticks, {} dug", self.dug));
        }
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
                return Status::Failed(why);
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
}
