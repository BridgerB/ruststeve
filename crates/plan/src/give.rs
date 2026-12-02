//! Giving one item to a mob (issue 82, piglin bartering; brain/wire/wire-actions.md): hold the
//! item, look at the mob, then one `Act::DropOne` (the item thrown along the look) or one
//! `Act::Interact` (a right-click with it in the main hand), and wait for the server's slot
//! update to say one went. `Task::Give` runs it; the barter plan (`barter`) chooses whom, what
//! and how. Every give writes its sending and its outcome to the ledger (`Plan::give_step`).

use data::ItemKind;
use physics::Controls;
use world::{Act, World};

use crate::Task;
use crate::hold::{self, Hold};

/// A right-click reaches this far from the eye to the mob's middle: the vanilla client's entity
/// interaction range (the `entity_interaction_range` attribute's base, 3.0). The 26.1.2 server
/// allows 3.0 more (`handleInteract`: `isWithinEntityInteractionRange(box, 3.0)`, javap probe
/// 46181340289); the bot keeps to what a client does.
pub const HAND_REACH: f64 = 3.0;

/// Ticks a give may take from its start: holding the item (a swap is up to three clicks, a
/// round trip each), one tick to look, the act, and the server's slot update (one round trip).
/// 40 ticks is 2 s, ten round trips at the 100 ms the races see.
pub const GIVE_TICKS: u64 = 40;

/// How the item goes to the mob.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum How {
    /// Dropped along the look (`player_action` 4): the mob picks it up if it wants it.
    Drop,
    /// Right-clicked onto the mob (`interact`, main hand): `Mob.mobInteract` takes it or not.
    Hand,
}

/// Where a give stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Phase {
    /// Bringing the item to the selected hotbar slot.
    Hold,
    /// Looking at the mob for one tick: a tick's look goes out with its move, after its acts.
    Aim,
    /// Sent at this tick, with this many of the item held then: waiting for one fewer.
    Sent { at: u64, held: i32 },
}

/// Why a give ended without the item going.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum GiveFailure {
    /// The slot named held nothing at the start, or the item is no longer in the inventory.
    Missing,
    /// The mob is gone from the world (or dead).
    Gone,
    /// A right-click asked beyond `HAND_REACH`.
    OutOfReach,
    /// Sent, and the held count never fell within `GIVE_TICKS`: the mob refused it (a
    /// piglin already admiring, angry, or not wanting it) or the drop never left.
    NotTaken,
    /// Not sent within `GIVE_TICKS` (a click never answered).
    Slow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GiveStatus {
    Running,
    Done,
    Failed(GiveFailure),
}

/// One item given to one mob (`Task::Give`).
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Give {
    /// The mob's entity id.
    pub entity: i32,
    /// Window 0's slot the item was in when the give was chosen (its kind is what is held).
    pub slot: i16,
    /// The item, read from `slot` at the start (`None`: the slot was empty).
    pub item: Option<ItemKind>,
    pub how: How,
    pub phase: Phase,
    pub started: u64,
}

/// What one tick of a give does.
#[derive(Clone, Debug, PartialEq)]
pub struct GiveStep {
    pub controls: Controls,
    pub act: Option<Act>,
    pub status: GiveStatus,
}

/// The look from `eye` at `at`: yaw and pitch in degrees, Notchian (yaw 0 toward +z, 90 toward
/// -x; pitch +90 straight down).
fn look(eye: [f64; 3], at: [f64; 3]) -> (f64, f32) {
    let (dx, dy, dz) = (at[0] - eye[0], at[1] - eye[1], at[2] - eye[2]);
    let yaw = (-dx).atan2(dz).to_degrees();
    let pitch = (-dy).atan2(dx.hypot(dz)).to_degrees();
    (yaw, pitch as f32)
}

impl Give {
    /// A give of one item from window 0's `slot` to `entity`.
    pub fn new(w: &World, entity: i32, slot: i16, how: How, tick: u64) -> Self {
        Give {
            entity,
            slot,
            item: w.inventory.slots.get(&slot).map(|(k, _)| *k),
            how,
            phase: Phase::Hold,
            started: tick,
        }
    }

    /// How many of the item the inventory holds.
    fn count(w: &World, item: ItemKind) -> i32 {
        w.inventory
            .slots
            .values()
            .filter(|(k, _)| *k == item)
            .map(|(_, n)| *n)
            .sum()
    }

