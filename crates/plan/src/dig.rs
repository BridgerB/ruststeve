//! The dig task (brain/ruststeve/design/digging.md): break one block from where the bot stands
//! and collect what it drops, believing only the server.
//!
//! - **Start**: `player_action` START at the block.
//! - **Finish**: FINISH once the block's break time has passed by the server's clock, with
//!   clojurecraft's margin: `ticks × 1.15 × slowdown + 2` (the 100 ms), the slowdown measured
//!   from `set_time`. An early FINISH is not lost (the server finishes a delayed destroy itself,
//!   brain/game/mc-dig-timing.md), but it is not counted on either.
//! - **Confirm**: the block update to air. Past the deadline without it the dig is retried, and
//!   the third try fails `Refused`.
//! - **Collect**: the drop is picked up when the player's grown box touches it; when it is not
//!   picked up where it fell, the bot walks onto it. Done when the inventory holds more of what
//!   the block drops; a drop that cannot be reached fails `Uncollected`.

use data::{BlockKind, ItemKind};
use world::{Act, BlockPos, DigStep, World};

use crate::path::{self, Cell, Goal};
use crate::walk::{Arrive, TaskStatus, Walk};

/// FINISH this much later than the break time: none, as the vanilla client sends it (its
/// `destroyProgress` reaches 1.0 on the break time's tick). The server takes a FINISH at 70% of
/// its own ticks, and an earlier one is a delayed destroy it finishes itself, never an abort
/// (brain/game/mc-dig-timing.md, read from the 26.1.2 jar); the measured `slowdown` still scales
/// it. clojurecraft's 1.15 and 100 ms (it believed an early FINISH aborted) cost a stone
/// pickaxe's stone 16 ticks for 12: digging is most of a stair's 75 ticks, and stairs were 37%
/// of the gear leg in wide race 47722087854 (docs/problems/gear-smelt.md, fx-gear).
pub const FINISH_MARGIN: f64 = 1.0;
/// And this many ticks more: the START's own trip to the server.
pub const FINISH_EXTRA_TICKS: u64 = 1;
/// Ticks after FINISH (beyond the break time) to wait for the block update (`confirm-ticks`).
pub const CONFIRM_TICKS: u64 = 60;
/// Tries before a dig fails `Refused`.
pub const MAX_TRIES: u32 = 3;
/// Ticks to wait where the drop fell before walking onto it (it falls, then the 10-tick delay).
pub const PICKUP_WAIT_TICKS: u64 = 20;
/// Ticks a collect may take in all before it fails.
pub const COLLECT_TICKS: u64 = 300;
/// The collect walks to within this of the drop's cell: a neighbouring column does, since the
/// touch box reaches 1.3 blocks out (the drop of a trunk's lowest log lies under the trunk,
/// where no one can stand).
pub const BESIDE: f64 = 1.0;
/// A drop farther than this from the block is not the block's.
pub const DROP_RANGE: f64 = 3.0;
/// Ticks a vanished drop is given for this bot's own pickup to show before it counts as taken.
pub const TAKEN_TICKS: u64 = 10;
/// The server's clock over ours is measured once this many server ticks have been heard.
const SLOWDOWN_AFTER: u64 = 200;

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum DigStage {
    Start,
    Finish { at: u64, started: u64 },
    Confirm { deadline: u64 },
    Collect { since: u64, walk: Option<Walk> },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum DigFailure {
    /// The block stood after three tries.
    Refused,
    /// The drop was not picked up in time.
    Uncollected,
    /// No route to beside the drop.
    DropUnreachable,
    /// The walk to the drop failed.
    DropWalkFailed,
    /// The drop went to someone else: it vanished and the bot neither took it nor holds more.
    Taken,
    /// The block was gone before the dig began (another player broke it).
    Gone,
    /// The body is gone.
    Lost,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DigStatus {
    Running,
    Done,
    Failed(DigFailure),
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Dig {
    pub target: Cell,
    pub stage: DigStage,
    pub tries: u32,
    /// What the block drops and how many the bot held before.
    pub drop: Option<ItemKind>,
    pub before: i32,
    pub started: u64,
    /// Where the drop was last seen and where the feet were then: for the case file.
    #[serde(default)]
    pub drop_seen: Option<[f64; 3]>,
    #[serde(default)]
    pub feet: Option<[f64; 3]>,
    /// The drop's entity once seen, and the tick it was last there.
    #[serde(default)]
    pub drop_id: Option<i32>,
    #[serde(default)]
    pub drop_last: u64,
    /// The block's chance drops besides `drop` (flint from gravel, issue 13b), with how many
    /// were held before: either kind collected ends the collect.
    #[serde(default)]
    pub others: Vec<(ItemKind, i32)>,
    /// The tool to dig with when held, before the fastest (issue 18: the hunt's filler is dug
    /// with a wooden pickaxe, never the stone ones' reserve).
    #[serde(default)]
    pub prefer: Option<ItemKind>,
    /// Issue 72: the collect followed its own drop past `DROP_RANGE` (it fell down a hole
    /// under the block): the planner's ledger counts it.
    #[serde(default)]
    pub followed: bool,
}

fn pos((x, y, z): Cell) -> BlockPos {
    BlockPos::new(x, y, z)
}

/// The block's break time in game ticks with the held item (`data::dig`, the rule the server
/// model uses too): a tool's speed and drops from its component; × 0.2 with the eyes in water,
/// ÷ 5 off the ground.
pub fn break_ticks(
    kind: BlockKind,
    held: Option<ItemKind>,
    eye_in_water: bool,
    on_ground: bool,
) -> Option<u64> {
    data::dig::break_ticks(kind, held, eye_in_water, on_ground)
}

/// The item in the selected hotbar slot, as the world last heard it.
pub fn held_item(w: &World) -> Option<ItemKind> {
    w.inventory
        .slots
        .get(&(36 + i16::from(w.held)))
        .map(|(k, _)| *k)
}

/// How much slower the server's ticks run than ours: our ticks over the server's, measured
/// once enough of the server's clock has been heard; 1 before, never under 1.
pub fn slowdown(w: &World) -> f64 {
    let server = w.session.server_ticks;
    if server < SLOWDOWN_AFTER {
        return 1.0;
    }
    (w.ticks as f64 / server as f64).clamp(1.0, 8.0)
}

fn held_of(w: &World, item: ItemKind) -> i32 {
    crate::craft::count(w, item)
}

/// The tool a cut takes with `spare` kept out of it: the fastest other one held that gets the
/// block's drops; `None` when only the spared one does (the dig's own choice then).
pub fn sparing_tool(
    block: BlockKind,
    items: impl IntoIterator<Item = ItemKind>,
    spare: ItemKind,
) -> Option<ItemKind> {
    data::dig::best_tool(block, items.into_iter().filter(|i| *i != spare))
}

impl Dig {
    pub fn new(w: &World, target: Cell, tick: u64) -> Self {
        let tries = w
            .block_at(pos(target))
            .map_or(&[][..], data::generated::loot::drops_of);
        // What it always drops when nothing rarer does (gravel's gravel); the rarer tries
        // before it are its chance drops (gravel's flint).
        let drop = tries.iter().find(|d| d.chance >= 1.0).map(|d| d.item);
        let others: Vec<(ItemKind, i32)> = tries
            .iter()
            .take_while(|d| d.chance < 1.0)
            .map(|d| (d.item, held_of(w, d.item)))
            .collect();
        Self {
            target,
            stage: DigStage::Start,
            tries: 0,
            drop,
            before: drop.map_or(0, |d| held_of(w, d)),
            started: tick,
            drop_seen: None,
            feet: None,
            drop_id: None,
            drop_last: tick,
            others,
            prefer: None,
            followed: false,
        }
    }

    /// `new`, digging with `tool` while one is held.
    pub fn with_tool(w: &World, target: Cell, tick: u64, tool: ItemKind) -> Self {
        Self {
            prefer: Some(tool),
            ..Self::new(w, target, tick)
        }
    }

    fn gone(&self, w: &World) -> bool {
        w.block_at(pos(self.target))
            // Water flows into a block dug beside it at once (an escape's dig, issue 12b).
            .is_none_or(|k| {
                matches!(
                    k,
                    BlockKind::Air | BlockKind::CaveAir | BlockKind::VoidAir | BlockKind::Water
                )
            })
    }

    /// The nearest item entity of the drop's kind within `DROP_RANGE` of the block.
    fn drop_entity(&self, w: &World) -> Option<(i32, [f64; 3])> {
        let main = self.drop?;
        let wanted = |k: ItemKind| k == main || self.others.iter().any(|(o, _)| *o == k);
        let (x, y, z) = self.target;
        let c = [f64::from(x) + 0.5, f64::from(y) + 0.5, f64::from(z) + 0.5];
        w.entities
            .iter()
            .filter(|(_, e)| e.item().is_some_and(|(k, _)| wanted(k)))
            .map(|(id, e)| (*id, e.pos))
            .filter(|(_, p)| {
                (0..3).map(|i| (p[i] - c[i]).powi(2)).sum::<f64>().sqrt() <= DROP_RANGE
            })
            .min_by(|(_, a), (_, b)| {
                let d = |p: &[f64; 3]| (0..3).map(|i| (p[i] - c[i]).powi(2)).sum::<f64>();
                d(a).total_cmp(&d(b))
            })
    }

    /// One tick: the walk's controls while collecting, the act to send, how the dig stands.
    pub fn step(&mut self, w: &World, tick: u64) -> (physics::Controls, Option<Act>, DigStatus) {
        let still = physics::Controls::default();
        let Some(body) = w.body else {
            return (still, None, DigStatus::Failed(DigFailure::Lost));
        };
        let gone = self.gone(w);
        let in_collect = matches!(self.stage, DigStage::Collect { .. });
        let seen = self.drop_entity(w);
        // Issue 72: once the collect knows its drop, it follows that entity past `DROP_RANGE`:
        // the bot's own drop is known as its own act, as in sight (tests/sight.rs). Race
        // 46945164524, rs-l00-b13 at 560: a canopy log with air under it dropped 7 blocks to
        // (20.0, 58.0, -47.1), out of range, and the collect stood its 300 ticks and failed
        // `Uncollected` (8 of 14 jungle bots lost a dig so before their first log).
        let followed = self
            .drop_id
            .filter(|_| in_collect && seen.is_none())
            .and_then(|id| w.entities.get(&id).map(|e| e.pos));
        let drop_at = seen.map(|(_, p)| p).or(followed);
        if followed.is_some() {
            self.followed = true;
        }
        if drop_at.is_some() {
            self.drop_seen = drop_at;
        }
        if let Some((id, _)) = seen.filter(|_| in_collect) {
            self.drop_id.get_or_insert(id);
        }
        if self.drop_id.is_some_and(|id| w.entities.contains_key(&id)) {
            self.drop_last = tick;
        }
        // The drop vanished, not into this bot's hands: someone else took it.
        let taken_by_other = self.drop_id.is_some_and(|id| {
            !w.entities.contains_key(&id) && !w.pickups.iter().any(|p| p.item_entity == id)
        }) && tick.saturating_sub(self.drop_last) > TAKEN_TICKS;
        self.feet = Some(body.pos);
        match &mut self.stage {
            DigStage::Start => {
                if gone && self.tries == 0 {
                    return (still, None, DigStatus::Failed(DigFailure::Gone));
                }
                if gone {
                    self.stage = DigStage::Collect {
                        since: tick,
                        walk: None,
                    };
                    return (still, None, DigStatus::Running);
                }
                let Some(kind) = w.block_at(pos(self.target)) else {
                    return (still, None, DigStatus::Failed(DigFailure::Refused));
                };
                // The fastest tool held that gets the block's drops goes in hand first, and the
                // dig waits until the world shows it selected (issue 11b).
                // The cursor counts: a tool picked up on its way to the hotbar is still the best
                // one. Leaving it out chose the next best mid-swap, put the first one back, and
                // looped (a bot clicked one slot 19,000 times: docs/problems/iron-kit.md wall 6).
                let items: Vec<ItemKind> = w
                    .inventory
                    .slots
                    .values()
                    .chain(w.inventory.carried.iter())
                    .map(|(k, _)| *k)
                    .collect();
                let preferred = self.prefer.filter(|t| items.contains(t));
                if let Some(tool) = preferred.or_else(|| data::dig::best_tool(kind, items)) {
                    match crate::hold::toward(w, tool) {
                        crate::hold::Hold::Held | crate::hold::Hold::Missing => {}
                        crate::hold::Hold::Act(a) => return (still, Some(a), DigStatus::Running),
                        crate::hold::Hold::Wait => return (still, None, DigStatus::Running),
                    }
                }
                let Some(ticks) =
                    break_ticks(kind, held_item(w), body.eye_in_water, body.on_ground)
                else {
                    return (still, None, DigStatus::Failed(DigFailure::Refused));
                };
                self.tries += 1;
                let wait =
                    (ticks as f64 * FINISH_MARGIN * slowdown(w)).ceil() as u64 + FINISH_EXTRA_TICKS;
                self.stage = DigStage::Finish {
                    at: tick + wait,
                    started: tick,
                };
                let act = Act::Dig {
                    step: DigStep::Start,
                    pos: pos(self.target),
                    face: 1,
                };
                (still, Some(act), DigStatus::Running)
            }
            DigStage::Finish { at, started } => {
                // The server judges a FINISH by the player's state then, times the ticks since
                // the start (`handleBlockBreakAction`: progress now * (ticks + 1) >= 0.7): a dig
                // started in the air (a stair's top cell, just stepped down onto) finishes at the
                // on-ground time once the bot has landed, not at five times it (wall 27).
                let now = w
                    .block_at(pos(self.target))
                    .and_then(|k| break_ticks(k, held_item(w), body.eye_in_water, body.on_ground))
                    .map(|t| {
                        *started
                            + (t as f64 * FINISH_MARGIN * slowdown(w)).ceil() as u64
                            + FINISH_EXTRA_TICKS
                    });
                if tick < now.map_or(*at, |n| n.min(*at)) {
                    return (still, None, DigStatus::Running);
                }
                let waited = tick - *started;
                self.stage = DigStage::Confirm {
                    deadline: tick + waited + CONFIRM_TICKS,
                };
                let act = Act::Dig {
                    step: DigStep::Finish,
                    pos: pos(self.target),
                    face: 1,
                };
                (still, Some(act), DigStatus::Running)
            }
            DigStage::Confirm { deadline } => {
                if gone {
                    self.stage = DigStage::Collect {
                        since: tick,
                        walk: None,
                    };
                    return (still, None, DigStatus::Running);
                }
                if tick < *deadline {
                    return (still, None, DigStatus::Running);
                }
                if self.tries >= MAX_TRIES {
                    return (still, None, DigStatus::Failed(DigFailure::Refused));
                }
                self.stage = DigStage::Start;
                (still, None, DigStatus::Running)
            }
            DigStage::Collect { since, walk } => {
                let Some(item) = self.drop else {
                    return (still, None, DigStatus::Done);
                };
                if held_of(w, item) > self.before
                    || self
                        .others
                        .iter()
                        .any(|(k, before)| held_of(w, *k) > *before)
                {
                    return (still, None, DigStatus::Done);
                }
                if taken_by_other {
                    return (still, None, DigStatus::Failed(DigFailure::Taken));
                }
                if tick.saturating_sub(*since) > COLLECT_TICKS {
                    return (still, None, DigStatus::Failed(DigFailure::Uncollected));
                }
                if tick.saturating_sub(*since) < PICKUP_WAIT_TICKS {
                    return (still, None, DigStatus::Running);
                }
                let Some(at) = drop_at else {
                    // Not in sight: it may be picked up as the server tells it; wait out the
                    // collect's time.
                    return (still, None, DigStatus::Running);
                };
                let cell = path::feet_cell(at);
                let fresh = walk.as_ref().is_none_or(|wk| wk.target != cell);
                if fresh {
                    let mut wk = Walk::new(
                        cell,
                        Goal::Near {
                            pos: cell,
                            range: BESIDE,
                        },
                        Arrive::Goal,
                        tick,
                    );
                    if !wk.route_now(w, tick) {
                        return (still, None, DigStatus::Failed(DigFailure::DropUnreachable));
                    }
                    *walk = Some(wk);
                }
                let Some(wk) = walk.as_mut() else {
                    return (still, None, DigStatus::Running);
                };
                match wk.step(w, tick) {
                    (c, TaskStatus::Running) => (c, None, DigStatus::Running),
                    // At the drop: the touch takes it on the next ticks.
                    (_, TaskStatus::Done) => (still, None, DigStatus::Running),
                    (_, TaskStatus::Failed(_)) => {
                        (still, None, DigStatus::Failed(DigFailure::DropWalkFailed))
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn break_times_by_hand() {
        // A log, hardness 2: 60 ticks; in water 300; in water and off the ground 1,500.
        assert_eq!(break_ticks(BlockKind::OakLog, None, false, true), Some(60));
        assert_eq!(break_ticks(BlockKind::OakLog, None, true, true), Some(300));
        assert_eq!(
            break_ticks(BlockKind::OakLog, None, true, false),
            Some(1500)
        );
        // Stone by hand does not harvest: 1.5 / 100 → 150 ticks; bedrock never.
        assert_eq!(break_ticks(BlockKind::Stone, None, false, true), Some(150));
        assert_eq!(break_ticks(BlockKind::Bedrock, None, false, true), None);
        assert_eq!(
            break_ticks(BlockKind::ShortGrass, None, false, true),
            Some(0)
        );
        // A wooden pickaxe on stone: 23 ticks.
        assert_eq!(
            break_ticks(BlockKind::Stone, Some(ItemKind::WoodenPickaxe), false, true),
            Some(23)
        );
    }
}