    /// One tick: hold, aim, send, then wait for the count to fall.
    pub fn step(&mut self, w: &World, tick: u64) -> GiveStep {
        let still = |c: Controls| GiveStep {
            controls: c,
            act: None,
            status: GiveStatus::Running,
        };
        let fail = |f| GiveStep {
            controls: Controls::default(),
            act: None,
            status: GiveStatus::Failed(f),
        };
        let Some(item) = self.item else {
            return fail(GiveFailure::Missing);
        };
        let Some(e) = w.entities.get(&self.entity).filter(|e| !e.dead) else {
            return fail(GiveFailure::Gone);
        };
        let Some(body) = w.body else {
            return still(Controls::default());
        };
        let eye = [body.pos[0], body.pos[1] + physics::EYE_HEIGHT, body.pos[2]];
        // Its middle for a right-click; its feet for a drop, so the throw lands by it.
        let at = match self.how {
            How::Hand => [e.pos[0], e.pos[1] + 0.975, e.pos[2]],
            How::Drop => e.pos,
        };
        let (yaw, pitch) = look(eye, at);
        let aimed = Controls {
            yaw,
            pitch: Some(pitch),
            ..Controls::default()
        };
        let late = tick.saturating_sub(self.started) > GIVE_TICKS;
        match self.phase {
            Phase::Sent { held, .. } => {
                if Self::count(w, item) < held {
                    GiveStep {
                        controls: aimed,
                        act: None,
                        status: GiveStatus::Done,
                    }
                } else if late {
                    fail(GiveFailure::NotTaken)
                } else {
                    still(aimed)
                }
            }
            Phase::Hold | Phase::Aim if late => fail(GiveFailure::Slow),
            Phase::Hold => match hold::toward(w, item) {
                Hold::Held => {
                    self.phase = Phase::Aim;
                    still(aimed)
                }
                Hold::Act(a) => GiveStep {
                    controls: aimed,
                    act: Some(a),
                    status: GiveStatus::Running,
                },
                Hold::Wait => still(aimed),
                Hold::Missing => fail(GiveFailure::Missing),
            },
            Phase::Aim => {
                if hold::held_item(w) != Some(item) {
                    self.phase = Phase::Hold;
                    return still(aimed);
                }
                let far = (0..3).map(|i| (at[i] - eye[i]).powi(2)).sum::<f64>().sqrt();
                if self.how == How::Hand && far > HAND_REACH {
                    return fail(GiveFailure::OutOfReach);
                }
                self.phase = Phase::Sent {
                    at: tick,
                    held: Self::count(w, item),
                };
                GiveStep {
                    controls: aimed,
                    act: Some(match self.how {
                        How::Drop => Act::DropOne,
                        How::Hand => Act::Interact {
                            entity: self.entity,
                        },
                    }),
                    status: GiveStatus::Running,
                }
            }
        }
    }
}

impl crate::Plan {
    /// One tick of `Task::Give`: its act sent, a ledger note when it is sent and when it ends.
    pub(crate) fn give_step(&mut self, w: &World, tick: u64) -> Controls {
        let Task::Give(g) = &mut self.task else {
            return Controls::default();
        };
        let was = g.phase;
        let out = g.step(w, tick);
        let g = *g;
        self.acts.extend(out.act);
        let item = g
            .item
            .and_then(|k| k.name())
            .unwrap_or("nothing")
            .to_owned();
        if let (Phase::Aim, Phase::Sent { held, .. }) = (was, g.phase) {
            self.note(
                tick,
                format!("give sent: {item} to {} ({:?})", g.entity, g.how),
                format!("from slot {}, {held} held", g.slot),
            );
        }
        match out.status {
            GiveStatus::Running => out.controls,
            GiveStatus::Done => {
                self.task = Task::Idle;
                self.retry_at = tick;
                self.note(
                    tick,
                    format!("give done: {item} to {}", g.entity),
                    format!(
                        "one fewer held after {} ticks ({:?}); admiring {}",
                        tick.saturating_sub(g.started),
                        g.how,
                        w.entities.get(&g.entity).is_some_and(|e| e.admiring())
                    ),
                );
                out.controls
            }
            GiveStatus::Failed(f) => {
                self.task = Task::Idle;
                self.retry_at = tick;
                *self.failures.entry(format!("{f:?}")).or_default() += 1;
                self.note(
                    tick,
                    format!("give failed: {f:?}"),
                    format!(
                        "{item} to {} ({:?}) from slot {}, after {} ticks",
                        g.entity,
                        g.how,
                        g.slot,
                        tick.saturating_sub(g.started)
                    ),
                );
                Controls::default()
            }
        }
    }
}
